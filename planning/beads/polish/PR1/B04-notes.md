# PR1 · B04 polish notes

Batch B04: the 31 beads BD-083..BD-108, BD-236, BD-238, BD-239, BD-240 and BD-243. The work was split into six groups:
G0 (the coordinator: BD-107, BD-108, BD-236, BD-240, BD-243), G1 (WP-12, BD-083..087), G2 (WP-15/16/17/13,
BD-088..092), G3 (forecasts and gates, BD-093..097), G4 (WP-30 tests, BD-098..103) and G5 (BD-104..106, BD-238,
BD-239). Polished bodies are in `planning/beads/polish/PR1/B04/<plan-id>.md`; each was applied with
`br update --description-file … --acceptance-criteria … --notes … --lock-timeout 60000`.

**Final checks (live tracker):**
- `python3 planning/tools/beads_check.py` on the 31 batch beads plus the 6 created beads: 37/37 clean, no failure in
  any check (S, W, T, F, X, R), 0 nodes in cycles. This includes the earlier `BD-107 | X upstream not named BD-276`.
- Firewall, recomputed from `.beads/issues.jsonl` after every B04 edge (excluding the root, rule-9 edges included):
  BD-107's closure is 115 beads and BD-240's is 85. Neither contains a forbidden bead (WP-06 EBB, BD-056, WP-18,
  BD-090, BD-142, WP-28, BD-067, BD-170, M1+, frankensim; for BD-240 also Ledger, shadow-executor, gym and WP-17).
  BD-090 and BD-303 are in neither closure.
- No edge removed; no status, priority, label or title changed on a batch bead; nothing deleted.
- Every Tests section in the batch writes its logs to BD-042's exact `fpline.testlog/1` contract: 24 keys,
  `run.start`/`run.end`, typed `expected` with an `oracle:`/`fixture:`/`gate_row:`/`spec:` source, `tolerance_id`
  rows, `exec` real-binary records, CAS storage and `testlog validate` V-01..V-22 before any `gtr_` cites
  `log_digest`. The early-log revalidation reference now points to BD-276 (coordinator course correction).

**Counts:** 31 beads changed, 6 beads created, 64 edges added.

## 1. Per-bead changes

### Enrichment proposal disposition (P-01..P-24)

