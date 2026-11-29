# PR4 B02 polish notes

Batch: 35 beads (BD-032–057, BD-232, BD-276, BD-281–285, BD-396, BD-397). These notes cover a cross-model review by Claude of the last Codex pass. The checker reported the batch clean before and after: `{"checked": 35, "clean": 35, "failures_by_check": {}}`. `br dep cycles` finds no cycles, and the longest chain is unchanged at 66.

Most PR4 changes in this batch fix a staging defect that the checker cannot see. A bead's own acceptance or e2e script depended on an artifact, verb or binary from a bead that is **downstream** of it in the live graph. I applied the PR3 pattern: the bead closes on what its closure provides, and the named downstream bead replays at its shipped stage. No step, assertion, fixture or exit code was dropped; each moved to a stage that can run it.

## 1. Existing beads changed

- **BD-034.** Added "One grammar implementation". The §6.3 dotted `WorldId` grammar's parser and printer exist once, in `fpline-core`, beside BD-012's value type. BD-044 calls that function and never re-parses world strings. Both beads share one golden corpus. Who authors the parser is referred to the lead (§4).
- **BD-035.** BD-060's RM26-6 workpapers and BD-284's Northwest pair are both downstream, so acceptance 3–4 and the goldens now close on synthetic fixtures of the same shape. BD-076 replays on BD-060's workpapers and BD-051 runs KA-DATA-04 on BD-284's bytes. The KA-DATA-04 `gate` tag is removed from this interface log: BD-051's log carries it. A synthetic fixture never stands in for a real one in a KA record.
- **BD-036.** Applied L8-06. The `refusals.toml` row is exactly the nine §44.2 fields, and the PR1 `owner`/`cause`/`status` column proposal is withdrawn. Owner blocks, cause parents and tombstones are now typed relation tables in the validator. Every check is kept: missing cause target, tombstoned live row, tombstone without `replaced_by`, and explain resolving to the replacement. Added the `registry-check` rule "row key outside the nine fields" and the unit test `row_shape_nine_fields`. The acceptance field was updated.
- **BD-037.** BD-042 is downstream, so acceptance 5 ("BD-042's writer … V-15 passes") could not be close evidence. It now closes on this bead's `guard` projection to `redacted` digests plus a canary scan of its own log. BD-042's writer uses the guard, and V-15 re-checks the log at first citation. The acceptance field was updated.
- **BD-039.** Corrected `interval_alpha_010`. The expected score 4.12663 is e12's seeded Monte Carlo mean (400,000 draws, seed 20261128, SE ≈ 0.0054). The exact expectation is 4.125426, from (u − l) + (2/α)·2·[φ(c) − c(1 − Φ(c))] with c = 1.6449, which matches R2's audited honest Winkler value of 4.12543. The MC value is kept as a separate seeded reproduction case, `interval_alpha_010_mc`. The `gate run GATE-CORE-16` / `gate register` verbs now sit at BD-276's replay stage.
- **BD-040.** The Runner paragraph claimed `fpline-lab` (BD-029, not upstream) and `gate run`/`gate register`/`gate show` (BD-097, downstream). The early close is now the `gate_core_01` test binary with a test-only seeded generator, whose digest and seed range are recorded. `fpline-lab` and the gate verbs move to BD-276's replay, which has BD-029 and BD-097 upstream.
- **BD-041.** BD-060 depends on BD-041, so acceptance 5 (RM26-6 known answers from "their pinned fixtures") could not be close evidence. It now closes on the manufactured-network and Barlow 192.105 fixtures. The RM26-6 values are unchanged and run through this runner in BD-076 after BD-060. The acceptance field was updated.
- **BD-042.** `vt_ns` had no encoding, and V-17 rejects JSON numbers outside its whitelist. It is now a u64 decimal string, like `seed.value`, with the unit test `vt_ns_encoding` at u64 max. The stale dependent count was updated: 59 at import and 61 after PR1 are kept, plus 174 direct dependents live. The acceptance field was updated.
- **BD-045.** The e2e script used `bin:fplined`, a daemon stop, daemon-served paging and the 221 round trip on `filing get`. BD-046 and BD-092 are downstream, so the steps are now marked *close* or *service*:
  - **Close**, with no `fplined`: schema, no-daemon exit 4 for reads and writes, usage exit 2, refusal render, page-token codec and panic 101.
  - **Service:** paging under concurrent append, token reuse and the F1 snapshot run in BD-046. BD-102 runs the 221 round trip after BD-092.

  Acceptance 4–5 and the acceptance field now carry the staging.
- **BD-046.** Now hosts BD-045's service-stage steps, with the same assertions:
  - daemon-served paging on `fpline log show --context <ctx>` under a concurrent append;
  - token reuse by another principal and after an epoch change;
  - Public snapshot export, then the warm-to-stopped F1 transition, with every other read and write exiting 4.
