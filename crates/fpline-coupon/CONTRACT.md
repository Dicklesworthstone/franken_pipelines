# fpline-coupon

- **Authoring beads:** `BD-041` (`fpl-bd-041-4ep`), `BD-042` (`fpl-bd-042-c2s`), `BD-031` (`fpl-bd-031-2wa` rehearsal tests), `BD-078` (`fpl-bd-078-6j2`)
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
5. `BD-042` `FMT-TESTLOG-1` (`fpline.testlog/1`) E2E harness (`testlog` feature, default-enabled):
   typed writer (`TestLog`), lane-aware confidentiality redaction via `fpline-claim::Label`,
   real-binary `§44.2` outcome capture (`run_binary`/`classify_exec_output`), full `V-01..V-22`
   validator reusing `mutation::FaultLibrary`, canonical `trace_digest` & `first_divergence`,
   CAS-stored `CrashPack` + replay, Draft 2020-12 JSON Schema generator (`schema/testlog-1.json`),
   and dev-only `cli_dispatch` (`validate`, `digest`, `diff`, `schema`, `replay`).
6. `BD-031` 1,000-seed M0 Trench spine fault-injection rehearsal integration tests
   (`tests/spine_faults_bd_031.rs` and `tests/e2e_bd_031.rs`), housed in `fpline-coupon`
   because `fpline-lab`'s `main_deps` allowlist excludes storage crates (`xtask check-layers`).

## Inputs

Oracle input/output byte payloads with `OracleCaptureRecord` (`FMT-ORACLE-1`:
`oracle_id`, `version`, `source`, `retrieved_at`, `publisher_version`, `licence`,
`command`, `captured_by`, `reviewer`, optional `cfr_edition`, `bead_ref`,
`erratum_reason`), registered `KaToleranceRow` entries, and (under `m0-ratebase`)
frozen BLS captures + `NoticeBasis`.

### Reviewing crosswalk links with Coupon (BD-073)

Use `tools/audit_crosswalk.py` from an internal review environment with Python
3.11 or later. Save each authorized `fpline alignment xwalk explain` JSON result
at a fixed history, anchor and decision cut. Preserve the exact stdout bytes as
`<sha256>.json` in the capture directory. A numeric-only grant cannot supply
the reviewer's source coordinates. Keep the explanations and draw private.

