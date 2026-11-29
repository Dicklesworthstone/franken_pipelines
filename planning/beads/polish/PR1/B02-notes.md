# PR1 · B02 polish notes

Batch B02 has 27 beads: WP-03 (BD-032 to BD-040), WP-30 M0 (BD-041 to BD-043), WP-04 M0 (BD-044 to BD-048), WP-05
(BD-049, BD-050, BD-232, BD-051) and WP-07 (BD-052 to BD-057).

The work was split across one lead worker and five forks, all on the same model family:
- the lead worker took BD-042 and the new BD-276;
- A took BD-032 to BD-037;
- B took BD-038 to BD-041 and BD-043;
- C took BD-044 to BD-048;
- D took BD-049, BD-050, BD-232 and BD-051;
- E took BD-052 to BD-057.

Bodies are in `planning/beads/polish/PR1/B02/<plan-id>.md`. For all 33 beads (27 + 6 created), the br description
was compared with its file and matches exactly.

`beads_check.py` on all 33 beads reports no failures. Graph facts after this batch's edges:
- 0 cycles; longest chain 44 (unchanged by B02).
- At the final check the graph's longest chain is 48. The extra length comes from other batches' new beads (BD-320,
  BD-348, BD-349, BD-351). One 48-long witness runs through B02's BD-041 → BD-283 → BD-050 → BD-054 → BD-055, but
  B02's edges leave BD-050 at depth 13 and BD-055 at 15, as before.
- BD-107 is still at depth 22. BD-042 is still at depth 12.
- The §57.6 firewall holds. The closures of BD-107, BD-184 and BD-204 contain:
  - no WP-06, WP-18 or WP-28 bead;
  - none of BD-056, BD-067 or BD-170;
  - no M3+ bead.
- BD-240's closure has no BD-090, BD-142, or WP-17/18/19 bead.
- Closure sizes grew across all batches: BD-107 104 → 111, BD-240 68 → 78.

Operational warning for the lead: the shared session scratchpad was also used by a B03 worker. At 23:03 it replaced
`scratchpad/apply.py` with its own batch driver (edits_a/b/c → BD-058…BD-082). Fork A ran it twice by mistake. Each
run stopped at its first assertion ("BD-058 changed since dump") before writing anything. All B02 writes used private
appliers (`B02A/`, `B02C/`, `applyE.py`, `apply_D.py`, `B02LEAD/`).

## 1. Beads changed (27 of 27)

- **BD-032** (fpl-bd-032-fqv):
  - Content added:
    - the full evidence order with OPEN-CORE-12, and the colour projection (`Derived` is not a rung);
    - the six ClaimState axes with their value sets, and the G-EXEC display order;
    - NL-1…NL-23 stated one per line with refusal codes;
    - TransformContract operators and fields, and the NL-4 calibration-transport math;
    - INV-CORE-27/28/29, and refusals 105, 180 and 209;
    - the e02/e03 known answers (805,000; 2,412,000 vs 3,213,000; PIT 9.9e-15; 0.599; 0.661/0.657).
  - E2E script: `tests/e2e/claim_evidence_algebra`.
- **BD-033** (fpl-bd-033-6sc):
  - Claim and LegalFact fields (§8.2–8.3), the status automaton, the §8.5 status-use table, the §8.7 composition rules,
    and the 154.501(d) refund recurrence.
  - Worked example 8-A was recomputed: $5,490,000 + $261,441 = $5,751,441 ($5,751,441.17 unrounded). The 8-C values
    were checked.
  - Refusals 108, 222 and 561.
  - GATE-CORE-06 is routed to BD-098, and GATE-CORE-07/KA-CORE-03 to BD-126.
  - E2E script: `tests/e2e/claim_legalfact_lifecycle`.
- **BD-034** (fpl-bd-034-iy7):
  - The WorldId grammar, including the per-episode opaque `sim.` aliases.
  - All 18 roles in roles.toml, and refusals 305 (with ADR-LEAD-05), 306 and 309.
  - A static check that the authz crate stays independent.
  - The M1 gates are owned by BD-150 and BD-153.
  - E2E script: `tests/e2e/authz_world_principal`.
