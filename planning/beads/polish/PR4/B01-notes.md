# PR4 B01 bead polish (cross-model round, Claude)

Batch B01 has 35 beads: BD-001 to BD-031, BD-264, BD-265, BD-384 and BD-385. PR3 created none. The previous pass was by
Codex. This pass was split across WP-00, WP-01 and WP-02 read-only reviewers, plus one integrator who checked every
proposed edit against the plan before applying it. The lead's BD-009 and BD-264 to BD-385 reviews were done directly.
Every `br` call used `--lock-timeout 60000`, and long text went through a Python subprocess argument list. Each saved body
in `PR4/B01/` equals the live tracker description. 32 of the 35 beads changed: all but BD-020, BD-023 and BD-024.

## 1. Beads changed

### R8 actions

- **BD-009 (L8-02).** The live receipt now reads 268 canonical codes, with 0 errors. The pinned inputs are
  REGISTRIES.md SHA-256 `86c7a047…cbf091` and the assembled plan `99683d9a…ad32cd`. The assembled plan gives 9 FPIPE
  warnings and one NUM-UNLABELLED summary, and the 13 Parts give the 22-warning baseline. The PR1 and PR3 266-row
  receipts are kept as dated history, and `bootstrap_provenance_only` stays as a negative regression fixture.
  - The golden now pins the REGISTRIES digest, and a changed digest fails until it is re-pinned.
  - New checks: `REG-PARITY`, compared per code by number, name and exit against §7.6 [DESIGN PR4]. The parity tests
    the bead already required had no rule id that implemented them.
  - New tests: `stale_704_name`, `parity_pr4_known_answer` and `parity_clean`.
  - Fresh finding in §6: the per-code comparison shows the L8-02 mirror is still incomplete.
- **BD-004 and BD-005 (BDF8-10).** The copied BD-170 title now reads "outside every M0–M2 acceptance closure".
- **BD-001, BD-002, BD-003, BD-007 and BD-008 (BDF8-04).** No change: these were checked and retained. BD-003
  applies §42.4 and §57.7 rule 4 exactly. It warns at 80%, needs a BUDGET-AMEND ADR at 100%, and blocks at 1.15× of the
  governing budget even with an ADR. An approved amendment changes the denominator and never waives the ceiling. The
  quoted title "block at 1.15×" stays correct. The changes below are fresh findings.

### Fresh correctness and implementability fixes

- **BD-001.** `check-roster` could not see what a cited decision covers, so its exclusion rule was not implementable.
  - Adds `[[decision]]` coverage rows with question, operators, model families, scope and `record_digest`
    [DESIGN PR4]. No permission text is stored in the roster.
  - Adds the tests `roster_unknown_decision`, `roster_wrong_question` and `roster_scope_outside`, a monotonicity
    property and fixtures.
- **BD-002.** Nine crate rows claimed to be copied "byte for byte" from §42.3 had drifted. They are now re-copied
  (units, money, registry, eos, hub, hydro, liquids, fa-bridge and xtask).
  - The fa-bridge row now has no `fpline-books` edge at any milestone.
  - The eos row is now an isolated clean-room attempt.
  - The two cross-references are inlined.
  - The determinism classes are attributed to §43.1, not to a "BD-008 ADR".
  - The reconciliation now also covers the subsystem and main-dependency cells, with a seeded dropped clause.
- **BD-003.**
  - BD-004 moved from "downstream" to "upstream", matching the live edge.
  - Adds an L-5 test (`contract_or_budget_missing`).
  - Adds a denial step for the edges §42.3 forbids although L-1 allows them [DESIGN PR4]: fa-bridge → books,
    gasday ↔ prover, prover ↔ decide, and hub → any crate outside its row and S0 unless an ADR adds it. The integrator
    narrowed the fork's hub rule so S0 dependencies stay legal.
- **BD-004.** BD-003 and BD-022 were added to the downstream list (§40.2: "before BD-022 and BD-238 consume it").
- **BD-006.** `not_a_crate` now covers `fpline-scored` and `fpline-survey`, which the bead already says are not crates.
- **BD-007.** `check-claims` had no rule for deciding which `f64` is a quantity. It is now deny-by-default over
  aliases, wrappers and `pub` fields, with listed in-source exemptions [DESIGN PR4]. It gains three tests.
- **BD-008.** Each lane now runs `check-roster` before building any asupersync- or fsqlite-derived code, which is the
  bead's own constraint and RISK-01's default. Adds `lane_roster_first`. BD-385 was added downstream.
