# Round 3 dispositions: Part VIII (P8_delivery_milestones_beads.md)

Integrator: P7+P8 (owner of the gate register and the beads, L3-02; Gemini family). Line numbers are those of
`planning/draft/P8_delivery_milestones_beads.md` after this pass. Shared items carry the exact same verdict in
`R3-dispositions-P7.md`.

**L3-04 same-family check:** `R3_bundle_P8.md` contains zero `R3-agy1-*` (same-family) items. Three P7 same-family
items (`R3-agy1-01`, `R3-agy1-06`, `R3-agy1-07`) had duplicate copies in P8 (`BD-160`, §55.3/`BD-090`, `BD-161`) that
were independently verified against owning sections and synchronized below.

**L3-01 statistics check:** All 12 items were checked against L3-01. None changes a D-21..D-26 or D-33 rule or any
AM-01..AM-35 text (0 `LEAD-STATS`).

## Dispositions table (12 items)

| Item | Verdict | What changed (§, lines) | Reason |
|---|---|---|---|
| R3-cod1-11 | agree | §55.7 Gym v2 (l. 609–612), §55.7 `BD-218` row (l. 625), §56.3 `WP-27` (l. 841), `BD-218` (l. 1405): delivers `igp_` and `abn_` (with `GATE-TRF-05` and the deterministic `WF-03` floor/funding/`rcl_` fixture contending with FID and a sourced pending recovery, `KILL-HOOP-1` holding) under `BD-218` even when GEN is unqualified; keeps `BD-219`'s GEN gates attached only to elective integrity ranking claims. | Under D-03, mandatory floor reservation, funding and rate-recovery links are deterministic and must not wait on elective-ranking GEN qualification. Also aligns `BD-218` with `WP-27`'s L2-03 object list. |
| R3-cod1-13 | agree | §55.3 `BD-102` row (l. 196), `BD-102` (l. 1202), `BD-113`/`BD-114` (l. 1220–1221), `BD-151` (l. 1294), §57.8 `OPEN-DLV-12` (l. 1536): stages `GATE-VERBS-01` at M0 (CLI examples + generated schemas and cluster assignments) and M1 (`INT-FMCP-001`/`INT-FTUI-01` transport parity in `BD-113`/`BD-114`); adds the in-process Live-advisory lab adapter to `BD-151` (`GATE-CORE-04`), asserting permitted simulated/counterfactual/unminted live-advisory outcomes and proving actual mint is unavailable to MCP and Shadow. P7 copy changed: §52.3 `GATE-VERBS-01` (l. 664). | M0 has no MCP or TUI binaries, so transport parity cannot run at `BD-102`, while `BD-151` had omitted §52.3 `GATE-CORE-04`'s Live-advisory lab adapter. |
| R3-cod1-14 | somewhat | §55.5 `BD-201 children` row (l. 431), §55.7 new `M4 producer children (before BD-223)` row (l. 626, also carrying `GATE-WORK-01` packet stage from `R3-cod3-09`), `BD-201` (l. 1376), `BD-223` (l. 1410), §57.8 `OPEN-DLV-12` (l. 1537–1538): derives `BD-201`'s M2 workflow child prerequisites from the action/record producers its enabled branches consume (`BD-126`, `BD-188`, `BD-189`, `BD-190`, `BD-197`, `BD-198` as applicable; generated edge to a firewall-excluded integration fails decomposition), makes `GATE-CEO-PLAY-01` consume that stage's workflow evidence, adds M4 producer children before `BD-223`, and applies the stage mapping to `GATE-WF-01` at M3–M6. P7 copies changed: §52.3 `GATE-CEO-PLAY-01` (l. 630), `GATE-WF-01` (l. 673), `GATE-ROBOT-02` (l. 674). | Agreed on branch-derived child prerequisites and M4/M3–M6 workflow producer homes. Kept `BD-223`'s `Depends on` cell pure bead IDs (`BD-216..BD-222`) and placed the decomposition-time child edge in Acceptance/Notes so `dag_check.py` remains cleanly parseable with zero unknown dependency IDs. |
| R3-cod1-15 | agree | §55.9 `GATE-CEO-E2E-01` row (l. 701) and `BD-227` (l. 1424): adds `workflows.toml` and embeds a declared continuous 12-month company trace exercising eligible `WF-01–10` entry/handoff paths from the agenda and release docket across at least one role handoff, one checkpoint/lost-ACK recovery and an epoch-crossing obligation, recording every due occurrence, closing receipt or carryover and verifying next-month balances and rate-review right vintages; notes `GATE-WF-01`'s pinned `ShadowPublic` source-year continuation/refusal replay with zero authority released. P7 copies changed: §52.3 `GATE-CEO-E2E-01` (l. 625) and `GATE-WF-01` (l. 673). | Prevents isolated per-card fixtures from missing cross-month state, balance, right-vintage and carryover bugs while staying inside D-12's M6 deliverable and Shadow no-release rules. |
| R3-cod1-16 | somewhat | Intro (l. 5), §55.5 `GATE-PROG-01` row (l. 415), prose (l. 452–470) & Continue bullet (l. 488–490), §56.2 `WP-30` & Total (l. 807–808), §57.1 Ids (l. 968–970), `BD-204` (l. 1379), **new `BD-235`** (l. 1381), §57.7 rule 7 (l. 1489–1492), §57.8 `OPEN-DLV-12` (l. 1532–1533), §57.6 DAG facts (l. 1434–1466): creates concrete `BD-235` (WP-30 task, `Depends on: BD-097`) to record the month-12 `GATE-PROG-01` verdict independently of M2 demonstration beads; retains the dated verdict while checking candidate eligibility under §51.10; adds the `GATE-PROG-01` owner `CELL-DEC` scope check at dispatch for M3 spending to §57.7 rule 7. Harmonized with `R3-cod3-01` in P7. | Agreed on decoupling the month-12 verdict producer from `BD-204`'s demonstration barrier and closing the early-start M3 spending gap in §57.7 rule 7 (e.g., `BD-214` has no `BD-204` edge). Minted concrete `BD-235` (parallel to R2's `BD-234`, using L3-02's free ID) instead of putting prose in `BD-204`'s `Depends on` column so `dag_check.py` verifies the exact edge mechanically. |
| R3-cod2-12 | somewhat | §55.6 `BD-213` row (l. 563) and `BD-213` (l. 1395): drops `on SYS-GAS-2` from title, aligns `GATE-GYM-PARITY-01` (`class record`) with §31.8/§52.3's per-series observed-grain disposition including an unfilled `SYS-GAS-2` branch without blocking M3. P7 copy changed: §52.3 `GATE-GYM-PARITY-01` (l. 609). | Fixes the contradiction with FINAL D-12/D-14 when `SYS-GAS-2` is unfilled. Retained the concrete `GATE-GYM-THRU-01` (`≥ 2×` headroom) and `GATE-GYM-MEMO-01` (byte-identical C0/C1/observations/exceptions/conduct evidence) acceptance criteria in `BD-213` rather than replacing them with a generic pointer. |
| R3-cod3-01 | agree | §55.5 `GATE-PROG-01` row (l. 415), prose (l. 452–470) & Continue bullet (l. 488–490), `BD-204` (l. 1379), **new `BD-235`** (l. 1381), §56.2 `WP-30` (l. 807), §57.1 (l. 968), §57.6 (l. 1434–1466): adds the public workbench (`BD-201`) to D-12 M2 demonstrations, marks `GATE-PROG-01` `class pass` for original M2, gives it independent producer `BD-235` (`Depends on: BD-097`), preserves the dated month-12 verdict, and separates any owner-authorized reduced workstream in `CELL-DEC` from original ladder acceptance. Harmonized with `R3-cod1-16` and P7. | Same reasoning as P7; `BD-235` cleanly realizes the independent producer in the machine-checked DAG. |
| R3-cod3-02 | agree | §55.8 Kill and continue (l. 670–672) and `BD-226` (l. 1418): base M5 closes on `BD-224`'s public evidence map and records the partner disposition under `cond:OPEN-OPERATOR-SHADOW` (including approved-but-unsigned and approved-but-failed-OT replay cases); `BD-225` stays outside the milestone closure in every approval state; partner intake and separate partner release require scoped owner approval, signed partner agreement and `BD-225`'s `GATE-OT-01` PASS. Matches P7 `GATE-DLV-05` & `OPEN-006`. | Eliminates the either/or deadlock where approving `OPEN-OPERATOR-SHADOW` before signing or passing `GATE-OT-01` blocked M5 base acceptance. |
| R3-cod3-05 | agree | §55.3 `BD-021` row (l. 194), §55.6 `BD-212` row (l. 562), §56.3 `WP-01` (l. 815) & `WP-25` (l. 839), `BD-021` (l. 1030), `BD-212` (l. 1394), §57.8 `OPEN-DLV-12` (l. 1536): removes M3 `KA-SUB-06` from M0 `GATE-UNITS-01` (`KA-SUB-01..05 and -08`) and homes `KA-SUB-06` in M3 `BD-212` (`WP-25`). Matches P7. | Removes the M0→M3 prerequisite inversion on `BD-021`; also caught and fixed stale copies in `WP-01` and `WP-25`. |
| R3-cod3-06 | agree | §55.4 `BD-157` row (l. 322) and `BD-157` (l. 1300): adds §6.10's prepared, tokenless (`304`), unposted, posted and lost-ACK crossing trace (with one MF visibility transition and zero memo-channel crossings), composed with `R3-cod2-03`'s payload/recipient/mode fixtures. Matches P7 `GATE-ORG-01`. | Same reasoning as P7. |
| R3-cod3-07 | agree | §55.4 `BD-167` row (l. 313) and `BD-167` (l. 1320): updates `KILL-HOOP-1` to §22.10's full ID, scope, original deadline, restrictions and discharge predicates and registers §22.10's CI code-change trigger for later crew, capital and recovery paths. Matches P7 `KILL-HOOP-1` & `RISK-52`. | Same reasoning as P7. |
| R3-cod3-08 | agree | §55.6 `BD-214` row (l. 564) and `BD-214` (l. 1396): records M3 base status (`class record`) naming the qualified subprocess pin (`INT-FA-PL-001`) and results, or `NOT-RUN` with the failed or unavailable prerequisite and shadow-books disposition; decouples `INT-FA-PL-001` subprocess admission from host `asupersync 0.7.0` alignment; requires separate passing evidence for certified episodes. Matches P7 `GATE-FA-02/03`. | Same reasoning as P7. |