- **BD-047.** BD-097 was not upstream, and its body has no `gates_rerun` handling, so acceptance 5 and `exec.gates_rerun_visible` could not run at close. The bead now closes on the recorded `odr_` `gates_rerun[]`, checked through `open show`, `cmp set_eq` against the fixture, plus an unknown-gate refusal. `gate check` ineligibility runs in BD-097 over the same `odr_` fixture. Added the edge BD-097 → BD-047 (§3). The acceptance field was updated.
- **BD-048.** The four BD-096 Ratebase rows (July ceiling, census status, KA status, registration receipt) use verbs that BD-092, downstream, ships. The bead now closes on the four GATE-QST-01 fixture cards over verbs in its closure. BD-096 runs the four Ratebase rows through this executor after BD-092.
- **BD-054.** `staged_matches_official(stage_row, ff_)` and its golden needed BD-035 (`ff_`) and BD-052's CAS, neither upstream. The check now reads the official key projection. The bead closes on `fixture:pudl/official-keys`: hand-recorded key tuples plus the instance sha256, with an FMT-ORACLE-1 record through BD-041, which is upstream. BD-055 replays the tie against minted `ff_`.
- **BD-055.** The `fpline filing get` CLI row is BD-092's, downstream. The e2e steps become library queries (`query.filing_get*`), and BD-102 repeats them on the CLI. Added `stage.tie_replay.<row>`, which replays BD-054's tie against minted `ff_` from BD-052's CAS, with a seeded wrong-identity refusal.
- **BD-057.** `exec.counted_nowcast` had no verb in the bead's closure. It is now `nowcast.counted` on the information-set API (608). The CLI `forecast register` route is BD-092's, and BD-093 refuses with 608 at its stage. The Verbs paragraph notes that the `filing get` CLI is BD-092's.
- **BD-276.** The e2e had no step list. Added concrete steps: locate, validate, rerun, `gtr.check`, `cli.replay.BD-039/BD-040`, sweep, negatives, store. Each step has typed expectations and sources.
- **BD-283.** The oracle-edit negative now names BD-041's compiled verifier. `fpline` is not upstream of this bead, and the CLI wrapper repeats the check at its shipped stage.
- **BD-285.** Fixed two log-contract violations. `runner{…}` sat inside `inputs`, which holds digests only, and now moves to `observed.runner`. "Expected PASS" is now a typed `digest` expectation with `src oracle:<id>`.
- **BD-396.** Named the unit cases. Made the e2e concrete: eight per-family round-trip steps with content-id digests, `refuse.missing_do_nothing` (283 `MissingDoNothing`, exit 3), `refuse.scenario_mismatch` (285 `ScenarioSetMismatch`), missing-field and lookahead failures, an unqualified owner value serialized as system value, and map-order invariance.
- **BD-397.** Made the e2e concrete: truth-table rows per acceptance class, both GATE-DATA-01 stages, owner default/approved/expired, metamorphic cases, negatives including `log_invalid:<V-id>`, and the CLI/CI link-boundary checks.

Each changed bead's notes field has a `PR4 (B02)` line. Body files are in `planning/beads/polish/PR4/B02/`.

**Reviewed without edit:** BD-032, BD-033, BD-038, BD-043, BD-044, BD-049, BD-050, BD-051, BD-052, BD-053, BD-056, BD-232, BD-281, BD-282 and BD-284.
- I checked BD-038's gas-day/DST arithmetic, AM-34 and the 8-A numbers, and BD-039's other numerics against R5-sims P2/e02, e03 and e12 (805,000; 0.42156917; K = 9/99/999; 0.2337/23.3695), and found no other discrepancy.
- BD-049, BD-050, BD-051 and BD-052 already state their citation-time validation and their downstream gate stages.

**R8 carry:**
- BDF8-11 is satisfied as written ("lab lane" and Live-advisory 305 in BD-039/040/041/042/043). No churn was needed.
- L8-06 is applied to BD-036.
- No B02 bead cites the old 266-code count or BD-170's "outside every" wording.

## 2. Beads created

None. `B02-created.jsonl` is empty. Every restaged step has an existing owner downstream: BD-046, BD-051, BD-055, BD-076, BD-092, BD-093, BD-096, BD-097, BD-102 or BD-276.

## 3. Edges added

| Dependent | Prerequisite | Why |
|---|---|---|
| BD-097 (fpl-bd-097-en2) | BD-047 (fpl-bd-047-rdx) | `gate check` must treat PASS records listed in an `odr_`'s `gates_rerun[]` as ineligible. The `odr_` type and `gates_rerun[]` contract are BD-047's, and BD-097 also honours owner decisions for `cond:<OPEN-id>` branches. The edge was missing. The longest chain stays at 66: BD-097's depth stays at 21. |

## 4. Lead proposals