Before labelling, freeze a `fpline.crosswalk-panel/1` JSON object containing
`builder`, `reviewer`, `history_id`, `cut` (anchor, sequence and Unix time
`at`), a 64-hex `seed`, `sample_size` of at least 100, `manifest` from
[the identity reader](../fpline-crosswalk/CONTRACT.md#offline-identity-sources-bd-288)
using `--manifest-only`, and a `links` array. Each entry has `cid`, `link_id`
and `explain_sha256`. Alternatively omit `--captures` and put the saved result
or its data object under `explain` in place of the digest. See
`tests/test_crosswalk_audit.py` for synthetic inputs.

```bash
audit=(python3 -I -B crates/fpline-coupon/tools/audit_crosswalk.py
  --panel "$panel" --panel-sha256 "$panel_sha256" --captures "$captures"
  --manifest "$manifest" --review "$review" --review-sha256 "$review_sha256"
  --opid "$operators" --county "$mileage" --eia "$companies"
  --cut "$decision_unix_seconds" --sequence "$served_cell_src_sequence")
"${audit[@]}" draw
"${audit[@]}" blind --draw-sha256 "$draw_sha256"
"${audit[@]}" score --draw-sha256 "$draw_sha256" --labels "$labels" --labels-sha256 "$labels_sha256"
```

Record the SHA-256 of the exact draw bytes before revealing labels. Give the
independent reviewer only the blind packet and authorized issuer sources.
Their `fpline.crosswalk-labels/1` object contains `reviewer`, `packet_sha256`
of the exact blind packet, and `labels` with one `case_id` and Boolean `match`
per case. Obtain the label digest independently. Each command reopens the
sources. The optional `--registry` selects the pinned registry archive.

Sampling covers available states, scheme pairs and deciles, then cycles
through joint strata in seeded order. The draw retains the prequalification
prediction and the current decision state separately. The score reports
known precision, empirical minus predicted probability by decile, diagnostic
Wilson intervals, conflict rates in the sample and individual decisions.
Exit 3 denotes failed or insufficient measurements. Exit 1 denotes refused
input with no score. A successful score establishes only the measured thresholds.

This review requires company-level Form 2 or Form 6 filing evidence. It
rejects unsupported key-point associations. It checks PHMSA and EIA identity
coordinates against the reviewed source bytes. Custodians remain responsible
for authenticating reviewer independence, the complete panel, external issuer
evidence and capture rights. Coupon does not issue a gate receipt or change
join permissions from these results.

## Outputs

`VerifiedOracle`, `GateChildReceipt` (`gtr_...`) with measured values and
denominators, `CompositeGateReceipt`, rendered measured-only Markdown for
`docs/delivery/`, and `MultiplierReconstruction` (under `m0-ratebase`).

For scalar delivery, call `KaRunner::render_verified_delivery_markdown`.
It checks the composite digest and replays each stored measurement against
the exact capture version and registered tolerance. The generic renderer
can check structural consistency alone. Scalar child IDs use version 2
and include the tolerance row and denominator. Composite digests use
version 3 and bind the oracle ID and version. Previously issued IDs remain
historical and do not qualify as newly verified scalar receipts.

## Validating a stored test log

Use `testlog::append_validated_log(bytes, &mut cas, &ctx)` for an existing
NDJSON file. A refusal returns `TestlogError::ValidationFailed` with the
sequence, rule and key before writing the log or report. Writers get the
same receipt from `TestLog::finish`. Supply independently known manifest
digests in `ValidationContext::expected_inputs`. The validator checks every
supplied role against `run.start.inputs`.

Set `expected_bin_digests` from the candidate binaries, keyed by binary
name. V-12 checks every `bin:<name>` pin at run start, including daemons
without an execution record. Set `require_exec_steps` and
`require_fault_steps` from the planned run. Each name must occur inside
the log and every occurrence must carry its corresponding record. A
crash prefix checks the binary pins even when it ends before later steps.

Every fault must match `run.start.inputs.mutation_library`. For writing,
appending, validating a citation or restoring it, supply the corresponding
`FaultLibrary` in `fault_library` so V-10 can verify the class, trial and
control. Shape checks alone cannot establish membership.

For BD-041 captures set `oracle_store` to the existing store directory,
release its writer first and pin the index bytes as `inputs.oracles` in
the run manifest. Each assertion carries the capture record digest as
`inputs.oracle_record`. The source `oracle:<id>` selects the active version.
Use `oracle:<id>@<version>` to cite an exact historical capture. Digest
expectations identify the record. Exact scalar expectations use the
registered KA id as `basis`, its quantity as `kind`, its scale and the
canonical integer mantissa stored in the output object. Pass the registered
`ToleranceTable` as `tolerances`. Verification reads both capture payloads.

`LogReceipt::restore_verified` rechecks the log CAS root, flat byte digest,
trace, crash pack and exact stored validator report. `verify_for_gate` supplies
the checked root and trace to the gate evaluator. A valid log can describe
a failed run. The gate still evaluates the measured outcome separately.

The dev dispatcher’s `validate` command and citation checks require the
store for oracle sources and the log CAS for failed runs. For structural
fixtures, `validate_log_bytes` also supports legacy unversioned labels
without a store and failure logs without a CAS. Replay requires a canonical
prefix through the first failure. Only pass trusted executable paths and
reviewed process arguments. For a non-process failure, `canonical_only`
indicates a byte round trip. Reproducing the observation requires its
domain runner.

## Rule 9 qualification (BD-276)

`tests/e2e/rule9_qualification` uses the compiled `e2e_bd_276` integration
probe supplied via `FPLINE_BD276_PROBE_BIN`. The default run checks the six
frozen shape fixtures and negative controls. Its summary always has
`eligible=false` and an empty `qualified` map, even on success.

For candidate intake set `FPLINE_RULE9_COMMIT` to the full revision and
`FPLINE_RULE9_LOG_DIR` to the directory of original `BD-NNN.ndjson` files.
Provide separate same-seed runs in `rerun/` and `repeat/`. The reader never
executes commands from a log. It follows blocking edges in
`.beads/issues.jsonl` or the worker snapshot in `FPLINE_RULE9_GRAPH`.
Candidate evidence requires a matching RCH build revision, stack lock and
covered runner. Supply `FPLINE_BD276_ORACLES` for BD-041 assertions.

For read-only gate checks supply `FPLINE_BIN`, `FPLINE_RULE9_SOCKET`,
`FPLINE_RULE9_CREDENTIAL` and one `FPLINE_RULE9_ANCHOR`. BD-031 also
requires its own `FPLINE_RULE9_REHEARSAL_SUBJECT`. Missing or unverified
citations keep the candidate at `NOT-RUN` (exit 8).

`FPLINE_BD276_CAS` defaults to the output path plus `.cas`. The reader
verifies stored logs, validator reports and the qualification manifest on
readback. Use the historical CAS when checking a rejected original. The
reader checks its existing bytes without importing rejected data. The
summary distinguishes the flat `log_digest` from the Merkle root `log_cas`.

## Invariants

- **Anti-circularity (`GATE-COUP-01`):** `reviewer != captured_by`; candidate
  binary/crate invocations are rejected in capture `command`; `fpline-coupon`
  is never in any production closure.
- **Immutability & tombstoning (`INV-COUP-02`):** new versions tombstone older
  versions while retaining original CAS chunks and capture records.
- **CFR edition binding (`INV-COUP-07`):** regulation-derived oracles require
  a valid `YYYY-MM-DD` edition date in `cfr_edition`.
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

- **D-32 standalone binary deferral (`BD-042`):** `xtask check-names` / `check-scaffold` enforce
  the `D-32` binary allowlist (`fpline`, `fplined`, `fpline-mcp`, `fpline-tui`, `fpline-scored`,
  `xtask`). `Cargo.toml` sets `autobins = false` and exposes the dev-only `testlog` tool via
  `fpline_coupon::testlog::cli_dispatch` plus compiled `#[ignore]` integration probe executables
  (`tests/e2e_bd_042.rs`, mirroring `BD-013` and `BD-029`) rather than undeclared `[[bin]]`
  targets named `testlog` or `testlog-fixture-bin`.
- **Live Rule 9 evidence:** The registered runners must supply producer logs
  and shipped CLI replays. CI owns gate registration and supersession.
  BD-107 must cite the verified candidate receipt in GATE-DLV-00.
- **M1 `GATE-TRENCH-LAB-01` & backend support ADR (`BD-031`):** `BD-031` is the M0 candidate
  rehearsal (`support_status = candidate_only_unsupported` under `OPEN-SUB-13`); independent M1
  qualification belongs to `BD-109`.
- `CELL-GATE` authority `GateRecord` ledger storage belongs to `BD-097`; full 14-version BLS
  notice replay and RM26-6 workpaper ingestion belong to `BD-060`, `BD-061`, `BD-065`, and `BD-076`.
