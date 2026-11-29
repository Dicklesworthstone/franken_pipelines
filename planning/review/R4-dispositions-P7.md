# Round 4 dispositions: Part VII (P7_verification_gates_risks_opens.md)

Integrator: P6+P7+P8+P9 (single owner of the gate register and beads, L3-02; Gemini family). Line numbers are those of
`planning/draft/P7_verification_gates_risks_opens.md` after this pass. Every shared item and duplicate copy in Parts VI
and VIII was synchronized in the same pass (`R4-dispositions-P6.md`, `R4-dispositions-P8.md`).

**L3-04 same-family check:** `R4_bundle_P7.md` contains zero `R4-agy1-*` (same-family) items (all 14 items are
`R4-cod1-*` or `R4-cod2-*`, Codex family).

**L3-01 statistics check:** All 14 items were checked against L3-01. Zero items alter any D-21..D-26, D-33 or
AM-01..AM-35 statistics rule (0 `LEAD-STATS`); all edits are process, dependency, witness, fixture or verification fixes
explicitly permitted by L3-01.

## Dispositions table (14 items)

| Item | Verdict | What changed (§, lines) | Reason |
|---|---|---|---|
| R4-cod1-01 | agree | §51.10 (l. 283–305): makes `registries/gates.toml` explicit `required_by` membership, per-stage subject/producer/prerequisite/outcome declarations and explicit class/closure outcomes the sole milestone input (retaining that a fallback marker alone grants no acceptance credit). §52.3 `GATE-GATE-01` (l. 654): requires two-way agreement between required stages and closures, single rendering per required stage in §55, rejection of cadence-only milestone requirements or producerless stages, and import-time validation of M0/M1 producers and M2 stages (with parent producers for unresolved children). §52.3 `GATE-PLAN-LINT-01` (l. 673): Milestone `Assembly` → `Assembly; M0 (BD-009), class pass`. §52.3 `GATE-DLV-00..06` (l. 712): `"every required stage registered for the milestone"`. §52.6 (l. 787–796): recounted M0 54→56, other 18→16. §54.3 `OPEN-DLV-12` (l. 1032): records `BD-009`. Copies changed: P8 §55.1 (l. 50–54), `BD-097` (l. 1191), §57.8 `OPEN-DLV-12` (l. 1537). | Eliminates the three-selector drift between §51.10 tags, §52.3 cadence labels and §55 prose tables (specifically resolving §55.3 requiring `GATE-PLAN-LINT-01` at M0 while §52.3 listed only `Assembly`). |
| R4-cod1-02 | agree | §51.10 `GateRecord` (l. 276–279) and `Milestone receipts` (l. 306–322): records required prerequisite stage keys, exact evidence ids/digests (owner and fallback witnesses included), selected branch and qualification anchor on each `gtr_`; reevaluates prerequisite witnesses recursively (requiring a rerun or recorded equivalence for a successor witness); validates the witness set at both acceptance and release authority boundaries; seeds an unchanged consumer of an invalidated oracle, a replacement oracle and a preview-to-release invalidation in `BD-097`. Copies synchronized: §52.3 `GATE-GATE-01` (l. 654) and P8 `BD-097` (l. 1191). | Prevents an older consumer PASS from silently pairing with a replacement oracle without rerunning, and closes the preview-to-release invalidation window while keeping historical records replayable. |
| R4-cod1-03 | agree | §52.3 `GATE-VERBS-01` (l. 672): moves M1 transport-stage `gtr_` production to `BD-183` over the full registered M1 handler set and real `INT-FMCP-001`/`INT-FTUI-01` parity evidence on released transports or exercised registered fallbacks, with `BD-113`/`BD-114` supplying adapter evidence; Milestone `M0 (BD-102, CLI and generated registry); M1 (BD-183, transport stage); standing`. §54.3 `OPEN-DLV-12` (l. 1032): updated from `BD-113`/`BD-114` to `BD-183`. Copies changed: P8 §55.4 (l. 321), `BD-102` (l. 1196), `BD-113`/`BD-114` (l. 1215–1216), `BD-178` (l. 1336), `BD-183` (l. 1341), §57.8 `OPEN-DLV-12` (l. 1537). | `BD-113` and `BD-114` depend only on `BD-044` and cannot depend on `BD-178` without creating a cycle; `BD-102` previously omitted `BD-047`, `BD-048`, `BD-066`, `BD-095`, `BD-096` and `BD-097`; `BD-178` previously precluded the CLI-only TUI fallback. |
| R4-cod1-04 | agree | §52.3 `GATE-WF-01` (l. 681, composed with `R4-cod2-01`): freezes a case matrix by milestone, fixture, mode, card branch and due clock at decomposition; separates M2 `WF-10` independent credit/cash-out producers and `WF-01`/`WF-08` filing legs (alongside M2+ general workflow cases and `R4-cod2-01`'s direct-call origin cases) from M4 shared `WF-06` credit / `WF-03` report resume orders and floor-clock decline; requires checking every enabled branch in the matrix, logging actual prerequisite producers, reporting recognized later-stage branches by due stage, and keeping a stage open on any missing due-branch producer. Copies changed: P8 §55.5 (l. 426), §55.7 (l. 618), `BD-201` (l. 1371). | Prevents M2 `GATE-WF-01` from pulling M4 `WF-03`/`WF-06` cards into M2 while still requiring real applied credits, cash-out and monthly close evidence in M2. |
| R4-cod1-05 | agree | §52.3 `GATE-PROG-01` (l. 710): updates Milestone cell so `BD-235` evaluates the registered month-12 cut under §55.5, records every unavailable, ineligible or failed demonstration, checks eligible evidence for all five on its PASS branch, and appends a separate verdict on any later eligible cut. Copies changed: P8 §55.5 `BD-235` row (l. 410), §55.5 prose (l. 451–459), `BD-235` (l. 1376). | Seals the 2027-11-30 cutoff instant/time zone and persists the scheduled-job receipt across writer outages so a December retry evaluates the original cut and post-cutoff evidence belongs to a later cut. |
| R4-cod1-06 | agree | §52.3 `GATE-RB-01` (l. 533): Milestone `M0` → `M0, class pass (BD-236)`. §52.3 `GATE-DLV-00..06` (l. 712) and §54.3 `OPEN-DLV-12` (l. 1032): register `BD-236` as independent M0 producer for `GATE-RB-01`. Copies changed: P8 intro (l. 5), §55.3 (l. 174, l. 210–213), §56.2 (l. 799–800), §57.1 (l. 962), §57.3 (l. 993, `BD-107` l. 1201, new `BD-236` l. 1202, `BD-108` l. 1203), §57.6 (l. 1430–1461), §57.8 (l. 1537). | Removes `BD-107`'s self-production of `GATE-RB-01` (which violated `GATE-GATE-01`'s producer-in-closure rule) and lets CI emit a D-11 hard-stop record while other M0 beads remain open, paralleling `BD-235`. |
| R4-cod1-07 | agree | §52.3 `GATE-COUP-03` (l. 715): requires real-binary domain scenario coverage (preserving that an adverse domain result never turns into a passing claim), isolated seeded-log exercise of the acceptance protocol (reject, append, replay), and candidate-bound suite evidence written before `GATE-DLV` evaluation; Milestone `Each milestone (M0 BD-105, M1 BD-183, M2 BD-237; later producers at decomposition), class pass`. §52.3 `GATE-DLV-00..06` (l. 712), §52.6 (l. 796), §54.3 `OPEN-DLV-12` (l. 1032): register `BD-237` and recount first-milestone counts (M0 54→56, other 18→16). Copies changed: P8 intro (l. 5), §55.5 (l. 431), §56.2 (l. 799–800), §57.1 (l. 962), `BD-105` (l. 1199), §57.5 (l. 1344, `BD-204` l. 1374, new `BD-237` l. 1377), §57.6 (l. 1430–1461), §57.8 (l. 1537). | Removes `BD-204`'s circular self-production of M2 `GATE-COUP-03` and tests acceptance-protocol reject/append/replay on an isolated seeded log before live `GATE-DLV` issuance. |
| R4-cod1-09 | agree | §52.3 `GATE-AGENDA-01` (l. 679): expands Pass rule to execute returned starter, status and authorized resume through projection rebuild from fresh contexts on both CLI and released MCP transport (and its registered fallback), drive a ready prepare through lost-ACK retry, compare authorized Gym release-docket and workflow-status continuations, follow role handoffs on that role's own session, check target cluster and typed argument bindings (trigger, idempotency key, witness), verify Shadow docket refusal continuation and outside-lane disposition. Copy synced: P8 §55.5 (l. 426). | Closes the gap where a CLI-only implementation could pass while an MCP continuation omitted its target cluster, trigger, idempotency key or role-handoff binding. |
| R4-cod1-11 | agree | §52.3 `GATE-DATA-03` (l. 692): adds `an interrupted BD-232 handoff` to Oracle/evidence and requires preserving cursor, original request times and residual host budget with one active requester per feed. Copies synchronized: P6 §47.12 `GATE-DATA-03` (l. 640), P8 §55.3 (l. 195), §56.4 (l. 840–843), `BD-050`/`BD-232` (l. 1078–1079). | Prevents double polling, split host budgets and loss of original capture/availability metadata during the `BD-232` → `BD-050` handover. |
| R4-cod1-12 | agree | §52.3 `KILL-TRF-ORDER` (l. 543): updates Fallback from `✖ Operational optimisers moved earlier` to `✖ Ship the approved revised optimizer bead order and checked dependency graph under BD-233`. Copies changed: P8 §55.4 (l. 340), `BD-233` (l. 1240). | Defines a verifiable M1 fallback deliverable under §57.7 rule 6 without pulling M3 physics across the D-12 firewall, while preserving D-38's tested ratio and denominator unchanged. |
| R4-cod1-15 | agree | §54.3 `OPEN-DLV-1, -2, -3, -8, -10` (l. 1027): removes the stale lead-ruling request on `GATE-SCHED-03` GTN rebinding and records that D-14 demotes GTN for first-system selection while C-18 retains GTN solely as `GATE-SCHED-03`'s conditional archival fixture. Copy changed: P8 §57.8 (l. 1509–1510). | Verified against §52.3 `GATE-SCHED-03` (l. 519) and §52.5 `C-18` (l. 764): C-18 already settled the archival scope and complete synthetic fallback. |
| R4-cod2-01 | agree | §52.3 `GATE-WF-01` (l. 681, composed with `R4-cod1-04`): adds fixtures for an entitled direct domain prepare without a workflow reference before card resume (one bound origin and receipt) and an ambiguous direct call (unclaimed key) in the M2+ workflow cases. | Closes the gap where a direct domain write before card start lacked `workflow_ref`, blocking resume or causing `560` on replay. P2 owns §6.4 request normalization (see Cross-Part notes). |
| R4-cod2-05 | agree | §52.3 `GATE-CORE-03` (l. 449): replaces random triples with 10⁶ paired cases starting from admissible matching `(world, effect, token)` inputs (including distinct deployments of the same mode) and changing only the presented world binding for each negative, requiring all matching controls to verify, 0 cross-world negatives to verify, and logging both denominators and first decisive refusal. Copies changed: P8 §55.4 (l. 296), `BD-150` (l. 1288). | Prevents an always-false verifier from trivially passing `0 cross-world verifications` and proves world binding is the decisive check for `INV-CORE-03`. P2 owns §6.13 mirror (see Cross-Part notes). |
| R4-cod2-08 | agree | §52.3 `GATE-DATA-04` (l. 696): adds transactional windows, last admitted `RetentionProbe` per pipeline × dataset, injected outage/schema-drift cases, `RetentionProbe` age ≤ 35 days, pending-window reporting and explicit `BD-071` optional monitor ownership outside milestone closures. Copies changed: P6 §47.12 (l. 644), P8 `BD-071` (l. 1120). | Consolidates §47.12's monitor requirements into canonical §52.3 and binds them cleanly to optional `BD-071` under FINAL D-12 and D-13. |

