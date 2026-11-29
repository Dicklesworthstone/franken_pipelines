# PR1 lead integration, Part B

## Applied changes

The receipt counts one fix per bead edited, including retitles, and counts dependency edges separately. Verified all 31 saved bodies and 9 retitles against the live export, with 2 beads receiving both edits. Each added edge names the upstream plan id, tracker id and consumed artifact in the child. [Application receipt](LEAD/applied.txt).

| Child → prerequisite | Why it is needed |
| --- | --- |
| BD-045 → BD-019 | The CLI and robot-docs renderers use the shared wording lint under INV-SUB-36 (§44.6, B02.4.6). |
| BD-055 → BD-051 | Filing extraction uses the actual vintage and quarantine contract (§47.12, §56 WP-05, B02.4.6). |
| BD-102 → BD-281 | Real CLI keyed-write and replay evidence belongs with GATE-VERBS-01 and reaches M0 acceptance through BD-102 (§44.4, §55.3, B02.4.6). |
| BD-107 → BD-282 | M0 consumes the moved service-SLO evidence. The test requires both real binaries and BD-097's reference-runner manifest (§39.12, §57.3, B02.4.6). |
| BD-152 → BD-312 | The wall suite's fail-closed 543 test exercises actual CELL-AUD persistence (§45.3, B05 F1). |
| BD-171 → BD-124 | The synthetic company uses clause-cited CaptureAttribution for owner value (§19.7.3, FINAL D-40, B05 F6). |
| BD-171 → BD-139 | The v0 contract book directly uses Firm issuance and exercisable rights (§16.10, B06.4.3). The scheduler path already reached BD-139 and continues to test its own inputs. |
| BD-174 → BD-331 | T1 uses the exact pinned toy-world artifact for KILL-GYM-MEANING (§34.4, B06.4.4). BD-156 remains the frozen roster producer. |
| BD-184 → BD-328 | The M1 acceptance stage map needs the integrated crash/resume receipt and its uninterrupted-campaign fallback (§30.10, §52.3, B06.4.1). |
| BD-189 → BD-165 | The RegCo GATE-TRF-06 leg extends the vintaged M1 LegalProposition registry (§19.9, §52.3, C-21, B10 F1). |
| BD-190 → BD-158 | RegCo's GATE-DEC-03 consumes the shared counterfactual identity and planted-value fixtures (§26.9, §35.10, B06.4.4). |
| BD-201 → BD-159 | GATE-ROBOT-01 explicitly consumes the twelve TRK-TUTOR-01 regressions separately from its held-out task set (§44.7, §52.3, B06.4.4). |

| Body-only edit or retitle | Change and basis |
| --- | --- |
| BD-011 | The security inventory covers external curl used by BD-232 (§40.2, §45.6, B02). |
| BD-027, BD-028 | Named BD-102 as a downstream CLI example consumer (§55.3, B04). |
| BD-043 | Assigned the enumerated BD-099 through BD-103 fixture/control registrations to the existing preregistered mutation framework (§51.5–51.6, B04). |
| BD-046 | Doctor reports candidate evidence and unsupported durability until the applicable BD-109 qualification (§39.3, §44.6, OPEN-SUB-13, B01). |
| BD-055 | Added Form 2 p.514 reported state mileage for BD-072's §48.4 Jaccard witness and preserved `unavailable` when needed (B03). |
| BD-074, BD-079 | Added BD-091's same-cut Page 700 status guard at GATE-TRF-01 record assembly and BD-089's ceiling/enum absorption step, respectively (§55.3 and §57.3, B04). |
| BD-097 | Named the BD-264 and BD-265 input digests, the catalogue/link-check split, and the stage keys for the already specified controls (§52.3, B01/B02/B04). |
| BD-102, BD-103 | Bound CLI replay to eligible real handlers and examples, and the production profile to a negative test for the BD-283 test CA trust hook (§44.3, §45.6, §55.3, B02). |
| BD-131 | Cited the independent FIX-XSCHED-FUEL capture from BD-300 through BD-084 and kept the retention and CER witnesses distinct (KA-MEAS-05, B04). |
| BD-143, BD-147 | Placed the Prover-close mutation preregistration and correction-window publication witness with BD-143. Described BD-147's CELL-EP handoff at actual authorized root publication, with BD-148 supplying sealed receipts (§9.5, §39.2, §51.6, §51.11, B02/B05). |
| BD-160, BD-161 | Cited the accepted KA-CORE-01 digest in KA-SCHED-01 and added the binding KA-LIQ-05 requirement to the Batch title (§52.3, §55.4, B01/B07). |
| BD-180, BD-182, BD-183, BD-184 | Corrected resume test ownership, pinned the BD-313 parser manifest, added actual status/deciles/rank-refusal controls, and cited the BD-303 settlement capture through BD-090 at M1 (§19.8.9, §28.10, §30.10, §51.5, §55.4, B04/B05/B06). |
| BD-193 | Assigned the July 2027 multiplier and SYS-LIQ-2 resolution and receipt to the existing uncounted nowcast column (§19.8.7, §55.11, P-B06-WP13-01). |
| BD-209, BD-213, BD-218, BD-219, BD-222, BD-225, BD-227 | Replaced truncated tracker titles with complete gate identifiers and short scope descriptions (§57.5, B09). BD-218 also pins BD-319's preregistered denominator and receipt at the M4 use stage (§27.5, §52.3, B05). |
| BD-241 | Named BD-308 as implementation owner and BD-239 as the M0 fixture/seal/test owner (§39.13, B04). |
| BD-326 | Renamed the keyless `ebb.ioc` snapshot lane in the tracker and body heading. The host-terms checks and the separate transactional EBB owner default still apply (§47.8–47.9, FINAL D-13, B02). |

