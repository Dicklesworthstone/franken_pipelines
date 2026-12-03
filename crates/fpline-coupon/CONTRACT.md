# fpline-coupon

- **Authoring beads:** `BD-041` (`fpl-bd-041-4ep`), `BD-078` (`fpl-bd-078-6j2`)
- **Earliest consuming bead:** `BD-016` (`fpl-bd-016-0fw`)

## Purpose

Coupon qualification harness (`Layer::T`, dev-only):
1. Content-addressed `FMT-ORACLE-1` pinned oracle store backed by `fpline-object`
   CAS (`FMT-CAS-1`) where oracles are never regenerated from candidates and
   superseded versions are tombstoned without deleting historical evidence
   (`INV-COUP-02`).
2. Exact-decimal KA runner (`KaRunner`) bound to a registered `ToleranceTable`
   (`INV-COUP-05`) and composite `K ∧ F` gate receipts (`A-10`).
3. Measured-only `docs/delivery/` renderer refusing target placeholders.
4. Ratebase BLS source replay (`m0-ratebase` feature, `bls::reconstruct_from_captures`).

## Inputs

Oracle input/output byte payloads with `OracleCaptureRecord` (`FMT-ORACLE-1`:
`oracle_id`, `version`, `source`, `retrieved_at`, `publisher_version`, `licence`,
`command`, `captured_by`, `reviewer`, optional `cfr_edition`, `bead_ref`,
`erratum_reason`), registered `KaToleranceRow` entries, and (under `m0-ratebase`)
frozen BLS captures + `NoticeBasis`.

## Outputs

`VerifiedOracle`, `GateChildReceipt` (`gtr_...`) with measured values and
denominators, `CompositeGateReceipt`, rendered measured-only Markdown for
`docs/delivery/`, and `MultiplierReconstruction` (under `m0-ratebase`).

## Invariants

- **Anti-circularity (`GATE-COUP-01`):** `reviewer != captured_by`; candidate
  binary/crate invocations are rejected in capture `command`; `fpline-coupon`
  is never in any production closure.
- **Immutability & tombstoning (`INV-COUP-02`):** new versions tombstone older
  versions while retaining original CAS chunks and capture records.
- **CFR edition binding (`INV-COUP-07`):** regulation-derived oracles require
  non-empty `cfr_edition`.
- **Tolerance discipline (`INV-COUP-05`):** unregistered KA IDs refuse
  `FPLINE-REF-187`; tolerances cannot be loosened in place.
- **Composite honesty (`A-10`):** a passing `F` child never masks a failing `K`
  child; both child receipts survive.

## Refusals

- `OracleError::SelfReviewed`, `CandidateGenerated`, `MissingCfrEdition`,
  `ErratumMetadataMissing`, `VersionAlreadyExists`, `TamperedPayload`,
  `FixtureBudgetExceeded`.
- `CouponError::ToleranceUnregistered` (`FPLINE-REF-187`),
  `ToleranceLooseningRefused`, `TargetUsedAsMeasurement`,
  `UnverifiedKnownAnswer`.
- `ReplayError::Source` / `ReplayError::Multiplier` (under `m0-ratebase`).

## Determinism class

`Exact` (§43.1) using checked integer/fixed-point arithmetic and portable
BLAKE3 digests.

## Evidence class of outputs

Lab qualification receipts and verification results (`Layer::T` dev-only).
Authority `GateRecord` admission onto `CELL-GATE` belongs to `BD-097`.

## Validity domain

Analytical Barlow 49 CFR 192.105, manufactured network conservation, RM26-6
exact scalar KA records, and BLS monthly multiplier replay (`m0-ratebase`).

## Oracles

`tests/coupon_ka.rs` (BD-041 provenance, tamper rejection, tombstoning, Barlow
192.105, manufactured 3-node loop network, RM26-6 NOPR/Final schema, composite
`K ∧ F`, measured-only Markdown rendering) and `tests/bls.rs` (BD-078).

## Known gaps

`CELL-GATE` authority `GateRecord` ledger storage belongs to `BD-097`; full
14-version BLS notice replay and RM26-6 workpaper ingestion belong to `BD-060`,
`BD-061`, `BD-065`, and `BD-076`.
