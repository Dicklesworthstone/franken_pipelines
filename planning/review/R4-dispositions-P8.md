# Round 4 dispositions: Part VIII (P8_delivery_milestones_beads.md)

Integrator: P6+P7+P8+P9 (single owner of the gate register and beads, L3-02; Gemini family). Line numbers are those of
`planning/draft/P8_delivery_milestones_beads.md` after this pass. Shared items carry the exact same verdict in
`R4-dispositions-P6.md` and `R4-dispositions-P7.md`.

**L3-04 same-family check:** `R4_bundle_P8.md` contains zero `R4-agy1-*` (same-family) items (all 19 items are
`R4-cod1-*` or `R4-cod2-*`, Codex family).

**L3-01 statistics check:** All 19 items were checked against L3-01. Zero items alter any D-21..D-26, D-33 or
AM-01..AM-35 statistics rule (0 `LEAD-STATS`).

## Dispositions table (19 items)

| Item | Verdict | What changed (§, lines) | Reason |
|---|---|---|---|
| R4-cod1-01 | agree | §55.1 `Acceptance [DESIGN]` (l. 50–54): replaces prose class-enumeration with `fpline gate check --milestone Mn` evaluating registered required stages and classes for one candidate commit and evidence cut, makes §55 tables generated views of those stages/producers, and points to `GATE-COUP-03` (§52.3, §57.2). Copies synchronized: `BD-097` (l. 1191), §57.8 `OPEN-DLV-12` (l. 1537), and P7 §51.10/§52.3/§52.6. | Makes `registries/gates.toml` `required_by` the single milestone selector across P7 and P8. |
| R4-cod1-03 | agree | §55.4 `BD-183` row (l. 321), `BD-102` (l. 1196), `BD-113`/`BD-114` (l. 1215–1216), `BD-178` (l. 1336), `BD-183` (l. 1341), §57.8 `OPEN-DLV-12` (l. 1537): adds `BD-047, BD-048, BD-066, BD-095, BD-096, BD-097` to `BD-102`; scopes `BD-113`/`BD-114` to adapter evidence; allows `BD-178` to run CLI-backed examples with registered MCP/TUI eligibility (keeping the CLI-only TUI fallback runnable); adds `BD-111, BD-116, BD-157, BD-165` to `BD-183` and places M1 `GATE-VERBS-01` transport-stage production directly in `BD-183`'s Acceptance (satisfying `GATE-GATE-01`'s literal acceptance rule). Matches P7 §52.3 `GATE-VERBS-01` (l. 672). | Resolves the M1 dependency inversion between `BD-113`/`BD-114` and `BD-178` without introducing a cycle and guarantees all M0/M1 handler implementations exist before verb parity certification. |
| R4-cod1-04 | agree | §55.5 `BD-201 children` row (l. 426), §55.7 `M4 producer children` row (l. 618), `BD-201` (l. 1371): binds M2 workflow child prerequisites to §52.3's M2 branch matrix, decomposes named M2 producers for due `WF-10` cycle/close results missing from earlier kernels (applied cash-out and credits, agreement bill, due posting slots, close receipt), and places shared `WF-06`/`WF-03` resume-order cases at their registered M4 stage. Matches P7 §52.3 `GATE-WF-01` (l. 681). | Keeps M4 `WF-03`/`WF-06` cards out of M2 while enforcing real applied M2 `WF-10` monthly-close evidence. |
| R4-cod1-05 | agree | §55.5 `BD-235` row (l. 410), §55.5 prose (l. 451–459), `BD-235` (l. 1376): installs the 2027-11-30 cutoff job independently of `BD-204` and demonstration producers, freezes cutoff instant and time zone, persists the scheduled-job receipt in CI across `CELL-GATE` outages for import through `BD-097`, evaluates the original cut on retry so post-cutoff evidence belongs to a later cut, and tests missing candidate, writer outage and overnight retry with a late demonstration. Matches P7 §52.3 `GATE-PROG-01` (l. 710). | Prevents a delayed retry from leaking December receipts into the dated month-12 `GATE-PROG-01` verdict while preserving later-cut qualification for original M2. |
| R4-cod1-06 | agree | Intro (l. 5), §55.3 `BD-236` row (l. 174) & Kill/continue (l. 210–213), §56.2 `WP-30`/Total (l. 799–800), §57.1 `Ids` (l. 962–964), §57.3 heading (l. 993), `BD-107` (l. 1201), **new `BD-236`** (l. 1202), `BD-108` (l. 1203), §57.6 (l. 1430–1461), §57.8 `OPEN-DLV-12` (l. 1537): mints `BD-236` (`WP-30` M0 task, `Depends on: BD-097`, depended on by `BD-107`) as the independent composite producer for `GATE-RB-01` (`class pass`), and updates `BD-108` and §55.3 to name `BD-236` on hard stops. Matches P7 §52.3 `GATE-RB-01` (l. 533). | Eliminates `BD-107` self-producing its own required `GATE-RB-01` PASS and lets CI record a D-11 hard stop while other M0 beads stay open. |
| R4-cod1-07 | agree | Intro (l. 5), §55.5 `BD-237` row (l. 431), §56.2 `WP-30`/Total (l. 799–800), §57.1 `Ids` (l. 962–964), `BD-105` (l. 1199), §57.5 heading (l. 1344), `BD-204` (l. 1374), **new `BD-237`** (l. 1377), §57.6 (l. 1430–1461), §57.8 `OPEN-DLV-12` (l. 1537): mints `BD-237` (`WP-30` M2 `[e2e]` test, `Depends on: BD-042, BD-097, BD-185, BD-191, BD-193, BD-194, BD-197, BD-201, BD-235`, depended on by `BD-204`) as the pre-acceptance producer for M2 `GATE-COUP-03`, and aligns `BD-105` with §52.3's full registered scenario set. Matches P7 §52.3 `GATE-COUP-03` (l. 715). | Removes `BD-204` self-producing M2 `GATE-COUP-03` and isolates acceptance-protocol reject/append/replay testing from live `GATE-DLV-02` issuance. |
| R4-cod1-08 | agree | §55.4 `BD-118` row (l. 291), `BD-086` (l. 1150), `BD-118` (l. 1225), plus harmonized §55.3 `BD-077, BD-086` row (l. 180) and P7 §52.3 `KA-RB-05` (l. 530): allows `BD-086` (`KA-RB-GAS` M0) and `BD-118` (`KA-RB-05` + `GATE-TRF-01` M1, both class `record`) to close on complete reported attempt records including measured mismatches/failed replays, while keeping dependent assurances `screen-only` or blocked until a separate passing result. | Aligns bead-closure rules with FINAL D-11 and D-12 so a measured adverse Ratebase result cannot deadlock `BD-107` or `BD-184` through hard edges. |
| R4-cod1-10 | agree | `BD-111` (l. 1213, adds `BD-152` dep), `BD-152` (l. 1290, adds `BD-157` dep), plus synchronized §55.4 `BD-111, BD-135` row (l. 318), §56.1–§56.3 per-milestone slices for `WP-02` and `WP-13` (l. 750–754, l. 771, l. 782, l. 808), §57.6 package-graph slice note (l. 1456), and P7 §52.3 `GATE-DIFF-02` (l. 653): binds `BD-152` (`GATE-CORE-05`) to `BD-157`'s scoped crossing trace and `BD-111` (`GATE-DIFF-02`) to `BD-152`, asserting single post-receipt posting visibility while protected source and pending state stay filtered. | Closes the M1 wiring gap after Round 3 added the `GATE-ORG-01` trace to `GATE-CORE-05`. Splitting `WP-02` and `WP-13` by `(package, milestone)` slice in §56.2 (parallel to `WP-18` and `WP-21`) preserves acyclicity of the derived slice graph (`WP-02 M1 → WP-19 M1 → WP-02 M0`) with zero increase in `BD-135` depth (still 20). |
| R4-cod1-11 | agree | §56.4 (l. 840–843), `BD-050` (l. 1078), `BD-232` (l. 1079), plus synchronized §55.3 (l. 195), P6 §47.12 (l. 640) and P7 §52.3 `GATE-DATA-03` (l. 692): per feed, fences new bootstrap requests, drains/freezes cursor, imports captures idempotently with original metadata, commits cursor and host-budget ownership before starting the governed requester, and replays in-flight requests and restarts on either side of handoff. | Prevents concurrent polling, host-budget double-spending and provenance/availability loss during week-1 capture handoff. |
| R4-cod1-12 | agree | §55.4 Kill/continue (l. 340), `BD-233` (l. 1240): defines `KILL-TRF-ORDER`'s M1 shipped fallback as a versioned, approved work-package order and checked dependency graph naming moved optimizer beads, earliest eligible milestone, fixtures, prerequisites and `GATE-GATE-01` preflight while preserving the early-milestone firewall. Matches P7 §52.3 `KILL-TRF-ORDER` (l. 543). | Makes the M1 kill fallback executable under §57.7 rule 6 without breaking the D-12 M0–M2 physics firewall, keeping D-38's ratio and denominator intact. |
| R4-cod1-13 | agree | `BD-030` (l. 1038): adds `BD-038, BD-051, BD-058, BD-063` to `Depends on`, runs pinned fixture bytes through the real source/vintage readers and production forecast ledger, checks verified early-posting eligibility despite a later posting deadline, and moves pure cross-package `[KA]` test `BD-030` from `WP-02` to `WP-30` (synchronized in §56.2 l. 771, l. 799 and §56.3 l. 808, l. 836). | Ensures `GATE-CORE-10` exercises real M0 readers rather than stand-ins. Moving `BD-030` (which builds no crates and feeds only `BD-107`) into `WP-30` alongside `BD-098..BD-106` prevents a same-milestone `(WP-02, M0) ↔ (WP-05, M0)` package-graph cycle and preserves §56.1/§57.6 acyclicity. |
| R4-cod1-14 | agree | §55.6 (l. 566–568): replaces the 11-line duplicate of `The null rule` with a 3-line `Annual fuel-screening lane [DESIGN]` pointer to §51.7 and §52.3 (`KILL-PHYS-NULL`, `GATE-SYS-01`), shrinking P8 by 8 lines. | Verified every formula (`N0`–`N3b`), threshold (`≥ 80%`, `≤ 15%`, `≥ 2 of 3`), CER series and GTN observation is already defined canonically in P7 §51.7 (l. 160–203) and §52.3 (l. 488). |
| R4-cod1-15 | agree | §57.8 `OPEN-DLV-3, -4, -5, -9 and -11` (l. 1509–1510): removes the stale GTN rebinding request and states that C-18 resolves it with `GATE-SCHED-03` retaining its conditional GTN archive fixture and complete synthetic fallback under §52.3. Matches P7 §54.3 (l. 1027). | Eliminates contradictory lead action item already settled by C-18 and §52.3 `GATE-SCHED-03`. |
| R4-cod2-04 | agree | §57.1 `Notes` (l. 940–946), `BD-017` (l. 1020), plus harmonized §57.6 step 4 (l. 1463–1467): makes each bead's generated context pack resolve §D clauses under §0.8 (not FINAL alone), include input roles, schemas, fixture locators/digests or named predecessor outputs, comparators, dispositions, capture selection rules and owner-gated defaults, and block import on unresolved selectors, unowned placeholders or unanchored fixtures; specifies `BD-017`'s seven registry goldens and malformed/duplicate rejection. | Fixes the bug where `§57.1` pointed non-FINAL entries (e.g. D-16, D-27) to FINAL and gives the importer concrete pre-scheduling failure checks, while letting `BD-017` test the source schema without waiting on `BD-049`'s catalogue. |
| R4-cod2-05 | agree | §55.4 `BD-150, BD-151, BD-152` row (l. 296), `BD-150` (l. 1288): points to §52.3's paired admissible controls and single-binding cross-world negatives with per-case detailed logging. Matches P7 §52.3 `GATE-CORE-03` (l. 449). | Eliminates the vacuous-pass loophole on `GATE-CORE-03` by exercising `INV-CORE-03` with matched positive controls. |
| R4-cod2-06 | agree | `BD-064` (l. 1108), `BD-122` (l. 1229), plus synchronized §55.4 `BD-162, BD-122` row (l. 293) and P7 §52.3 `KA-MEAS-03` (l. 495): pins an independently reviewable source manifest for the 12 NGA §5 pipeline-years (preserving both NGPL years unresolved) and freezes the E104 fuel-retention comparison cohort (or reports unresolved inputs), reporting matched/missing separately and requiring complete comparable cases, filed arithmetic precision and the ±0.65 MMDth bound. | Preserves FINAL D-11's cohort and `KA-MEAS-03`'s tolerance while making both public-data fixtures auditable and reproducible. |
| R4-cod2-07 | agree | `BD-179` (l. 1337): specifies canonical business-field comparison after inverse-mapping shipper labels (preserving cited source-row associations, units, amounts, residue signs and dispositions), separate contract-order permutation keyed-result checks, and §17.3.7 Timely-scheduler equivariance holding tariff-relevant attributes fixed, with detailed logging of each transformation and any field mismatch. | Fixes the broken "invariant outputs" test on shipper relabeling (where visible shipper IDs and digests legitimately change) while matching §17.3.7 verbatim. |
| R4-cod2-08 | agree | `BD-071` (l. 1120): records §52.3 archive health and fault outcomes with detailed logging and exercises the EBB HTML parser's `GATE-SEC-01` 10⁶-input fuzz smoke as assigned by `BD-103`, inside the approved optional archive lane. Matches P6 §47.12 (l. 644) and P7 §52.3 `GATE-DATA-04` (l. 696). | Closes the dangling assignment in `BD-103` (l. 1197) onto `BD-071` while staying outside all milestone closures under FINAL D-12 and D-13. |
| R4-cod2-09 | agree | §56.4 `NBPL` (l. 855–856), `BD-070` (l. 1119): routes `OPEN-DATA-9`'s archive-depth check under `OPEN-EBB-HARVEST` as linked evidence for the optional archive lane (interpreting it under §50.4 and FINAL D-14, with any archive purchase under `OPEN-DATA-10`), removing the stale claim that finding history re-examines NBPL's demotion. | Aligns P8 with P6 §50.4 (l. 1041–1042), P6 §47.12 (`OPEN-DATA-10`, l. 650) and FINAL D-14 (NBPL 0/12 quarters demotion stands). |