- **BD-010.** Row 20 (`check-roster`) is required, no longer "if adopted", because L7-05 and PR3 assigned it to BD-001.
  - Rows 21–23 seed BD-004's floating-source, modified-rider and first-party `unsafe` controls [DESIGN PR4].
  - The denominator test is now 23/22, and the e2e script runs every row.
  - BD-097 was added downstream.
- **BD-011.** It inventories BD-232's `curl` client but has no graph path to BD-232. The row stays `planned` until
  BD-232 publishes, and verifying the populated row joins BD-103's closure. No edge was added, because it would create a
  WP-00 ↔ WP-05 slice cycle.
- **BD-013.** At v1 no N−1 exists, so AC1, `bad_header` and the migration property were unimplementable.
  - The N, N−1 and N−2 dispatch tests run on a test-only fixture kind [DESIGN PR4].
  - No fictitious FMT-QTY-1 predecessor is created.
  - BD-022 and BD-029 were added downstream.
- **BD-014.** `perday_bases` keeps 180 with a hold note, because the plan's code conflicts (§6). BD-013 was added
  upstream and BD-058 downstream.
- **BD-017.** `tolerance_kind` counted four seed rows, but the bead defines six.
- **BD-018.**
  - `exit_by_block` now covers 506, 541 and 561.
  - The dated PR4 mirror receipt pins both digests and records the five-code parity gap.
  - New tests: `stale_704_name`, `extra_row_column` (L8-06) and `bootstrap_parity_current`.
  - `count_268` and AC2 compare per code, not by count, and keep the plan's figure.
  - BD-304 and BD-397 were added downstream.
- **BD-019.** `bare_ratebase_accusation` keeps 307 with a hold note pending the lead's ruling (§6). BD-045 and BD-081
  were added downstream.
- **BD-021.** A fused bullet was split. Adds BD-016's 23-hour divide-by-24 case (103) to the negative set [DESIGN PR4].
- **BD-022.** One unit test and e2e steps 3–4 started the real `fplined` and doctor, which belong to BD-046 downstream.
  They now use OperationsRegion stand-ins, and BD-046 reruns them on the real service.
  - The printed fix `fpline log verify --context` used a flag §44.3 does not register. It is now `fpline log verify`.
  - BD-004 and BD-013 were added as named upstreams.
- **BD-025.** `rebuild_mismatch` and the e2e script called doctor (downstream) and loaded the real 2020–2025 Ratebase
  fixture, which nothing upstream produces.
  - They now call the projection digest check that doctor will call, on a labelled synthetic filing-fact fixture.
  - BD-100 and BD-046 keep the real reruns.
  - BD-110 and BD-308 were added downstream.
- **BD-026.** The bead claimed the real KA-DATA-04 Northwest vintages, whose bytes are BD-284's frozen oracle,
  downstream through BD-050, BD-046 and BD-025. It now uses a synthetic fixture of the same shape, and BD-051 owns the
  replay (§52.3).
  - Imports BD-001's `[[decision]]` coverage row with `owner_decision_ref` [DESIGN PR4].
  - Four live consumers were added downstream.
- **BD-027.** SLO-SUB-09 results are bound to the measuring runner's hardware-manifest digest, because BD-097's pin is
  not upstream (OPEN-SUB-4). Adds a negative test.
- **BD-028.** E2e step 5 calls the read handler in-process, and BD-102 replays it through the CLI. BD-027 and BD-384
  were added downstream.
- **BD-029.** At close, "the enabled protocols" are defined as the reference protocols in
  `fixtures/lab/protocol-faults.toml` [DESIGN PR4]. Without that definition, coverage could pass vacuously. BD-013 was
  added upstream.
- **BD-030 and BD-031.** Neither bead can append a `gtr_`: only the CI gate-runner may (§39.2), and BD-097 is not
  upstream. Both now stage their close evidence for later registration, with BD-276's `cite_check` [DESIGN PR4].
  - BD-030 lists BD-284 upstream.
  - BD-031's `lost_cas_chunk` now resolves OB-SEAL exactly once with a pinned outcome per seed.
  - BD-031 names BD-023's ledger-side repair entry points.
- **BD-012, BD-015 and BD-016.** These are dependency-list completions only:
  - BD-012 adds BD-409;
  - BD-015 adds BD-013 upstream and BD-033 downstream;
  - BD-016 adds BD-041 upstream and BD-384, BD-338 and BD-444 downstream.
- **BD-001 to BD-012 (FMT-TESTLOG-1 producer).** These beads said "Use FMT-TESTLOG-1 from BD-013" without reaching
  BD-013, and ten of them are its ancestors. The text now says the script emits the §57.2 shape itself, and the log is
  re-read through BD-013's codec when BD-276 or BD-097 validates a citation.
