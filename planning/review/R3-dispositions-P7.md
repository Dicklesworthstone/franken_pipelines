# Round 3 dispositions: Part VII (P7_verification_gates_risks_opens.md)

Integrator: P7+P8 (owner of the gate register and the beads, L3-02; Gemini family). Line numbers are those of
`planning/draft/P7_verification_gates_risks_opens.md` after this pass. Every item applied here was synchronized with
its Part VIII copies in the same pass (see `R3-dispositions-P8.md`).

**L3-04 same-family check:** Four items in this bundle (`R3-agy1-01`, `R3-agy1-06`, `R3-agy1-07`, `R3-agy1-13`) were
written by the same model family (`agy1`, Gemini). Each was independently re-verified from scratch against the owning
Part files and binding text (`PLAN_SPINE_D_B7_FINAL.md`, §0.8) and is explicitly marked `[same-family, L3-04]` below.
One claim (`R3-agy1-13`'s `"pass required by M1"` tightening on `KA-RB-GAS`) failed independent verification against
FINAL D-12 and `BD-119` and was rejected.

**L3-01 statistics check:** All 25 items were checked against L3-01. None changes a D-21..D-26 or D-33 rule or any
AM-01..AM-35 text (so 0 items are `LEAD-STATS`); `R3-cod2-07` (`GATE-GYM-REPLAY-01`) is a D-20 custody/replay-stage
fix, `R3-cod3-07` (`KILL-HOOP-1`) is a D-03 floor trigger fix, and `R3-cod3-09` (`GATE-WORK-01`) is a BET-13 trial
staging fix.

## Dispositions table (25 items)

| Item | Verdict | What changed (§, lines) | Reason |
|---|---|---|---|
| R3-agy1-01 `[same-family, L3-04]` | agree | §52.3 `KA-SCHED-06` (l. 508): adds the ID1 bump-cycle case (cap 100, surviving IT 100 with EPSQ 25, new PF 20, new SIP 60 → PF 20, SIP 55, IT 25), composed with `R3-cod3-15` on the same row. Copy changed: P8 `BD-160` (l. 1308). | Independently verified against P3b §17.3.2 (l. 694–696): fixing IT after PF locks `L_IT = 80` and starves SIP (`0` instead of `55`), contradicting `INV-SCHED-02/03` and 18 CFR 284.12(b)(1). Fixture arithmetic (`20 + 55 + 25 = 100`) checks out. |
| R3-agy1-06 `[same-family, L3-04]` | agree | §52.3 `KA-FA-01` (l. 572): adds the `S > W` AFUDC fixture (`Aᵢ = 5.00%`, `Aₑ = 0%`, `$416,666.67` monthly) and `W = 0` zero-accrual guard beside `S < W`. Copies changed: P8 §55.3 `BD-090` row (l. 205), `BD-090` (l. 1175). | Independently verified against P3d §25.4.2 (l. 182–183) and 18 CFR Part 201 Gas Plant Instruction 3(17): unbounded `1 − S/W` goes negative whenever `S > W`, yielding negative equity AFUDC. `$100M × 5% / 12 = $416,666.67` checks out. |
| R3-agy1-07 `[same-family, L3-04]` | agree | §52.3 `KA-LIQ-04` (l. 515): adds an under-nominating new shipper whose shortfall redistributes iteratively inside `N_m` before spilling to regular shippers. Copy changed: P8 `BD-161` (l. 1309). | Independently verified against P3b §18.3.1 (l. 1040–1043): single-pass `N_m / \|new\|` leaks unused `N_m` to regular shippers whenever one new shipper nominates below equal share while another is uncapped (holds under Enbridge ND `φ = 0.10, κ = 0.025` too). |
| R3-agy1-13 `[same-family, L3-04]` | somewhat | §52.3 `KA-RB-GAS` (l. 524): milestone updated to `M0 (registered and reported separately, class record, BD-086); M1 rebuild (BD-119, class record: match or undecidable); pass required before any staff-comparable gas screen`. Recounted §52.6 (l. 785: M0 53→54, M1 73→72). | Independently verified against FINAL D-12 M0, `GATE-RB-01` (l. 525), P3b §19.8.6, and P8 `BD-086`/`BD-119`. Agreed on adding M0 registration/reporting, which §52.3 omitted; **rejected** `R3-agy1-13`'s proposed `"pass required by M1"` wording because D-12 and `BD-119` gate only staff-comparable gas screens on a pass, not M1 acceptance (`undecidable` / total-capital ROR fallback stays valid). The other four hunks (`KA-NET-02`, `GATE-FSIM-LEAF`, `GATE-LIQ-01`, `KA-HOOP-05`) belong to P3a/P3b/P3c/P9. |
| R3-cod2-01 | somewhat | §52.3 `GATE-GYM-RESUME-01` (l. 606): single durable step cut crash points (before staged release, after staging release, after staged dispatch before cut, after cut before reply), identical-step replay after queue advance and episode close, conflicting body (`560`), stale cursor (`561`), and concurrent-caller race. Copy changed: P8 `BD-147` (l. 1290). | Agreed on the single-cut idempotent-step substance and failure fixtures; kept §52.3 self-contained per §52.1/C-32 (so `gates.toml` retains the pass rule) instead of replacing the Pass rule with `"As §30.10"`. |
| R3-cod2-03 | somewhat | §52.3 `GATE-ORG-01` (l. 456): adds typed wall-crossing payload/recipient/purpose and mode-delivery fixtures (posted subset, notice citing protected evidence, wrong recipient/purpose, tokenless `304`, gym posting receipt, Shadow counterfactual, Live draft receipt), composed with `R3-cod3-06`. Copies changed: P8 §55.4 (l. 322), `BD-157` (l. 1300). | Agreed on payload-scoped public records, per-recipient private exchanges and mode-specific delivery rules. Kept a concise self-contained summary beside the P2 §6.10/§6.13 ownership pointer rather than an `"As §6.13"` stub, and merged `R3-cod3-06`'s lost-ACK / single-transition trace on the same row. |
| R3-cod2-07 | somewhat | §52.3 `GATE-GYM-REPLAY-01` (l. 624): splits verification into pre-publication cold check of the signed sealed manifest in custody (cache off) and post-retirement offline check of the same manifest with its signed whole-sharing-set retirement receipt and authorized openings; completed episode verifies internally while release stays pending and open sibling exposes no replay material; fallback updated to `Withhold or void dependent rank (FPLINE-REF-614)`. Copy changed: §51.10 (l. 320–321). | Removes the circular dependency of requiring a retirement receipt before publication. Kept §52.3 self-contained per §52.1/C-32 instead of `"As §35.8"`. |
| R3-cod2-08 | somewhat | §52.3 `GATE-DATA-01` (l. 680) and `GATE-DATA-03` (l. 684): weekly link checks use §47.3 admission (off-by-default archive endpoints recorded unattempted); `GATE-DATA-03` tests mixed archive + §284.13(c) customer-index on one host across planned, queued, generic and manual paths plus scoped-approval revocation fencing. Copies changed: P8 §55.3 (l. 201), `BD-049` (l. 1083), `BD-050` (l. 1084). | Prevents unapproved EBB probes via generic link checks or manual paths under the FINAL D-12/D-13 default while keeping §284.13(c) customer-index snapshots on their own route. Kept both §52.3 rows self-contained per C-32 rather than `"As §46.14"` / `"As §47.12"`. |
| R3-cod2-11 | somewhat | §52.3 `GATE-CORE-11` (l. 449): tests two successive in-window corrections at one point in one month under distinct source-vintage keys, duplicate delivery, stale competing predecessor (`561`) and late-correction refusal. Copies changed: P8 §55.4 (l. 302), `BD-112` (l. 1219). | Fixes key collision when a second legitimate PPA arrives in the same open production month or at a different point. Kept §52.3 self-contained per C-32 instead of `"As §9.8"`. |
| R3-cod3-01 | agree | §51.10 (l. 285): names `GATE-PROG-01 (for original M2)` among hard stops (`class pass`). §52.3 `GATE-PROG-01` (l. 702) and `GATE-DLV-00..06` (l. 704): adds public workbench (`BD-201`) and prescribed-envelope wording; sets `class pass` for original M2; assigns concrete producer `BD-235` (WP-30, depending on `BD-097` only, no demonstration-bead blockers); retains dated month-12 verdict while allowing a later eligible cut to qualify original M2; separate owner `CELL-DEC` may authorize a named reduced workstream without granting original-ladder credit. Harmonized with `R3-cod1-16` in P8 (§55.5, `BD-204`, new `BD-235`, §57.7 rule 7). | Eliminates the deadlock where `BD-204` could not emit the 2027-11-30 verdict when demonstrations were missing, prevents `✖` default from turning a re-scope into M2 acceptance credit, and restores the fifth D-12 M2 deliverable. |
| R3-cod3-02 | agree | §52.3 `GATE-DLV-00..06` (l. 704): `GATE-DLV-05` closes the public evidence-map scope and records the current partner disposition; a separate partner release requires an in-scope owner decision (`OPEN-OPERATOR-SHADOW`), a signed partner agreement and `BD-225`'s passing `GATE-OT-01` evidence. Copy changed: §54.2 `OPEN-006` `Blocks` column (l. 994); P8 §55.8 (l. 670), `BD-226` (l. 1418). | Aligns `GATE-DLV-05` with FINAL D-12 and §51.10 `cond` so an approved-but-unsigned or failed-OT partner never blocks base M5 acceptance. |
| R3-cod3-03 | agree | §51.10 `GateRecord` (l. 273–278) and `Milestone receipts` (l. 306–316): binds each `gtr_` to registered test subject and scope; resolves supersession by `CELL-GATE` sequence within `(gate, stage, test_subject_lineage)` with explicit invalidation/successor links (output digests identify results, never subjects; narrower/sibling scope never supersedes); checks cited stages of an earlier `GATE-DLV` receipt for current eligibility at a new cut. §52.3 `GATE-GATE-01` (l. 646): adds same-subject FAIL with different output digest, sibling-scope PASS non-rescue, and cited earlier receipt with a now-invalid stage. Copy changed: P8 `BD-097` (l. 1197). | Prevents an unrelated sibling PASS from masking a scoped FAIL and prevents a failed rerun's changed output digest from letting an older PASS survive. |
| R3-cod3-04 | agree | §52.3 `GATE-GATE-01` (l. 646, composed with `R3-cod3-03`): transitively expands every required stage's registry dependencies per permitted branch, requires an eligible producer in the same or earlier closure (or declared versioned external observation with capture evidence), rejects cycles through gate dependencies or milestone outputs and impossible evidence branches, checks default-fallback producer independence, and adds seeded negative fixtures. Copy changed: P8 `BD-097` (l. 1197). | Bead reachability alone missed cross-milestone gate prerequisites like M0 `GATE-UNITS-01` calling M3 `KA-SUB-06`. |
| R3-cod3-05 | agree | §52.3 `KA-SUB-06` (l. 635) and `GATE-UNITS-01` (l. 641): removes `KA-SUB-06` from M0 `GATE-UNITS-01` (`KA-SUB-01…05, 08`) and assigns `KA-SUB-06` to `M3 (BD-212); required before any affected Canadian temperature-corrected output`. Copies changed: §54.3 `OPEN-DLV-12` (l. 1020); P8 §55.3 (l. 194), §55.6 (l. 562), `WP-01` (l. 815), `WP-25` (l. 839), `BD-021` (l. 1030), `BD-212` (l. 1394), §57.8 (l. 1536). | Unblocks M0 `BD-021` from an M3 Canadian regulatory fixture while keeping Canadian temperature rows gated at M3. |
| R3-cod3-06 | agree | §52.3 `GATE-ORG-01` (l. 456, composed with `R3-cod2-03`): `memo register` cannot lower taint or create `PublicRelease`; tokenless release refuses `304`; MF sees released fields only at and after the posting receipt (exactly one visibility transition, including after lost-ACK replay). Copies changed: P8 §55.4 (l. 322), `BD-157` (l. 1300). | Closes the gap where a prepared or released-but-unposted `pub_` could unblock MF before the posting receipt. |
| R3-cod3-07 | agree | §52.3 `KILL-HOOP-1` (l. 557) and §53.1 `RISK-52` (l. 857): copies §22.10's full ID, scope, original deadline, restrictions and discharge witness contract and its CI code-change trigger (Tailboard, `cpg_`, `igp_`, `rcl_`). Copies changed: P8 §55.4 (l. 313), `BD-167` (l. 1320). | Brings the register, risk table and producer into sync with P3c §22.10 (verified directly at P3c l. 926–934). |
| R3-cod3-08 | agree | §52.3 `GATE-FA-02` (l. 579) and `GATE-FA-03` (l. 580): adds `M3 base status, class record (BD-214)` recording the comparison/measurement or `NOT-RUN` with the failed or unavailable admission prerequisite, while keeping separate PASS / qualified size-and-runtime evidence required before certified output and at every pin bump. Copies changed: P8 §55.6 (l. 564), `BD-214` (l. 1396). | Resolves the M3 acceptance mismatch where `BD-214` could close on FA unavailable while `GATE-FA-02/03` lacked a `NOT-RUN`-eligible base stage, and decouples D-30 subprocess admission (`INT-FA-PL-001`) from host `asupersync 0.7.0` alignment. |
| R3-cod3-09 | agree | §52.3 `GATE-WORK-01` (l. 599) and §54.1 `ReaderTrial` (l. 965–967): splits M2 filing stage (Form 2/6 draft, Page 700 re-render) and M4 packet stage (`rcd_` packet), freezes ≥ 10 pairs per class, evaluates per class rather than pooled, marks zero hand median undefined, allows `NOT-RUN` with prerequisite when a class is ineligible at the stage cut, and records `task class` in `rdt_`. Copies changed: P8 §55.5 (l. 434), §55.7 M4 producer children (l. 626), `BD-223` (l. 1410), §57.8 (l. 1538). | Prevents two fast early classes from burying a failing packet class and removes the M2 3-class vs 2-class contradiction. |
| R3-cod3-10 | agree | §54.4: removes stale `OPEN-DATA-1` row (which carried a blank default and contradicted FINAL D-13/D-12), tombstones `OPEN-DATA-1` under `by D_B7 FINAL` (l. 1119), and replaces hardcoded prose counts with the `**Counts [DESIGN].**` rule rendered from `open.toml` (l. 1125–1128). | Verified against P6 §46.14 (l. 340–342) and FINAL D-13: `OPEN-EBB-HARVEST` is canonical for all collection and probes. |
| R3-cod3-11 | agree | §53.1 `RISK-07` (l. 812) and §54.4 `OPEN-NET-1` (l. 1034), `OPEN-DATA-6` (l. 1086): replaces `"internal only"` / tag-only wording with per-operation transitive grant evaluation under §47.5 (`INV-DATA-10`), failing closed for any operation lacking a recorded compatible grant. Additional copy harmonized: §54.4 `OPEN-MKT-1` (l. 1047, `"Private use only"` → same §47.5 operation-grant default). | Verified against P6 §47.5 (l. 420–428): an internal fit or sealed gym run can violate licence terms before export. |
| R3-cod3-12 | agree | §52.3 `KA-DATA-02` (l. 682): covers Emerson I (`× 37.500`) alongside Kingsgate and Monchy (`× 37.80`), freezes and lists dated Monchy 2020 exception rows by source vintage, and notes this does not supply D-14's independent heat-basis evidence. Copies changed: P8 §55.3 (l. 202), `BD-058` (l. 1103). | Verified against P6 §46.14 (l. 338): aligns canonical register and M0 harvester with the amended station cohort and exception handling. |
| R3-cod3-13 | agree | §52.3 `GATE-DATA-08` (l. 696): requires full annual/quarterly panel per-window receipts (scope, numerator, denominator, state, source locators), rejects seeded missing/duplicate-day windows, and clarifies in the fallback that an invalid window stays refused and grants no slot qualification. Copies changed: P8 §55.3 (l. 190), `BD-059` (l. 1104). | Verified against P6 §50.2 & §50.9 (l. 960–986, l. 1156): summary extrema alone can hide an even-month join error in a non-minimum quarter. |
| R3-cod3-14 | agree | §52.3 `GATE-REG-01` (l. 700), §53.1 `RISK-02` (l. 807), §53.2 pre-mortem #10 (l. 924–926): distinguishes historical quote replay against pinned editions from decision-time refusal (`206`) on an obsolete edition for effective/compliance dates; directs the 7-day pending-rule watch to `GATE-REG-02`. Copies changed: P8 §55.2 (l. 101), §55.8 (l. 666), `BD-066` (l. 1116), `BD-166` (l. 1319). | Verified against P3c §22.10 (l. 896–924): refusing every superseded edition unconditionally would break `GATE-REG-02`'s required historical replay. |
| R3-cod3-15 | agree | §52.3 `KA-SCHED-06` (l. 508, composed with `R3-agy1-01`): names the new confirmed 31 explicitly and states that in both class cases the incumbent keeps 70 of its protected 70 and, of the new confirmed 31, 30 is scheduled and 1 is unserved (total scheduled 100). Copy changed: P8 `BD-160` (l. 1308). | Fixes the ambiguous `"a further 30 is admitted and 31 rejected"` wording against §17.3.2's divisible LP. |
| R3-cod3-19 | agree | §52.3 `KA-FILE-01` (l. 604): fixes M1 base scope unconditionally as `class record` (renderer result or typed oracle-blocked record plus passing `screen-only` guard whenever any assurance prerequisite is unpassed), and keeps assured renderer output gated on `KA-FILE-01`, the applicable row oracle and `GATE-TRF-01` all passing. Copies changed: P8 §55.4 (l. 303), `BD-144` (l. 1282). | Verified against FINAL D-12 M1 and P3d §28.10 (l. 1551): removes the instability where passing the row oracle flipped `KA-FILE-01` out of `class record` while `GATE-TRF-01` remained pending. |

## Summary by agreement level

- **Wholeheartedly agree (19):** `R3-agy1-01` (same-family), `R3-agy1-06` (same-family), `R3-agy1-07` (same-family),
  `R3-cod3-01`, `R3-cod3-02`, `R3-cod3-03`, `R3-cod3-04`, `R3-cod3-05`, `R3-cod3-06`, `R3-cod3-07`, `R3-cod3-08`,
  `R3-cod3-09`, `R3-cod3-10`, `R3-cod3-11`, `R3-cod3-12`, `R3-cod3-13`, `R3-cod3-14`, `R3-cod3-15`, `R3-cod3-19`.
- **Somewhat agree (6):** `R3-agy1-13` (same-family; added M0 registration, rejected `"pass required by M1"` against
  FINAL D-12), `R3-cod2-01`, `R3-cod2-03`, `R3-cod2-07`, `R3-cod2-08`, `R3-cod2-11` (all five agreed in substance;
  kept §52.3 rows self-contained for `gates.toml` generation per §52.1/C-32 instead of `"As §nn.m"` stubs).
- **Disagree (0):** None.

## Copies of P8-bundle items synchronized in P7

- `R3-cod1-13`: §52.3 `GATE-VERBS-01` (l. 664) staged by shipped surface (M0 CLI + schemas/clusters; M1 `INT-FMCP-001`
  and `INT-FTUI-01` transport parity; standing parity).
- `R3-cod1-14`: §52.3 `GATE-CEO-PLAY-01` (l. 630), `GATE-WF-01` (l. 673) and `GATE-ROBOT-02` (l. 674) updated to name
  M3–M6 / M4 decomposition producer children.
- `R3-cod1-15`: §52.3 `GATE-CEO-E2E-01` (l. 625) adds `workflows.toml` and the continuous 12-month agenda/release-docket
  trace with role handoff, checkpoint/lost-ACK recovery, carryovers, next-month balances and rate-review right vintages;
  `GATE-WF-01` (l. 673) adds the pinned `ShadowPublic` source-year continuation/refusal replay with zero authority
  released.
- `R3-cod2-12`: §52.3 `GATE-GYM-PARITY-01` (l. 609) explicitly notes that an unfilled `SYS-GAS-2` slot is recorded and
  does not block the manufactured M3 path (D-12, D-14).
- `OPEN-DLV-12` (§54.3 l. 1020): updated with Round 3 producer homes (`BD-235`, `BD-212`, `BD-113`/`BD-114`, and
  M3–M6 decomposition children).

## Other changes found by checks

- **§52.6 Register counts (l. 778–785):** Recounted by script after `KA-RB-GAS` added its M0 registration stage:
  269 records, 303 distinct IDs (186 GATE-, 99 KA-, 18 KILL-, plus 9 INT-), 41 `✖` fallbacks, kinds unchanged
  (K 186, R 52, D 13, P 10, F 5, mixed 3), first milestone `M0 54; M1 72; M2 41; M3 51; M4 28; M5 3; M6 2; other 18`.

## Registry requests

- **New bead `BD-235`** (WP-30, M2 task, `Depends on: BD-097`): independent producer for `GATE-PROG-01` (month-12
  2027-11-30 cut verdict, `class pass` for original M2). Next free bead becomes **`BD-236`**.
- **`GateRecord` (`gtr_`) schema (§51.10):** add registered test subject and scope (cohort, configuration, release leg),
  and explicit invalidation and successor links keyed by `(gate, stage, test_subject_lineage)`.
- **`registries/gates.toml` schema (`GATE-GATE-01`):** declare transitive gate-stage prerequisites per permitted branch
  and default-fallback producer independence so `GATE-GATE-01` validates the full prerequisite graph, not bead
  reachability alone.
- **`ReaderTrial` (`rdt_`) schema (§54.1):** add `task_class` for per-class `GATE-WORK-01` accounting.
- **`registries/open.toml`:** tombstone `OPEN-DATA-1` under `D_B7 FINAL` (`§46.14`, D-13, `OPEN-EBB-HARVEST`), and
  update `OPEN-006`, `OPEN-NET-1`, `OPEN-MKT-1` and `OPEN-DATA-6` defaults/blocks to match §54.
- No new refusal code, verb, gate ID, OB ID or OPEN ID minted by P7.

## Cross-Part notes

- **P1:** `R3-cod3-09` (`§2 BET-13` per-class qualification).
- **P2:** `R3-cod2-03` + `R3-cod3-06` (`§6.10`, `§6.13` `GATE-ORG-01` crossing trace, payload/recipient/purpose binding
  and mode delivery); `R3-cod2-11` (`§9.5`, `§9.8` `GATE-CORE-11` per-vintage PPA key and predecessor check).
- **P3a:** `R3-agy1-13` (`§11.15` `KA-NET-02` → `KA-HOOP-03`, `§12.14` `GATE-FSIM-LEAF-01..03`).
- **P3b:** `R3-agy1-01` + `R3-cod3-15` (`§17.3.2`, `§17.8` `KA-SCHED-06` composed bump + residual 30-of-31 fix);
  `R3-agy1-07` (`§18.3.1`, `§18.8` `KA-LIQ-04` new-shipper shortfall redistribution); `R3-agy1-13` (`§18.8` `GATE-LIQ-01`
  dedupe, `§19.8.6` `KA-RB-GAS` — note: do **not** adopt `"pass required by M1"`; match P7's M0 registration + M1
  rebuild + pass-before-staff-comparable-screen wording).
- **P3c:** `R3-agy1-13` (`§22.3` `KA-HOOP-05` `22,220.29`); `R3-cod3-07` (`§22.10` already matched); `R3-cod3-14`
  (`§22.10` `GATE-REG-01`/`02` distinction).
- **P3d:** `R3-agy1-06` (`§25.4.2`, `§25.14` `KA-FA-01` `S/W ≤ 1` cap & `W = 0` guard); `R3-cod3-08` (`§25.5` FA base
  status vs certification); `R3-cod3-19` (`§28.10` `KA-FILE-01` stable M1 `class record` and renderer release gate).
- **P4:** `R3-cod2-01` (`§30.7`, `§30.10` single-cut idempotent `gym step` & `GATE-GYM-RESUME-01`); `R3-cod2-07`
  (`§35.3–35.4`, `§35.8` blinded `truth_commitment` and two-stage sealed-manifest vs post-retirement replay);
  `R3-cod3-06` (`§32.6` wall crossings as released effects, not memos); `R3-cod2-12` (`§31.8` `GATE-GYM-PARITY-01`
  unfilled `SYS-GAS-2`).
- **P5:** `R3-cod3-05` (`§38` `GATE-UNITS-01` drops `KA-SUB-06` from M0); `R3-cod1-13` (`§44.3`, `§44.7` staged
  `GATE-VERBS-01`).
- **P6:** `R3-cod2-08` (`§46.14`, `§47.3`, `§47.8`, `§47.12` archive admission fencing); `R3-cod3-10`–`13` (`§46`,
  `§47.5`, `§50` already aligned or updated by P6 integrator).
- **P8:** All shared items and duplicate copies synchronized in the same pass (`R3-dispositions-P8.md`).
- **P9:** `R3-agy1-13` (`Appendix E.8` `22,220.29`). Appendix H was not edited (L3-03).

## Lines before → after

1,178 → 1,183 (+5, +0.42%; limit +8% = 1,272).
Lint: `python3 planning/tools/plan_lint.py planning/draft/P7_verification_gates_risks_opens.md` → **0 errors**, 626
warnings (625 `XREF-NOT-IN-SET` expected on single-file lint + 1 `NUM-UNLABELLED` summary; full-set `P*.md` lint gives
**0 errors**, 0 `XREF-BROKEN`).
