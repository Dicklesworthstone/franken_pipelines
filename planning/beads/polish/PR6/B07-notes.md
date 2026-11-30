# PR6 B07 polish

Reviewed 34 assigned work orders, including PR5’s BD-816 and BD-817, against the assembled plan, the §0.8 binding clauses, the R6–R9 lead rulings, the B07 enrichment proposals and prior rounds, PR5 APPLY, and the live tracker. The initial checker was 34/34 clean. The semantic review covered stage ownership and eligibility, named interfaces, fixture arithmetic, source wording and the test-log wire contract.

## 1. Beads changed

All 34 already required FMT-TESTLOG-1. Their end-to-end instructions now specify the existing BD-042 v1 wire shape. The scorer commitment goes in tagged `seed.value` with kind `commitment`; a non-secret seed uses the appropriate tagged variant. Canonical `inputs_digest`, typed expected/observed values, applicable tolerance, decision, refusal, binary execution, fault attribution and required failure crash pack remain in the same CAS-backed witness. An invalid cited log grants no stage eligibility.

| Bead | B07 disposition |
|---|---|
| BD-160 | Corrected the logging example. Named the tutorial, RegCo bump witness and five-cycle scheduler as downstream consumers. Timely-only runtime scope and the pinned intraday fixtures stay distinct. |
| BD-161 | Corrected the logging example and named the RegCo world and independent liquid panel consumers. Rechecked quality bank, reserve, linefill and title-exit arithmetic. |
| BD-162 | Corrected the logging example and named the Books and Stamp consumers. Recomputed the WLS case and retained the PR5 KA-MEAS-03 coverage boundary. |
| BD-163 | Corrected the logging example for the reproducible moment and sealed replay cases. Kept the declared price mode, stationary initialization and same-draw controls. |
| BD-164 | Corrected the logging example and named the RegCo factor-design downstream. Kept the M1 synthesis and M3 conditional evidence distinct. |
| BD-165 | Corrected the logging example and named the X-01 fault-suite downstream. Kept the scoped L8-01 check 3 and frozen legal-registry handoff. |
| BD-166 | Corrected the logging example and named the synthesis, automata, floor-oracle and Girth projection downstreams. Kept the cadence and edition-source fixtures. |
| BD-167 | Corrected the logging example and named the tutorial, transport, toy-engine and RegCo conduct downstreams. Verified Barlow/PIR and the action-level comparison. |
| BD-168 | Corrected the logging example and named the transport and RegCo conduct downstreams. Recomputed KA-CON-03’s normal quantiles and retained the independent class-pass route witness. |
| BD-169 | Corrected the logging example and named the independent law-admission witness. Verified the two published fixture records and recomputed Z from P, ρ, R and T; the M1 attempt stays unqualified. |
| BD-170 | Corrected the logging example. Confirmed that the recorded spike feeds M3 via BD-205 and is absent from M0–M2 closures. |
| BD-171 | Corrected the logging example and short criterion for sealed replay. Named tutorial, RegCo conduct and fitted-company downstreams. Kept the PR4 N-SCRIPT design and L8-04 no-split ruling. |
| BD-172 | Corrected the logging example and short criterion for the sealed COS fixture. Kept the $1 comparisons, independent oracle and all five generator defects. |
| BD-173 | Specified the actual M1 CompanyBrief `record` producer with its CI writer, digests, denominators, adverse verdict and missing/invalid controls. Corrected the sealed log shape, BD-177’s direct edge description and named the T-4, transport and M2 acceptance consumers. |
| BD-174 | Corrected the sealed wire example and short criterion. Named the T3 witness downstream and kept all AM-05 outcomes and the T1 arm ownership. |
| BD-175 | Fixed double-counting of retries, exact cap comparisons and equality-boundary fixtures. Corrected the scorer log fields. Named the later null-pilot witness. Kept the prior proposed clustered bound and the distinct 12-cell ranking requirement. |
| BD-176 | Corrected the wire example and short criterion for sealed and lab seeds. Named the X-01 downstream. Recomputed all three E-WIDE expected CRPS values and kept the exploit battery with BD-176. |
| BD-177 | Corrected the sealed logging example and named the RegCo conduct, bump, commercial and five-cycle work that consumes the v0 freeze. |
| BD-178 | Corrected the logging example and named the check-agreement, M2 agenda, workflow and held-out corpus downstreams. |
| BD-179 | Corrected the logging example for shipper relabelling, contract permutations and Batch controls. |
| BD-180 | Corrected the sealed logging example and short criterion for crash/resume and PPA replay. |
| BD-181 | Corrected the logging example for the registered prepare/check fuzz matrix. Kept the IW-10 refusal-recovery terminology. |
| BD-182 | Corrected the logging example for the pinned FIX-PUB-1 parser corpus and quarantine controls. |
| BD-183 | Required three separate M1 witnesses, including the class-record coverage report. Corrected CosShadow’s qualification preconditions, named the adapter and writer prerequisites, and kept all candidate-derived transport evidence. |
| BD-184 | Corrected explicit acceptance classes and rate/stage producer references, synced the token-envelope check, and exposed the existing BD-141 tracker/milestone conflict. Preserved BD-141’s optional NBPL fixture and GATE-CAP-01 dry run, BD-140’s GATE-CAP-02 stage, and the keyless CapacityRight deliverable. |
| BD-241 | Corrected the logging example. Retained the full and stripped licensed-artifact replay fixtures, unchanged lower classes, and eligible/denied certificate reads. |
| BD-336 | Corrected the logging example. Kept type/fixture production separate from BD-164’s independent gate execution. |
| BD-337 | Corrected the logging example for the earliest Console/Tailboard route check and source-linked obligation clocks. |
| BD-338 | Corrected the logging example and named BD-162 as the consumer of the allocation and measurement identity. The Prover result still uses `alc_`. |
| BD-339 | Corrected the logging example for the independent floor matrix and mutation catches. |
| BD-456 | Completed the BD-042 logging contract while preserving four curtailment lifecycle cases and the separate jurisdiction-calendar controls. |
| BD-457 | Corrected the sealed wire example and short criterion while retaining the independent M2 full-transcript, with-read/no-read and public-smoke isolation tests. |
| BD-816 | Fixed the purported §39 quote, bound the §17.3.2 evidence and custody fields, corrected per-version digest and legacy-reader comparisons, and distinguished truncation from CRC corruption. Named the pre-registration and layer check providers and completed the logged codec/route tests. |
| BD-817 | Replaced a false pointwise Winkler property with AM-35’s expected-loss test and exact tail counterexample. Added independent finite-law goldens, typed zero-mass log loss, AM-43 numerical-error propagation, the §51.8 planted-truth control, and full class-record evidence admission. |