## Summary by agreement level

- **Wholeheartedly agree (14):** `R4-cod1-01`, `R4-cod1-02`, `R4-cod1-03`, `R4-cod1-04`, `R4-cod1-05`, `R4-cod1-06`,
  `R4-cod1-07`, `R4-cod1-09`, `R4-cod1-11`, `R4-cod1-12`, `R4-cod1-15`, `R4-cod2-01`, `R4-cod2-05`, `R4-cod2-08`.
- **Somewhat agree (0):** None.
- **Disagree (0):** None.
- **LEAD (0):** None.

## Copies of P8-bundle items synchronized in P7

- `R4-cod1-08`: §52.3 `KA-RB-05` (l. 530) Milestone cell clarified to `M1 (BD-118, class record, frozen before any
  residual is opened; reported separately); pass required with GATE-TRF-01 before dependent CosShadow assurance`,
  matching `KA-RB-GAS` (l. 532), `GATE-TRF-01` (l. 531) and P8 `BD-118` (l. 1225).
- `R4-cod1-10`: §52.3 `GATE-DIFF-02` (l. 653) synchronized with P8 `BD-111` (l. 1213) and `BD-152` (l. 1290) to consume
  the scoped `GATE-ORG-01` crossing fixture through `BD-152` so the authorized posting appears after its receipt once
  while protected source and pending state remain filtered.
