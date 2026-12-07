# Crate Contract: fpline-object

- **Crate:** `fpline-object`
- **Layer:** `R`
- **Subsystem:** `Trench (CAS)`
- **kLOC TARGET:** `7.0`
- **First-ship milestone:** `M0`
- **Authoring bead:** `BD-024`
- **Earliest consuming bead:** `BD-041` (`fpl-bd-041-4ep`)

## Purpose

Implement FMT-CAS-1 durable content-addressed storage for harvested raw bytes,
snapshots, oracle packs, and test logs. Guarantees root-last durability through
`fpline-runtime::publish_durable`, tracks staged sets with a journaled `OB-SEAL`
lifecycle, records dual BLAKE3 (CAS) and SHA-256 (`RawObject`) digests, and runs
reachability GC preserving every object cited by old or current anchors.

## Inputs

- Canonical object byte slices and optional `RawProvenance` metadata.
- `AnchorRetention` lists naming every root retained by historical and current anchors.
- Explicit `DurableFs` implementations (real `OsDurableFs` or fault-injecting shims).

## Outputs

- `MerkleLayout` and `CasManifest` (framed with `FPLN` magic, kind `0xCA51`, CRC32C).
- `RawObjectReceipt` carrying both CAS BLAKE3 root and independent raw SHA-256.
- `verify_object` verifies without collecting payload bytes; `open_verified`
  returns a `Read` stream after complete source verification. The existing
  `get_verified` API still returns a fully checked byte vector.
- `ObSealRecord` / `ObSealConservation` and `GcReport` with deterministic
  `reachability_digest`.

## Invariants

- `#![forbid(unsafe_code)]`; portable BLAKE3 via `fpline-core::hash` only (L2-01).
- 4 MiB fixed chunk size (`CHUNK_SIZE`), fanout-16 domain-separated Merkle tree.
- Root-last ordering (PO-TRENCH-3): every chunk must be staged, verified, flushed,
  renamed, and directory-flushed before any root manifest is written.
- Root publication re-reads the actual staged bytes, checks every length and
  BLAKE3 digest and the complete ordered payload SHA-256, and confirms chunk
  and parent-directory durability again. A stale or caller-modified manifest
  cannot turn corrupted staged bytes into an acknowledged root.
- Commit-time verification keeps one chunk and incremental source-hash state,
  rather than assembling a second complete payload. OS chunk reads enforce the
  claimed length and the 4 MiB maximum during I/O; root and journal reads enforce
  the framed 16 MiB metadata limit. Custom small chunks remain available for tests.
- Streaming reads verify the whole object before exposing the reader, then check
  each chunk again before releasing its bytes. A late storage fault stays an
  error, never a successful early EOF. Consumers must finish the stream before
  acknowledging a complete copy or parsed object.
- Existing identical chunks/roots are preserved without overwrite.
- `OB-SEAL` conservation (`reserved == committed + aborted + live`) and exact-once
  resolution (`Live -> Committed` or `Live -> Aborted`).
- Reachability GC is monotone and never collects any root or chunk reachable from any
  anchor or live `OB-SEAL` obligation; every unlink flushes its directory.

## Refusals

- `CasError::Persist(PersistFault)` -> callers surface `542 WriterDegraded` (exit 4)
  and `505 Indeterminate` (exit 9).
- `CasError::MissingChunk` refuses root publication over absent chunks.
- `CasError::AnchorProtected` refuses collecting an anchor-reachable root, naming
  the protecting anchor.
- `CasError::ObligationAlreadyResolved` refuses double commit/abort of `OB-SEAL`.

## Determinism class

- `BitwisePortable` for `MerkleLayout`, `CasManifest`, `ObSealRecord`,
  `RawObjectReceipt`, and `GcReport::reachability_digest`.
- `Exact` for `ObSealStatus` and `ObSealConservation`.

## Evidence class of outputs

- Content digests prove byte integrity at CAS (BLAKE3) and source (`RawObject` SHA-256)
  levels. Byte integrity is kept distinct from semantic decode/execution horizons (§39.13)
  and does not claim `GATE-TRENCH-LAB-01` host durability qualification (OPEN-SUB-13).

## Validity domain

- Local single-host CAS under `ObjectStoreRegion <0,0,0,1,0>`.
- Never stores Hydrotest sealed truth (D-20); stores commitments only.

## Oracles

- `crates/fpline-object/tests/cas_contract.rs` verifies empty / 4 MiB / 4 MiB+1 /
  17-chunk fanout-16 boundaries, corrupted staged chunk refusal, missing chunk refusal,
  same-digest inode/mtime preservation, `OB-SEAL` abort & conservation, old-anchor GC
  retention, mixed-reference restart replay, independent SHA-256 parity, and crash
  injection at every stage/flush/rename/root point.
- Commit-time regressions cover real staged-file corruption, truncation and missing
  chunks, a false raw SHA-256 with an independent `abc` known answer, and file/directory
  reflush failures. The fault sweep derives its complete publication boundary count
  from the successful control run instead of a fixed bound.
- `tests/streaming_reads.rs` covers irregular read buffers, empty objects,
  independently pinned source SHA-256, corruption before and after opening,
  persistent read failure, bounded real OS reads, oversized sparse chunk/root/
  journal files, and rejection of oversized chunk declarations. These newly
  authored Rust regressions still require execution on the pinned workflow.

## Known gaps

- Full host crash-consistency qualification belongs to `BD-031` and `BD-109`
  (`GATE-TRENCH-LAB-01`); backup/restore sealing belongs to `BD-239` and `BD-308`.
- `tests/e2e/bd-024-cas-root-last.sh` cross-harness log ingestion awaits `BD-042`.
- Writers still accept complete input byte slices. The streaming reader trades a
  full verification pass before first output for bounded payload memory, then
  reads each chunk again as consumed. It supplies no early-start parsing or
  streaming-input publication API.
- `DurableFs` adapters inherit a source-compatible bounded-read default that
  checks after reading. The OS adapter enforces the limit during I/O; other
  production adapters must override it to guarantee the same allocation bound.
