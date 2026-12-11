# fpline-projection

- **Authoring bead:** `BD-025` (`fpl-bd-025-qce`)
- **Earliest consuming bead:** `BD-046` (`fpl-bd-046-k82`)

## Purpose

Implement deterministic, disposable projections over pinned `fsqlite` (git rev
`2fd94f0f7a7525f4676f46830df2226406b5f74c`, feature `fsqlite`, `m0` profile)
and the `KILL-FSQL` segment fallback (feature `segments-only`, `m0-kill-fsql`
profile). Projections serve indexed filing and tariff queries pinned to an
exact whole-cut anchor and are always rebuildable to identical digests from the
authoritative log and CAS (`INV-SUB-12`).

## Inputs

Authoritative committed `ProjectionBatch` records (per-context monotonic `seq`,
`batch_digest`, and typed `FilingFactRow` / `TariffTextRow` events), whole-cut
`ProjectionCut` seals, `RegisteredScale` column specifications, and `FilingQuery`
/ tariff text queries with optional freshness requirements.

## Outputs

`ProjectedAnswer<T>` carrying the query result, the exact `ProjectionCut` anchor
at which it was served, the canonical portable BLAKE3 `projection_digest`, the
active `ProjectionBackendKind`, and `OutputClass::Exact`. Rebuilds return a
`RebuildReceipt`; disposable `FMT-PROJ-1` warm-start attempts return a
`WarmStartReceipt` reporting `WarmSnapshot` vs `RebuiltFromLog { reason }`.
`recover_segments` also reports the recovery origin, the number of batches
replayed, and the reason for discarding a bad checkpoint.

### Segment recovery

A sealed `segments_snapshot_bytes` export is byte-identical to the durable
`projection.seg` file. The storage caller supplies bytes from a bounded read,
the independently pinned checkpoint cut and projection digest, the committed
suffix, and the target cut with its projection digest. The reader checks the
v1 framing, CRC32C, BLAKE3 trailer, canonical row order, exact decimal keys,
context heads and full reconstructed state digest. Tariff postings are rebuilt
after the checkpoint state digest matches. Zero-head contexts come from the
pinned cut because the v1 writer records only contexts with committed batches.

A successful suffix replay must match the target digest. Missing checkpoints,
unusable snapshots and divergent suffixes trigger the supplied genesis reader.
The genesis replay must meet the same cut and digest. A failed recovery keeps
reads behind `FPLINE-REF-541` and prevents snapshot export until recovery
succeeds. CAS lookup, budgeted input acquisition and authoritative anchor
resolution belong to the caller.

## Invariants

- **Single storage class & exact ordered keys:** every indexed exact decimal
  column stores 16-byte `OrderedDecimalKey` BLOBs
  (`big_endian(u128_bits(mantissa) XOR 2^127)`). Values not exact at the
  registered scale are refused without rounding.
- **Rust-checked aggregation:** sums and means decode into checked `i128`
  arithmetic in Rust; SQL `SUM`/`AVG` are never used.
- **Whole-cut consistency:** a projection seals a cut only when every context
  high-water mark equals that cut's head. Multi-context reads never mix cuts.
- **Backend parity:** `fsqlite` and `segments-only` produce byte-identical
  query ordering, aggregates, and canonical BLAKE3 digests over the same log.
- **Deterministic `Cx` lineage (`INT-FSQL-01`):** every `fsqlite` connection
  opens through `ConnectionEnv::new_with_root_cx`.

## Refusals

- `FPLINE-REF-540` (`ProjectionBehind`, exit 4): required anchor is ahead of
  projection high-water marks and `allow_older_cut` is false.
- `FPLINE-REF-541` (`ProjectionRebuilding`, exit 4): reads arrive while a
  projection rebuild (including post-drift discard) is in progress.
- `KeyError::InexactScale` / `ScaleOverflow` / `ArithmeticOverflow` (exit 3):
  value cannot be represented exactly at the column's registered scale or
  overflows checked `i128`.
- `ProjectionError::DriftDetected` / `CutIntegrityViolation` (exit 5).

## Determinism class

`Exact` (§43.1). Two independent rebuilds from the same committed log batches
and cut produce identical canonical BLAKE3 digests across both `fsqlite` and
`segments-only` backends.

## Evidence class of outputs

Derived index views carrying `OutputClass::Exact` for deterministic ordering and
checked `i128` aggregation over projected facts. Projections remain strictly
disposable and never confer authority (`INV-SUB-12`); the authority log and CAS
remain the sole source of truth.

## Validity domain

M0 filing facts (Form 2 / 2-A / 3-Q / 6 / 6-Q), tariff text rows, exact
fixed-point scales `0..=18`, and whole-cut anchor pinning. Spatial R-tree and
M1+ scheduling/leaderboard tables follow the same pattern in later milestones.

## Oracles

`tests/projection_contract.rs` tests ordered 16-byte BLOB keys across the `i64`
boundary and extreme negative values, inexact scale refusal, checked `i128`
aggregation, Form 2/6 2020–2025 dataset parity between `fsqlite` and
`segments-only`, deterministic rebuilds through `ConnectionEnv::new_with_root_cx`,
540/541 freshness refusals, and drift detection -> discard -> identical digest
recovery. `tests/warm_checkpoint.rs` tests cut-verified disposable `FMT-PROJ-1`
checkpoint export/restore parity across both `fsqlite` and `segments-only`
backends and negative controls (bit-flip, truncation, scale mismatch, HWM drift,
and cut mismatch fallback to genesis rebuild).

## Known gaps

M0 ships in-memory `fsqlite` connections (`default-features = false`,
`features = ["native"]` matching `franken-stack.lock` `FD-FSQL-00` and
`crates/fpline-projection/Cargo.toml`) backed by atomic, disposable, cut-verified
`FMT-PROJ-1` warm-start checkpoints (`export_verified_snapshot`,
`persist_warm_checkpoint`, `load_verified_snapshot`, `restore_or_rebuild_from_log`)
shared across both `fsqlite` and `segments-only` backends, falling back to full
deterministic log/CAS rebuild on any mismatch or corruption (`INV-SUB-12`).
Large-scale stage `f` reference-host 10-minute SLO timing receipts (`GATE-STORE-01`,
`SLO-SUB-08`) belong to `BD-100` and `BD-282`.
