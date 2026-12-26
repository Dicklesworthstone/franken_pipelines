# Crate Contract: fpline-lab

- Crate: fpline-lab
- Layer: T
- Subsystem: Coupon (LabRuntime)
- First ship: M0
- Bead: BD-029
- **Earliest consuming bead:** `BD-031` (`fpl-bd-031-2wa`)
- Direct dependencies: asupersync (FD-AS-00 git revision `08e29920`, version 0.7.0, `default-features = false`,
  features `full-runtime` and `native-runtime`), fpline-core, fpline-formats, fpline-runtime

## Purpose

Provide the deterministic protocol-testing harness built on `asupersync` 0.7.0's
`LabRuntime` and `DporExplorer` so protocol implementers and reviewers can reproduce
any virtual-time schedule or crash/durability fault from its pinned case identity
(seed, starting digests, `BuildProfile`, fault recipe, and schedule identity).
Separate from the Cx-free integer-tick discrete-event episode clock (`§39.9`).

## Inputs

- Case identities (`CaseIdentity`): `u64` seed, starting input/state/code/stack-lock
  BLAKE3 digests, admitted `BuildProfile`, protocol ID, schedule ID, and `FaultRecipe`.
- Seed profiles (`LabProfile::Ci` covering seeds `0..=999` inclusive with no-fault and
  every applicable boundary fault; `LabProfile::Nightly` configuring `10_000` DPOR cases).
- Reference protocol manifests and §39.9 basic schedules under `fixtures/lab/`.
- Pinned 12 runtime-fed oracle names from `asupersync::lab::oracle::registry::LAB_RUNTIME_FED_ORACLE_NAMES`.

## Outputs

- Per-case `CaseEvidence` recording virtual time (`vt_ns`), separate non-identity
  wall-clock `elapsed_ms`, targeted fault signal, reached `reserve`/`commit`/`publish`
  boundaries, catching control (or `"missed"`), all 12 runtime-fed oracle observations,
  reconciled batch ID, canonical `LabTrace`, BLAKE3 `trace_digest`, and any propagated
  target refusal code/exit.
- Byte-stable canonical trace serialization (`to_canonical_bytes`/`from_canonical_bytes`,
  `FPLINE-LAB-TRACE/1`: 7-field header, 8-column event rows including exact escaped detail fields)
  and `verify_replay` divergence diagnostics preserving both traces on mismatch.
- `MatrixSummary` (1,000-seed CI coverage), `DporSummary` (DPOR equivalence classes and
  per-boundary visit counts), declarative `lab_test!` manifests (`LabTestManifest`), and
  self-checked `FMT-TESTLOG-1` (`fpline.testlog/1`) NDJSON records via `fpline-formats`.
- The eight-record parent log pins ten case logs by canonical trace digest.
  For a parent at `run.ndjson`, the case logs range from
  `run.ndjson.ci_000_099.ndjson` through `run.ndjson.ci_900_999.ndjson`.
  Each has 2,000 case rows plus its own start and end, within the BD-013
  32 MiB limit. The script returns both raw and trace digests. The case rows
  record twelve runtime observations, the reached boundaries, batch, actual
  control, propagated refusal and exit, and both executions' final state,
  trace and virtual time. Divergence rows retain both serialized traces.

## Invariants

- Exact replay of the same `(seed, inputs, state, code, stack_lock, build_profile, chaos,
  protocol, schedule, fault_recipe)` yields the exact same canonical BLAKE3 `trace_digest`
  (bound to the full 256-bit `CaseIdentity::identity_digest()` and full 64-hex `input_digest`).
- Virtual time (`vt_ns`) is monotonic non-decreasing and completely independent of host
  wall-clock duration (`elapsed_ms` is excluded from `LabTrace` and `trace_digest`).
- Independent non-authority no-op tasks never alter the canonical authority `trace_digest`
  or final committed state digest.
- Only the 12 runtime-fed `asupersync` 0.7.0 oracles count (`task_leak`, `obligation_leak`,
  `quiescence`, `loser_drain`, `finalizer`, `region_tree`, `deadline_monotone`,
  `cancellation_protocol`, `cancel_correctness`, `down_order`, `supervision`,
  `reply_linearity`). Any missing oracle observation fails with `oracle_missing`.
- Any fault recipe whose target boundary (`reserve`, `commit`, or `publish`) is not
  reached fails with `boundary_not_reached`; no case passes vacuously.
- The CI catalog runs the 20 recipes twice for each seed, counting the 20,000
  original cases separately from their 20,000 replays. An interrupted attempt
  stops at its fault boundary. A replay must reach publication. This requires
  20,000 reserve visits, 17,000 commits attempted and 10,000 publish visits
  across the original cases. Each partition is settled under its original
  batch ID. A restart must advance the writer and projection generations,
  keep operations available and refuse a fresh read during rebuild. A storage
  fault requires the actual supervisor refusal and a degraded writer.