## Proposal dispositions

| Batch | Already satisfied, declined or routed |
| --- | --- |
| [B01](B01-notes.md#4-proposals-for-the-lead) | BD-107 already directly consumes BD-276 and cites its qualification log for the six early logs. BD-312 owns M1 CELL-AUD. Retained BD-028 → BD-016 for direct calendar and DST use even though BD-023 also reaches BD-016. Retained OB-SEAL inside the CAS journal under the current contract. BD-265 has its own oracle capture, so enlarging the fixed BD-232 bootstrap allow-list adds no acceptance coverage. OPEN-DLV-2's pointer correction goes to Part A. Profile registry ownership, renderer ownership, roster lint and six L-MEANING dispositions need decisions below. |
| [B02](B02-notes.md#4-proposals-for-the-lead) | BD-097 already implements validator refusal, both digests and `log_invalid:<V-id>`. BD-099 → BD-043 already exists. BD-051 → BD-284 stays for the exact real-pair witness. Declined direct harness or gate-runner edges on BD-051/058/063 and a gate-runner edge on BD-052. KA publication needs validated CI evidence, while an implementation dependency would also block the week-one capture path. Retain BD-052's existing harness edge and resolve CI production separately. BD-107 consumes the BD-281 receipt via BD-102, so a second edge adds no coverage. The six early logs stay with BD-276's sweep while the rule-9 wording is routed to Part A. |
| [B03](B03-notes.md#4-proposals-for-the-lead) | Declined dropping or retyping BD-062 → BD-060 and BD-064 → BD-060. The sealed-capture pattern is an explicit plan prerequisite, and the proposals do not prove that the direct use is wrong. Week-one harvest remains startable independently. Separate BD-059/074 and other capture-versus-KA tests require decomposition and allocation. BD-288's EIA-176 snapshot is the current M0 path pending the source-register decision. The current checker expands paired KA shorthand and returns clean, so the earlier R failure needs no checker change. |
| [B04](B04-notes.md#4-proposals-for-the-lead) | D3 and D2 already landed, including BD-092 → BD-081/085/089, BD-103 → BD-238 and BD-183 → BD-102. BD-238 already names BD-100/103. BD-107 already cites BD-276/300/302/304/308 via the live producer paths. Declined fallback BD-106 → BD-081/085/089 and direct copies from BD-107, which add no reachability. BD-102's M0 roster has no KA-RB-GAS example requiring BD-086. Keep BD-303 out of BD-107/240. BD-079 → BD-089 and BD-074 → BD-091 would cycle. The former has an absorption step and the latter a candidate-cut citation. BD-026/097 already name CELL-GATE and its CI writer. BD-071 already owns optional EBB HTML fuzz smoke. §57.6 counts are recomputed below. Form 2 pp.111–113, p.518/p.520 discrepancy ownership, FIX-PUB-1, Q-RATES-05..07, verb registration and missing parent stage keys are routed below. |
| [B05](B05-notes.md#graph-and-ownership-proposals-for-the-lead) | Kept BD-109 → BD-312 as a direct durability witness, even though BD-111 also reaches it. Kept the existing BD-143 → BD-112, BD-182 → … → BD-313, BD-179 → … → BD-121 and other verified transitive producer paths. No TUI/live evidence merge. BD-131/183 read status at render or test time, so missing qualification does not block construction of the independent paths. CELL-MEAS and CELL-EP diff kinds, the §26.13 M0 ownership and the BD-211 post-trigger assignment go to the lead. |
| [B06](B06-notes.md#4-proposals-for-the-lead-cross-batch-edges-splits--re-prioritisation-outside-b06) | BD-160 → BD-139 already exists. BD-184 already reaches BD-329 and the other listed witnesses. Kept BD-180 as a preview with independent cut fixtures, with BD-328 separately feeding M1 acceptance. BD-063 already covers Epping across the eight §47.9 hosts. The BD-111 split, renewal-value production, M2 α-spending placement and the bridge layer change need decisions. The detailed P-B06-WP19T-06 proposal concerns BD-190 → BD-158 and is applied. M2 α-spending is a separate decomposition decision. |
| [B07](B07-notes.md#proposals-and-dispositions-for-the-lead) | BD-160 already reaches BD-089 through BD-338, BD-161 reaches BD-015 and BD-168 reaches BD-028 through BD-166/165. Declined direct duplicates. Kept M1 reported/ticket quantities independent of EOS; the optional shared five-OPID roster and EOS crate admission stay in the ruling list. BD-144's implementation/test separation already uses BD-327. |
| [B08](B08-notes.md#enrichment-proposal-dispositions-and-lead-work) | BD-173 already points public CompanyBriefs to BD-195. BD-253 already owns commissioning the later severity review. BD-234 stays independently runnable on its early scope. Preserve BD-235 as a scheduled gate-store reader, keep BD-196/FA triggers outside M2, and keep the domain evidence edges on the stage that consumes their outputs. Deferred producer/test splits, independent episode probes, scoped receipts and prospective WP-13 commitments require allocation or owner selection. No retroactive commitment can count. |
| [B09](B09-notes.md#4-proposals-for-the-lead) | The candidate closure already reaches BD-360 through BD-209 and BD-362 through BD-206. BD-361 remains outside M3 and is reached at M4. BD-363 is M6-only. Kept the listed redundant plan-mandated edges to preserve named stage inputs. Deferred the proposed BD-360/207/242/215 child edges to allocated child work. Kept the current KA-BLOW-01 and KA-DATA-05 producers. Scope and stage rulings below cover the geo.context source, unhosted gates, missing required rows, and GATE-GIRTH-KAT-01. |
| [B10](B10-notes.md#4-proposals-for-the-lead) | BD-222 already hosts GATE-BLOW-01. Declined BD-258 → BD-216/218/222 because proposition rows can be authored before their firing code; declined optional BD-256 → BD-258 for lack of a required input. Kept BD-244's direct §55.12 contract inputs and BD-256's transitive BD-185 path. BD-221 consumes program evidence only at conditional publication, so its GATE-DLV path stays independent. BD-262 → BD-246 depends on the OPEN-DATA-11 selection. Declined the BD-259/260 → BD-257 liquid-pack edges because they couple independent KILL-MEDIUM withdrawals and hard-code OPEN-THESIS-4. Later child and shared-framework allocations stay pending. The fifteen numeric scratch files are outside this assignment and remain on disk. |

No prerequisite edges were removed. The plan grounds the existing direct edges retained above, and the weak capture-pattern edges have no demonstrated error. The graph and checker receipts below use only blocking and parent-child dependencies when computing closure.

BD-302 remains the sealed settlement capture for BD-088. B04's alternative to merge it into BD-064 requires an ownership ruling and a supersession decision under §57.7 rule 8. The source choice should preserve the existing pinned settlement and staff-ROE scopes.

## Graph health

The [live export check](LEAD/graph-after.json) finds **328 beads, 1,229 prerequisite edges, zero cycles and one root, BD-001**. The checker returned **328/328 clean** with zero failures. There are no isolated beads. The 17 leaves include two intentional task leaves under owner defaults, BD-056 (keyed FERC API) and BD-070 (NBPL archive depth), plus delivery and program endpoints. The standalone `br dep cycles` check also returned zero.

The [robot insights](LEAD/bv-insights.json), [plan](LEAD/bv-plan.json), [suggestions](LEAD/bv-suggest.json), [alerts](LEAD/bv-alerts.json) and [priorities](LEAD/bv-priority.json) agree on data hash `5386b61f33f5a887`. This build reports dependency metrics over 240 tasks and epics with 708 induced edges, excluding all 88 test beads. It reports no cycles or isolated nodes and density 0.01234. BD-001 is its one actionable bead, with 239 blocked items in scope and an informational alert for four direct unblocks. The leading betweenness bottlenecks are BD-204 (M2 acceptance and transition to the physics ladder), BD-206 (natural-gas law admission and physics), BD-042 (logging/evidence harness), BD-215 (M3 acceptance) and BD-050 (governed harvest). BD-001 heads its critical-path scores.

The full live graph confirms these three cut vertices. Removing any one leaves a singleton and a connected 326-bead component.

| Articulation point | Detached bead and reason |
| --- | --- |
| **BD-050** | BD-056, the optional data.ferc.gov API client, has only BD-050's governed request path. It stays outside the acceptance closures under OPEN-DATA-KEY. |
| **BD-067** | BD-070, the NBPL archive-depth check, has only the owner posture/source-card prerequisite. GTN's BD-068 also reaches BD-050, so the wider archive branch keeps a path to the core. |
| **BD-227** | BD-228, rank publication under KILL-RLPIPE and the D-21 confirmation budget, needs the company gym as its sole direct prerequisite. The acceptance and read-only API path remains connected through BD-229 and BD-231. |

The reduced robot graph also flags BD-068 and BD-222. With tests included, BD-069 reconnects through BD-071 to BD-042, and BD-255 reconnects through BD-379 to BD-042. Neither is a cut vertex of the full export.

The robot priority recommendations all suggest lowering P0. At confidence 1.00 it suggests P1 for BD-042 and P2 for BD-001, BD-008, BD-012, BD-013 and BD-050. At 0.929 it suggests P2 for BD-033, BD-055 and BD-063. BD-041 is also reported at 0.786. Retained the existing priorities since the plan places these inputs in the M0 foundation, week-one capture, or binding test and acceptance path. The 50 keyword-based suggestions (30 labels, 20 links) supplied no additional plan-supported change. For example, the proposed BD-126 → BD-170 would put the optional EOS spike into M1 acceptance.

The longest live chain is **53 beads, 52 edges**, up from 51 beads before this integration. The governing path now traverses the wording and vintage contracts before filing extraction. One prerequisite-to-consumer witness is below.

```text
BD-001 → BD-002 → BD-003 → BD-007 → BD-008 → BD-011 → BD-013 → BD-017
 → BD-018 → BD-264 → BD-019 → BD-045 → BD-046 → BD-050 → BD-284 → BD-051
 → BD-055 → BD-074 → BD-079 → BD-089 → BD-320 → BD-126 → BD-162 → BD-327
 → BD-144 → BD-171 → BD-172 → BD-177 → BD-348 → BD-185 → BD-186 → BD-349
 → BD-187 → BD-190 → BD-351 → BD-191 → BD-202 → BD-203 → BD-204 → BD-362
 → BD-206 → BD-209 → BD-210 → BD-213 → BD-215 → BD-216 → BD-218 → BD-223
 → BD-224 → BD-226 → BD-227 → BD-229 → BD-231
```

### §57.6 firewall checks

[graph_check.py](LEAD/graph_check.py) walks `.beads/issues.jsonl` by plan id and uses the live package and milestone labels. The closure denominator excludes the starting bead and includes rule-9 edges in the export. The depth counts beads, including the starting bead. [Before](LEAD/graph-before.json) and [after](LEAD/graph-after.json) receipts use the same convention.

| Delivery gate | Bead | Prerequisites before → after | Depth | Firewall violations |
| --- | --- | ---: | ---: | ---: |
| GATE-DLV-00 | BD-107 | 115 → 117 | 25 | 0 |
| GATE-DLV-01 | BD-184 | 215 → 218 | 30 | 0 |
| GATE-DLV-02 | BD-204 | 249 → 252 | 39 | 0 |
| GATE-DLV-03 | BD-215 | 266 → 269 | 45 | 0 |
| GATE-DLV-04 | BD-223 | 276 → 279 | 48 | 0 |
| GATE-DLV-05 | BD-226 | 278 → 281 | 50 | 0 |
| GATE-DLV-06 | BD-231 | 283 → 286 | 53 | 0 |

BD-107, BD-184 and BD-204 reach zero WP-06/18/28 beads, none of BD-056/067/170, and zero M3-or-later beads. All seven delivery closures reach zero WP-31 beads. The four later closures also reach zero WP-06/28 beads and exactly BD-145, BD-196 and BD-214 from WP-18. BD-240's separate Ratebase closure contains 85 prerequisites and zero WP-17/18/19 beads. BD-090 is outside M0 and inside M1.

## Round diff and batch verdicts

`python3 planning/tools/beads_diff.py diff pre-pr1 live` reports **263 → 328 beads**, **65 added**, **zero removed**, **475 edges added** and **zero edges removed** for the entire round. It reports 258 changed existing beads, 185 over 10% change, median change 0.5956, mean change 0.4908, and 398,799 → 829,056 body words. The [full diff](LEAD/beads-diff.txt) contains all 65 created IDs and the change ranking. Part B accounts for **38 bead fixes and 12 of the added edges**, with zero removals.

| Batch | Verdict | Main result in the batch note |
| --- | --- | --- |
| B01 | Material | Temporal and wording oracles, precise substrate/foundation contracts. |
| B02 | Material | Rule-9 revalidation, real-binary and SLO tests, capture and data oracles. |
| B03 | Material | M0 NPMS/EIA-176 pins, dependencies, vintage and source-scope controls. |
| B04 | Material | Independent Ratebase oracles, restore producer, milestone stop path and stage evidence. |
| B05 | Material | M1 filing, watch, qualification, tariff and Manifold ownership and evidence. |
| B06 | Material | Forecast/scheduler and ledger/scorer producers, integrated M1 resume battery. |
| B07 | Material | Gasday and exact money, clean-room EOS boundaries, safety gates, M1 readiness. |
| B08 | Material | RegCo, M2 forecasts, scored episodes, stage-specific workflow and terminal evidence. |
| B09 | Material | Four M3–M6 producers, sixteen edges and later-stage decompositions. |
| B10 | Material | WP-31 boundary and contract corrections, twelve gate test beads and sixty-four edges. |

## Rulings for the lead

These are 15 grouped rulings on the bead-level decisions and material plan choices surfaced by Part B. Part A owns the detailed evidence and classifications in `planning/review/R6-from-beads.md`.

1. **M0 substrate and rule 9.** Ratify BD-276's relocated sweep and the timing for validating early close-evidence logs. Decide the durable `fpline.testlog/1` format and N−1 read contract, gate-register invalid-log and unregistered-subject exits, field-set and seed rules, and whether to separate week-one capture from CI gate writers. Adopt candidate-only OPEN-SUB-13 until BD-109 and the support ADR. Set the two SLO sampling rules.
2. **M0 workspace ownership.** Ratify the BD-001 profile shell and BD-005 schema validation, `xtask check-roster`, ownership or retirement of `plan_render.py` in BD-018, the six L-MEANING dispositions, and the boundary cases for phrase mapping, FMT-QTY-1 and the exact 1.15× ceiling. Confirm whether to add a non-CAS OB-SEAL route.
3. **M0 acceptance and writers.** Ratify or rename the lead-only CELL-DEC verb and `dec_` schema, plus the SYS-slot record route. Decide first-failure stop versus fix-cycle escalation for GATE-RB-01, its two proposed spine children, KA-MEAS-05's pass class, BD-104/106 parent stage rows, and any formal GATE-DATA-01 producer-split change in §55.3. Confirm BD-308's replay/bundle/restore verb ownership and name a `cert show` owner, a general FIX-PUB-1 owner, and registry owners for Q-RATES-05..07.
4. **Access, week-one harvest and forms.** Align §47.9 and §52.3 on BD-288's M0 EIA-176 input. Set the Form 549B/552 and keyless-fallback policy and the narrow eLibrary/VFP access paths. Decide whether to extend BD-055 to Form 2 pp.111–113 or retain typed unavailable construction cards, and assign the p.518 versus p.520 issuer-discrepancy comparison. Keep the WP-06 archive decision separate from the posted customer-index snapshot.
5. **M1 clocks, ownership and staging.** Split BD-111's core WatchRule/OB-WATCH work from GATE-DIFF-02 before the April 2027 BD-135 clock is at risk. Choose formal T-3/T-4 stage rules, exact nowcast clocks, the first-disclosure search and any additional prospective registrations. Decide the Epping/July audit division and any nonblocking BD-137/BD-192 linkage. Keep the ordered BD-079/089 absorption unless the lead chooses to rewire it. Keep BD-302 as the capture owner unless the lead chooses consolidation with BD-064.
6. **M1 publication, tariffs and regulated surfaces.** Approve or decline new CELL-EP/CELL-MEAS diff kinds and assign the release writer's real publication boundary. Resolve the PPA production day count, authority deadline, durable id and refusal ambiguities, the Firm renewal-value verb's owner/milestone and the branch-specific KILL-TRF-ORDER dispositions. Ratify M0/M1 Manifold header/registry ownership, fallback roster placement and registration, plus calibration, zero-SE and evidence-authority policies.
7. **M1 layer and safety choices.** Choose a neutral intent type or move the bridge→books crate edge to M1 under L-1. Ratify Gasday/Prover composition, typed units gaps and whether curtailment needs a durable prefix. Resolve EOS std-only/`det` admission and evidence placement, optional five-OPID roster sharing and independent mechanical limits. Preserve D-18's independent models and admission policy.
8. **M2 score and design qualification.** Resolve AM-33/§49.9 estimability, absent rank admission versus the four-score rule, D-21 null selection, the M2 board α-spending ledger, day-180 discovery versus actual adequate-information evidence, and the 12-cell budget. Freeze actual stage ownership, corpus independence and reviewer/adoption custody before results.
9. **M2 acceptance registry.** Choose stage/classes for BD-192, KA-LIQ-01, E2 ClosePolicy, GATE-ROBOT-01 and GATE-AGENDA-01, and specify the public CompanyBrief token check. Preserve the cutoff job, admitted evidence requirements and no-retroactive-forecast rule. Allocate the deferred stage-specific product/test children to exact producers when the M2 epics are decomposed.
10. **M3 rows and source ownership.** Set the required GATE-DLV-03 inventory for BD-360, BD-362 and BD-215's WF/COUP/GATE stages. Classify the non-closure rows, including BD-361 KA-CAPX-01, KA-FLU-04 and GATE-PACK-01. Resolve GATE-GIRTH-KAT-01's M3 producer and record class, GATE-FILE-03/GATE-SCHED-03 ownership, KA-DATA-05/KA-BLOW-01 placement and the BD-208 Survey source split. Assign unique producers and settle Alliance/Viking/SYS-LIQ-1 scope, T6 and the EIA/EBB conditional input classes.
11. **M4–M6 delivery and physics.** Set remaining required stage keys/classes and exact owners for branched feasibility, the fs-gasnet PR, the WP-29 renderers, conditional human trials, and OB-UNGS-BRA/192.12. Resolve the `fpline-liquids`/EventWindow home, REF-490's other use, GATE-FSIM-RECONV's oracle and the explicit-world wording against D-15.
12. **WP-31 schemas and command registration.** Choose the acyclic Manifold/Prover VOI composition and register or retire the proposition, response/plan, challenge, advisory trial, Blowdown and severity read/run verbs. Decide the durable wrapper/schema names and generated families under L5-10, seeded registry slices, KILL-SPEC measurements and the X-01 generation-stage identity. Define applicable refusal codes for export, advisory designs, undue discrimination and protected data.
13. **WP-31 operator, markets and authority.** Decide the independent-law conditions on GATE-TRF-06's M4 refusal set, GATE-MKT-03's canonical checks and Hub input wiring, the licensed input policy, and legal-pack stage routes. Give GATE-DATA-10's partner run its scoped class and sanction a pack suspension/reinstatement record. Select OPEN-DATA-11 before wiring partner evidence to a consuming gate. Keep WP-31 evidence outside GATE-DLV prerequisite closures.
14. **WP-31 severity and medium packs.** Register BD-253's own later STATREV-family review and decide how AM-38 tail predicates and disclosure scope apply. Resolve the blowdown destinations and contents of existing liquids, the OPEN-FLU-6/KA-FLU-08 tension and the NGL conversion measurand. Allocate a shared D-16a framework if chosen and preserve pack-local kill decisions.
15. **Deferred implementation/test IDs.** Allocate the BD-245, BD-254, BD-263, BD-261, BD-253, BD-262, BD-259 and BD-260 gate tests at their milestone rounds. Allocate the BD-249 clearing/gym-tier and BD-255 S2/R2 production children and the BD-254 structural generator edges there. At the same stage-specific decomposition, place the B03/B08/B09 test splits and BD-211's post-trigger candidate advancement with the registered producer and fallback evidence.