## Summary by agreement level

- **Wholeheartedly agree (19):** `R4-cod1-01`, `R4-cod1-03`, `R4-cod1-04`, `R4-cod1-05`, `R4-cod1-06`, `R4-cod1-07`,
  `R4-cod1-08`, `R4-cod1-10`, `R4-cod1-11`, `R4-cod1-12`, `R4-cod1-13`, `R4-cod1-14`, `R4-cod1-15`, `R4-cod2-04`,
  `R4-cod2-05`, `R4-cod2-06`, `R4-cod2-07`, `R4-cod2-08`, `R4-cod2-09`.
- **Somewhat agree (0):** None.
- **Disagree (0):** None.
- **LEAD (0):** None.

## Copies of P7-bundle items changed here

- `R4-cod1-02` (P7 §51.10 prerequisite witnesses & release-boundary validation): `BD-097` (l. 1191) synchronized to
  require prerequisite stage keys/exact evidence digests on `gtr_`, recursive reevaluation at acceptance and release
  boundaries, and the three seeded oracle/preview-to-release invalidation fixtures.
- `R4-cod1-09` (P7 §52.3 `GATE-AGENDA-01`): §55.5 `BD-201 children` row (l. 426) notes CLI and released MCP/fallback
  replay under `GATE-AGENDA-01`.