- **BD-035** (fpl-bd-035-7qu):
  - FilingFact fields, the key, and the re-extraction record (a parser change is not a vintage).
  - The three vintage policies under §9.7, with 208 and 207.
  - Fixtures: Northwest and Alliance.
  - Corrected a provenance cite: §19.7 → §19.8.6 for KA-RB-01.
- **BD-036** (fpl-bd-036-013): correctness fixes.
  - 7xx is now 790–794 §27 and 795–798 §28. The row said "790–798" for Openseason, Dealroom and Stamp together.
  - 5xx now follows OPEN-CORE-15's closure: 500–509 §40–41, 510–529 §25, 530–559 per §7.6. The old P3d/P5 split was
    wrong; it is kept as history.
  - The §44.2 row schema is reconciled with the §57 row's `{code, what, fix}`.
  - Added the 13 tombstones, the cause parents, the B3 6xx→7xx map, the 58 remaps and the `registry-check` rules.
  - BD-042's V-09 is named as a consumer.
- **BD-037** (fpl-bd-037-gz7):
  - The label set algebra and join, with sender taint.
  - The viewer check: visible, redacted, existence-as-absence, withheld.
  - Refusals 380, 382 and 384 next to 301–303, 344 and 346, plus INV-SUB-31/32/33.
  - The `lane show` model.
  - BD-042 is named as the downstream consumer of the lane type (V-15 redaction).
- **BD-038** (fpl-bd-038-o2f):
  - A self-contained ledger spec covering:
    - record fields and estimands;
    - trust pinning and the cmt formula;
    - TSA and transparency-log verification;
    - strict precedence with UTC cutoff evidence (a receipt at exactly 14:00 UTC on a gas day is a nowcast);
    - the dispositions;
    - the AM-11/22/31 fallbacks.
  - INV-CORE-22/24/30 and INV-RB-03.
  - Refusals with names and exits: 608, 223, 255 and 617.
  - States that GATE-CORE-17 runs at M2 (BD-193), and that this bead supplies its M0 estimand types and fixtures.
- **BD-039** (fpl-bd-039-lrq):
  - Every closed form and numeric golden was verified: 0.2336949773; Winkler 0.80 and 10.0; Brier 0.7225; log 1.897.
  - Added the §10.5 example 10-A CRPS goldens and the AM-43 audit goldens.
  - Fixed a wrong script path: `e12_crps_quantile.py` is under R5-sims/P2.
  - D-21, D-24, OPEN-GYM-STAT-1 and GATE-GYM-STATREV-01 stay frozen.
  - The revalidator is now BD-276, not BD-042.
- **BD-040** (fpl-bd-040-k1z):
  - NL-1…NL-23, one predicate each.
  - The PO-CORE-03 coverage goldens.
  - Refusals 202, 206, 207 and 346.
  - Per-rule denominators.
  - The revalidator is now BD-276.
- **BD-041** (fpl-bd-041-4ep):
  - FMT-ORACLE-1 and the 12 §51.4 oracle classes.
  - The runner result is split from the `gtr_` authority fields.
  - The RM26-6 eligible/retained counts (196/156 and 195/155) and KA-RB-01's ≤ 1×10⁻⁹ pp tolerance.
  - `expected.src = oracle:<id>` for BD-042.
- **BD-042** (fpl-bd-042-c2s): rewritten as the exact rule-9 contract, `fpline.testlog/1`.
  - The 24-key record table with its null rules: the §57.2 minimum plus `schema`, `seq`, `stage`, `inputs_digest`,
    `cmp`, `decision`, `reason`, `exec`, `vt_ns` and `crash_pack`.
  - Typed values: no JSON numbers for quantities (covering i128, FMT-QTY-1, f64 bits and typed infinities); NaN and
    −0.0 are invalid.
  - `expected.src`, which can never be the candidate.
  - The `exec` record, with §44.2's five outcome classes and stand-in-binary detection.
  - The `run.start` manifest: commit, stack lock, registry, fixtures, binaries, determinism lane, build profile,
    harness digest, and the OPEN-001 runner record.
  - The batch-step rule.
  - Lane-aware redaction and secret/canary scanning; sealed seeds are logged only as commitments.
  - The trace digest and the first-divergence diff.
  - CAS storage, validated when a `gtr_` cites the log.
  - Validator rules V-01…V-22.
  - The crash pack, the dev-only `testlog` tool, and the GATE-COUP-03 reject/append/replay protocol fixture.
  - Concrete tests: 24 per-key removal tests, one golden per rule, trace-identity and encoding properties, and a fixture
    binary covering all five outcome classes.
  - The six-log revalidation moved to BD-276, which BD-042 names.
  - Why: the enriched body listed the fields but left types, null rules, ordering, digests, the binary record and the
    validator open, and it contained sentences that could not be implemented.
