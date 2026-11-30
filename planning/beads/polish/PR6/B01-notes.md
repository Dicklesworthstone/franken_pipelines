# PR6 B01 bead polish

Reviewed the 35 live B01 work orders against the post-R9 assembled plan, the §0.8 sources, the R6–R9 lead rulings and the B01 rows of PR5 APPLY. The four binding-file SHA-256 values match §0.8. The review used the plan’s pinned facts and offline calculations. The gate outcomes below describe planning checks and fixture expectations.

## 1. Beads changed

- **BD-002** — Replaced the stale `fpline-assay` row with the exact §42.3 row covering WP-22 gas objects and law resolution and WP-25 liquids. The 75-row comparison now matches byte for byte. Clarified the 31 first-ship rows at 290 full-budget kLOC and the separate ≈115 kLOC M0 implementation forecast.
- **BD-009** — Pinned the post-R9 assembled plan and formal bootstrap reference together. Kept the earlier 266-, 268- and 272-row receipts and the five-finding negative fixture with its historical plan digest. Named the renderer as an upstream and the specification-owner fixture consumer BD-421 as a downstream.
- **BD-012** — Named BD-816's direct M1 use of S0 ids, prefixes and hashing while preserving BD-012's WorldId grammar ownership under L9-06.
- **BD-013** — Made the codec e2e step use the existing test-only versioned kind for v1 N−1 dispatch and handed the existing FMT-TESTLOG-1 golden to the downstream BD-042 validator. Named BD-816's codec use.
- **BD-014** — Applied the standing BDF-098/BDF9-02 distinction to `perday_bases`. Mixed typed basis arithmetic expects 180, incompatible support comparison expects 103, and incorrect boundary expects 186. Named BD-080's direct use of the exact volume conversions.
- **BD-016** — Made the sparse DST CSV mechanically comparable to every day in 2026–2030. Require exactly the ten pinned exception dates and compare their UTC endpoints, with 24 hours on all unlisted days. The local API owns the closing run and downstream BD-044 can reuse its fixture through the registered surface. Named the BD-816 time-coordinate handoff.
- **BD-018** — Made the current registry parity golden expect zero findings across the 272 code identities, with a distinct pinned PR4 five-finding negative. Recorded ADR-LEAD-08's served anchor boundary under BD-026. The §44.2 refusal row schema and the external BD-036 relation checker remain the contract.
- **BD-019** — Made the e2e test runnable through the local lint interface with typed Ratebase, Stamp and Gym fixtures. Check identical typed inputs and selectors for adapter parity, and verify context-dependent failures independently. The shipped render integrations receive their scoped oracles. Retained PR5's 307/618 mapping.
- **BD-026** — Bound the eligibility monotonicity test to a fixed cut, viewer and policy, and checked selected-vintage supersession separately. Used only shipped served-form goldens in the product reader. Separated the fixture-backed stop, remediation resume and final continue replays under L9-07, including a rejected continue while BD-107 is open. Named BD-145's CELL-DEC receipt input.
- **BD-028** — Named five direct consumers of the obligation registry, automata and read surface: BD-110, BD-114, BD-324, BD-325 and BD-684.
- **BD-029** — Pinned two admissible interleavings for the alternate-schedule fixture and required deterministic replay of each. The test no longer treats different seed numbers as proof of different event orders.
- **BD-030** — Used §36.5 and AM-45's target-age convention. The golden measures a 1-day registration lead and a 58-day target age, and rejects a 57-day age computed at issue. Kept BD-276's CI-principal registration of the candidate GATE-CORE-10 witness.
- **BD-031** — Bound the separately registered M0 rehearsal to its candidate/backend subject and seeded rejection of substitution for M1 or support qualification. This bead stages the backend fixture and expected disposition, and BD-046 owns its actual doctor replay. BD-276 registers the rehearsal as ruled in L9-06.
- **BD-264** — Fixed the independent wording oracle under §6.5 item 6 and BDF9-03. The validator checks a 307 flag assertion in a gym report, a 618 non-flag gym phrase and a 618 Ratebase accusation. Kept the 300/300 denominators and per-flag, Stamp and render-subset counts.
- **BD-265** — Matched the quoted GATE-CORE-09 pass and failure wording to §52.3 and cited the same-digest KA-SCHED-01 test without a stale quotation. Named the reviewed offline BD-041 capture in the upstream list.
- **BD-384** — Named BD-456's live direct reuse of the independently reviewed calendar and posting cases on the M1 Gasday–Prover path.

**Retained after review.** BD-001 keeps OPEN-FSIM-LICENSE (b), roster matching and the nightly pin. BD-003 keeps the resolved-profile and transitive authority exclusions, and the 80%/100%/115% boundary tests. BD-004/005 keep the isolated profiles, pinned identities and fallback rules. BD-006/007/008 keep the naming, hard-false, deny-by-default and CI/ADR matrix contracts. BD-010's 23 seeded controls require 23 detections and its M0 profile witness remains class `pass`. BD-011 keeps the security inventory, with BD-103 verifying the populated bootstrap entry. BD-015's money, FX and rounding vectors reconcile. BD-017's seven loader fixtures and six tolerance rows retain distinct measures. BD-020 keeps its golden-only GATE-CORE-02 stage and the other two independent witnesses. BD-021 retains the M0 exact and `det` scope and the later TimeBasis stage. BD-022 keeps isolated INT-AS-001 admission. BD-023/024/025 keep candidate persistence, root-last CAS and GATE-STORE-01's separate K and F receipts. BD-027 keeps the ADR-LEAD-08 envelope, algebra, paging and first-useful-page latency. BD-385 keeps fixture-based renderer qualification before the authored-registry replay.

## 2. Beads created