## DAG check

Command: `python3 -I planning/review/R1-sync-sims/dag_check.py planning/draft/P8_delivery_milestones_beads.md`

- `parse problems: none; unknown dependency ids: none`
- **Beads:** 237 (M0 110 [1 epic, 86 tasks, 23 tests], M1 77 [1 epic, 45 tasks, 31 tests], M2 23 [20 epics, 2 tasks:
  `BD-234`, `BD-235`, 1 test: `BD-237`], M3 11, M4 8, M5 3, M6 5); 55 test beads (19 KA, 14 fault/mutation, 8 e2e,
  6 unit, 5 metamorphic, 3 untagged).
- **Edges:** 611 row edges (+28 from `R4-cod1-03`, `-06`, `-07`, `-10`, `-13`); §57.7 rule 9 adds 52, for 663 total.
- **Acyclicity:** 237/237 consumed by Kahn; 0 cycles; single root `BD-001`; longest chain 44 beads; `BD-107` depth 22.
- **Edges to a higher ID (13):** `BD-030 → BD-038`, `BD-030 → BD-051`, `BD-030 → BD-058`, `BD-030 → BD-063`,
  `BD-050 → BD-232`, `BD-107 → BD-236`, `BD-111 → BD-152`, `BD-152 → BD-157`, `BD-184 → BD-233`, `BD-202 → BD-234`,
  `BD-204 → BD-234`, `BD-204 → BD-235`, `BD-204 → BD-237`.