## 2. Beads created

None. All test and implementation deliverables had an owner. BD-936 through BD-947 remain unused and `B07-created.jsonl` is empty.

## 3. Edges added

| Child | Prerequisite | Evidence |
|---|---|---|
| BD-816 (fpl-bd-816-zq8v) | BD-043 (fpl-bd-043-odk) | BD-816 logs seeded CRC/corruption and forbidden layer-edge controls. Its BD-042 fault evidence consumes BD-043’s registered manifest and detector contract. |
| BD-817 (fpl-bd-817-4024) | BD-155 (fpl-bd-155-jqd) | §51.8 requires a forecaster fed planted truth to be caught by §35.5’s leak check. BD-155 provides the local planted-leak witness and comparator. |

Each prerequisite was unreachable before the addition. Neither prerequisite reached its child. Both edges leave all existing delivery and Ratebase closure memberships intact.

## 4. Proposals for the lead

- Resolve the existing BD-184 → BD-141 blocking edge. The tracker and §57.4 list it, while §55.4 puts the GATE-CAP-01 M1 pilot outside acceptance. The pilot’s optional fixture and the public CapacityRight deliverable should survive any scheduling correction. Check other paths to BD-141 before changing the edge.
- The separate M2 scorer BD-193 currently has no path to BD-817. At M2 decomposition bind the M1 independent fixture digest if the M2 suite consumes it and add the corresponding dependency. Its scored-record evidence must remain M2-specific.
- Leave BD-162 → BD-160 declined per the PR4 lead ruling. §42.3 says, “BD-160/162 exercise independent inputs and reconcile the receipt at composition level without a crate edge between the kernels.” The ledger consumes independent neutral fixtures and BD-456 integrates both runtime producers. Chain length does not enter that disposition.
- Leave the PR5-declined BD-165 → BD-126 and BD-564 → BD-165 edges declined. The PR5 refusal-roster and pilot scope actions remain in force.
- P-B07-183 is satisfied in plan space by the retained reachable BD-564 renewal-value handler and the BD-113/114 transport witness paths via BD-178. BD-152 remains the independent wall witness through BD-184, outside the handler roster. The installed producer/example join remains a candidate-time test. P-B07-241 stays implemented in BD-241 using the pinned `m1-restore-licensed-price-tape.v1.json` full and stripped manifests.
- The assembled §57.4 BD-170 row still has broader wording than the tracker’s current title. Refresh the assembled row per L8-05 through the lead.