- **BD-264.**
  - Canonical bytes now forbid Unicode normalization and case folding, so the homoglyph and full-width adversarial
    rows survive [DESIGN PR4]. Adds `no_normalization`.
  - BD-096 was added downstream.
  - A risk note holds the INV-RB-02 code pending the lead's ruling.
- **BD-265.** Adds `value_in_span` [DESIGN PR4]. The negative test said an edited ID2 time "fails
  `span_hash_matches`". It cannot: the span bytes are unchanged, so the hash still matches.
- **BD-384.**
  - Every form class is pinned with §55.2's dates, including unchanged deadlines. Before this, no golden exercised the
    `unchanged` outcome its Purpose names. The Q2 3-Q roll is 2027-08-29 → 2027-08-30. The dates 2027-06-09, 2027-09-08,
    2027-11-29 and 2027-12-09 stay unchanged.
  - The D + 3 cutoff is pinned as UTC on both DST days: 2027-03-16 16:30Z and 2027-11-09 17:30Z. Naive 74.5-hour
    arithmetic is an hour off on each, so the test discriminates.
- **BD-385.** Each manifest entry declares a row-order key [DESIGN PR4]. Without one, the permutation property was
  ambiguous and BD-018's byte-for-byte equivalence was unreachable. Adds two negative cases.

## 2. Beads created

None. `B01-created.jsonl` is empty. Every change fits an existing work order.

## 3. Edges added

| Dependent | Prerequisite | Basis |
|---|---|---|
| BD-022 (`fpl-bd-022-dwq`) | BD-013 (`fpl-bd-013-u8u`) | Its e2e script writes FMT-TESTLOG-1, whose codec is in `fpline-formats` (§39.12) |
| BD-029 (`fpl-bd-029-6f7`) | BD-013 (`fpl-bd-013-u8u`) | It emits `vt_ns` and trace-digest records in FMT-TESTLOG-1 for BD-042 |

`br` reported both acyclic, and `br dep cycles` reports none. BD-013 was already in every delivery closure. GATE-DLV-00
to -06 are unchanged at 124, 232, 280, 297, 307, 309 and 314, and BD-240 at 92. WP-02 → WP-01 already existed, so the
package projection is unchanged. Both bodies name the new upstream, and BD-013 names both new downstreams.

## 4. Proposals for the lead

- **Registry sync (§6, first item).** Add formal §1.3 rows for 125, 159, 542 and 543, and rename 344 to
  `GrantConditionsExceeded`. Then decide whether the canonical count is 272 or 268, and refresh §7.6's "all 268",
  §57.3's 268 and the BD-009, BD-018 and BD-036 targets. BD-036 (B02) also cites the 268 target.
- **BD-103 (outside B01).** Verify the populated BD-232 bootstrap-client row on each M0 candidate cut, as BD-011 now
  hands it off.
- **BD-046 and BD-100 (outside B01).** Name the reruns handed to them: BD-022's `operations_survive_writer`, BD-025's
  `rebuild_mismatch` through doctor, and the real `fixtures/ratebase/2020-2025` build for GATE-STORE-01.
- **BD-097 and BD-276 (outside B01).** Confirm which bead registers the staged GATE-CORE-10 (BD-030) and rehearsal
  (BD-031) evidence as `gtr_`. §39.2 names only BD-010's staged pack.
- **BD-244 and BD-139 (outside B01).** Align them with the 180-versus-103 ruling.
- **Edges not added.** BD-011 → BD-232 would create a WP-00 ↔ WP-05 slice cycle. BD-009 → BD-013 is unnecessary,
  because the linter is stdlib Python and the wording fix covers it.

## 5. `[DESIGN, proposed at polish PR4]` items

- **BD-009.** `REG-PARITY` and its `stale_704_name` and `parity_pr4_known_answer` tests. The golden re-pin rule for the
  REGISTRIES digest.
- **BD-001 and BD-026.** The `[[decision]]` coverage rows and their import.
- **BD-003.** The §42.3 forbidden-edge denial step.
- **BD-007.** Deny-by-default `f64` classification with listed exemptions.
- **BD-010.** Rows 21–23.
- **BD-013.** The test-only dispatch fixture kind.
- **BD-021.** The 103 negative case.
- **BD-022 and BD-025.** The stand-in components and the synthetic fixture.
- **BD-026.** The KA-DATA-04-shaped synthetic fixture.
- **BD-029.** The reference protocols at close.
- **BD-030 and BD-031.** Staged close evidence.
- **BD-264.** The no-normalization canonical bytes.
- **BD-265.** `value_in_span`.
- **BD-384.** The every-form-class and DST D + 3 goldens.
- **BD-385.** Declared row-order keys.
- **BD-001 to BD-012.** The FMT-TESTLOG-1 producer wording.