- **Firewall closures:** `BD-107` 102, `BD-184` 177, `BD-204` 199 (all 0 hits on WP-06/WP-18/WP-28/BD-056/BD-067/BD-170
  and 0 M3+ hits); `BD-215` 214, `BD-223` 222, `BD-226` 224, `BD-231` 228 (0 hits on WP-06/WP-28/BD-056/BD-067; WP-18
  contains exactly `BD-145`, `BD-196`, `BD-214`).
- **Package slice graph:** Checked programmatically over `(package, milestone)` slices excluding `WP-30`: **0 cycles**
  (after moving pure cross-package test `BD-030` to `WP-30` and splitting `WP-02` and `WP-13` by milestone slice in
  §56.2).
- §57.6 (l. 1426–1467), intro (l. 5), §56.1–§56.3 (l. 750–836), §57.1 `Ids` (l. 962–964), §57.3 (l. 993) and §57.5
  (l. 1344) updated to match verbatim.

## Registry requests

- **New bead `BD-236`** (WP-30, M0 task, `Depends on: BD-097`, depended on by `BD-107`): `GATE-RB-01` composite verdict.
- **New bead `BD-237`** (WP-30, M2 `[e2e]` test, `Depends on: BD-042, BD-097, BD-185, BD-191, BD-193, BD-194, BD-197,
  BD-201, BD-235`, depended on by `BD-204`): M2 acceptance suite (`GATE-COUP-03`).