## 5. Design proposals

No new product or statistical design proposals. The finite-support scoring and two-shipper codec examples instantiate existing registered predicates. They do not change D-21, D-24, OPEN defaults or rank criteria.

## 6. Plan defects

1. **§55.4 versus §57.4 and the live tracker.** §55.4 says “GATE-CAP-01's M1 pilot (BD-141) is outside M1 acceptance and gates nothing until M4.” The BD-184 §57.4 row and the live tracker both block BD-184 on BD-141. The issue is prerequisite scheduling, separate from stage membership. BD-184’s work order now calls out the discrepancy.
2. **§55.4, §57.4 and RISK-47.** The token rows print 12,056 and 18,084 as `≤` bounds for a measured mean. The D-21/F69 calculation gives 500,000,000/41,472 = 1,953,125/162 and 500,000,000/27,648 = 1,953,125/108. Whole-token displays are approximations. For example 12,056.1 passes the exact 12-cell point comparison and 18,084.1 passes the exact 8-cell comparison. BD-175 and BD-184 use exact comparisons and count retries once.
3. **§51.10 versus §52.3 and §55.4.** The generic `kill` example cites KILL-GYM-MEANING’s unqualified result without qualifying milestone. §52.3 explicitly makes the complete T1 run a `record` at M1 for its pass, kill or unqualified outcome. BD-184 uses the explicit M1 class.
4. **§10 versus §52.3 and §55.4.** The local GATE-CORE-13 table lists M2 only and omits the M1 toy stage and AM-43’s numerical-error propagation. The canonical register and milestone membership govern BD-817.
5. **§57.4 BD-169 and BD-170 summaries.** “GATE-EOS-NIST may pass here” conflicts with §12.15, §42.3 and §55.4’s unqualified M1 attempt and M3 suite qualification. “Outside every acceptance closure” conflicts with §57.6 and L8-05’s M0–M2 rule and the live BD-205 dependency. Both are prior outstanding plan defects.
6. **§57.2 wire shorthand.** The record-field prose alternates `seed` and `seed_commitment`; BD-042 v1 uses one tagged `seed` key. Clarify the logical versus wire spelling in §57.2 or FMT-TESTLOG-1 to prevent future work orders from specifying an extra top-level key.

## 7. Verdict

**material**. Changed 34 existing beads, created zero and added two prerequisites. Final batch checker was 34/34 clean. Live export contained 362 beads and 1,556 edges with zero cycles. The closure check passed all seven delivery firewalls and the independent Ratebase closure. Longest chain remained 69. The 34 saved bodies matched the tracker byte for byte and every direct neighbor resolved in both namespaces.

Independent arithmetic assertions passed for EPSQ and allocation, sulfur and barrel settlement, linefill, WLS, Barlow and PIR, alarm-power multipliers, E-WIDE CRPS, dates, tariff share bounds, the EOS Z consistency check, and both new scoring and token-budget boundary fixtures. Pinned external oracles remain implementation-time inputs. The review ran no product or acceptance gates.

A read-only `git status` ran during initial intake before the brief was read. All tracker mutations used `br`.