- **BD-043** (fpl-bd-043-odk):
  - The 12 D-11 classes, with their control mapping.
  - The (0.8×12−8)/4 = 40% loophole.
  - The library entry format and digest.
  - The `FaultLibrary` implementation for BD-042's V-10.
  - Trial logging aligned with BD-042's `fault` member and batch-step rule.
  - The §51.6 extensions.
- **BD-044** (fpl-bd-044-osi):
  - The full §44.3 row schema, the five classes and the closed vocabulary.
  - MCP clusters (≤ 7 tools; 309), and the typed action object.
  - The full §44.4 key grammar: world kinds, families, scopes and the 7 tcoord forms.
  - A pure admission table with codes by number and name: 305, 560, 561 and `already_prepared`.
  - The real-binary replay moved to BD-281.
- **BD-045** (fpl-bd-045-q8j):
  - The full FMT-ENV-1 envelope, the exit table, and the refusal object and its rendering.
  - The binary-outcome interface:
    - exactly one terminal envelope;
    - exit 1 is never designed, and a panic exits 101;
    - five outcome classes, mapped to BD-042's `exec.outcome`.
  - KA-SUB-18 (M1) stated as the client contract.
  - The SLO-SUB-06 measurement moved to BD-282.
- **BD-046** (fpl-bd-046-k82):
  - Session binding, the durable key table, and the authorize → dedup → admit order.
  - The harvester is the only process with outbound HTTP.
  - Supervision: 5 restarts in 60 s, then 542 at exit 4.
  - All 13 doctor checks, the F2 classes, and repair prepare/run (561, 309).
  - The SLO-SUB-08 measurement moved to BD-282.
- **BD-047** (fpl-bd-047-rdx):
  - Plan and runtime prefixes, aliases and tombstones (243 → 221), and offline resolution.
  - The open.toml fields.
  - GATE-OPEN-01's five fields.
  - `open resolve`: class record, odr, 305, 309 and 306.
  - The §54.5 rules, and goldens for OPEN-001, 006, 008, 009 and 010.
- **BD-048** (fpl-bd-048-qc4):
  - QuestionCard fields, the 11 reader codes, and the CI compile rejections.
  - The seven execution steps, stopping at the first prepare or record.
  - Bare-`fpline` triage for M0 to M2.
  - Makes explicit that GATE-QST-01's producer is BD-096, not this bead.
- **BD-049** (fpl-bd-049-aun):
  - Defines SourceCard, AccessTerms and the grant model.
  - Predicates 240, 340, 341, 342, 343, 344 and 347.
  - Exact 90-day validity.
  - A link-check plan and the 24 h alert rule. The live weekly run moved to BD-050 (see defects).
- **BD-050** (fpl-bd-050-laj):
  - Defines HarvestPlan, HarvestRun, RawObject and ProvenanceRecord.
  - Admission at plan, dispatch, redirect, retry, manual and CAS, with an epoch fence.
  - The governor table.
  - The six-step BD-232 handoff.
  - AC 1–4 kept; AC 5 (the weekly link-check stage) and AC 6 (verb refusals) added.
- **BD-232** (fpl-bd-232-ze8):
  - The exact allow-list table, per-host terms readings and hard caps.
  - A hash-chained `fpline.capturelog/1` request log, which BD-050 verifies.
  - Fence, drain and freeze.
  - No BD-042 edge, so it keeps its week-1 start.
- **BD-051** (fpl-bd-051-d7l):
  - Defines vintage, policy, amendment edge, SchemaFingerprint and stale.
  - Quarantine, and the operational vs historical reads.
  - Refusals 207, 208, 221, 241, 242, 245, 246 and 247.
  - KA-DATA-04 now runs against BD-284's frozen pair.
  - AC 5 added (the failure response).
- **BD-052** (fpl-bd-052-oai):
  - KA-DATA-03 inlined (650 = 156+257+232+2+2+1).
  - The gap model and the BD-232 cursor handoff.
  - SLO-RB-01's feed-side share.