- **Next free bead ID:** **`BD-238`**.
- Schema requests for `gates.toml` and `GateRecord` (`gtr_`) are listed once in `R4-dispositions-P7.md`.
- No new refusal code, verb, gate ID, OB ID or OPEN ID minted by P8.

## Cross-Part notes

- **P2:** `R4-cod2-05` (`§6.13` `GATE-CORE-03` pointer to §52.3).
- **P3a / P3b:** `R4-cod2-06` (`§14.10`, `§19.8.6` already aligned); `R4-cod2-07` (`§17.3.7` equivariance cited
  verbatim).
- **P5:** `R4-cod1-03` (`§44.7` M1 `GATE-VERBS-01` transport stage now in `BD-183`, with `BD-113`/`BD-114` supplying
  adapter evidence).
- **P6 & P7:** All shared items and copies synchronized in the same pass (`R4-dispositions-P6.md`,
  `R4-dispositions-P7.md`).
- **P9:** Appendix H was not edited (L3-03; see `R4-dispositions-P9.md`).

## Lines before → after

1,541 → 1,538 (−3, −0.19%; limit +8% = 1,664).
Lint: `python3 planning/tools/plan_lint.py planning/draft/P8_delivery_milestones_beads.md` → **0 errors**, 246 warnings
(244 `XREF-NOT-IN-SET` expected on single-file lint, 1 pre-existing `FPIPE` on `BD-001`'s note about the unrelated
`fpipe` tool, and 1 `NUM-UNLABELLED` summary; full-set `P*.md` lint gives **0 errors**, 0 `XREF-BROKEN`).
