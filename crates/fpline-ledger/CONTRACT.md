# Crate Contract: fpline-ledger

- **Crate:** `fpline-ledger`
- **Layer:** `R`
- **Subsystem:** `Trench (authority log)`
- **kLOC TARGET:** `12.0`
- **First-ship milestone:** `M0`
- **Authoring bead:** `BD-023`
- **Earliest consuming bead:** `BD-026` (`fpl-bd-026-r6j`)

## Purpose

Implement Trench's single-writer authority log (`FMT-LEDGER-1`, `FMT-SEG-1` with CRC32C,
BLAKE3 hash chains, and MMR peak footers), D-08 exact i128 commit-time allocation law hook,
cross-context combiner, non-mutating §39.11 F2 damage verifier and reviewed immutable repair
(`BD-023`), plus `FMT-ANCHOR-1` causal cuts, `ADR-LEAD-08` lane-scoped served anchors,
M0 as-of queries (`BD-026`), and composable log-suffix anchor diffs (`BD-027`).

## Inputs

- Per-context `LedgerBatch` appends with explicit `fpline-time::TimeEvidence`, canonical
  `DeltaRecord`s, optimistic `HeadWitness`es, and `DurabilityClass`.
- Cross-context staged transactions submitted through the combiner.
- Segment files on disk for non-mutating F2 verification and reviewed `RepairPlan` execution.
- `Anchor` cuts, `QuadTemporalStamp`/`LegalTime` records, and lane authorization sets.

## Outputs

- `CommitReceipt` bound to `BackendManifest::digest()` (OPEN-SUB-13 candidate mode).
- `F2Disposition` (`Healthy`, `QuarantinedTornTail`, `StoppedPossiblyCommitted`, `RecordedLoss`),
  `RepairPlan`, and `RepairReceipt` (retaining old segment bytes verbatim).
- `Anchor`, N/N-1 `ServedAnchor` (clear heads for full-read contexts, opaque per-lane
  commitments for `CELL-QUAR`/`CELL-AUD`), `SnapshotRestoreResult`, and `AnchorDiff`.

## Invariants

- `#![forbid(unsafe_code)]`; `FMT-SEG-1` and `FMT-ANCHOR-1` live readers accept N (v2) and
  N-1 (v1).
- One authorized writer per context (`INV-SUB-08`); duplicate writers are refused and their
  deltas routed to `CELL-QUAR` as correction requests.
- Stale witnesses fail with exit 6 without consuming any sequence number.
- Exact zero-tolerance i128 allocation conservation (`Σ ALC + OBA == M`) enforced at commit;
  violations refuse with `FPLINE-REF-101` `AllocationIncomplete` (exit 3).
- Staged cross-context deltas remain invisible until the combiner publishes one
  durable, CRC-framed commit record referring to immutable, digest-addressed
  member snapshots. All witnesses are checked against the same original cut;
  no participant head advances before the final publication succeeds.
- A persistence fault leaves every participant degraded and the transaction
  outcome indeterminate. Reopening verifies all committed members before
  exposing any recovered transaction. The original transaction id returns its
  original receipts after recovery; changed inputs under that id conflict.
- Ordinary appends after a combiner commit use a new segment generation and
  retain the journal snapshots. Recovery checks ancestor commit records even
  when their batches are also present in later ordinary generations. Reviewed
  repair cannot discard one member of a committed transaction.
- `log_verify_segment` never modifies source bytes; `repair_run` refuses `561 StaleAnchor`
  (exit 6) if any context head moved since `repair_prepare` and retains the old generation.
- `publish_anchor` rejects any dangling cross-context reference; `query_as_of_decision`
  enforces zero lookahead; `anchor_diff` reads the log suffix directly and composes cleanly.

## Refusals

- `FPLINE-REF-101` `AllocationIncomplete` (exit 3)
- `FPLINE-REF-505` `Indeterminate` (exit 9) on post-submit persistence fault
- `FPLINE-REF-542` `WriterDegraded` (exit 4) on degraded context or persistence fault
- `FPLINE-REF-561` `StaleAnchor` (exit 6) on `repair_run` after head advance
- Stale witness returns exit 6; duplicate writer returns exit 7.
- Reused combiner ids with different inputs return exit 6. Missing, corrupt, or
  inconsistent committed transaction evidence stops recovery with exit 4.

## Determinism class

- `BitwisePortable` for `LedgerBatch`, `SegmentFooter`, `MmrAccumulator`, `CommitReceipt`,
  `F2Disposition`, `RepairPlan`, `Anchor`, `ServedAnchor`, and `AnchorDiff`.
- `Exact` for `ContextId` and `LawRefusal`.

## Evidence class of outputs

- Persistence receipts carry `BackendSupportStatus::CandidateOnly` under OPEN-SUB-13 and
  never claim deployment durability without matching `GATE-TRENCH-LAB-01` evidence and a
  support ADR.

## Validity domain

- Single-host M0 Trench (`cell = 0`, `epoch = 0`), covering all 8 M0 contexts (`CELL-SRC`,
  `CELL-FIL`, `CELL-REG`, `CELL-SCR`, `CELL-FCST`, `CELL-POST`, `CELL-QUAR`, `CELL-DEC`)
  plus `CELL-GATE` and `CELL-AUD`.

## Oracles

- `crates/fpline-ledger/tests/ledger_and_anchors.rs` exercises CRC/chain corruption, stale
  witnesses, duplicate-writer quarantine, i128 10^30 allocation conservation & shipper-split
  invariance, `TimeEvidence` manual 60 s default & missing refusal, combiner invisibility,
  all three F2(a)/(b)/(c) dispositions without source mutation, `repair_run` 561 stale-head
  refusal & immutable new generation, `FMT-SEG-1` & `ServedAnchor` v1/v2 N/N-1 codecs,
  dangling-ref rejection, zero-lookahead as-of queries, snapshot mismatch genesis rebuild,
  `ADR-LEAD-08` lane hiding, and `anchor_diff` composition.
- `tests/combiner_atomicity.rs` exercises mutual witnesses at the original cut,
  interruption at every filesystem publication boundary, restart before
  acknowledgment, exact retries and conflicting ids, corrupt/missing members,
  missing ancestor markers, subsequent ordinary appends, repair preservation,
  and parent-directory durability faults.

## Known gaps

Recovery manifests retain the complete, world-bound anchor archive, the current
ordinary segment generations, and every committed combiner marker/member. The
optional forecast vault is digest-pinned. Backup and restore copy only named
manifest files and verify their digests before writing; unrelated later files
cannot enter the restored authority. A source segment rewritten after sealing
refuses a delayed copy and requires preparing a new cut. Copy verification
establishes byte integrity, while decode remains unverified until an actual
projection rebuild succeeds. Existing v1/v2 bundles remain readable; a legacy
bundle lacking the full anchor archive explicitly refuses fresh-host restore.
`tests/recovery_portability.rs` covers independent restoration, journal and vault
tampering, source changes after sealing, and unsupported legacy restoration.

- 1,000-seed lab fault injection (`BD-031`), `GATE-CORE-10` 30-gas-day replay (`BD-030`),
  `GATE-TRENCH-LAB-01` (`BD-109`), and `fplined` CLI/socket wiring (`BD-046`) live in their
  owning beads.
- Legacy cross-context batches without a commit record fail closed: their
  atomicity cannot be established from separate context files. A missing or
  damaged journal snapshot is recoverable only when a retained ordinary
  generation reproduces its exact committed bytes. Otherwise reopening refuses;
  this change does not add an offline repair or legacy migration command.