1. **WorldId parser owner (BD-012 / BD-034 / BD-044).** BD-034's scope claims the grammar, parser and round trip. BD-044 uses the grammar "supplied by BD-012 via BD-020" and has no edge to BD-034. BD-012's body has `WorldId` canonical bytes but not the §6.3 dotted grammar. There are two ways to fix this:
   - **Preferred, no graph change:** add to BD-012 (outside B02) the §6.3 dotted text form, with its parser and printer, as `WorldId`'s canonical text.
   - **Otherwise:** add BD-044 → BD-034. My computation shows this lengthens the longest chain from 66 to 67.

   BD-034 now states the one-implementation rule either way.
2. **BD-097 (outside B02):** name the case `exec.gates_rerun_visible` (`gate check` lists the voided PASS) over BD-047's `odr_` fixture, now that the edge exists.
3. **BD-102 (outside B02):** name the cases these beads hand to it:
   - from BD-045, the 221 `VintageUnspecified` refusal and its fix round trip on `fpline filing get`;
   - from BD-055 and BD-057, the `filing get --vintage AsOriginallyFiled` and no-policy examples.

   BD-035's handoff is already in BD-035.
4. **BD-096 (outside B02):** name its run of the four Ratebase executor goldens (July ceiling, census status, KA status, registration receipt) through BD-048's executor after BD-092.
5. **BD-076 (outside B02):** name its two replays:
   - BD-035's `AsUsedBy(order)` selection on BD-060's pinned workpapers;
   - the RM26-6 known answers through BD-041's KA runner (196/156 and 195/155, ≤ 1×10⁻⁹ pp).

   Both are implied through BD-060 today.
6. **R5_EXT / R5-sims P4 e12:** label 4.12663 as a seeded MC mean wherever it is presented as the interval score (R5-amend-P4.md:380, e12_crps_types.out line 14). Do not edit the frozen statistics. This is a labelling note only.
7. **BD-052 (marginal, not applied):** its e2e could add `observed.runner` on `run.start` and per-case refusal steps for its negatives (342, 340, 345, 208). I left it unchanged because the negatives are already listed concretely.

## 5. `[DESIGN, proposed at polish PR4]` items

- BD-034: one dotted-grammar implementation in `fpline-core`, shared with BD-044 and tested against one corpus.
- BD-035, BD-041, BD-045, BD-048, BD-054, BD-055 and BD-057: the staging paragraphs above (close stage versus named replay stage). They are tagged `[DESIGN, proposed at polish PR4]` or `[staging, polish PR4]` in the bodies.
- BD-040: a test-only seeded generator in the early `gate_core_01` binary, with its digest recorded as `inputs.generator`.
- BD-042: `vt_ns` encoded as a u64 decimal string.
- BD-046: hosting BD-045's service-stage steps, using `fpline log show --context <ctx>` as the daemon-served paged read.
- BD-047: the `exec.gates_rerun_recorded` and `exec.gates_rerun_unknown_gate` steps.
- BD-054: the `fixture:pudl/official-keys` fixture and the key-projection reading of `staged_matches_official`.
- BD-276, BD-396 and BD-397: the concrete e2e step lists.

## 6. Plan defects

1. **§7.6, line 2373: "Parents, carried in `cause`"** implies a `cause` row field. §44.2 (row shape at about line 16503) defines the row as `{code, family, exit, title, why, disposition, fix, retryable, docs}`, which has no `cause`. Under L8-06 the parent relation lives outside the row. §7.6 should read "Parents (a registry relation, not a row field)".
2. **§57.3 BD-034 row/title** names `WorldId` in the `fpline-authz` M0 slice. §6.3 and §42.2 L-1, and BD-012's row, place the `WorldId` type in S0 `fpline-core`, because `fpline-claim` must not import `fpline-authz` (cycle). The plan does not say which bead owns the dotted grammar's parser. See §4 item 1.
3. **R5_EXT and R5-amend-P4.md:380** report the α = 0.10 interval score for [−1.6449, +1.6449] against N(0,1) as 4.12663. That figure is a seeded Monte Carlo mean (e12_crps_types.py, 400,000 draws, `default_rng(20261128)`). The exact expectation is 4.125426, and R2-stats-reaudit-b.md:330 has 4.12543. The difference is about 0.2 SE, so this is not a statistical error. But a bead that took the MC figure as an exact test expectation would fail. R2_STATS outranks R5_EXT under §0.8.

## 7. Verdict

**material.** 20 beads changed, 0 created, 1 edge added. The changes are:
- correctness: the BD-039 expectation, the BD-042 `vt_ns` encoding, and the BD-285 log fields that would fail validation;
- L8-06 applied to BD-036;
- staging repairs in ten beads whose close evidence depended on downstream artifacts, verbs or binaries;
- concrete e2e step lists for three beads.