Zero. Existing owners and test beads cover the corrections. The creation ledger is empty.

## 3. Edges added

Zero. All omissions found in the direct dependency lists were already live edges. The checker and a separate two-way check find the plan id and br id for every direct endpoint in all 35 bodies.

## 4. Proposals for the lead

- Keep BD-011's bootstrap-client row planned until BD-232 publishes it. §52.3's GATE-SEC-01 row requires the inventory “for each M0 candidate” and BD-103 already reaches both producers. The seeded scaffold inventory has no dependency on a live capture. Package coordination or chain length alone does not decide that edge.
- Clarify the post-authoring OPEN renderer verification described in §6 below. Confirm which pre-freeze consumer cites the regenerated OPEN outputs after BD-047 publishes the authored rows.
- Treat the new projected package groups as coordination at this export cut under L7-02. The scheduling DAG and delivery firewalls pass. §57.6's R7 figures are dated snapshots.

**Prior proposals and rulings checked.** The four early B01 test logs go through BD-276 under §57.7 rule 9. GATE-WORD-01's 300 pairs and separate counts agree across §6.5, §19.8.4, §52.3 and §55.3. KA-SUB-14 remains a later stage of the units gate through KA-CAP-03. BD-310 and BD-108 own the two M0 CELL-DEC handoffs and BD-123 owns the M1 fallback roster. The BD-028 clock edge to BD-016 is live. OPEN-SUB-13 allows candidate-only data at M0 and independently qualified support only with the matched ADR. The PR5 correction for 180 versus 103 is reflected here and remains with the existing BD-139 and BD-244 work. The PR5 dispositions for the §0.8 ADR set, the resolved closure deny, the served anchor, the wording code and the CI gate writer all stand.

## 5. Design proposed at polish PR6

No new product design. The synthetic timestamps discriminating the AM-45 endpoint and the two pinned LabRuntime interleavings are fixture choices applying existing semantics.

## 6. Plan defects found

- **§0.7 rule 7 and §§54.4, 57.3 — authored OPEN renderer handoff.** §0.7 says “BD-018 reruns the check on the authored registries before freeze” for a manifest that includes OPEN tables and filtered views. BD-018's five-file deliverable in §57.3 omits `open.toml` and BD-047 populates it downstream of BD-018. The full authored replay therefore needs a named post-authoring owner or a staged receipt that separates BD-018's available inputs from BD-047's OPEN inputs. BD-385 can already exercise all four families from fixtures.
- **§57.3, BD-023 import row — supported backend wording.** The row says the M0 close test runs on a filesystem and flush mode “from the supported list.” The owning §§39.3, 54.4 OPEN-SUB-13 and 55.3 explicitly make the M0 evidence candidate-only and require independent qualification plus the support ADR for rollout. Annotate the historical row or put a pointer at the current contract boundary.
- **§57.3, BD-020 and BD-026 import rows — superseded stage split.** BD-020's “first half” and “second” wording predates the three separate M0 `pass` witnesses in §52.3 and §55.3. BD-026's stop-or-continue wording predates §55.3 and L9-07's distinct BD-310 stop/remediation and BD-108 final continue. The live work orders use the current stages. The historical dependency columns remain import records under §57.6.

The assembled plan and bootstrap registry retained their original SHA-256 values during this pass. One read-only `git status --short --branch` ran in the initial parallel intake before the brief's command restriction was read.

## 7. Verdict and verification

**material.** Sixteen work orders corrected. The main changes are the forecast target-age endpoint, the wording oracle's context-sensitive refusal controls, the TimeBasis operation split, the exact Assay crate row, the matched registry golden pair and the M0 rehearsal evidence boundary.

- **Checker and artifacts.** Before and after, `beads_check.py` reported 35/35 clean, with no failures. All 16 body files match the exported descriptions byte for byte. The other 19 bodies and all 35 titles match the intake snapshot. The writes addressed descriptions and BD-026's acceptance field only.
- **Graph.** 362 beads, 1,554 blocking edges, one root (BD-001), 17 leaves and zero cycles. All five requested BV robot views ran. GATE-DLV-00 through -06 have 124, 236, 285, 302, 312, 314 and 319 distinct predecessors, and BD-240 has 93. All eight firewalls pass. BD-090, BD-384 and BD-816 are out of the M0 and Ratebase closures and in M1's. M3–M6 each have exactly BD-145, BD-196 and BD-214 from WP-18.
- **Package projection.** 61 slices, 249 edges. Coordination groups: M0 WP-05/07 and WP-09/11/12/15, M1 WP-02/03/04/12/14/15/16/17/19/20, M2 WP-20/21, M3 WP-22/24. The projection excludes same-WP and WP-30 edges as specified.
- **Known answers.** Recomputed the 75-row crate budget sums (653 kLOC overall, 290 kLOC in first-ship M0 rows, 750,950 LOC as 1.15× overall), 272 registry code/name matches, the pressure rebase (1.002313554708764…), atmospheric conversion (14.695948775513… psia), exact barrel and Dth ratios, temperature affine transform, money rounding, signed i128 order keys across i64, CRC32C `0xE3069283`, and the 6/300 wording FP ceiling. Recomputed ten DST exceptions across 2026–2030, the 109,938-date civil range, dates and weekdays in BD-016/384, spring/fall D + 3 (16:30Z/17:30Z), the synthetic tenth business day (2027-05-17), and the 31-day foundation-expiry fixture. Host tzdata was used for this arithmetic cross-check. BD-265 still supplies the independently pinned implementation oracle.
- **Plan lint.** The post-R9 assembled plan with the current working registry gives 272 canonical refusals, zero errors and ten warning records. The independent code/name check found zero differences in the formal §1.3 and §7.6 rows.