- `R4-cod2-06`: §52.3 `KA-MEAS-03` (l. 495) synchronized with P8 `BD-122` (l. 1229) to cite the frozen E104 comparison
  cohort manifest, separate reporting of matched/missing cases, filed arithmetic precision and the ±0.65 MMDth bound.

## Other changes found by checks

- **§52.6 Register counts (l. 787–796):** Recounted by script after `GATE-PLAN-LINT-01` added `M0 (BD-009)` and
  `GATE-COUP-03` added `(M0 BD-105, M1 BD-183, M2 BD-237; ...)`: 269 records, 303 distinct IDs (186 GATE-, 99 KA-, 18
  KILL-, plus 9 INT-), 41 `✖` fallbacks, kinds unchanged (K 186, R 52, D 13, P 10, F 5, mixed 3), first milestone
  `M0 56; M1 72; M2 41; M3 51; M4 28; M5 3; M6 2; assembly, cadence or trigger only 16`.

## Registry requests

- **New bead `BD-236`** (WP-30, M0 task, `Depends on: BD-097`, depended on by `BD-107`): independent composite producer
  for `GATE-RB-01` (M0 hard stop, class `pass`).
- **New bead `BD-237`** (WP-30, M2 `[e2e]` test, `Depends on: BD-042, BD-097, BD-185, BD-191, BD-193, BD-194, BD-197,
  BD-201, BD-235`, depended on by `BD-204`): pre-acceptance M2 suite producer for `GATE-COUP-03` (class `pass`).
