# Changelog

All notable changes to franken_pipelines. No tag or GitHub Release exists yet, so everything below is
unreleased. Implementation is actively underway across 28 Rust workspace crates (27 in `crates/` plus `xtask`),
with 9 bootstrap beads closed (`BD-001`–`BD-007` plus chores) and M0 product qualification still open.

## Scope and method

Scope window: 2026-11-27 (the first research pass) to 2026-12-05 (active M0 implementation and bridge integration).

- **Window.** The whole project history: no work predates the first research pass.
- **Evidence.** Git history starts at publication, so the earlier history comes from the project's own records,
  in this order of trust:
  1. the review records in [`planning/review/`][review]: each round's register, lead decisions, sync report and
     bead actions;
  2. the bead round record in [`planning/beads/README.md`][beads-readme] and the export
     [`.beads/issues.jsonl`][issues];
  3. Appendix H of the plan, the review fold-in ([`planning/draft/P9_appendices.md`][p9]);
  4. file timestamps, for the order of work within a day.
- **Organization.** A timeline table comes first, then one section per capability wave. Counts are copied from
  those records, not recomputed.
- **Releases.** None exist. When the first one is tagged, this file gains a version section above
  "Unreleased".

## Version Timeline

No tags or GitHub Releases exist; every row below is part of "Unreleased".


| Date | Round | What changed | Record |
|---|---|---|---|
| 2026-11-27 | Research | Six research passes, six Brenner hypothesis sessions, the idea wizard, and a modes-of-reasoning audit with 129 claims | [`planning/research/`][research], [`planning/brenner/`][brenner], [`planning/mor/`][mor] |
| 2026-11-27 | First assembly | The plan assembled from Part drafts P0–P9 and linted. The binding spine `PLAN_SPINE_D_B7_FINAL.md` frozen | [`assemble_plan.py`][assemble], [`plan_lint.py`][lint] |
| 2026-11-28 | Review round 1 | 174 items from Codex, Claude and Gemini on the 17,860-line plan; 123 sync fixes | [R1 lead decisions][r1] |
| 2026-11-28 | Review round 2 | 110 items, weighted toward defects introduced by round 1's fixes; 132 sync fixes | [R2 lead decisions][r2] |
| 2026-11-28 | Review round 3 | 73 items, including a 12-month operability walk; 119 sync fixes | [R3 lead decisions][r3] |
| 2026-11-28 | Review round 4 | 39 items with a structural-or-marginal label and the planning-workflow validation loop; 66 sync fixes | [R4 validation loop][r4] |
| 2026-11-28 | Review round 5 | The owner's external deep review: 77 findings and 8 expansion programs. Binding corrections AM-36..AM-51; 237 sync fixes | [R5 lead decisions][r5] |
| 2026-11-28 | Bead conversion | 263 plan rows imported as beads with 754 edges, then enriched into self-contained work orders | [beads README][beads-readme] |
| 2026-11-29 | PR1 and round 6 | PR1 added 65 beads and 463 edges, and surfaced 188 plan defects, ruled on in round 6 | [R6 lead decisions][r6] |
| 2026-11-29 | PR2 and round 7 | 355 beads; 36 defects. The bead DAG became the scheduling authority | [R7 lead decisions][r7] |
| 2026-11-29 | PR3 and round 8 | 357 beads; 18 defects. The refusal registry reached 272 codes | [R8 lead decisions][r8] |
| 2026-11-29 | PR4 and round 9 | The cross-model Claude round: 358 beads; 82 defects in groups A–K | [R9 lead decisions][r9] |
| 2026-11-29 | PR5 (targeted) | Round 9's bead actions and one B04 review applied: 361 beads, 1,541 edges | [PR5 apply table][pr5] |
| 2026-11-29 | Publication | Public repository with README, CHANGELOG, LICENSE and `.gitignore` | this file |
| 2026-11-30..12-04 | Bootstrap & M0 crates | Closed `BD-001`–`BD-007`, built `xtask` checks, and implemented 27 Rust crates across S0/R/K/E/V/U layers | `Cargo.toml`, `xtask/CONTRACT.md` |
| 2026-12-04..12-05 | Bridge integration | Emitted canonical `registries/*.toml` (272 refusals, 353 gates, questions, obligations, 6 automata), unified CLI + bare `fpline`, added `FMT-PROJ-1` warm-start checkpoints, wired `CELL-GATE`/`OB-M0-STOP`/`question.run`/`fplined --role harvester`, and activated `fpline-automata` (`BD-028`) | `registries/`, `crates/fpline-*`, `tests/e2e/bd-956-bridge-integration.sh` |

## Capability waves

### Research and framing (2026-11-27)

The plan began from studies of the three sibling projects (frankensim, franken_mining and franken_accounting), the
asupersync suite, and the free US and Canadian public data a pipeline gym could use.

**Delivered capability**
- Six research passes: frankensim and fs-matdb, the suite and asupersync, two passes on franken_mining patterns
  worth transplanting, the franken_accounting fit, and a US–Canada public-data catalogue (FERC, CER, PHMSA, EIA,
  eCFR).
- Six Brenner sessions (B1–B6) on network and physics representation, gym design and epistemics, commercial value,
  substrate integration, wedge sequencing with a premortem, and integrity and the control room. B7 replicated them
  across model families.
- The idea wizard's 30 → 5 → 15 ranking, kept in Appendix C.
- A modes-of-reasoning audit with 72 verified, 54 partially supported and 3 hypothesis claims, indexed in
  Appendix I.

**Records:** [`planning/research/`][research], [`planning/brenner/`][brenner],
[`IDEA_WIZARD_ROUND1.md`][idea], [`MOR_CLAIMS.jsonl`][mor-claims].

### The plan and its review rounds 1–5 (2026-11-27 to 2026-11-28)

The plan is assembled from Part drafts, and every Part was reviewed by at least two model families. Through round
5 the defects stayed structural, and each round also had to repair what the previous round's fixes had broken.