- **BD-053** (fpl-bd-053-tyr):
  - The XBRL and DBF eras.
  - The DBF 286 row 110 and concept known answers.
  - Typed-axis and nil semantics, and the taxonomy-package-set rule.
  - Typed bounded errors, and fuzz targets per parser.
- **BD-054** (fpl-bd-054-bnq):
  - Defines PUDL; the pinned release (the nightly-zip swap, §47.7).
  - A staging record and an exact-key equivalence check; staged rows are never minted as `ff_`.
  - The F71 [HYP] counts kept verbatim.
- **BD-055** (fpl-bd-055-v6n):
  - Per-page rules for Page 700 and pp.110, 114, 313, 508, 518 and 520.
  - The four states: absent, blank, nil and zero.
  - KA-RB-04's grain and the 508/508, 491/508 and 512/537 tallies.
  - Fixtures now come from BD-285.
  - MOR C089 kept, since it is valid (Appendix I.5).
- **BD-056** (fpl-bd-056-4a2):
  - The dataset inventory.
  - The OPEN-DATA-KEY default (needed_by 2027-05-28; blocks: none).
  - Per-dataset ranked repairs.
  - Key custody (OS keyring; INV-SUB-33; BD-042 V-14).
  - Form 552 stays out of acceptance (enrichment proposal 2).
- **BD-057** (fpl-bd-057-r63):
  - The forecast forms (§50.7).
  - D-14's Form 2 fourth-quarter-context option, which had been missing.
  - Cut semantics (INV-CORE-19, INV-DATA-09).
  - Refusals 221, 208, 207, 103 and 608.

Every bead now has its own `tests/e2e/` script written against `fpline.testlog/1`, in place of the shared boilerplate
paragraph. Nothing was dropped. Fork A token-diffed its old and new bodies; the only token that disappeared was the
wrong §19.7 cite.

## 2. Beads created (6; BD-277, 278, 279, 280, 286 and 287 unused)

All six have priority 0. Labels are milestone, WP, lane and polish-pr1.

| Plan id | br id | Type | Labels | Serves | What |
|---|---|---|---|---|---|
| BD-276 | fpl-bd-276-wjxq | test | m0, wp-30 | BD-042, BD-107 | [e2e] Rule-9 log qualification of the six early logs, plus a sweep of close-evidence logs upstream of it |
| BD-281 | fpl-bd-281-o15x | test | m0, wp-04 | BD-044, BD-046, BD-047 | M0 keyed-write admission matrix on the real binaries |
| BD-282 | fpl-bd-282-zh3s | test | m0, wp-04 | BD-045, BD-046 | SLO-SUB-06 and SLO-SUB-08 on the pinned reference runner (kind F) |
| BD-283 | fpl-bd-283-4ikn | task | m0, wp-05 | BD-050 | GATE-DATA-03 fixture hosts and 30-day replay corpus |
| BD-284 | fpl-bd-284-cqvv | task | m0, wp-05 | BD-051 | KA-DATA-04 oracle freeze (Northwest C000640, before and after 2026-08-20) |
| BD-285 | fpl-bd-285-3cpm | task | m0, wp-07 | BD-055 | Hand-checked FilingFact oracle set |

## 3. Edges added (37)

- **BD-276 (8):** → BD-042, BD-010, BD-021, BD-030, BD-031, BD-039, BD-040, BD-097.
- **Lead worker (5):**
  - BD-107 → BD-276;
  - BD-042 → BD-037 (lane type for redaction);
  - BD-042 → BD-020 (FMT-ENV-1 parser);
  - BD-097 → BD-042 (gate records cite and validate log digests);
  - BD-043 → BD-042 (fault records; the `FaultLibrary` trait).
- **Fork A (2):** BD-033 → BD-015 (Money); BD-034 → BD-037 (session-taint label type).
- **Fork B (1):** BD-038 → BD-026 (the CELL-FCST context and anchors).
- **Fork C (10):**
  - BD-046 → BD-034;
  - BD-047 → BD-046;
  - BD-048 → BD-046;
  - BD-281 → BD-042, BD-046, BD-047;
  - BD-282 → BD-042, BD-045, BD-046, BD-097.