- `fpline-lab` is confined to Layer `T` (never linked into `K`/`E` crates or shipped
  product `BuildProfile` closures `m0` / `m0-kill-fsql`).
- Covered `asupersync` lab runs operate under owner decision `odr_open_001_b_20261202_01`.

## Refusals

- No new product CLI/MCP verbs, keys, or refusal codes are introduced (`BD-029`).
- Target protocol refusals from `fpline-runtime` propagate with their exact numeric code
  and exit status unchanged (for example `505 Indeterminate` -> exit `9`,
  `542 WriterDegraded` -> exit `4`).
- Linking `fpline-lab` / `asupersync::Cx` into a `K` or `E` crate is refused with
  `502 CxOutsideConfined` (exit `8`) by `xtask check-cx` (`BD-005`).

## Determinism class

Exact for `LabTrace`, `vt_ns`, `FaultDurableFs` state, and canonical BLAKE3 trace
digests under pinned `(seed, inputs, code, stack_lock, profile, fault_recipe, schedule)`.
Wall-clock `elapsed_ms` is operational telemetry strictly outside trace identity.

## Evidence class of outputs

Deterministic virtual-time protocol verification evidence and `FMT-TESTLOG-1` NDJSON
step logs. Schedule exploration does not certify wall-clock latency SLOs (which are
measured separately on the `OPEN-SUB-4` reference host).

## Validity domain

Single-process deterministic `LabRuntime` execution on `asupersync` 0.7.0 (`default-features = false`)
with bounded step limits (`max_steps`), bounded trace buffers (`trace_capacity`), and
explicit in-memory `FaultDurableFs` PO-TRENCH-9 fault simulation.

## Oracles

- Exact 12 runtime-fed oracles exported by `asupersync::lab::oracle::registry::LAB_RUNTIME_FED_ORACLE_NAMES`
  (`asupersync` 0.7.0, pinned in `fixtures/lab/oracles-asupersync-0.7.0.toml`).
- Reference `reserve -> commit -> publish` protocol manifest in `fixtures/lab/protocol-faults.toml`.
- §39.9 basic schedules (`writer_restart`, `projection_restart`, `harvest_cancellation`)
  in `fixtures/lab/basic-schedules/manifest.toml`.
- Unit, property, golden, negative, and E2E suites in `crates/fpline-lab/tests/` and
  `tests/e2e/bd-029-lab-matrix.sh`.
- The script's reader reconstructs each declared authority trace and durable
  file set from the catalog and run inputs. It validates all eleven logs before
  publishing the parent at a fresh output path. `FPLINE_DPOR_RUNS` selects a
  sample of 100 by default or 10,000 for nightly coverage.
- Downstream `fpline-coupon/tests/bd029_case_evidence.rs` reads the same set
  via `FPLINE_BD029_SOURCE` (path to the parent), or emits a fresh run. It
  validates each log under BD-042 with the registered recipe controls and
  independent fixture pins, stores it in the BD-024 CAS and verifies readback.
  The CAS root, flat byte digest and trace digest have different meanings.

## Known gaps

- **Per-step `FaultDurableFs` write-corruption model & crash rollback:** `FaultDurableFs`
  tracks volatile `files`, `flushed_inodes`, `pending_unlinks`, and crash-durable
  `durable_files` (rolled back by `simulate_crash()` on un-synced writes/renames/unlinks),
  and enforces `OsDurableFs` fault variants. `LostUnflushedWrite` and
  `ReorderedUnflushedWrite` also perturb staged bytes on single `write_temp` calls so
  `publish_durable_with_fs`'s pre-flush checksum readback detects single-write corruption;
  multi-file cross-context spine crash recovery across 1,000 seeds is tested in `BD-031`.
- **DPOR reporting:** `DporSummary` reports `unique_classes` (exact `asupersync`
  `TraceMonoid::class_fingerprint()` count) separately from `distinct_orders` (unique
  observed sequential task interleavings) without conflating the two, and replays every
  unique discovered seed with all 12 runtime-fed oracles enabled (since upstream
  `DporExplorer::run_once` enables only its 5 built-in invariants).
- **Attribute proc-macro `#[lab_test]` deferred:** This crate provides the declarative
  `lab_test!` macro and typed `LabTestManifest` registry instead of a `#[lab_test]`
  attribute proc-macro. Adding a separate proc-macro crate would violate `check_budgets`'s
  75-crate map invariant (`active + planned == 75`), and enabling `asupersync/proc-macros`
  would violate `franken-stack.lock` `FD-AS-00`, which admits only `full-runtime` and
  `native-runtime` (BD-950), and introduce `asupersync-macros` (not currently in `Cargo.lock`
  or `deny.toml`).
- Downstream integration suites (`BD-030` `GATE-CORE-10`, `BD-031` 1,000-seed real
  authority-spine fault injection, `BD-042` full V-01..V-22 Rust validator, `BD-109`
  `GATE-TRENCH-LAB-01`, `BD-147` gym world loop) belong to their respective beads.