| Proposal | Bead | Disposition |
|---|---|---|
| P-01 | BD-082 → BD-083 | Already present (added in PR1 from BD-082's batch); G1 verified, nothing added |
| P-02, P-03 | BD-083 | Applied (captions to confirm against the pinned linkbase, explicit key sets, decomposition table, `FIX-KA-RB-04-keys`) |
| P-04 | BD-084 | Applied; the stage is now checked against BD-300's independent roster. The `pass` class goes to the lead for ratification |
| P-05 | BD-085 | Applied (construction cards, fewer-than-three rule, inclusive endpoints) |
| P-06 | BD-086 | Applied (12 cards frozen and reviewed before the first comparison) |
| P-07 | BD-087 | Applied as a `dec_` of kind `sys_slot` keyed by `SYS-` (no new prefix) |
| P-08 | BD-088 | BD-302 created and edge BD-088 → BD-302 |
| P-09 | BD-088 | Applied ((a) contract source selection, (c) M0 read paths) |
| P-10 | BD-088 / BD-056 | Recorded as a plan defect (Form 549B key status) |
| P-11 | BD-089 | Applied in full (tie rule, closed `rbs_`, one ceiling function, `ceiling_fn` digest) |
| P-12 | BD-092 | D3 edges BD-092 → BD-038, BD-089, BD-081, BD-085; full work order |
| P-13 | BD-094 | Applied (frozen comparator recipe per card) |
| P-14, P-15 | BD-095 | Applied (per-target cutoffs, using the stricter PPI-FG date; XPress specs gated on review) |
| P-16 | BD-096 | Applied (card table; Q-RATES-05..07 proposed) |
| P-17 | BD-099 | D4 edges BD-099 → BD-063, BD-065 (plus BD-061, BD-062, BD-064, BD-043) |
| P-18 | BD-097 / BD-238 | D1: INT-AS-001 admission rows; per-profile typed witnesses |
| P-19 | BD-103 / BD-238 / BD-240 | D2: fifth GATE-SEC-01 check; edges BD-103 → BD-238 and BD-100 → BD-238 |
| P-20 | BD-106 | Applied (`croot`, edge roles, impact matrix, trimmed vs excluded) |
| P-21 | BD-108 / BD-236 | BD-310 created (stop path); edge BD-108 → BD-310 |
| P-22 | BD-240 / BD-107 | Applied (separate `attends()` and `publishable()`) |
| P-23 | BD-243 | Applied (`fpline.specbundle/1` manifest, assembly receipt route) |
| P-24 | BD-107 / BD-240 | Count convention stated in both beads; recorded as a plan defect |

### G0 (coordinator): BD-107, BD-108, BD-236, BD-240, BD-243 and BD-310

- **BD-236** (fpl-bd-236-e76h): rewritten as a self-contained work order. GATE-RB-01 now declares nine typed children (A-10), each with its producer, class and threshold row. Two of them are new, `spine.provenance` (GATE-DATA-02, BD-099) and `spine.replay` (GATE-STORE-01 stage k, BD-100), which make "the Trench filing spine" checkable. KA-RB-01R and KA-RB-GAS are attendance-only `record` children. Also added: the C-04 "M0-ingested inputs" eligibility check; the pass, fail and incomplete rules; §51.10 recursive eligibility; the record fields; the refusals 305, 306, 560 and 561; the typed `stop_request` with a KA-RB-01 fix-cycle ordinal (P-21); named unit, property, golden, negative and e2e tests; and `fpline.testlog/1` logging. No producer edges, by design.
- **BD-108** (fpl-bd-108-k320): it now keeps the continue decision and integrates BD-310's stop path, which was split out (P-21). Added: the lead's four-step review, the `continue` `dec_` fields, commit-time revalidation (561), the open-stop refusal, replay of the whole decision history, the BD-184 contract, named tests and testlog logging. It cites the BD-117 and BD-119 retry route.
- **BD-240** (fpl-bd-240-tse3): added a capability roster, which is [DESIGN, proposed at polish PR1]: seven capabilities, a common witness set and per-capability witnesses, with KA-RB-01R and KA-RB-GAS statuses always published. Per P-22, it has separate `attends()` (class `record`) and `publishable()` predicates and the M0 `permitted_outcomes`. Also added: the list of invalidating changes; the mechanical closure check with its stated count convention; the C-20 fixtures A (failed KA-FA-01 plus a missing GATE-RESTORE-01) and B (mutated index source and mutated ceiling formula) on isolated copies; the public rendition under OPEN-NAMING-PUBLIC; named tests; testlog logging; and the GATE-SEC-01 per-profile inventory routed through BD-103 to BD-238 (P-19).
- **BD-243** (fpl-bd-243-2u82): added the full §0.8 digests and precedence order, and the five bundle contents, with the 15 Appendix G.1 owner rows enumerated. Also added: the `fpline.specbundle/1` manifest schema (P-23), a deterministic archive and `xtask spec-bundle verify` (offline sandbox). The three seeded regressions are written out with their owning-object predicates (AM-50, LAW-HYD-FRICTION, BuildProfile). Further additions: the reproduction sweep; the assembly receipt route before CELL-GATE, then a `gtr_` import keeping its original date; a rerun when BD-245 ships; BD-372 as a downstream consumer; named tests; testlog logging.
- **BD-107** (fpl-bd-107-tuvw), the GATE-DLV-00 epic, written last. Changes:
  - The full §55.3 M0 roster table (stage, producer, class, pass rule), 30 rows, with the TARGET values inlined: KA-RB-01..04, GATE-RB-04, BoundaryCoverage minima, GATE-STORE-01 `k`/`f` per profile, INT-AS-001 admission rows (D1), GATE-SEC-01's fifth check (D2) and the rest.
  - The `record`-class rows are explicit: KA-RB-01R, KA-RB-GAS, GATE-TRF-01, the cohort probe, the ceiling nowcast and GATE-RB-05.
  - **Correction:** the enriched body required GATE-TRENCH-LAB-01 at M0. That gate is M1 (BD-109, fpl-bd-109-4qe); BD-031 is only the M0 rehearsal.
  - GATE-OPEN-01's pass rule now has all its fields: owner, default, `needed_by`, and `blocks` or `blocks: none`.
  - KA-FA-01/02/04 (BD-090) are optional and outside the closure. GATE-SPEC-02 (BD-243) is not an M0 row.
  - Evaluation rules follow §51.10 eligibility, with `log_invalid:<V-id>` for a log that fails BD-042's validator.
  - The firewall list (WP-06, BD-056, WP-18/BD-090/BD-142, WP-28, BD-067, BD-170, M1+, frankensim) and the P-24 count convention.
  - Every direct upstream is named by plan id and br id, with what it provides. This includes **BD-276** (fpl-bd-276-wjxq), the rule-9 revalidation of the six early logs, whose qualification log GATE-DLV-00 cites (the coordinator's request), plus the 27 producers reached transitively. Among them are this batch's BD-300, BD-302, BD-304 and BD-308; BD-308 is named under GATE-RESTORE-01 at G5's request.
  - BD-104 and BD-106's proposed stage keys are cited.
  - BD-310 owns stop/resume and BD-108 owns continue.
  - Named unit, property, golden (`FIX-DLV00-M0`), negative and e2e (`tests/e2e/gate_dlv00.sh`) tests, with testlog logging.
  - The acceptance-criteria field carries the full roster.
- **BD-236** (follow-up after G3): the crate placement was aligned with BD-097's correction. The GATE-RB-01 predicate is a pure function in `fpline-ratebase`, evaluated by `fpline-registry`'s `gate check`, with no link to `fpline-coupon` (INV-COUP-01).

### G1: BD-083..BD-087 and BD-300 (WP-12)

- **BD-083** (fpl-bd-083-rrh), KA-RB-04 census. P-01 checked: the BD-082 → BD-083 edge was already there, so nothing was added. P-03 resolved: explicit key sets, a decomposition table (it reports, it does not fail) and the regression fixture `FIX-KA-RB-04-keys`. Added: the §48.8 per-year receipts − deliveries = LAUF counts; a note that ~37% of LAUF values are negative (ΔE-B5-3), so negative is not an error; the NL-15 wording; the GATE-RB-04 control map with `caught_by`; and a "who writes what" section (library entry `fpline_ratebase::census::run_ka_rb_04`, the `xtask ka run KA-RB-04` runner; BD-018 compiles the row, BD-092 wraps the verb, BD-097 registers the `gtr_`). The scale-fault negative was corrected: a ×1000 on one line is caught; a whole-record rescale is caught by BD-055's scale validation. New unit tests. BD-300 and BD-314 are named.
- **BD-084** (fpl-bd-084-94j), cross-schedule screen and KA-MEAS-05 M0 stage. P-04 kept. The stage is no longer self-referential: its exception set must `set_eq` BD-300's independent roster. Comparison C now calls BD-059's D-14 matching (new edge) and has an explicit discrepancy rule: ratio ≤ 1 is coverage; ratio > 1 + ε̄ is classified as `explained` (registered cause) or `issuer_discrepancy`; a rejected window is `refused`. The library entry plus the `xtask ka run KA-MEAS-05 --stage m0` stage command remove the e2e's use of BD-092/BD-097 verbs. The p.518 peak-day anomaly and negative LAUF are marked out of scope. New negatives: 181, 103, 104, 242 and 107.
- **BD-085** (fpl-bd-085-7kg), ROR interval. P-05 kept. Construction cards now declare: the Part 201 accounts; pp.110–117; the `TaxAllowanceRegime` for each C5 variant; C3's Form 501-G rows (Order No. 849); and a refusal of 270 `concept_not_extracted` instead of a plug. Added a rule for fewer than three constructions (270 or `undecidable`; a rank request gives 271 `interval_unavailable`). Median endpoints are inclusive and an even population uses the exact midpoint. Library entry. New tests for C5, endpoints and concept gaps.
- **BD-086** (fpl-bd-086-pqn), KA-RB-GAS replay. P-06 kept. All 12 cards are frozen and reviewed by a non-author before the first comparison, and the log shows the freeze step before any compare; this guards against fitting a card to its target. Listed the §51.10 run-result fields and `prerequisite_witnesses`, the library entry and the `xtask ka run KA-RB-GAS --stage replay` command, and a G-FA-8 guard against comparing with BD-085's `ReturnOnRateBase`. BD-106 is named downstream.
- **BD-087** (fpl-bd-087-lx3), SYS slots. P-07 resolved: a `dec_` record (kind `sys_slot`) keyed by `SYS-`, both already in §0.3, so no new prefix. The M0 writer is a CI-principal `xtask slots record` step (§44.3 has no M0 slot write verb); BD-123's `survey roster register` reuses the same guard at M1. SYS-HYD-1 is now `designated`. This corrects the enrichment claim that M0 reads the class-6 manifest; those manifests are M3. Also written: the GATE-DATA-08 fallback on the slot side; the evidence guard for the liquids slots (KA-RB-03 and KA-RB-02); and refusal of a GasLib case that has no OPEN-017 `odr_`. New edges.

### G2: BD-088..BD-092 and BD-302, BD-303

- **BD-088 (fpl-bd-088-5fg).**
  - Restructured to the ten sections.
  - Effective dates now come from the §19.6 chronology resolver: route `order | oil_notice_342_3a | withheld` plus
    `index_year_start`. Epping stays at 1 August (IS25-634).
  - The settlement path reads BD-302's manifest, with the §19.6 `Settled(moratorium)` LegalFact mapping, a
    `none_found` coverage row and the NBPL 2019 control (2024-07-01).
  - Added the contract source-selection rule with the D-39 starter fields (P-09a). Kept the M0 read paths (P-09c).
  - `FIX-PEV-M0` is now reviewer-authored.
  - Expanded the unit, metamorphic, refusal (151/222/108/208/221 with names) and e2e tests, with fault classes.
  - Recorded the P-10 and eLibrary-start plan defects in Risks.
- **BD-089 (fpl-bd-089-cyw).** Proposal P-11 is applied in full:
  - The tie rule `ceiling.nearest_hundredth_cent@1` flags `rounding_tie` with both candidates, aligned with BD-079.
  - The `rbs_` schema is closed with the §19.8.2 key fields. Its only M0 instances are fixture rows (BD-081 Keystone,
    BD-062 index rows).
  - There is one ceiling function, and BD-079's arithmetic moves behind it with a golden byte-diff (INV-RB-06).
  - `ceiling_fn{rules_version, rounding_id, fn_digest}` lets the GATE-RB-05 ceiling-formula mutation be detected.
  - BD-092 is now a direct consumer (D3). Added BD-139 and BD-240 as downstream.
  - Added the tests and the ordering-inversion risk.
- **BD-090 (fpl-bd-090-iwe).**
  - Added the upstream BD-303. Oracles are read by digest and never authored here.
  - Crate placement is resolved as a DESIGN item (an optional early `fpline-books` slice; `fpline-fa-bridge` keeps
    formats as its only M0 edge; KA driver links are test-only).
  - Added the closure rule to the header and acceptance (firewall check at close).
  - Added tests: S = W, ready-for-service stop, cessation-window 517, prospective rate change, `gen` supersession,
    scale-invariance metamorphics. The e2e now has fault classes.
  - Refusal names added: 511, 560, 517, 182.
- **BD-091 (fpl-bd-091-cig).**
  - Added the GATE-TRF-01 reported role (§55.3: BD-074 owns the record; BD-091 supplies the lines and the guard).
  - Concept map path `registries/ferc_xbrl_concepts/<taxonomy_version>.toml`, shared with BD-055's ingest entries.
  - Added `fsp_` and `edc_` (§28.8) and G-FILE-2 (wall, plus 346 on a public audience).
  - The §28.10 guard matrix now covers each prerequisite separately pending and failed, including a failed renderer
    after the row oracle passes.
  - BD-264 is named as the corpus author, reached through BD-019. BD-327 is a new M1 downstream.
  - Full refusal names (795–798, 107, 307, 346). Expanded the e2e.
- **BD-092 (fpl-bd-092-ypt).** Codex-written; expanded to a self-contained work order:
  - a verb table with class, effect, modes, handler bead and a per-verb refusal set;
  - a registry-driven KA id argument (M0: KA-RB-01..04; KA-RB-01R and KA-RB-GAS add rows);
  - M0 internal packets, with 272 except on BD-081's Keystone fixture;
  - keys and replay (`already_prepared`, 560, 561, the `check` twin);
  - the typed FMT-ENV-1 action object;
  - MCP cluster assignment (≤ 7 tools);
  - a `forecast resolve` row staged at M1;
  - D3 edges;
  - full tests.

### G3: BD-093..BD-097 and BD-304

- BD-093: expanded to a full work order. Added the crate placement (card type in fpline-forecast, cohort and validator in fpline-ratebase), the card field list, a `shape` field beside `ResolutionSource.form = nowcast`, a versioned cohort rule, validator rules RLQ-V-01..07 with §7.6 codes (208, 221, 103, 207, 608, 270), the oil revenue conditioning rule, the GTN doubtful flag (MOR C087) and the rule that filed LAUF is never replaced by the residual (INV-RB-04). Named tests and the BD-042 testlog block.
- BD-094: added the per-card comparator recipe (P-13), with defaults: the oil index multiplier for revenue, the PPI-FG ratio for COS, identity for physical quantities. Added the 2021–2025 climatology window, the insufficiency rule, the bundle schema inside the fc_ record, the AM-11/AM-22/AM-31 and AM-43 constraints, and named tests including an exact empirical CRPS case. Edge to BD-078.
- BD-095: added the per-target cutoff schedule (P-14). T-1 uses min(2027-02-26, the filer's first disclosure); the multiplier and SYS-LIQ-2 ceilings must precede BLS's January 2027 PPI-FG release (§19.8.7, stricter than §55.3). The XPress specs are gated on review (P-15), with the §48.5 candidate reading (2026 p.508 HP at Athol, Starbuck and Kent). Also added receipt-policy pinning, the batch manifest and exclusions, a reviewer distinct from the registrar for the GATE-CORE-12 M0 audit, the ceiling-nowcast `record` stage, a corrected ceiling arithmetic test, and refusal tests for 608, 560, 561, 305, 208 and 346.
- BD-096: added the card table: Q-RATES-01, Q-RATES-02 and Q-REGR-01, plus proposed Q-RATES-05 (census), -06 (KA status) and -07 (receipt) (P-16). Added the FIX-PUB-1 Ratebase slice, which uses a pinned fixture receipt instead of the live BD-095 batch, and goldens sourced from oracles (the KA-RB-01, -02 and -04 values). This bead owns the GATE-QST-01 M0 record, per BD-048's AC. Edge to BD-097.
- BD-097: corrected the crate placement. The earlier body put the verification logic in fpline-coupon, which a shipped `fpline gate check` cannot link under INV-COUP-01 and GATE-COUP-01. The evaluator is now in fpline-registry, and `gate run` spawns lab-lane commands. Also added:
  - the full gates.toml row and gtr_ schema, with aliases and families;
  - the §52.6 count check (334 records, 372 ids, 9 INT- rows);
  - admission rows (D1, P-18), with the missing-profile and wrong-profile cases;
  - B02 proposal 2: `log_digest` and `trace_digest` on every gtr_, `log_invalid:<V-id>`, and no gtr_ citing an invalid log;
  - `gate run --from-record` for offline re-runs (refusal 614);
  - the OPEN-SUB-4 hardware manifest.
  The downstream list now names BD-100, BD-117..120, BD-123, BD-125, BD-129, BD-233, BD-276, BD-282 and BD-310. BD-097 now depends on the new BD-304.
- All five: the BD-042 `fpline.testlog/1` block is in Tests, per the coordinator's course correction.

### G4: BD-098..BD-103 (WP-30 tests)

- BD-098 (fpl-bd-098-re3) GATE-CORE-06: full work order. Panel manifest and selection rule, independent oracle pinned
  before the first encode run, eight FIX-LF-CORE06-* seeded fixtures (remand without vacatur reused by BD-126),
  computed charge $0.40 × 500,000 × 31 = $6,200,000.00 kept as a Claim, 222/561/307 negatives, failure response
  "ADR before M1". No edge changes.
- BD-099 (fpl-bd-099-fge) GATE-DATA-02: subject per cut (M0 candidate and each Ratebase release), census → trace →
  re-parse → compare in both directions, transcribed-oracle facts as their own denominator, direct-control table by
  class × family (Form 6, Form 2, tariff, BLS) plus truncated-object and changed-parser rows, refusals 246, 247, 242,
  221, 208, 207, 344. D4 done.
- BD-100 (fpl-bd-100-gl9) GATE-STORE-01: K ∧ F with four child gtr_ records (k and f × the M0 profile and the M0
  KILL-FSQL profile). i64-boundary witness context (isolated), 16-byte sign-flipped BLOB key, sums in Rust i128,
  snapshot-plus-suffix check, f run on the OPEN-SUB-4 pinned host (BD-097), seeded fast-but-wrong and correct-but-slow
  runs, 540/541. Covers both stages on both profiles as the directive asked.
- BD-101 (fpl-bd-101-ucy) GATE-CORE-02 export fuzz: serializer and handler layers, ≥ 10⁶ exports counted apart from
  rejected inputs, ≥ 10³ per variant, planted detector controls, roster shared with BD-102, stage split from BD-020
  (golden) and BD-007 (static), 307.
- BD-102 (fpl-bd-102-3rw) GATE-VERBS-01 M0: M0 verb-to-producer table, import check (missing producer is refused
  even when a similarly named bead exists), example execution rules (envelope, exit, refusal, next_actions
  dispositions, keyed retry 560/305/561), static cluster checks (≤ 7 tools, admin and reserved record verbs off MCP,
  309), `m0_cli` stage record, no transport credit at M0.
- BD-103 (fpl-bd-103-x22) GATE-SEC-01: fifth check (per-profile native/unsafe inventory from BD-238, P-19/D2), parser
  roster derived from `registries/fuzz_targets.toml` ∩ the profile's resolved graph, EBB HTML assigned to BD-071
  outside M0, per-cut records, secret findings logged as salted digests only, 482.

### G5: BD-104..BD-106, BD-238, BD-239 and BD-308

- **BD-104**: full work order. The four MR families are made concrete:
  - MR-1, permutation, including percentile ties;
  - MR-2a, order-preserving re-key; MR-2b, tie-break reversal as a predicted known change; MR-2c, 221;
  - MR-3a/b/c, quarter split with the YTD→increment rule, a ±δ shift, and refusals 105/103/270;
  - MR-4a–d, Dth↔MMBtu↔GJ with the converted p.520 tolerance, bbl↔m³ on KA-RB-03, a bbl·mi→m³·km rescale on KA-RB-01, and refusals 180/184/187.

  Also added: inlined oracles, an independent predictor in fpline-coupon, oracle digests checked before and after, the BD-080 edge, and testlog logging.
- **BD-105**:
  - an explicit live step list with verb classes;
  - a registered M0 scenario matrix (success/stop/withheld/fallback per criterion) with named refusals: 221, 242, 270, 271, 272, 306, 340, 342, 540, 560, 608, 706 and 707;
  - harvest replayed by key (`already_prepared`, no network);
  - a registration replay never requests a new nonce or receipt;
  - the acceptance-protocol exercise (reject/append/replay) on BD-042's `data/fixtures/testlog/protocol/`;
  - prerequisite `gtr_` ids bound in the manifest;
  - a BD-236 edge for the GATE-RB-01 stop branch.
- **BD-106 (P-20)**:
  - three digests kept apart: raw fixture digest, full-world root, and a defined claim-scoped root `croot`;
  - four edge roles (value-bearing, selection, provenance, diagnostic) and an impact matrix;
  - a new `absorbed_by_output_rounding` class;
  - a trimmed-vs-excluded correction: KA-RB-01's median and percentiles use every eligible row, so a trimmed row is not an invariance control;
  - an explicit M0 scored-artifact roster with producers;
  - a fourth planted control (false lineage);
  - six producer edges.
- **BD-238 (P-18/D1, P-19/D2)**:
  - a typed per-profile child `gtr_` witness schema under the INT-AS-001 admission row (stages `M0/profile:m0` and `M0/profile:m0-kill-fsql`);
  - a per-profile native/unsafe inventory artifact for BD-103;
  - `smol` restored to check (c) from §52.4, and check (d) `check-cx` kept from §40.3;
  - refusals 500, 501, 502 and 509 tied to named unit tests;
  - FACTs inlined: the Cargo unification quote, "0.7.0 is a label", ring/BoringSSL, and the ftui executor;
  - BD-103 named downstream.
- **BD-239**:
  - the implementation is split out to BD-308;
  - an explicit M0 Durable context set with denominators: CELL-GATE is included, and CELL-POST only if present (no BD-090 dependency, since it is outside BD-107's closure);
  - commitments are recomputed with their original receipt times;
  - BD-097 and BD-308 edges added.

## 2. Beads created

All six are P0, M0 and carry the `polish-pr1` label. Each was created with
`br create … --external-ref BD-nnn --slug bd-nnn --description-file … --json --lock-timeout 60000` and has the full
ten sections. Every new bead depends on BD-042 (rule 9), except BD-308, which is an implementation task. Its tests
log to `fpline.testlog/1`, and BD-239 qualifies it. The machine-readable list is `B04-created.jsonl`.

| Plan id | br id | Type | Labels | Serves | Why |
|---|---|---|---|---|---|
| BD-300 | fpl-bd-300-cadm | task | lane-base, m0, plan-57, wp-12 | BD-084 | KA-MEAS-05's M0 stage defined its own expected exceptions; `FIX-XSCHED-FUEL` is the independent lab-runner roster (§51.3, INV-COUP-02) |
| BD-302 | fpl-bd-302-e4v0 | task | lane-base, m0, plan-57, wp-15 | BD-088 | P-08: no bead froze the Alliance and Viking settlement and rate-order accessions the M0 PositionEvent slice needs (the eLibrary watch is M1) |
| BD-303 | fpl-bd-303-jbrm | task | lane-base, m0, plan-57, wp-17 | BD-090 | KA-FA-01/02/04 oracles had no author separate from BD-090; outside the BD-107 and BD-240 closures by construction |
| BD-304 | fpl-bd-304-d7bc | test | lane-base, m0, plan-57, wp-30 | BD-097 | GATE-GATE-01's seeded cases need expected `gate check` results authored independently of the evaluator |
| BD-308 | fpl-bd-308-xz5n | task | lane-base, m0, wp-30 | BD-239 | No bead owned FMT-ERB-1, `registries/replay_classes.toml`, separate-failure-domain backups or the M0 `replay bundle`/`replay restore run` verbs |
| BD-310 | fpl-bd-310-orpr | task | lane-base, m0, plan-57, wp-30 | BD-108 | P-21: the M0 hard-stop path (`OB-M0-STOP`, stop/resume `dec_`) sat behind BD-107; split out so it is schedulable early |

Unused reserved ids: BD-301, BD-305, BD-306, BD-307, BD-309 and BD-311.

## 3. Edges added (child → parent), 64

All were checked with the firewall script before being added. None breaches BD-107 or BD-240, and none creates a
cycle.

| Group | Edges |
|---|---|
| G0 (5) | BD-310 → BD-236, BD-097, BD-026, BD-042; BD-108 → BD-310 |
| G1 (9) | BD-300 → BD-052, BD-058, BD-041, BD-042; BD-084 → BD-300, BD-059; BD-087 → BD-079, BD-080, BD-047 |
| G2 (11) | BD-302 → BD-050, BD-041, BD-042; BD-303 → BD-041, BD-042; BD-088 → BD-302; BD-090 → BD-303; BD-092 → BD-038, BD-089, BD-081, BD-085 (D3) |
| G3 (6) | BD-304 → BD-042, BD-018, BD-041; BD-097 → BD-304; BD-096 → BD-097; BD-094 → BD-078 |
| G4 (17) | BD-099 → BD-061, BD-062, BD-063, BD-064, BD-065, BD-043; BD-100 → BD-238, BD-097; BD-101 → BD-102, BD-043; BD-102 → BD-027, BD-028, BD-043; BD-103 → BD-238 (D2), BD-052, BD-065, BD-043 |
| G5 (16) | BD-308 → BD-026, BD-025, BD-038, BD-037, BD-045, BD-046; BD-239 → BD-308, BD-097; BD-104 → BD-080; BD-105 → BD-236; BD-106 → BD-043, BD-073, BD-075, BD-077, BD-086, BD-091 |

The audit diff against `planning/beads/snapshots/issues-pre-pr1.jsonl` also shows three PR1 edges with a B04 child
that this batch did not add: BD-107 → BD-276 and BD-097 → BD-042 (both from the B02 worker), and BD-082 → BD-083
(P-01, from BD-082's batch). No B04 edge was removed.

## 4. Proposals for the lead

### Cross-group requests resolved inside the batch

- D3 landed (G2), so G4's BD-102 closure and G5's BD-106 roster both reach BD-081, BD-085 and BD-089. G5's fallback
  edges BD-106 → BD-081/085/089 were not needed.
- BD-238 names BD-100 and BD-103 as downstream (G4's request to G5).
- BD-107 names BD-308 under GATE-RESTORE-01, and names BD-300, BD-302 and BD-304 among its transitive producers (the
  G5, G1, G2 and G3 requests). No direct edge was needed; each is reached through BD-239, BD-084, BD-088 and BD-097.
- BD-102 → BD-086 was not added: BD-102's M0 example roster runs no KA-RB-GAS example.
- BD-183 → BD-102 is already present on the live graph from another batch's PR1 work.
- BD-236's crate placement was aligned with G3's BD-097 correction. The predicate lives in `fpline-ratebase`, and
  `fpline-registry`'s evaluator runs it, never through `fpline-coupon`.
- BD-303 must never be added to BD-107 or BD-240. Verified: it is outside both closures.


### G0 (coordinator): BD-107, BD-108, BD-236, BD-240, BD-243 and BD-310

- **P-24.** Recompute §57.6's closure counts under one stated convention. At import, BD-107's closure was 104 excluding the root, with rule-9 edges; BD-107's row lists BD-042, so the edge exists either way. BD-240's closure was 68 without rule-9 edges and 70 with them. On the live graph after all PR1 B04 edges, the closures are 115 and 85 (excluding the root, rule-9 edges included); both firewalls are clean. Record the convention in the generated receipt (BD-240 now does this).
- **Ratify or rename the CELL-DEC decision verb** proposed in BD-310 and BD-108: `fpline gate decide --milestone M --decision stop|resume|continue --cite <gtr_>…`. It is lead-only, has no MCP tool, is class `record` and writes record family `dec`. Add it to §44.3 and the `dec` family to §44.4. Without it, BD-310's handler fails GATE-VERBS-01.
- **Ratify the GATE-RB-01 spine children:** GATE-DATA-02 and GATE-STORE-01 stage k.
- GATE-DLV-00 should cite BD-276's qualification log as its rule-9 witness (B02 proposal 1; BD-107 now does).

### G1: BD-083..BD-087 and BD-300 (WP-12)

- **Coordinator.** BD-300 reaches BD-107 through BD-084 → BD-092 and BD-084 → BD-104. I added no direct M0-acceptance edge; whether BD-107 or BD-240 names it is your call.
- **Coordinator (D3).** The BD-092 → BD-085 edge was still missing when I checked the live graph. G2 owns it.
- **Lead.** BD-131 (M1) should cite `FIX-XSCHED-FUEL` as its exception oracle. It already reaches BD-084 and BD-300 transitively through BD-130, so no edge is needed.
- **Lead.** BD-055's §57.3 row lists pp.110, 114, 313 and 518 (plus p.508 and p.520). BD-085's C1–C3 cards need ADIT, regulatory assets and liabilities, working capital and CWIP (C4), which sit on pp.111–113. Either widen BD-055's extraction or accept that these cards refuse with 270 `concept_not_extracted`.
- **Lead.** The p.518 peak day against p.520 deliveries/365 is an issuer discrepancy (10–14 filers a year; §48.8, MOR P04 C6) that no bead at any milestone owns. Assign it, for example as a further comparison in BD-121 at M1.
- **Lead.** Ratify KA-MEAS-05's acceptance class as `pass` in `gates.toml` (BD-097).

### G2: BD-088..BD-092 and BD-302, BD-303

- **Coordinator.**
  - BD-302 is M0 acceptance material, but BD-107 already depends on BD-088, which depends on BD-302. No new BD-107
    edge is requested. BD-107's epic body may name BD-302 (fpl-bd-302-e4v0) as BD-088's source capture.
  - BD-303 must never be added to BD-107 or BD-240. It enters M1 acceptance through BD-090 and BD-184, and BD-184's
    body may name it.
- **Coordinator (another B04 group's bead).** If BD-102 (GATE-VERBS-01) runs a KA-RB-GAS example of `ratebase
  known-answer run`, it needs BD-102 -> BD-086 (fpl-bd-086-pqn). Firewall status of BD-086 is to be checked by BD-102's
  owner. I did not add it.
- **Lead (ordering inversion).** §57.3 orders BD-079 before BD-089 (BD-089 depends on BD-079). Yet BD-079 computes C_y
  and records `RateBasis`, while BD-089 owns the ceiling function and the enum. BD-089 takes the plan-consistent route
  (a provisional field in BD-079, then absorption with a byte-diff). The alternative is to reverse the order, which
  only the lead can do.
- **Lead (non-B04 bead text).**
  - BD-079 (fpl-bd-079-stz) should state that its C_y calls BD-089's `tariff::ceiling::next` once that lands, and that
    its basis field adopts `RateBasisKind`.
  - BD-074 (fpl-bd-074-e1v) should cite BD-091's status guard in its GATE-TRF-01 reported record.
  - BD-043 (fpl-bd-043-odk) should register the fault classes named in the seven e2e sections.
- **Lead (P-08 route).** BD-064 (WP-09) was not edited, because it is outside B04. If the lead prefers to fold the
  settlement capture into a WP-09 bead, BD-302 can be superseded by it under §57.7 rule 8.

### G3: BD-093..BD-097 and BD-304

- No edge is needed from the coordinator: BD-304 enters BD-107's and BD-240's closures through BD-097 automatically.
- §7.6 has no refusal code for an ill-formed or unregistered-subject `gtr_` submitted to `gate register`. It is treated as a usage error (exit 2). The lead may register a code.
- The FIX-PUB-1 fixture world has no producer bead: BD-048 and BD-096 only consume it. BD-096 now defines the Ratebase slice, but a general FIX-PUB-1 producer should be assigned (cross-batch).
- The new question ids Q-RATES-05, -06 and -07 need to be accepted into `questions.toml` and §3 by the registry owner.

### G4: BD-098..BD-103 (WP-30 tests)

- **Lead: M0 verbs with no task-bead producer.** `replay bundle prepare|show|verify`, `replay restore run` and
  `cert show` are M0 verbs (§55.3, §44.3) with no producing task bead in §57.3. BD-239 exercises the bundle verbs only
  as a test. Proposal: allocate a task bead (BD-306 is free), or name an existing owner (for example BD-025, which already owns `replay verify`). Until
  then, BD-102's import check refuses those examples as missing-producer, which is the designed behaviour.
- **G2 (D3) dependency.** BD-102's producer closure still lacks BD-081, BD-085 and BD-089. It completes when BD-092 →
  BD-038/089/081/085 lands. Please confirm G2 applied D3.
- **G5 (BD-238).** Name BD-100 and BD-103 as downstream. Emit the per-profile inventory artifact (profile id,
  package id+version+source, native components, unsafe/FFI boundary, build-script-compiles flag) for both M0
  profiles (fsqlite present and KILL-FSQL).
- **BD-097 owner.** Register these stage keys in `gates.toml`:
  - GATE-STORE-01 `k` and `f`, per profile;
  - GATE-DATA-02 `trace`, `reparse` and `direct_controls`;
  - GATE-CORE-02 `golden` (BD-020), `static` (BD-007) and `export_fuzz` (BD-101);
  - GATE-VERBS-01 `m0_cli`;
  - GATE-CORE-06 `m0`;
  - GATE-SEC-01 `m0`.

  Also pin the reference-host hardware manifest (OPEN-SUB-4 default).
- **BD-043 owner.** Register these fault classes:
  - BD-099: identity, period_vintage, scale, duplicate, silent_drop, truncated_object, changed_parser;
  - BD-100: fast_but_wrong, correct_but_slow;
  - BD-101: the flag-detector controls (true, missing, misspelled, non-boolean, null map, extra key);
  - BD-102: missing handler and missing producer;
  - BD-103: banned crate, unpinned source, planted secret, missing inventory row.

  Also name BD-101, BD-102 and BD-103 as downstream.
- **BD-027 and BD-028 owners:** name BD-102 as downstream. **BD-071 owner:** accept the EBB HTML fuzz-smoke
  assignment (no graph edge).
- **BD-183 owner (M1):** consider BD-183 → BD-102, so the transport stage reuses the frozen M0 roster. Not added
  here, because BD-183 is not G4's.

### G5: BD-104..BD-106, BD-238, BD-239 and BD-308

- **Stage registration (cross-group, BD-097/G3).** §52.3 has no row for BD-104 or BD-106, so `gate check --milestone M0` cannot compute them, yet BD-107 depends on both. Proposed:
  - BD-104: `meta/M0/mr-1..mr-4` as explicit `required_by = M0` sibling stages under GATE-COUP-03 M0;
  - BD-106: `GATE-COUP-02/M0/live-dependency`, since its planted controls are GATE-COUP-02 controls.

  The lead confirms the parent rows.
- **D3 not yet landed.** At G5 finish BD-092's upstream was still BD-045/076/078/079/080/083/084, with no BD-081, BD-085 or BD-089. If D3 does not land, add BD-106 -> BD-081, BD-085 and BD-089; BD-106's roster tests those artifacts. All three are firewall-clean.
- **BD-308 in M0 acceptance.** Name BD-308 in BD-107's epic body under GATE-RESTORE-01. No direct edge is needed; the path is BD-308 -> BD-239 -> BD-107.
- **BD-241 (outside batch).** Its text says "BD-239 owns the restore implementation"; it should name BD-308 (`fpl-bd-308-xz5n`). The edge is transitive via BD-239.
- **CELL-GATE ownership (outside batch).** BD-026's M0 context list omits CELL-GATE, which §39.2 marks First: M0 (sole writer: the CI gate-runner). BD-026 or BD-097 should own creating it. BD-239 restores it and now depends on BD-097.
- **D2 confirmation.** BD-103 -> BD-238 is present (G4).

## 5. [DESIGN, proposed at polish PR1] items

### G0 (coordinator): BD-107, BD-108, BD-236, BD-240, BD-243 and BD-310

- GATE-RB-01's `spine.provenance` and `spine.replay` child witnesses (BD-236).
- The `stop_request` and the KA-RB-01 fix-cycle ordinal (BD-236 and BD-310).
- `OB-M0-STOP`, the `dec_` stop, resume and continue records, and the `fpline gate decide` verb and `dec` family (BD-310 and BD-108).
- The `resume` decision kind (BD-310).
- BD-240's capability roster, the `attends` and `publishable` predicates, the M0 permitted outcomes and the closure-count convention.
- BD-243: the manifest refinements; the non-gating diagnostics for the other 12 G.1 regressions; the import of the assembly receipt as a `gtr_` that keeps its original date.

### G1: BD-083..BD-087 and BD-300 (WP-12)

- KA producers (BD-083, BD-084, BD-086) and the BD-085 screen each ship a library entry and an `xtask ka run` / `xtask screen run` stage command. BD-092 wraps them as CLI verbs, and BD-102/BD-105 exercise the CLI paths. This keeps the graph acyclic.
- BD-084: the comparison-C discrepancy rule; the `set_eq` stage check against BD-300; the packet subject token `rsc_xschedfuel`.
- BD-085: the card declarations (accounts, pages, regime, 501-G rows); the fewer-than-three rule; inclusive endpoints and the even-population median.
- BD-086: freeze cards before any comparison; the `FIX-KA-RB-GAS-cards` fixture name.
- BD-087: `dec_` kind `sys_slot`; state `designated`; the `xtask slots record` CI writer; 340 TermsUnresolved for a GasLib case with no OPEN-017 approval.
- BD-300: the whole bead, including the rule for a roster that disagrees with the published ranges.

### G2: BD-088..BD-092 and BD-302, BD-303

- BD-088: `index_year_start` plus the resolver route field; the settlement LegalFact mapping (`moratorium_until`,
  `supersedes`, reopen on vacatur); the `no_settlement_found` coverage row; the NBPL control; the contract
  source-selection rule; the slice manifest (no new prefix); FIX-PEV-M0 authored by the reviewer.
- BD-089: tie rule `ceiling.nearest_hundredth_cent@1` (flag, never resolve); the single function
  `tariff::ceiling::next`; `ceiling_fn` digest; the closed `rbs_` schema; M0 fixture-only instances; migration of
  BD-079's basis field.
- BD-090: crate placement (early `fpline-books` slice, test-only KA links).
- BD-091: concept-map path and ownership split with BD-055; the guard reads statuses from `gtr_` ids.
- BD-092: per-verb refusal sets; registry-driven KA id with exit 2 for an unknown id; MCP clusters `ratebase`,
  `packets` and `forecast`; `tui_view`; `forecast resolve` row staged at M1; 272 terminal disposition except on the
  Keystone fixture.
- BD-302: the whole bead (search-plan freeze, selection rule, manifest schema, `none_found`, the 2010-01-01 window).
- BD-303: the whole bead (author independence, expected-output CSV schema, tie row, Part 201-only accounts).
- All: fault classes to register in BD-043.

### G3: BD-093..BD-097 and BD-304

- BD-093: the `card_id` grammar `RLQ-T1-<form>-<cid>-<line>`; the `shape` field; the validator rule ids RLQ-V-01..07; the revenue `concept_unmatched` rule; fixture FIX-T1-CARDS-M0.
- BD-094: the index_ref defaults, the 2021–2025 window and the threshold of fewer than 3 years for insufficiency; fixture FIX-T1-COMPARATORS-M0.
- BD-095: a frozen forecaster as the T-1 author; the XPress candidate reading and `not_registered{spec_unreviewed}`; `Void{conflicted_hp}`; FIX-RECEIPT-KA.
- BD-096: the FIX-PUB-1 Ratebase slice with a pinned fixture receipt; the new card ids.
- BD-097: the evaluator in fpline-registry; admission rows; `gate run --from-record`; the gate key example; the vocabulary of missing-stage reasons.
- BD-304: the whole corpus split.

### G4: BD-098..BD-103 (WP-30 tests)

- BD-098: the panel selection rule and manifest; the FIX-LF-CORE06-* fixture names.
- BD-099: the transcribed-oracle separate denominator; the direct-control table (class × family → expected
  control); the stage keys.
- BD-100: the exact witness mantissa list; the name FIX-STORE-EXTREMES.
- BD-101: the ≥ 10³ per-variant floor; the stage-key split; the wording-lint diagnostic outside the pass rule.
- BD-102: the `m0_cli` stage key.
- BD-103: extending the mandatory 10⁶ smoke to every external-format parser in the M0 release profile (RSS, eCFR
  XML, BLS PPI-FG, EIA bulk), with the roster taken from the registry and the resolved graph.
- All six: the e2e script names `tests/e2e/gate_*.sh` and the step names.

### G5: BD-104..BD-106, BD-238, BD-239 and BD-308

- **BD-104**: parent-stage placement; `tests/e2e/m0/ratebase_metamorphic.sh`; seeded permutation batch sizes; the predictor location; MR-2b, MR-3b and MR-4c relation statements.
- **BD-105**: the `tests/e2e/m0/scenarios.toml` matrix and its per-criterion refusal assignments; ingest replay by key.
- **BD-106**:
  - the `croot` definition, the impact-matrix columns and the `absorbed_by_output_rounding` class;
  - the manifest path `tests/fault/m0/live_dependency.toml` and the false-lineage control;
  - the stage key and `tests/fault/m0/live_dependency.sh`.

  P-20 itself was proposed at enrichment.
- **BD-238**: the witness and inventory artifact schemas (basis D1/D2, §52.4, the §55.3 row) and `tests/fault/int_as_matrix.sh`.
- **BD-239 / BD-308**: `tests/e2e/m0/restore.sh` and `tests/e2e/m0/erb_roundtrip.sh`; the `erb` key family; refusing a restore onto a non-empty host.

## 6. Plan defects

### G0 (coordinator): BD-107, BD-108, BD-236, BD-240, BD-243 and BD-310

- **§57.6 contradicts itself.** Its facts give 263 beads and 754 edges. "Check after conversion" step 2 says "260 issues, 745 dependency edges", and the closure-count convention is unstated (P-24).
- **§44.3 and §44.4 have no M0 verb or record family for the CELL-DEC M0 stop/continue decision**, which §55.3 and §57.3's BD-108 require. GATE-VERBS-01 forbids unregistered handlers. BD-026's polished body also says "through `record` verbs" without naming one.
- **§55.3 Kill and continue vs §52.3 GATE-RB-01.** §55.3 says KA-RB-01 becomes a hard stop "if it still fails after one fix cycle". §52.3's kill column says any GATE-RB-01 failure means "✖ M0 feature work stops". So it is ambiguous whether the first failure stops feature work. Adopted reading: every adverse verdict records a stop, and the fix-cycle ordinal sets the B5 T-0 diagnosis.
- **GATE-RB-01 (§52.3, §19.8.6)** names "the Trench filing spine" as an input but gives it no typed child witness. A-10 and GATE-GATE-01 reject a composite PASS without typed children.
- **"C-20" collides.** GATE-RB-05 and §25.1 cite "R5 C-20", the R5-ext1 review item. §52.5's C-20 row is an unrelated GATE-PHYS-ADEQ conflict, and the resolving row is §52.5 C-39.
- **The BD-240 firewall is worded two ways.** §57.6 says "no WP-17 … bead". §55.3 and §52.3 say "no Ledger, shadow-executor, FA or gym bead (WP-17's BD-090 and BD-142 …)". These differ for Stamp (BD-091, WP-17). Both hold today, because BD-091 is not in BD-240's closure.

### G1: BD-083..BD-087 and BD-300 (WP-12)

- **§52.3 KA-MEAS-05 and §57.3 BD-084 row.** No independent oracle is named for the frozen exception set. §14.10 and §19.8.5 give only ranges (23–28 differing, 53–59 footing) and three exact footers. A stage that compares the screen with itself breaks §51.3 ("never regenerated from the candidate"). Fixed by BD-300.
- **§57.3 WP-12 rows and §57.7 rule 3.** The e2e for BD-083 to BD-086 needs CLI verbs (`ratebase known-answer run`, `ratebase screen run`, `gate run`) that BD-092 and BD-097 own, and both of those depend on these beads, so the rule as written implies a cycle. The plan should say that KA producers ship runner-level stage commands.
- **§55.3 and §44.3.** §55.3 lists "SYS slot records" as M0 decision objects. §44.3 has no M0 write verb for them, and no record prefix is stated for them.
- **§57.3 BD-055 row and §19.8.5.** INV-RB-07's C2 and C3 constructions need balance-sheet concepts that the extraction row does not list (see 4).
- **§48.8 and MOR P04 C6.** The p.518 and p.520 discrepancy is documented, but no bead owns it.
- **§52.3.** KA-MEAS-05's M0 acceptance class is not stated, although §55.3 lists it as an acceptance row.

### G2: BD-088..BD-092 and BD-302, BD-303

- **P-10, Form 549B access.**
  - §16.4 (plan line 6192) says "Form 549B (dataset 34, keyless, OPEN-DLV-6…)".
  - §16.8 (line 6299) says "readable without a key".
  - §46.3 (line 16588) says data.ferc.gov needs a "free key required", and line 16592 lists 549B as "posted 284.13(c)
    index (no key); dataset 34 (key)".
  - The §57.3 BD-056 row (line 20493) says the client is "off under the OPEN-DATA-KEY default".
  - It binds BD-138 at M1, not M0.
- **eLibrary start.**
  - §47.9's register (line 17088) puts `ferc.elibrary` at **M0**, with watched dockets for "RP and IS dockets of the
    first systems".
  - OPEN-DLV-8 (line 20980) and §56.4 (line 20270) say that "P6 places `ferc.elibrary` at M1", so WP-09 "fetches only
    the named accessions".
  - §25.13 (E049) says eLibrary blocks scripts, so pulls are manual.
- **Ledger crate placement.**
  - §25.15 (around line 11054) has the M0 optional "pack parts 1–2; KA-FA-01, 02 and 04".
  - §25.4 (line 10481) and §25.7 (line 10822) put the pack and LMDI "in `fpline-books`".
  - §42.3 lists `fpline-books` at "M1 (synthetic v0), M2" (line 15586), and `fpline-fa-bridge` at M0 with "formats …
    no `fpline-books` edge" (line 15619). The KA-FA cases have no stated home at M0.
- **Ceiling and enum ordering.**
  - The §57.3 BD-089 row (line 20566) depends on BD-079.
  - The BD-079 row (line 20541) records "basis change" per movement, and BD-128's row says the classifier "needs the
    enumeration first", which is BD-089's.
  - The enum owner is therefore downstream of a consumer.

### G3: BD-093..BD-097 and BD-304

- The multiplier deadline differs between two sections. §55.3's ceiling-nowcast row says "before the Commission's index order"; the §19.8.7 table says "register before BLS's January 2027 release of December 2026 PPI-FG". The bead uses the stricter (P-14).
- The §19.8.7 table gives 2027-04-01 as the T-1 "register before" date, while §55.11 and the §57.3 BD-095 row give 2027-02-26. The bead uses 2027-02-26.
- §55.11 gives the April 2027 filing deadline as 2027-04-19, while §10.4 and §19.8.7 say April 18 (statutory). 2027-04-18 is a Sunday, so the two agree only if the plan states the next-business-day rule. Minor.
- The §57.3 BD-095 row's "three GTN XPress forecasts" are not specified anywhere in the plan (P-15).
- The §57.3 BD-097 row and §51.10 imply the gate evaluator belongs to Coupon. But §42.3 makes fpline-coupon dev-only (INV-COUP-01), while `gate list|show|check` are M0 GSL verbs of the shipped CLI. The plan should place the evaluator in a production crate.

### G4: BD-098..BD-103 (WP-30 tests)

- §57.3 BD-103 row lists four checks (deny, SBOM, fuzz, secrets). §52.3 GATE-SEC-01's test column has five: it adds
  the per-BuildProfile native-component and unsafe/FFI inventory (A-08; INT-AS-001). Fixed in the bead (D2); the plan
  row is still short.
- §57.3 BD-099 deps omit the eTariff (BD-063) and BLS (BD-065) producers. GATE-DATA-02 (D-11 F43) requires
  direct-control detection on the tariff and BLS families. Fixed (D4).
- §57.3 BD-100 has no dependency on per-profile resolution (BD-238). Yet §55.3 and C-36/A-04 make GATE-STORE-01
  per BuildProfile, KILL-FSQL included. Fixed.
- §57.3 BD-102 deps omit the producers of the M0 verbs `anchor diff` (BD-027) and `obligation list` (BD-028), both
  listed for M0 in §55.3 and §44.3. Fixed.
- §55.3 and §44.3 list `replay bundle *`, `replay restore run` and `cert show` as M0 verbs, but no §57.3 task bead
  produces them (open; see §4).
- §52.3 GATE-CORE-02 names three test parts (goldens, check-flags, envelope fuzz) under one gate, split across BD-007,
  BD-020 and BD-101, with no stage keys defined. Proposed keys are in §4.
- §45.6 says "every external-format parser … has a fuzz target". §57.3 BD-103 names only four parsers for the 10⁶
  smoke, so the M0 treatment of the RSS, eCFR, BLS and EIA readers is ambiguous. Proposed in §5.
- Tracker, not plan: BD-098's br title is truncated with "…". The body H1 gives the full §57.3 title. The title was
  left unchanged, as the rules require.

### G5: BD-104..BD-106, BD-238, BD-239 and BD-308

- **INT-AS-001 clause (c).** §40.3's clause (c) omits `smol` but has a (d) `check-cx` clause. §52.4's owning row includes `smol` and has no (d). BD-238 follows §52.4 for (c) and keeps (d).
- **Restore implementation unowned.** No §57 bead owns FMT-ERB-1, `registries/replay_classes.toml` or the four M0 replay verbs (§44.3 rows marked M0; §39.13). §57.3's BD-239 is a test, and BD-241's row assumes an implementation exists. Fixed by BD-308.
- **No gate ids for BD-104 / BD-106.** Both are M0 dependencies of BD-107 with no §52.3 gate id, so GATE-GATE-01 (GATE-/KA-/KILL- ids only) gives them no computed stage. INT-AS-001 is likewise a §52.4 id outside GATE-GATE-01's set; coordinator D1 covers that one.
- **Scenario set has no registry.** GATE-COUP-03's "registered scenario set" names no registry file. BD-105 proposes `tests/e2e/m0/scenarios.toml`.
- **CELL-GATE missing from BD-026.** §57.3 BD-026's M0 context list omits CELL-GATE, which §39.2 and §55.3 (GateRecords as M0 objects) require.

## 7. Verdict: **material**

All six groups returned `material`:
- **Independent oracles.** Two oracles were missing or self-referential: KA-MEAS-05's M0 stage (BD-300) and the
  KA-FA oracles (BD-303). GATE-GATE-01's seeded corpus is now authored independently (BD-304).
- **Unowned work.** Two M0 capabilities had no owner: the restore implementation (BD-308) and the settlement-accession
  capture for an M0 deliverable (BD-302). The M0 hard stop was blocked behind its own milestone receipt (BD-310).
- **Factual errors corrected:**
  - BD-107 required GATE-TRENCH-LAB-01 at M0; that gate is M1 (BD-109).
  - BD-087 claimed that SYS-HYD-1 reads the class-6 manifest at M0.
  - BD-097 placed the shipped `gate check` evaluator in the dev-only `fpline-coupon`, which INV-COUP-01 forbids.
  - BD-238 left `smol` out of INT-AS-001's forbidden list.
- **Gate predicates.** Several were under-specified: GATE-RB-01 had no typed spine children, GATE-SEC-01 lacked its
  fifth check, GATE-STORE-01 lacked per-profile k ∧ f children, and BD-240 used one predicate for both attendance
  and publication.
- **Edges.** 64 edges supply missing producers, including the D3 handler edges that make GATE-VERBS-01's build order
  true.
- **Thin beads.** The 22 compressed Codex beads are now full work orders. No feature, check, fixture or constraint
  was dropped.