## 6. Plan defects

- **REGISTRIES §1.3 against §7.6, the L8-02 class again.** I parsed §7.6's compact rows and owner index per code. §7.6
  names 272 codes, and all 268 §1.3 rows are among them.
  - §7.6 says "all 268 codes" (plan L2303), and §57.3 makes 268 the acceptance count (L21326).
  - Four round-5 allocations have no formal §1.3 row, although REGISTRIES provenance L1287–1288 lists them: 125
    ParameterFamilyMismatch (§12.10), 159 MakeupCreditOverdrawn (§16.3.8), 542 WriterDegraded and 543
    AccessAuditUnavailable (both exit 4; plan L2311, L2345).
  - §1.3 L254 still names 344 `LicenceBlocksPublication`. §7.6 (L2340) and the round-4 note (L1271) say
    `GrantConditionsExceeded`.
  - `plan_lint` reports `canonical_codes: 268` with 0 errors because the plan cites these codes as bare numbers
    ("refusal 542"), so REF-UNKNOWN never sees them.
- **TimeBasis mixing code.** §38.2's law table (L14679) gives 180. §16.3.1 (L5981), §16's reused list (L6383) and
  KA-CAP-03 (L6481) give 103 SupportMismatch, and §38.2 defers TimeBasis meanings to §16.3.
- **Non-flag INV-RB-02 code.** §6.5 item 6 (L1756) and §19.8.4 (L7889–7892) fix 307 only for flag content.
  ANTIGOAL-005 (L1106) lists "over-earning", "violation" and "unjust" under 618. §7.6 (L2323) scopes 307 to flag
  content. No clause gives the code for a non-gym, non-flag hit.
- **§57.8 OPEN-DLV-1 (L21934)** says fa-bridge's `fpline-books` dependency starts at M2–M3. §42.3 (L16037) and §25
  (L11263) say there is no `fpline-books` edge.
- **§42.3 boundary contracts** (L16080, L16088, L16091) and the fa-bridge row forbid edges that L-1 allows, and the
  plan names no enforcing check. BD-003 now proposes one.
- **§38 GATE-UNITS-01 (L14887) and §52.3 (L19372)** forbid a bare `f64` "physical or money" signature, but neither
  says how a static check classifies an `f64`.
- **§7.6 (L2373)** says the parents are "carried in `cause`". The §44.2 row shape has no `cause`, and L8-06 keeps the
  relation outside the row.
- **§39.12** requires N and N−1 readers and goldens per version, but does not state the v1 case.
- **Historical rows.** §57.4's BD-170 import row (L21656) still reads "outside every acceptance closure". Under §57.6
  it is an import record, and L8-05 retitles the bead in its own batch. §57.3's BD-018 note (L21325) correctly calls
  266 the original bootstrap count. Neither needs a fix.

## 7. Verification and verdict

- **Checker.** `beads_check.py` on all 35 batch beads reports 35/35 clean, both before (35/35) and after.
- **Graph.** The live graph has 357 beads and 1,430 edges, with zero nodes in cycles and BD-001 as the only root.
  `bv --robot-insights` reports 0 cycles and one orphan (the root). `bv --robot-alerts` raises only the usual BD-001
  unblock alerts.
- **Bodies.** All 32 saved bodies equal the live descriptions. No status, priority, label or title was changed, and no
  edge was removed.
- **Lint.** `plan_lint` on the assembled plan reports `canonical_codes: 268`, 0 errors and 10 warnings. On the 13
  Parts it reports 268 codes, 0 errors and 22 warnings.

**Verdict: material.** The R8 carry touched three beads (BD-004, BD-005 and BD-009), and the rest are fresh findings.
They include:
- a five-code registry parity gap that the lint cannot see;
- nine drifted crate rows;
- tests that need downstream binaries or oracles (BD-022, BD-025, BD-026 and BD-028);
- gate records that the bead cannot write (BD-030 and BD-031);
- unimplementable checks: roster coverage, `f64` classification, the v1 N−1 dispatch, the span-value oracle and the
  render order key.

Five of the 32 changed beads (BD-004, BD-005, BD-012, BD-015 and BD-016) changed only their dependency lists, a copied
title or wording.
