# Crate Contract: fpline-runtime

- **Crate:** `fpline-runtime`
- **Layer:** `R`
- **Subsystem:** `Trench`
- **kLOC TARGET:** `8.0`
- **First-ship milestone:** `M0`
- **Authoring bead:** `BD-022`
- **Earliest consuming bead:** `BD-024` (`fpl-bd-024-zi9`)

## Purpose

Implement the admitted M0 Trench structured-concurrency runtime on `asupersync` 0.7.0
(`default-features = false`, FD-AS-00), providing §39.9 region capability narrowing,
Spork supervision (`one_for_one` node, `rest_for_one` storage, 5 restarts per 60 s),
budget enforcement and uncertain batch-id reconciliation, and the single shared
`publish_durable` persistence helper used by `fpline-ledger` (BD-023) and
`fpline-object` (BD-024).

## Inputs

- Root `asupersync::Cx` narrowed monotonically into §39.9 region capability sets.
- Context writer registrations (`INV-SUB-08`), failure reports (`ChildFailure`),
  virtual timestamps (`u64` nanoseconds), and batch submissions scoped to principals.
- Filesystem paths, canonical payload bytes, `IntegrityCheck` (`BLAKE3` or `CRC32C`),
  and `DurabilityClass` (`Durable`, `Checkpoint`, `Episodic`).

## Outputs

- Type-narrowed `Cx<TargetCaps>` instances whose widening is statically rejected.
- `NodeSupervisor` state, `DoctorSnapshot`, `RegionFailureTrace` with portable BLAKE3
  digest, `CommitOutcome`, `BatchStatus`, `EpisodicBuffer` checkpoints, and
  `SimworkerRunOutcome`.
- `DurableName` proof tokens and `BackendManifest` (canonical bytes and BLAKE3 digest)
  from `publish_durable`.

## Invariants

- `#![forbid(unsafe_code)]`; `asupersync` pinned by FD-AS-00 to git revision `08e29920` of main (version 0.7.0,
  BD-950) with `default-features = false` and features `full-runtime` and `native-runtime`.
- `HarvestRegion` is the sole `REMOTE`-capable region; `OperationsRegion` is `fplined`'s
  sole `RANDOM`-capable region; `LawRegion` and `EngineRunRegion` carry `[0,0,0,0,0]`.
- `NodeRegion` is `one_for_one` (storage failures never restart `OperationsRegion`);
  `StorageRegion` and `AuthorityRegion` are `rest_for_one` (writer restarts restart
  downstream projections).
- A writer stopped by a `PersistenceFault` or exhausting 5 restarts/60 s enters
  read-only degraded mode (`542 WriterDegraded`, exit 4) and is never silently restarted.
- `publish_durable` strictly executes write-temp -> read/verify -> flush-file
  (`F_FULLFSYNC` on Darwin via `File::sync_all`, `fsync` on Linux) -> atomic rename ->
  flush-dir, and never yields `DurableName` on any fault.
- Reusing an identical existing file verifies its bytes and flushes the file and
  directory again before returning a new receipt, preserving the inode. A matching
  file left by a failed publication does not establish the earlier attempt's outcome.
  This also applies when a peer wins the exclusive link after staging. The OS
  backend bounds verification by the candidate size and syncs the same open
  file it verified. A failure to unlink the losing stage prevents acknowledgement.
  On Unix it checks the device and inode of staged names before installation
  and cleanup. These checks assume cooperating writers on the supported host.
- `EpisodicBuffer` checkpoints early when over 1 ms and never drops a batch.

## Refusals

- `FPLINE-REF-501` `SecondAsupersyncId` (exit 8)
- `FPLINE-REF-502` `CxOutsideConfined` (exit 8)
- `FPLINE-REF-505` `Indeterminate` (exit 9) — uncertain Durable commit after submission
- `FPLINE-REF-506` `SimworkerFailure` (exit 4) — exceeded 16 GiB / 8 cores / 3,600 s
- `FPLINE-REF-540` `ProjectionBehind` (exit 4)
- `FPLINE-REF-541` `ProjectionRebuilding` (exit 4)
- `FPLINE-REF-542` `WriterDegraded` (exit 4)
- Definite proven no-commit returns exit 6 (distinct from 505 exit 9).

## Determinism class

- `Exact` for capability rows, supervisor decisions, budget/refusal outcomes, and
  `DoctorSnapshot`.
- `BitwisePortable` for `BackendManifest`, `DurableName`, and `RegionFailureTrace`
  digests using `fpline-core::hash` portable BLAKE3.

## Evidence class of outputs

- Runtime supervision, trace digests, and `BackendManifest` carry `CandidateOnly`
  persistence support status under OPEN-SUB-13; they never claim deployment durability
  without matching independent `GATE-TRENCH-LAB-01` evidence and a support ADR.

## Validity domain

- Single-host M0 Trench runtime (`epoch = 0`, one authorized writer per context).
- Requires `OPEN-001 (b)` owner decision (`odr_open_001_b_20261202_01`) for covered
  `asupersync` builds and tests.

## Oracles

- `crates/fpline-runtime/tests/runtime_contract.rs` exercises compile-time narrowing,
  capability denials, 5-restart/60 s window escalation, `one_for_one` / `rest_for_one`
  isolation, `505` vs exit-6 commit reconciliation, 1,000-batch episodic conservation,
  simworker budget cancellation (`506`), exact 5-step `publish_durable` call ordering,
  and all `PersistFault` injections on both a recording shim and the real OS filesystem.
  Preserved-file regressions also cover a visible rename followed by a failed
  directory flush, repeated file/directory flush failures, and byte mismatch.
  The `competing_publish` tests use an actual competing hard link, including
  cleanup and sync errors, oversized winners, staged-name replacement, and
  the supervisor and batch-status response to a failed winner sync.

## Known gaps

The shared publisher uses bounded reads for existing and newly staged files.
`OsDurableFs` checks file length and caps the read itself, including concurrent
growth. Other `DurableFs` adapters remain source-compatible through a default
method, but must override it to enforce a bound before allocation.

- Full per-profile `INT-AS-001` matrix receipts across `m0` and `m0-kill-fsql` profiles
  belong to `BD-238` and activate once `fpline-projection` (BD-025), `fpline-service`
  (BD-046), and `fpline-cli/m0` (BD-045) land.
- Hosted cross-ISA (`x86_64-linux` and `aarch64-darwin`) `F_FULLFSYNC` lane evidence and
  `GATE-TRENCH-LAB-01` crash qualification belong to `BD-029`, `BD-031`, and `BD-109`.