**Delivered capability**
- The assembled plan: Part 0 (document control), Parts I–VIII and Appendices A–K, with the evidence labels FACT,
  DESIGN, HYP, TARGET and OPEN, and the §0.8 precedence over the binding spines.
- Registries for refusal codes, verbs, keys, gates, OPENs and formats, checked by the lint.
- Round 5 carried the owner's external review in full: 287 Part rows agreed and 27 narrowed, none rejected.
  Programs X-01..X-08 got their own lanes (§55.12), and no M0–M2 acceptance changed.

**Fixed**
- The 2006 FERC order permits basis-linked negotiated rates (AM-50).
- The energy equation no longer depends on the elevation datum.
- Two errors earlier rounds missed: a Rust panic exits with 101, and equal per-unit flow does not give equal surge
  margin.

**Known open:** the statistics rules (D-21, D-24) are frozen but not converged, so GATE-GYM-STATREV-01 stays open
and no gym rank is published.

**Records:** [`REVIEW_BRIEF.md`][review-brief], [R1][r1], [R2][r2], [R3][r3], [R4][r4], [R5][r5], and the
external review [`R5-ext1.md`][r5ext].

### Beads: conversion and polishing (2026-11-28 to 2026-11-29)

The plan's 263 bead rows became `br` beads. Each was then enriched into a self-contained work order: background,
design, binding constraints, acceptance criteria, and unit, property, golden, end-to-end and negative tests with
structured logs.

**Delivered capability**
- Import and batching tools, a quality checker for sections, ids, cycles and firewalls, and a snapshot diff tool
  for the steady-state measure.
- Polishing rounds PR1–PR4 across Claude, Codex and Gemini, with batches rotated so no worker reviewed its own
  writing. PR5 was a targeted pass.