- **Fork D (6):**
  - BD-050 → BD-283;
  - BD-283 → BD-041, BD-232;
  - BD-284 → BD-041, BD-050;
  - BD-051 → BD-284.
- **Fork E (5):**
  - BD-052 → BD-042;
  - BD-057 → BD-051;
  - BD-285 → BD-041, BD-050;
  - BD-055 → BD-285.

Depth changes:
- BD-047 and BD-048: 12 → 13.
- BD-051: 14 → 15.
- BD-030: 15 → 16.
- No change to BD-102 (20), BD-107 (22) or the longest chain (44).

## 4. Proposals for the lead

1. **BD-107** (fpl-bd-107-tuvw) must name BD-276 (fpl-bd-276-wjxq). The checker's X rule fails on BD-107 until it
   does. GATE-DLV-00 should cite BD-276's qualification log as the rule-9 witness.
2. **BD-097** (fpl-bd-097-en2) should state three things:
   - `gate register` writes no `gtr_` citing a log that fails BD-042's validator;
   - each `gtr_` carries `log_digest` and `trace_digest`;
   - `gate check` reports such a stage as missing with `log_invalid:<V-id>`.
3. **Amend §57.3's BD-042 row and §57.7 rule 9** to place the six early logs' revalidation in BD-276. Also state the
   general rule: a close-evidence log written before BD-042 is validated before acceptance (BD-276's sweep) or when
   cited.
   - Alternative (forks A and B): make BD-039 and BD-040, and any other early test bead, depend on BD-042 directly.
     There is no cycle risk.
4. **Register `fpline.testlog/1` as a durable format** (for example FMT-TESTLOG-1 in §39's FMT table) with N and N−1
   readers. Gate records cite logs for their lifetime.
5. **Allocate a refusal code** for "evidence log invalid" at `gate register`, or rule that exit 8 with the validator
   report is enough. §7.6 has none, and Coupon has no reserved block (OPEN-020).
6. **Proposed edges not added**, because each lengthens the longest chain or needs another batch's body to name it:
   - BD-055 → BD-051: BD-055 honours BD-051's quarantine and vintage contract. It would make the longest chain 45.
   - BD-045 → BD-019: the wording lint for `--human` and robot-docs. It would make the chain 45 and BD-107 23.
   - BD-099 → BD-043: §51.6 puts the Survey-provenance mutation library at M0. BD-099's body must name BD-043.
   - BD-107 or BD-102 → BD-281: so INV-SUB-29's M0 evidence feeds a gate.
   - BD-107 → BD-282, or a cite from the WP-04 M0 record: so the SLO evidence is consumed.
7. **The other KA-DATA producers are task beads**: BD-063, BD-058 and BD-051, as well as BD-052. Their `gtr_` evidence
   needs BD-042 and BD-097 at CI time. Only BD-052 → BD-042 was added; decide whether the rest get the edge.
8. **The M1 Prover-close mutation library** (GATE-CLOSE-01, GATE-MEAS-03; §51.6, §51.11) has no clear owning bead.
   BD-143 is the likely home.
9. **Ratify the GATE-DATA-01 producer split** in gates.toml and §55.3: the catalogue stage is BD-049, and the weekly
   link-check stage is BD-050.
10. **BD-051 → BD-284** adds one level to BD-051 and BD-030. Keep it, or move KA-DATA-04's real-pair leg into a separate
    [KA] test bead downstream of both.
11. **Form 552** (data.ferc.gov datasets 0/1) has no owner. Either add it to BD-056 as an optional dataset, or create an
    optional M2+ bead. Keep the keyless default (342) and the D-12 firewall either way. BD-049 keeps the source cards.
12. **Decide the SLO percentile and sample count** for SLO-SUB-06 and SLO-SUB-08. BD-282 applies the every-call
    reading.
13. **Housekeeping:**
    - BD-326's title says "under OPEN-EBB-HARVEST", but ebb.ioc is a separate snapshot source (§47.8, §47.9, D-13).
      Suggest a retitle.
    - BD-011's SBOM should list the external curl that BD-232 runs.
    - Confirm that GATE-SEC-01 checks that the production BuildProfile has no trust hook for BD-283's test CA.
14. **Stage-B CLI replays:** register `verbs.toml` examples so BD-102 replays BD-032 to BD-037's library-level
    scenarios on the real binary, once BD-044, BD-045 and BD-092 ship the verbs.

## 5. [DESIGN, proposed at polish PR1] items

Each item is marked in its bead body.

- **BD-042:**
  - the schema id, the ten extra keys and the typed-value encoding;
  - `expected.src`;
  - the bracketing records and the batch-step rule;
  - the trace-digest definition, validator rules V-01…V-22 and the report;
  - canary tokens;
  - the narrow `testlog` feature and the `FaultLibrary` trait;
  - the dev-only `testlog` tool and its exits;
  - the protocol fixture layout.
- **BD-276:** the whole bead (the staging, rerun-not-edit, `cite_check`, and the closure sweep).
- **BD-032 to BD-037:**
  - library-level e2e scripts at stage A;
  - tolerance rows: a psi→kPa PIT abs 1e-14 row, a separate nonlinear-map PIT row (the e03 log case reaches 3.5e-14),
    and an MC coverage row;
  - BD-036's extra row fields `owner`, `cause` and `status`;
  - the BD-037 guard signature and BD-034's `session_taint`.
- **BD-038:**
  - a sans-I/O receipt path, with transport through `fplined --role harvester`;
  - a second pinned receipt authority;
  - a nonce RNG that may be seeded only in the lab profile.
- **BD-039:** a `score.closed_form` abs 1e-12 tolerance row.
- **BD-040:** a rule with zero applicable DAGs fails the run.
- **BD-041:** a non-CI principal calling `gate register` outside the gym gets 306. The plan names only 305, for the
  gym.
- **BD-043:**
  - the library entry format and digest composition;
  - a toy-spine e2e fixture.
- **BD-044:**
  - `admit()` is pure, in BD-044; the durable table is in BD-046;
  - a missing `--key` is a usage refusal at exit 2.
- **BD-045:**
  - a `--timings` flag;
  - the SLO measurement moved to BD-282.
- **BD-046:** doctor exits 0 with failed checks, and refuses only when it cannot run.
- **BD-047:**
  - the odr key form;
  - with the daemon down, plan ids come from the Public snapshot.
- **BD-048:**
  - M0 triage takes the first three eligible cards in registry order;
  - `question list --coverage`.
- **BD-281 and BD-282:** both beads, including the matrix, N = 1,000 and N = 100, and the every-call reading.
- **BD-049:**
  - exact 90-day validity;
  - `xtask check-sources`;
  - the link-check stage moved to BD-050.
- **BD-050:**
  - the admission epoch fence;
  - `bootstrap_import`;
  - the handoff ordering.
- **BD-232:**
  - a pinned external curl for TLS;
  - curl flags `--max-redirs 0` and `Accept-Encoding: identity`;
  - `fpline.capturelog/1`;
  - per-host daily caps and a jitter seed;
  - the closing rule.
- **BD-283, BD-284 and BD-285:** the whole beads.
- **BD-052 to BD-057:**
  - the snapshot-overlap gap model;
  - a pinned taxonomy-package set, with `UnknownTaxonomy` → 242;
  - `#![forbid(unsafe_code)]`;
  - PUDL staging rules;
  - the four absent/blank/nil/zero states;
  - per-dataset ranked repairs;
  - a key-stripped URL template;
  - a quarterly manifest digest.

## 6. Plan defects (the plan was not edited)

1. **§57.3 (BD-042 row) and §57.7 rule 9.** BD-042's acceptance needs logs from six beads that are neither upstream
   nor downstream of it. BD-030 depends on BD-051, BD-058 and BD-063. As written, BD-042 closes only after BD-030's
   chain, and all 59 rule-9 dependents wait with it. BD-276 resolves this.
2. **§57.2 vs INV-SUB-33 (§45.8) and §51.9.** §57.2 requires `seed` in every record. INV-SUB-33 says no seed exists in
   the repository, the authority log or any envelope, and §51.9 keeps sealed seeds inside `fpline-scored`. The plan
   should say that lab and generator seeds are logged in clear and sealed seeds only as commitments, as BD-042 now does.
3. **§57.2 vs §51.5: two field lists for the same logs.** §51.5 adds command, anchor before and after, exit code,
   certificate digests and the crash pack. BD-042 unifies the two lists.
4. **§7.6 has no code for an invalid evidence log** at `gate register`. Also, the 5xx exit header ("4 for 506, 540,
   541") omits 542 and 543, which their own rows give exit 4.
5. **§57.6.** "Check after conversion" step 2 says 260 issues and 745 edges; the same section's facts say 263 and 754.
6. **§57.1 "Ids".** It says "BD-001 to BD-260 are used here … next free id onward (BD-261)", while BD-244 to BD-263 are
   the program lane.
7. **§42.5's layout lacks `tests/e2e/`**, which §51.5 requires.
8. **§57.3's BD-036 row** names the refusal row `{code, what, fix}`. §44.2's schema is {code, family, exit, title, why,
   disposition, fix, retryable, docs}. The old BD-036 5xx split also contradicted OPEN-CORE-15's closure.
9. **§57.3's BD-033 row** says "a derived LegalFact's finality is the meet of its inputs'". §8.4/§8.7 (D-07,
   INV-CORE-15) make a calculation on LegalFacts a Claim with separate facets. The bead follows §8.4/§8.7.
10. **§57.3's BD-045 row** closes on SLO-SUB-06, which needs BD-046's warm `fplined` (downstream of BD-045) and BD-097's
    host manifest (not upstream). The SLOs also have no percentile or sample count. BD-282 resolves the sequencing.
11. **§57.3's BD-044 row** names real-binary replay outcomes that cannot run upstream of the binaries. BD-281 resolves
    this.
12. **KILL-MCP's fallback** is "hand-written stdio JSON-RPC" in §52.3 but "generated" in §44.5.
13. **WorldId's crate:** the crate row says fpline-authz, while L-1 and §42.3 say fpline-core.
14. **§57.3 BD-049 / §52.3 GATE-DATA-01 vs §47.3.** BD-049's live weekly link check needs BD-050's governed network
    path, and BD-050 depends on BD-049. It would deadlock. Resolved by the producer split (proposal 9).
15. **§42.3 vs §57.3 BD-232 / §56.4.** `xtask` is std-only and cannot do TLS, but every BD-232 source is HTTPS.
16. **§57.7 rules 3 and 9.** Logs from beads not downstream of BD-042 (such as BD-232 and BD-049 to BD-051) are
    validated by nobody at close. BD-276's sweep covers its upstream closure; the plan should state the rule.
17. **§52.3 KA-DATA-04 / §57.3 BD-051.** No bead froze the KA-DATA-04 oracle, and BD-041 was outside BD-051's closure,
    contrary to §0.2 item 3 and §51.3. BD-284 fixes this.
18. **§57.3 BD-050's notes** list BD-067 among the week-1 harvesters, but BD-067 is the posture request and depends only
    on BD-049.
19. **Form 552 is orphaned.** §46.3 lists data.ferc.gov datasets 0/1 (Form 552) with their own row, and no §57 bead owns
    them.
20. **§46.3's data.ferc.gov numbering.** "42–46 Form 1" overlaps dataset 45, which is Form 6 Page 700 per §28.6 and
    KA-RB-05.
21. **SLO-RB-01** (§19.8, §9 WatchRule) is measured from XBRL on data.ferc.gov. That source is keyed, refused under
    OPEN-DATA-KEY's default, and has no Form 2 datasets. §47.9 uses eCollection instead.
22. **BD-053's "2025-01-01 entry point".** KA-RB-04 pins the 2025-04-01 p.520 linkbase, and §28.6 cites 2026-04-01.
    The 2021–2025 instances span several taxonomy versions.
23. **Minor citations.**
    - §47.7 cites "MOR P04 C5, C093" for the PUDL nightly-zip swap, but C093 is about backfill.
    - §57.3's BD-038 row says a registration with no external receipt is "refused" without naming a code. §10.4 implies
      608.

## 7. Verdict

**material.** The changes are structural and correctness changes:
- BD-042 is rewritten as an exact contract;
- six beads were created, and 37 edges added;
- the 7xx and 5xx sub-ranges in BD-036 are corrected;
- missing plan content is restored (D-14's Q4 option in BD-057, the M2 timing of GATE-CORE-17 in BD-038, and the
  goldens in BD-039);
- bodies with self-contradictory or deadlocking acceptances (BD-042, BD-044, BD-045, BD-049) are restaged.