## Summary by agreement level

- **Wholeheartedly agree (9):** `R3-cod1-11`, `R3-cod1-13`, `R3-cod1-15`, `R3-cod3-01`, `R3-cod3-02`, `R3-cod3-05`,
  `R3-cod3-06`, `R3-cod3-07`, `R3-cod3-08`.
- **Somewhat agree (3):** `R3-cod1-14` (kept `BD-223` `Depends on` pure bead IDs for `dag_check.py`), `R3-cod1-16`
  (minted concrete `BD-235` instead of prose in `BD-204` `Depends on`), `R3-cod2-12` (retained concrete throughput and
  memoization acceptance rules in `BD-213`).
- **Disagree (0):** None.

## Copies of P7-bundle items changed here

- `R3-agy1-01` & `R3-cod3-15` (P7 `KA-SCHED-06`): `BD-160` (l. 1308) adds `70 kept, 30 of 31 scheduled, 1 unserved`
  and the ID1 `PF+SIP`-over-IT bump case.
- `R3-agy1-06` (P7 `KA-FA-01`): §55.3 `BD-090` row (l. 205) and `BD-090` (l. 1175) add the `S > W` AFUDC case
  (`5.00%`, `0%`, `$416,666.67`) and `W = 0` guard.
- `R3-agy1-07` (P7 `KA-LIQ-04`): `BD-161` (l. 1309) adds new-shipper shortfall redistribution.
- `R3-cod2-01` (P7 `GATE-GYM-RESUME-01`): `BD-147` (l. 1290) updated to single durable cut crash points, duplicate
  replays, conflicting body (`560`), stale cursor (`561`) and concurrent callers.