- The graph grew from 263 to 361 beads and from 754 to 1,541 edges. It has no cycles, BD-001 is its only root, and
  the delivery firewalls hold. New beads include tests, oracles and owners for deliverables that had none, such as
  BD-816 (the `fpline-formats` allocation types) and BD-817 (GATE-CORE-13's M1 toy stage).

| Round | Beads | Edges added | Median text change | Verdicts |
|---|---|---|---|---|
| PR1 | 328 | +463, and +12 by the lead | 60% | all 10 material |
| PR2 | 355 | +175 | 6.9% | all 10 material |
| PR3 | 357 | +17 | 0.0% | all 10 material, mostly small corrections |
| PR4 | 358 | +68 | 1.9% | all 10 material, with real correctness defects |
| PR5 | 361 | +27 | 0.0% | targeted, not a full round |

**Records:** [`planning/beads/README.md`][beads-readme], [`POLISH_BRIEF.md`][polish-brief],
[`ENRICH_BRIEF.md`][enrich-brief], [`planning/beads/polish/`][polish].

### Plan rounds 6–9, fed by bead polishing (2026-11-29)

Reading the plan one work order at a time found defects that five section-level rounds had missed. Most were
deliverables with no owner, milestones that disagreed between a section and the bead table, stages with no key
or class, and missing verbs.

**Delivered capability**
- Round 6: 188 defects (55 M, 115 R, 18 N). Refusals 625 and 711 allocated.
- Round 7: 36 defects. The bead DAG is the scheduling authority, and §57.6's acyclic-slice figure is marked
  historical (L7-02).
- Round 8: 18 defects. L8-07 corrected L7-05 and set the refusal registry at 272 codes.
- Round 9: 82 entries. Rulings L9-01..L9-07 allocated OPEN-GYM-STAT-7 (thin calibration bins) and ADR-LEAD-08
  (lane-scoped anchor rendering).

**Fixed during PR5**
- §25.7's LMDI example gives MDQ in MMDth/d. Its revenue figures need million Dth per day.
- Beads BD-095 (Epping's ceiling year and the chained July 2027 ceiling), BD-302 (seed kind and a misquotation)
  and BD-086 (a CLI path with no M0 handler).

**Lesson recorded (Appendix H.12):** defect counts fell from 188 to 36 to 18 while only Codex and Gemini
reviewed, then rose to 82 when Claude returned. A steady-state claim therefore needs a cross-family round in its
final pair.

**Records:** [R6][r6], [R7][r7], [R8][r8], [R9][r9], [PR5 apply table][pr5].

### Publication (2026-11-29)

**Delivered capability**
- A public GitHub repository with README, CHANGELOG, LICENSE (MIT with an OpenAI/Anthropic rider) and a
  `.gitignore`. The `.gitignore` keeps out local agent state, the bead snapshots, the assembly backups and the
  downloaded public datasets.

### Implementation bring-up and bridge integration (2026-11-30 to 2026-12-05)

**Delivered capability**
- Closed bootstrap foundation beads `BD-001`–`BD-007` and recorded `OPEN-001 (b)` owner decision `odr_open_001_b_20261202_01`.
- Built 28 active Rust workspace crates (`xtask` + 27 crates in `crates/`), including `fpline-core`, `fpline-formats`, `fpline-units`, `fpline-money`, `fpline-time`, `fpline-registry`, `fpline-envelope`, `fpline-runtime`, `fpline-object`, `fpline-ledger`, `fpline-projection`, `fpline-claim`, `fpline-authz`, `fpline-automata`, `fpline-forecast`, `fpline-verbs`, `fpline-service`, `fpline-cli`, `fpline-xbrl`, `fpline-harvest`, `fpline-filing`, `fpline-cos`, `fpline-tariff`, `fpline-regscreen`, `fpline-ratebase`, `fpline-crosswalk`, and `fpline-coupon`.
- Emitted the canonical TOML registries (`registries/{refusals,verbs,ids,flags,gates,questions,obligations}.toml` and `registries/automata/*.toml`) verified by `plan_lint.py --require-lmeaning --require-reg-parity` (TOML mode, 272 canonical refusal codes, baseline parity) and `plan_render.py --self-test` (39/39 pass).
- Unified `fpline-cli` on all 272 canonical refusal codes, added bare `fpline` NS-10 orientation and universal `--schema`/`--help`, and installed `gate.*`, `obligation.list`, `question.*`, `world.show`, and `survey.source.harvest` verbs.
- Implemented verified `FMT-PROJ-1` CRC32C+BLAKE3 warm-start checkpoints across `segments` and `fsqlite` projection backends with automatic log-tail recovery in `fpline-service`.
- Replaced the `fplined --role harvester` placeholder stub with a governed acquisition worker enforcing `OPEN-EBB-HARVEST`, `OPEN-DATA-KEY`, terms, robots, and host rate walls and writing CAS + `CELL-SRC` receipts.
- Wired `CELL-GATE` / `OB-M0-STOP` (`BD-097`/`BD-310`) and read-only `question.run` (`BD-048`/`BD-096`) in `fpline-service`, compacted `fpline-registry` under its 6.0 kLOC budget, admitted all 15 `fsqlite*` sibling riders in `deny.toml`, enforced `FD-CORE-00` algebraic leaf feature closure in `xtask check-stack-lock`, and implemented/activated `fpline-automata` (`BD-028`).

- Repaired the 174-row column shift in `registries/verbs.toml` (moving draft remap prose to `draft_remap`) and tightened `CanonicalVerbs::load` validation (`BD-951`/`BD-018`).
- Hardened `fplined` Unix-socket authentication with kernel `SO_PEERCRED`/`getpeereid` peer UID verification (`FPLINE-REF-305 WorldMismatch` on wire mismatch, `fpline-cli` defaulting `peer_uid` to kernel eUID, propagating `0o700` dir-permission errors), replaced fake static `stack_lock` and `gates.toml` digests with real embedded digests, wired `fpline-authz::RoleRegistry` (18 roles, `CHK-AUTHZ-CATALOG`), covered all 10 `CELL-*` contexts in `CHK-LEDGER-F2`, persisted certificates in `CELL-DEC`, added `tariff_doc` ingest + replay for `tariff.search`, wired `fpline-xbrl::xml::parse_xml` for `raw_xbrl`, added the `page700`/`cos` screen recipe wired to `fpline-cos::Page700Line`, added concurrent `fplined --role harvester --outbox` with checksummed daemon drain, and reported honest `replay.bundle.verify` / `GATE-RB-05` closure witness modes.
- Added atomic candidate-engine rollback and cached sealed-cut read digests in `fpline-projection`, fixed nonmajor `FilingForm::Form2A` acceptance in `fpline-ratebase` census and `fpline-regscreen` `ror_interval`, fixed odd FPT memo offsets for `block_size == 1` in `fpline-xbrl`, and excluded `crates/fpline-harvest/fuzz` from the root workspace manifest.
- Added pure-Rust strict RFC 3161 DER `TSTInfo` and RFC 6962 BLAKE3 Merkle inclusion receipt verifiers (`BD-038`) in `fpline-forecast`.
- Added D-14 append-only `SysSlot` (`sys_`) + `GATE-SYS-01/M0/coverage` (`BD-087`) and `PositionEvent` (`pev_`) dated calendar slice (`BD-088`) in `fpline-ratebase`.
- Compacted `fpline-service` non-test source LOC back under its 12,000-line budget (`BD-954`/`e2e_bd_956`) and registered `doctor.run` in the `fpline-cli` catalog (`BD-952`).

- Hardened Wave-2 audit fixes: fixed `evaluate_gate_rb05` `is_m0_release` argument (`true`) and strict `admitted_m0_inputs` 64-hex `Digest` validation in `gate_verbs.rs`; restored `cas_root` lineage, symlink/size bounds, `560` conflict detection, fail-closed JSON errors, supervisor commit, and anchor publish in `drain_harvester_outbox`; added `outbox_mode` `560` conflict checks and 64-char receipt-filename cap in `harvester.rs`; added full idempotency and persisted `effective_utc_ns` to `tariff_doc` ingest (fail-closed rebuild on corrupt deltas); made `fplined` `current_euid()` fail closed (no root UID `0` fallback); hashed all semantic payload fields in `SysSlot` (`BD-087`) and `PositionEvent` (`BD-088`), enforced Gregorian leap-year validation in `CalendarDate::new`, and made `none_found` coverage append-only; tightened `receipt_verify` (DER `AlgorithmIdentifier.parameters`, canonical `serialNumber`, optional tail TLV check, `<= 64`-node audit path bound, domain-separated `FPLSTH01` STH signing); enabled genuine `FPLMKL01` Merkle proofs in `IndependentTimeReceipt::validate_for` and wired `strict_receipt` + `receipt_verification_mode` into `fplined` `forecast.resolve`; tightened `CanonicalVerbs::load` to match standalone mode tokens (`G`/`S`/`L`/`GSL`).
- Added pure-Rust exact-integer `fpline-forecast::real_lane` covering `BD-093` (`RealLaneQuestion` + `RLQ-V-01` + unnamed `PublicCardSummary` + shortfall denominators), `BD-094` (`persistence × index`, `N-PERSIST`, `N-CLIM` baseline comparator arms with half-to-even rounding and lookahead refusal `208`), and `BD-444` (dual-clock D-26 early Q1 / calendar-2027 schedule and `AM-43` endpoint-only CRPS refusal `617`).
- Hardened Wave-3 fresh-eyes audit fixes across 7 crates: sealed `ProjectionCut` + warm checkpoint + `supervisor.set_projection_ready` + `_idem_*` delta fields on `tariff_doc` ingest (fixing immediate live `tariff.search`/`filing.query` `542 ProjectionUnavailable`); persisted `register_certificate` strictly before caching; moved `drain_harvester_outbox` after role auth, eliminated head-of-line blocking, added bounded file reads, `feed`/`cas_root` `560` checks, and partial-drain anchor publication; prevented `harvester` failed fetches from returning `AlreadyCompleted`, filtered `.json`-only in `outbox_mode` scan with `payload_blake3` check, widened filename hash suffix to 128 bits (`preserve_existing = true`), and released pending slots on CAS/outbox failure; fixed `forecast.resolve` `outcome_occurred: null` scoring (`201 MissingOutcome`), eliminated `0x30` vs ASCII `'0'` DER sniffing collision (`looks_like_der_rfc3161_token`), renamed unverified modes to `*_structural_sig_unverified`, added cross-world idempotency checks + `--strict-receipt` CLI flag + fail-closed `current_euid()` in `fpline-cli`, and switched credential/vault staging writes to `O_CREAT | O_EXCL` (`create_new(true)`); wired `tariff.ceiling.run`/`ratebase.screen.run`/`ratebase.known-answer.run` aliases and `gate.register` `input_digests`/`filing_cohort_digest`/`registry_digest` replay (fixing `FPLINE-REF-614` exit `7`); fixed `fpline-projection` candidate `rebuild_from_log`, `seal_cut` rollback, and gated `persist_segments_snapshot`; tightened `fpline-runtime` `unix_peer_uid` (`u32::MAX`/`pid==0` guard + target `#[cfg]`) and `fpline-registry` mode-token splitting; hardened `sys_slot` (`v2` framed coverage digest fixing pass/fail collision, D-14 quarterly-window & evidence binding, `340`/`561` refusal codes, unnamed `PublicSlotSummary`) and `position_event` (Gregorian validation on struct literals, `year <= 9999`, framed `canonical_digest_as_of`, monotone supersession, `none_found` non-coexistence); hardened `receipt_verify` (X.690 OIDs, DER `NULL` params, RFC 3161 optional-tail ordering, `Accuracy` ceiling -> `latest_defensible_unix_secs`), `ledger::validate_for` (DER `genTime`), `correct_resolution` (forbids promoting non-`Counted` to `Counted`), and `real_lane` (`505` overflow code, `RLQ-V-07`, `BD-094` `Y + R`/`Y + I*R` conditioning, calendar-year `N-CLIM` window, complete-filer denominators, independent D-26 pre-period disclosure, `CALENDAR_2027_START_UNIX` binding).
- Added pure-Rust `fpline-forecast::m0_register` (`BD-095`): pinned per-family receipt policies, exact `RM26-6` oil-index multiplier & `18 CFR 342.3` hundredth-of-a-cent ceiling arithmetic (`KA-RB-02/M0/ceiling-nowcast`), canonical `BDF-070` GTN XPress holdout exclusions (`not_registered{spec_unreviewed}`), `255 HindcastAsSkill` guard, `608` missed-cutoff exclusion manifest, unnamed public commitment manifest, and distinct-reviewer `GATE-CORE-12/M0/internal` audit.
- Hardened Wave-4 fresh-eyes audit fixes & live `GATE-CORE-12` wiring across 7 crates (`d614a40..a8c79ef`; remote `rch`: 307 unique tests passed, 0 failed, 3 ignored, 0 warnings + 204-crate feature-matrix `cargo check` covering `fpline-projection/fsqlite` and default no-`m0` `fpline-service` + `bd-956` smoke 6/6 non-`xtask` checks pass): wired `ServiceNode::set_receipt_signature_verifier` into `forecast.resolve` using `resolve_forecast_strict` (`rfc3161_der_sig_verified` / `rfc6962_merkle_sig_verified`, `608` on forged signatures, `effective_latest_receipt_unix_secs` recorded in CAS, automatic `Counted -> Nowcast` demotion when RFC 3161 fraction/accuracy crosses `target_start_unix_secs`); separated pure `tariff_doc` CAS bytes from `_idem_*`/`_idem_outcome` delta fields and guarded `set_projection_ready` with `!is_rebuilding()`; added typed `OutboxDrainError` (`KeyConflict` precedence, no filename substring spoof, `did_commit`/`did_rename` tracking, monotonic collision-free archiving, `read_dir` error propagation, non-string `feed` check), `try_register_certificate` (first-write-wins reconciliation), `(dev, ino)` TOCTOU checks in `read_bounded_regular_file` (reused in `load_plan_file`), `completed_bindings.json` + unrelated-corrupt-file tolerance + `None` `retry_after` on local harvester errors, deterministic `ExitCode::for_refusal` severity merge and `CRED_NONCE` in `fplined`, strict 64-hex `cohort_digest`, CAS digest parity on `gate.run --from-record`, `log_valid = false` on corrupt persisted gate digests, explicit `FPLINE_PEER_UID` `NotUnicode`/blank rejection in `fpline-cli`, and Linux PID-namespace-safe `unix_peer_uid`/`current_euid` (`uid == u32::MAX || gid == u32::MAX`) + symlink-aware `OsDurableFs::exists` + `rebuilding.is_none()` digest-cache gate in `fpline-projection`; pinned `TransparencyLog::checkpoint_root_digest` in `m0_register`, fixed sub-second double-rounding and trailing-byte downgrade in `receipt_verify`, added `earliest_defensible_unix_secs`, enforced exact `.5` `RoundingTie` (`505`) and `gcd` overflow avoidance, enforced `208`/`560`/`608` ordering, holdout hashing (`manifest.v2`), canonical `fc_` `registration_id`, and opening-set completeness in `audit_gate_core_12_m0_internal`, corrected `correct_resolution` refusal code (`608`, exit `7`, forbidding `Void/Withheld/Uncounted -> Nowcast` & no-ops), switched `PublicCardSummary` and `PublicSlotSummary` to 256-bit keyed-BLAKE3 blinded IDs (`OPEN-NAMING-PUBLIC`), fixed `N-PERSIST` window lookup for CY2027 prospective cards + `MissingIndex` + `YtdConditioned` lineage + same-year filer denominators + synthetic refusal retention in `real_lane`, tightened D-14 `SysSlot` rules (`BD-087`), and enforced `INV-TRF-04` paired `SettlementComeback`, dated settlements, kind-preserving supersession, and July-1 oil-index bounds in `position_event` (`BD-088`).
- Hardened Wave-5 fresh-eyes audit fixes, CAS re-poll deduplication, and M0 verb wiring across 7 crates (`2b5143c..e6b9c65`; remote `rch`: 310 unique tests passed, 0 failed, 3 ignored, 0 warnings across `ts1` + 159-crate default no-`m0` `fpline-service --all-targets` `cargo check` exit `0`, 0 warnings on `ovh-a` + `bd-956` smoke 6/6 non-`xtask` checks pass; all 7 bridge crate LOC budgets satisfied, `fpline-service` at `11,984/12,000`): closed the `ReceiptSignatureVerifier` downgrade bypass in `forecast.resolve` (always enforces `resolve_forecast_strict` when a verifier is installed, regardless of `strict_receipt`); separated pure `forecast.resolve` CAS payloads from `_idem_*`/`_idem_outcome` delta fields; replaced monolithic `completed_bindings.json` with immutable per-request checksummed `harvester/bindings/<req_digest>.json` (`preserve_existing = true`), deterministic sorted `read_dir`, and upfront `retry_after_deadline` validation (preventing permanent `345 FeedBusy` wedge on malformed HTTP `Retry-After`); wired live `stack.verify` (`BD-022`/`BD-045`), `survey.raw.register` (`BD-049`/`BD-050`, §47.3 admission + `ebb.`/case-normalized `host_class` guard + `G->305`), `survey.slot.register` (`BD-087`, `Owner` role, `CELL-DEC` append-only replay & blinded `public_summary`, `G->305`), and `gate.run GATE-SYS-01` (`evaluate_gate_sys01_m0_coverage`) end-to-end across `fplined` and `fpline-cli` (`catalog/verbs.toml` with reserved-record MCP exclusion + 7-segment canonical `fpline1:` example keys); fixed a real `CasStore::commit_root_with_fs` bug (`BD-024`) where re-storing unchanged raw bytes with updated `RawProvenance` (e.g., newer `retrieved_at_utc`) failed with a `.root` BLAKE3 mismatch instead of verifying and preserving the first-seen immutable manifest; fixed `anchor_lags_context` retry on certificate/outbox/idempotent replay, lazy bounded `processed_plans` archiving (`unique_archive_dest` with `NAME_MAX` truncation & `NotFound`-only free slot), non-`Harvester`/exit-severity `.max(...)` merging in `fplined`, strict `gate.run --from-record` field & `cited_prerequisites` parity, and deferred strict ASCII `FPLINE_PEER_UID`/`--peer-uid` (`!= u32::MAX`) parsing in `fpline-cli`; fixed BSD/macOS `nogroup` (`gid == u32::MAX`) in `unix_peer_uid`/`current_euid`, regular-file-only `OsDurableFs::exists`/`read_bytes` (rejecting live/dangling symlinks), and 64-step `STAGE_NONCE` probing (`BD-025`); hardened `looks_like_der_rfc3161_token` (BER `0x80`/`0xff`, oversized/truncated long-form lengths, `TimeStampResp`), `ForecastRegistration::validate`, `m0_register` `608`-excluded `used_commitments` + `ExclusionFingerprint` + substring holdout checks + `earliest_defensible_unix_secs` lookahead + `gcd` overflow prevention, `real_lane`/`sys_slot` domain-separated `public_id` tags & digest verification before `public_render`, `SYS-GAS-2` `Demoted -> Active` prohibition (`BD-087`), `INV-TRF-04` scoped 1-to-1 date-ordered comeback matching (`BD-088`), and `CanonicalVerbs` trailing-dot mode parsing & non-vacuous `owner` shift check (`BD-951`).
- Hardened Wave-6 fresh-eyes audit fixes (two passes), real pinned TZif snapshot, and final time/units M0 verb wiring across 8 crates (`0add0e9..9d73ac1`; remote `rch` on `ts1`: 364 passed, 0 failed, 3 ignored, 0 warnings across 63 suites + 159-crate default no-`m0` `fpline-service --all-targets` `cargo check` exit `0`, 0 warnings + `bd-956` smoke 6/6 non-`xtask` checks pass; all 7 bridge crate LOC budgets satisfied, `fpline-service` at `11,914/12,000`, `rem=+86`): replaced the static `tz_snapshot_digest` placeholder in `fpline-service` with the real embedded IANA `2026c` `America_Chicago.tzif` verified against its pinned BLAKE3 (`c297c8c6...`); wired `time.gasday.show` (`BD-016`, 23/24/25h NAESB 09:00 CCT synthetic reference tagged `qualified_tariff: false`), `units.basis.list` (`BD-014`, 19 declared `Unit` entries + 18 exact §38.2 rational constants), and `units.conversion.run` (`BD-014`, exact `i128` `Rational` arithmetic, zero `f64`, refusing `FPLINE-REF-181` on implicit HV, `180` on incompatible/unacknowledged gas-or-liquid base, `184` on undeclared unit) unconditionally across `fplined` and `fpline-cli` (leaving `lane.show` as the remaining unwired §23 M0 verb); fixed `gate.run GATE-SYS-01` authorization (requires `OperatorRead`, closing `PublicRead` lane-blinding oracle) and unknown `cut_anchor_id` (`561`), mandatory canonical `fpline1:` keys via `begin_keyed_write` for `survey.raw.register`/`survey.slot.register`, `host_class` allowlist & `is_ascii_hexdigit` `raw_hex` guard (`"+a+b"` rejected), strict numeric `replay_gate_records` / `--from-record` parity, `harvester` pre-reserve `bindings/` check surviving absent `governor.chk`, strictest valid multi-`Retry-After` deadline, and guaranteed governor settlement on post-reserve binding publish failure, `unique_archive_dest` traversal rejection & extension preservation, `anchor_lags_context` full `ContextHead` & startup double-publish fix, `fpline-cli` `FPLINE_PEER_UID` bypass gating, `--credential-file` strict `peer_uid` check, `stack.verify` embedded `StackSnapshot::digest()` default, and valid minimal `SlotEvidence` examples; hardened `OsDurableFs` (`path_present`, `write_temp_exclusive`, atomic hard-link `link_exclusive`, `O_NOFOLLOW | O_NONBLOCK` + `(dev, ino)` `read_bytes`, `BD-025`) and `CasStore` (symlink fail-closed reloads/reads/commits, pre-dedup `encode_frame`, dedup `flush_dir`, narrowed mismatch fallback, `BD-024`); fixed `m0_register` overflow-free `round_mul_div_u128_no_tie` (handling `r >= d`, `i128::MAX`, and `checked_mul(2)`), `ExclusionFingerprint` (`receipt_kind`/cutoffs), separator-normalized `is_holdout`, `looks_like_der_rfc3161_token` (incl. 2-byte `[0x30, >=0x80]` & whitespace/hex separation), sorted-unique `ForecastRegistration::source_digests`, forged `card_id`/`record_id` `public_render` checks, `SYS-GAS-2` `108 EditNotSupersede` precedence (`BD-087`), `INV-TRF-04` comeback deduplication (`BD-088`), and single trailing-dot stripping in `CanonicalVerbs` (`BD-951`).
- Hardened Wave-7 fresh-eyes audit fixes (two passes), symlink-safe `OsDurableFs::read_bytes` migration, and `lane.show` M0 verb wiring across 9 crates (`3dd0095..d1f5785`; remote `rch` on `ts1`: 373 passed, 0 failed, 3 ignored, 0 warnings across 67 suites + 159-crate default no-`m0` `fpline-service --all-targets` `cargo check` exit `0`, 0 warnings + `bd-956` smoke 6/6 non-`xtask` checks pass; all 7 bridge crate LOC budgets satisfied, `fpline-service` at `11,980/12,000`, `rem=+20`): wired canonical `lane.show` (`fpline lane show <id> [--venue <venue>]`, `BD-037` / `Q-CTRL-02`) behind `#[cfg(feature = "m0")]` across `fplined` and `fpline-cli`, reaching 100% canonical daemon M0 verb wiring, backed directly by `fpline_claim::guard_lane_show`, `Label`, `Restriction`, `DisclosurePolicy`, `Existence::ContentOnly`, and `request_declassification_m0()` (refuses `FPLINE-REF-408 ControllerFacingLive` exit 7 on controller/console/scada ids or venues; byte-identical suppressed `not_found` wire output with zero existence oracle for unauthorized callers and `--venue public` previews; least-privilege per-compartment entitlements matching `explain.id`); replaced all 8 remaining raw `fs::read` calls in `fpline-projection` and `fpline-service` (`snapshot.fproj`, active segment, `node_state.json`, `anc_*.json`, `idempotency.json`, `governor.chk`, forecast vault) with `symlink_metadata` + `OsDurableFs::read_bytes` (note `fpline-ledger` still has raw `fs::read` deferred); fixed `HarvesterEngine` unconditional pre-reserve scan across `CELL-SRC`/`outbox/`/`processed_outbox/`/`bindings/` even when `governor.chk` is absent (`A-HIGH #1`), fail-closed corrupt bindings even with matching `outbox/` (`A-#6`), post-reserve settlement across every error path incl. write-ahead checkpoint failure, and combined `bind_res`/`gov_res` errors; added `IdempotencyTable::is_dirty()` + `flush_replay_durability` (strict `505` on non-ledger persist failure and lagging anchors; best-effort sidecar heal on ledger-backed cells preserving `service_contract`); mapped unknown zones in `time.gasday.show` to `FPLINE-REF-184` (`ExitCode::DomainLaw`), emitted `hours: null` on non-integral historical transitions (tested `1883-11-18`, `86964s`) with `is_offset_transition`; enforced `fpline_units::Repr::validate` (`0 K`, `<= 0 Pa`, out-of-range `fraction`) and overflow-free `(int_p, rem)` `format_terminating_decimal` in `units.conversion.run`; rejected trailing `'/'` and `'/.'` in `unique_archive_dest`; wired `candidate_commit` alias into `gate.run` (`--from-record`, `GATE-RB-01`, `GATE-RB-05`), rejected `-0`/leading zeros in `strict_json_u64`/`i64`, and required exact untrimmed `ClaimKind` & strict `req_str`; gated `offline_public_snapshot` in `fpline-cli` on non-empty trimmed path and synced `verbs.toml` refusals (`184`, `505`, `forecast.resolve`); hardened `CasStore` (`any_preserved` `flush_dir`, chunk symlink & `.obseal` filename reload checks, `checked_add(1)` on `next_obligation_seq`, symlink `VerificationFailed` vs `MissingChunk`, narrowed `is_existing_digest_mismatch`) and `OsDurableFs` (`UnlinkFailed` propagation, `'existing durable file '` detail prefix, exact `libc-0.2.189` `O_NOFOLLOW | O_NONBLOCK` flags across BSD/Apple/Linux/Android/illumos/Solaris with `compile_error!` fallback); hardened `looks_like_der_rfc3161_token` (depth-64 nested loop, multiline ASCII false-positive fix), `m0_register` 1..=4 delimiter-window holdouts & `registration_fingerprints` (`560` on already-registered key mutations), `real_lane`/`sys_slot` stateless `public_render` validation + fixed both false-green constant `&[0x42; 32]` blinding-key tests, `SYS-GAS-1`/`2` `108` precedence, `INV-TRF-04` independent `legal_fact_id`/`legal_fact_digest` comeback conflict rejection + symmetric moratorium dedup, and `CanonicalVerbs` Unicode hyphen/apostrophe & owner punctuation trimming.
- Hardened Wave-8 fresh-eyes audit fixes (two passes, 23 findings) and workspace symlink/durability/TZif gap closures across 12 crates (`5195e2c..c9d89a5`; remote `rch` on `ts1`: `j-30142547074483104` 638 passed, 0 failed, 4 ignored, 0 warnings across 97 suites / 73 non-empty + `j-30142547074483109` 159-crate default no-`m0` `fpline-service --all-targets` `cargo check` exit `0`, 0 warnings + `bd-956` smoke 6/6 non-`xtask` checks pass; all 7 bridge crate LOC budgets satisfied, `fpline-service` at `11,982/12,000`, `rem=+18`, `fpline-registry` at `5,996/6,000`, `rem=+4`): flushed parent dir on `PersistFault::UnlinkFailed` in `publish_durable_with_fs`, exported shared `EXISTING_DURABLE_FILE_PREFIX`, narrowed default `write_temp_exclusive` error matching, and added shared `OsDurableFs::read_bytes_bounded` (reused by both `fpline-service` and `fpline-cli`, replacing raw `File::open`); flushed `roots_dir` when `commit_root_with_fs` preserves an existing root, rejected non-canonical/uppercase `.chunk`/`.root` filenames on reload, and guarded `stage_bytes_with_fs` with `checked_add(1)`; replaced all 14 raw `fs::read` calls in `fpline-ledger` (`store.rs` + `recovery.rs`) with `is_regular_present` / `OsDurableFs::read_bytes`, replaced `recovery.rs` `write_atomic` with `publish_durable_with_fs`, failed closed on symlinks in `copy_tree_files`, blocked ERB `s.context` and `cas_root:` path traversal, blocked `"+a"` in `parse_hex32`, and sorted all 5 `read_dir` loops; mapped delete-race `NotFound` in `fpline-projection` reload to `SnapshotRejectReason::Missing` and tested valid exported `.fproj` symlink rejection; guarded the final 2 workspace raw `fs::read` call sites (`fpline-coupon/src/oracle.rs`, `fpline-filing/src/reg_quote.rs`) with `symlink_metadata` and `Component::Normal`-only relative paths; exposed real TZif `tt_isdst` + POSIX DST state via `ZoneDatabase::is_dst_at` so `time.gasday.show` distinguishes DST transitions from non-DST standard-offset shifts (`1936-02-29`, `1936-11-14`); hardened `handle_lane_show` (`--venue external` entitlement suppression, `erb_` role/internal/same-world gating + `Digest::parse_hex`, pre-`MissingId` compound/scoped controller token `408` wall), `HarvesterEngine` (unconditional `CELL-SRC` / outbox corrupt-JSON `Err` even when `governor.chk` is absent; `prev_governor` rollback on pre-rename write-ahead checkpoint faults and `complete(Failure)` settlement on `DirFlushFailed`), `gate.register` exact untrimmed `ClaimKind`, `repair.prepare`/`repair.run`/`filing.ingest` replay durability across all 10 `CELL-*` contexts, `verbs.toml` refusal parity, and top-level `fpline --help` M0 commands; replaced vacuous `henv.get("human")` with full `encode_line()` + `reply.human` assertions; hardened `fpline-forecast` iterative DER/binary-TLV sniffing, Unicode dash holdouts, and fixed both false-green `extra_cutoff_unix_secs` tests; tightened `fpline-ratebase` `INV-TRF-04` cross-kind order digest checks and stateless `SysSlot` `108` precedence; and extended Unicode dash/quote handling in `CanonicalVerbs` (`0` net LOC).
- Hardened Wave-9 fresh-eyes audit fixes (two passes, 23 findings) and achieved **zero raw `fs::read`/`fs::read_to_string`/`fs::write`/`File::create`** across all 27 workspace crates (`45fa045..5d8f215`; remote `rch` on `ts1`: `j-30142547074483192` 639 passed, 0 failed, 4 ignored, 0 warnings across 97 suites / 73 non-empty + `j-30142547074483195` 159-crate default no-`m0` `fpline-service --all-targets` `cargo check` exit `0`, 0 warnings + `bd-956` smoke 6/6 non-`xtask` checks pass; all 7 bridge crate LOC budgets satisfied, `fpline-service` at `11,988/12,000`, `rem=+12`, `fpline-registry` at `5,996/6,000`, `rem=+4`): blocked `prepared.erb_id` path traversal (`../../pwn`, `/tmp/...`) and mismatched `.erb` filenames in `fpline-ledger/src/recovery.rs`; replaced every symlink-following `.is_dir()`/`.exists()` check in `recovery.rs` (`prepare`/`load`/`backup`/`verify`/`restore`/`copy_tree_files`/`count_files_recursive`) with `symlink_metadata`-backed `is_real_dir_present`, `check_real_subdir_chain`, and `ensure_real_dir`/`ensure_real_subdir` (blocking destination write escapes, `erb/` read escapes, and dangling-symlink silent skips); rejected symlink `.ledger.lock` and context dirs + non-canonical `gen-+`/`gen-1` segment filenames and added pure side-effect-free `LedgerStore::compute_repair_plan`; unified `repair.run` keyed and unkeyed replay via shared `finish_repair_replay` (closing unkeyed `is_rebuilding()` wedge and dirty `idempotency.json` skip); made `repair.prepare` restart replay re-hydrate reproducible plans using persisted `affected_anchors` in `outcome_json` (refusing `561 StaleAnchor` without degrading healthy contexts once ledger heads move); eliminated the final two workspace raw `fs::read`/`fs::read_to_string` sites in `fpline-coupon/src/oracle.rs` and `fpline-filing/src/reg_quote.rs` with `O_NOFOLLOW | O_NONBLOCK` + `(dev, ino)` bounded reads, intermediate directory symlink traversal checks, `.oracle.lock` symlink guards, and 64-probe `create_new(true)` staging writes in `oracle.rs`; closed `gate.register` non-string default coercion (`outcome: false -> PASS`, `claim_kind: 123 -> K`) and whitespace-padded `stage`/`commit`/`profile` (`201`); tightened `lane.show` controller wall (`trim_matches(is_ascii_digit)` catching `scada1`/`ctrl0`/`1scada`/`control_room1`, checking before non-string `venue` `201`) and fixed `cert_` `owning_context` (`CELL-DEC`) + uppercase 64-hex `digest_hex`; failed closed on missing `request_id` JSON and ordered `first_scan_err` before `matched` in `HarvesterEngine` + `drain_one_outbox_file`, added `preserved_existing` dir flushes for outbox/bindings, and propagated `dir.sync_all()` + non-`NotFound` `pending_plans` `read_dir` errors in `fplined`; synced missing canonical refusal codes across 9 `fpline-cli/catalog/verbs.toml` entries and isolated `offline.rs` from `FPLINE_SOCKET`/`FPLINE_CREDENTIAL_FILE`; enforced TZif footer `is_dst` continuity, UTC-coincident POSIX rule rejection, and TZif v3 extended hour-167 `year - 2..=year + 1` scanning with direct `is_dst_at` tests; closed `looks_like_der_rfc3161_token` constructed universal tag (`0x28/0x2b/0x32/0x34/0x35/0x39..=0x3f`), truncated/malformed sibling, and high-tag `0x5f` gaps; enforced symmetric `legal_fact_id <-> legal_fact_digest` bijection across all visible in-scope `INV-TRF-04` events; stripped Unicode curly quotes in `CanonicalVerbs` `owner` checks (`0` net LOC); rejected symlink CAS dirs, non-UTF-8 entries, and `obseal_+` suffixes in `CasStore`; narrowed `fpline-projection` delete-race `NotFound` fallback; excluded negated `"no such file exists"` phrases in default `DurableFs::write_temp_exclusive`; and replaced 3 false-green tests (`RacingRootFs`, `+a` hex lookup, nested `sym_dir/out_bak` `SameFailureDomain`).

**Known open**
- Milestone M0 qualification gates (`GATE-CORE-*`, `GATE-RB-*`) remain open until live verification closes them.
- `xtask check-deps --live` remains blocked by upstream `asupersync =0.7.0` / `fsqlite-{func,pager,wal}` transitive `rand` dependencies and `franken-{decision,evidence,kernel}` license-file packaging vs `L-4` (`BD-950`).
- External-host harvest runs beyond loopback fixtures, `BD-232` manual terms readings, native macOS `mmini` `dsr` lanes `L3`/`L4` (`BD-008`), and M1–M6 simulator/gym/accounting crates remain open.

## Closed workstreams

Bootstrap foundation beads `BD-001`–`BD-007` (plus 2 bootstrap chores) are closed in `.beads/issues.jsonl` (9 of 372 beads closed; bridge beads `BD-950`–`BD-956` and active M0 beads are in progress or `batch_pending` awaiting orchestrator verification). Each planning round's workstream remains linked above.

## Representative commits

- [`10ec1fa`](https://github.com/Dicklesworthstone/franken_pipelines/commit/10ec1fabaa68503e4dc727359c7ef6a77f7da664): the publication commit. It carries the whole history above as files, because the project had no git history before it.

## Notes for agents

- **Start with** [`README.md`](README.md), then Part 0 of the plan, then `br ready --json`.
- **When sources disagree,** §0.8 governs: the binding spines rank above the ADRs and lead rulings, and those rank
  above the Parts.
- **Edit the drafts, not the plan.** The assembled plan is regenerated from `planning/draft/P*.md`.
- **Change beads only with `br`,** and read the graph only with `bv --robot-*`.
- **Implementation status:** Active M0 implementation on `main`; see [README.md](README.md#honest-status) and the latest dated release entry above for verified scope and remaining blockers.

[review]: https://github.com/Dicklesworthstone/franken_pipelines/tree/main/planning/review
[beads-readme]: https://github.com/Dicklesworthstone/franken_pipelines/blob/main/planning/beads/README.md
[issues]: https://github.com/Dicklesworthstone/franken_pipelines/blob/main/.beads/issues.jsonl
[p9]: https://github.com/Dicklesworthstone/franken_pipelines/blob/main/planning/draft/P9_appendices.md
[research]: https://github.com/Dicklesworthstone/franken_pipelines/tree/main/planning/research
[brenner]: https://github.com/Dicklesworthstone/franken_pipelines/tree/main/planning/brenner
[mor]: https://github.com/Dicklesworthstone/franken_pipelines/tree/main/planning/mor
[mor-claims]: https://github.com/Dicklesworthstone/franken_pipelines/blob/main/planning/mor/MOR_CLAIMS.jsonl
[idea]: https://github.com/Dicklesworthstone/franken_pipelines/blob/main/planning/idea_wizard/IDEA_WIZARD_ROUND1.md
[assemble]: https://github.com/Dicklesworthstone/franken_pipelines/blob/main/planning/tools/assemble_plan.py
[lint]: https://github.com/Dicklesworthstone/franken_pipelines/blob/main/planning/tools/plan_lint.py
[review-brief]: https://github.com/Dicklesworthstone/franken_pipelines/blob/main/planning/review/REVIEW_BRIEF.md
[r1]: https://github.com/Dicklesworthstone/franken_pipelines/blob/main/planning/review/R1_LEAD_DECISIONS.md
[r2]: https://github.com/Dicklesworthstone/franken_pipelines/blob/main/planning/review/R2_LEAD_DECISIONS.md
[r3]: https://github.com/Dicklesworthstone/franken_pipelines/blob/main/planning/review/R3_LEAD_DECISIONS.md
[r4]: https://github.com/Dicklesworthstone/franken_pipelines/blob/main/planning/review/R4-cod2.md
[r5]: https://github.com/Dicklesworthstone/franken_pipelines/blob/main/planning/review/R5_LEAD_DECISIONS.md
[r5ext]: https://github.com/Dicklesworthstone/franken_pipelines/blob/main/planning/review/R5-ext1.md
[r6]: https://github.com/Dicklesworthstone/franken_pipelines/blob/main/planning/review/R6_LEAD_DECISIONS.md
[r7]: https://github.com/Dicklesworthstone/franken_pipelines/blob/main/planning/review/R7_LEAD_DECISIONS.md
[r8]: https://github.com/Dicklesworthstone/franken_pipelines/blob/main/planning/review/R8_LEAD_DECISIONS.md
[r9]: https://github.com/Dicklesworthstone/franken_pipelines/blob/main/planning/review/R9_LEAD_DECISIONS.md
[pr5]: https://github.com/Dicklesworthstone/franken_pipelines/blob/main/planning/beads/polish/PR5/APPLY.md
[polish]: https://github.com/Dicklesworthstone/franken_pipelines/tree/main/planning/beads/polish
[polish-brief]: https://github.com/Dicklesworthstone/franken_pipelines/blob/main/planning/beads/POLISH_BRIEF.md
[enrich-brief]: https://github.com/Dicklesworthstone/franken_pipelines/blob/main/planning/beads/ENRICH_BRIEF.md