- **Next free bead ID:** **`BD-238`**.
- **`registries/gates.toml` schema (§51.10, `GATE-GATE-01`):** add per-stage `subject_selector`, `producer`,
  `prerequisite_stages`, `permitted_outcomes`, `cadence`, and explicit `required_by` milestone-membership + acceptance
  class + permitted-fallback mappings; add `M0 (BD-009)` to `GATE-PLAN-LINT-01`, `BD-236` to `GATE-RB-01`, `BD-183`
  to M1 `GATE-VERBS-01`, and `BD-237` to M2 `GATE-COUP-03`.
- **`GateRecord` (`gtr_`) schema (§51.10):** add `prerequisite_witnesses` (stage keys and exact evidence ids/digests,
  including owner and fallback witnesses), `selected_branch`, and `witness_anchor` for recursive reevaluation at
  acceptance and release boundaries.
- No new refusal code, verb, gate ID, OB ID or OPEN ID minted by P7.

## Cross-Part notes

- **P1:** `R4-cod2-01` (`§5.3` workflow origin alignment if referenced).
- **P2:** `R4-cod2-01` (`§6.4` request normalization binding `workflow_ref` at the domain write boundary); `R4-cod2-05`
  (`§6.13` `GATE-CORE-03` pointer to §52.3).
- **P3a / P3b:** `R4-cod2-06` (`§14.10`, `§19.8.6` already aligned; manifest pinning lives in `BD-064`/`BD-122` and
  `KA-MEAS-03`).
- **P5:** `R4-cod1-03` (`§44.7` M1 `GATE-VERBS-01` transport stage now produced by `BD-183`, with `BD-113`/`BD-114`
  supplying adapter evidence); `R4-cod1-09` (`§44.7` `GATE-AGENDA-01` CLI + MCP/fallback handoff checks); `R4-cod2-01`
  (`§44.4` workflow-origin key alignment).
- **P6 & P8:** All shared items and duplicate copies synchronized in the same pass (`R4-dispositions-P6.md`,
  `R4-dispositions-P8.md`).
- **P9:** Appendix H was not edited (L3-03; see `R4-dispositions-P9.md`).

## Lines before → after

1,192 → 1,200 (+8, +0.67%; limit +8% = 1,287).
Lint: `python3 planning/tools/plan_lint.py planning/draft/P7_verification_gates_risks_opens.md` → **0 errors**, 639
warnings (638 `XREF-NOT-IN-SET` expected on single-file lint + 1 `NUM-UNLABELLED` summary; full-set `P*.md` lint gives
**0 errors**, 0 `XREF-BROKEN`).