- `R3-cod2-03` (P7 `GATE-ORG-01`): composed with `R3-cod3-06` in §55.4 (l. 322) and `BD-157` (l. 1300).
- `R3-cod2-08` (P7 `GATE-DATA-01/03`): §55.3 (l. 201), `BD-049` (l. 1083) and `BD-050` (l. 1084) fence off-by-default
  archive endpoints across link checks and mixed archive/customer-index + revocation fixtures.
- `R3-cod2-11` (P7 `GATE-CORE-11`): §55.4 (l. 302) and `BD-112` (l. 1219) add successive in-window PPA vintages at one
  point, replay preservation and `561` stale-predecessor refusal.
- `R3-cod3-03` & `R3-cod3-04` (P7 §51.10 & `GATE-GATE-01`): `BD-097` (l. 1197) adds subject-bound supersession and
  transitive gate-prerequisite reachability checks.
- `R3-cod3-09` (P7 `GATE-WORK-01`): §55.5 `BD-197` row (l. 434), §55.7 M4 producer children (l. 626), `BD-223`
  (l. 1410) and §57.8 `OPEN-DLV-12` (l. 1538) split M2 filing stage and M4 packet stage.
- `R3-cod3-12` (P7 `KA-DATA-02`): §55.3 (l. 202) and `BD-058` (l. 1103) update CER reported GJ to Emerson I `× 37.500`,
  Foothills `× 37.80` and frozen dated Monchy 2020 exceptions.
- `R3-cod3-13` (P7 `GATE-DATA-08`): §55.3 (l. 190) and `BD-059` (l. 1104) add per-window receipts and seeded
  missing/duplicate-day rejection.
- `R3-cod3-14` (P7 `GATE-REG-01/02`): §55.2 (l. 101), §55.8 (l. 666), `BD-066` (l. 1116) and `BD-166` (l. 1319)
  separate historical quote replay from obsolete-edition decision refusal (`206`) and point pending-rule watches to
  `GATE-REG-02`.
- `R3-cod3-19` (P7 `KA-FILE-01`): §55.4 (l. 303) and `BD-144` (l. 1282) keep M1 base scope unconditionally `class
  record` and gate assured renderer output on `KA-FILE-01`, the applicable row oracle and `GATE-TRF-01`.

## DAG check

Command: `python3 -I planning/review/R1-sync-sims/dag_check.py planning/draft/P8_delivery_milestones_beads.md`

- `parse problems: none; unknown dependency ids: none`
- **Beads:** 235 (M0 109 [1 epic, 85 tasks, 23 tests], M1 77 [1 epic, 45 tasks, 31 tests], M2 22 [20 epics, 2 tasks:
  `BD-234`, `BD-235`], M3 11, M4 8, M5 3, M6 5); 54 test beads.
- **Edges:** 583 row edges (+2 from `BD-235 → BD-097` and `BD-204 → BD-235`); §57.7 rule 9 adds 52, for 635 total.
- **Acyclicity:** 235/235 consumed by Kahn; 0 cycles; single root `BD-001`; longest chain 44 beads; `BD-107` depth 22.
- **Edges to a higher ID:** `BD-050 → BD-232`, `BD-184 → BD-233`, `BD-202 → BD-234`, `BD-204 → BD-234`,
  `BD-204 → BD-235`.
- **Firewall closures:** `BD-107` 101, `BD-184` 176, `BD-204` 197 (all 0 hits on WP-06/WP-18/WP-28/BD-056/BD-067/BD-170
  and 0 M3+ hits); `BD-215` 212, `BD-223` 220, `BD-226` 222, `BD-231` 226 (0 hits on WP-06/WP-28/BD-056/BD-067; WP-18
  only through `BD-145`, `BD-196`, `BD-214`).
- §57.6 (l. 1430–1466), intro (l. 5), §56.2 `WP-30`/Total (l. 807–808) and §57.1 Ids (l. 968–970) updated to match.

## Registry requests

- **New bead `BD-235`** (WP-30, M2 task, `Depends on: BD-097`, depended on by `BD-204`): independent producer for
  `GATE-PROG-01` (month-12 2027-11-30 cut verdict). Next free bead becomes **`BD-236`**.
- All other schema/registry requests (`GateRecord` subject/scope/invalidation, `gates.toml` transitive prerequisites,
  `ReaderTrial` `task_class`, `open.toml` `OPEN-DATA-1` tombstone) are listed once in `R3-dispositions-P7.md`.
- No new refusal code, verb, gate ID, OB ID or OPEN ID minted by P8.

## Cross-Part notes

- **P2:** `R3-cod3-06` (`§6.10`, `§6.13` `GATE-ORG-01` crossing trace, composed with `R3-cod2-03`).
- **P3c:** `R3-cod3-07` (`§22.10` `KILL-HOOP-1` already matched).
- **P3d:** `R3-cod1-11` (`§27` object list should match `BD-218` shipping `igp_` and `abn_` independently of GEN
  qualification); `R3-cod3-08` (`§25.5` FA base status vs certification).
- **P4:** `R3-cod2-12` (`§31.8` `GATE-GYM-PARITY-01` unfilled `SYS-GAS-2` branch); `R3-cod3-06` (`§32.6` wall
  crossings as released effects).
- **P5:** `R3-cod1-13` (`§44.3` mode outcomes, `§44.7` staged `GATE-VERBS-01`); `R3-cod3-05` (`§38` `GATE-UNITS-01`
  removes `KA-SUB-06` from M0).
- **P7:** All shared items and copies synchronized in the same pass (`R3-dispositions-P7.md`).
- **P9:** Appendix H was not edited (L3-03).

## Lines before → after

1,523 → 1,539 (+16, +1.05%; limit +8% = 1,644).
Lint: `python3 planning/tools/plan_lint.py planning/draft/P8_delivery_milestones_beads.md` → **0 errors**, 195
warnings (193 `XREF-NOT-IN-SET` expected on single-file lint, 1 pre-existing `FPIPE` on `BD-001`'s note about the
unrelated `fpipe` tool, and 1 `NUM-UNLABELLED` summary; full-set `P*.md` lint gives **0 errors**, 0 `XREF-BROKEN`).
