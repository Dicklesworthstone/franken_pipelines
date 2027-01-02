# Delivery Records (`docs/delivery/`)

Durable delivery controls, CI lane definitions, and BDF-010 receipt contracts for `franken_pipelines` (BD-001, BD-008; Plan §0.7 rule 1, §43.1, PO-NUM-3). Delivery records live here and never in the plan.

## Files

| File | Owner | Role |
|---|---|---|
| [roster.toml](roster.toml) | BD-001 | OPEN-001 (b) runner admission under `odr_open_001_b_20261202_01`. The `claude-orchestrator` row covers the native CI runner. |
| [lanes.toml](lanes.toml) | BD-008 | Authoritative 4-tuple PO-NUM-3 determinism matrix (`L1`–`L4`), pinned FD-RUST-00 toolchain (`nightly-2026-08-31`), declared BuildProfiles (`m0`, `m0-kill-fsql`), pinned `cargo-deny` (`0.20.2` + SHA-256), and required M0 checks. |
| [Debug](bd-008-dsr-debug.yaml) and [release](bd-008-dsr-release.yaml) | BD-008 | Reviewed dsr configurations for the four native jobs. |
| [ci-receipt-schema.json](ci-receipt-schema.json) | BD-008 | Canonical JSON schema for per-lane receipts (`fpline.ci_lane_receipt/1`) and combined 4-lane aggregate receipts (`fpline.ci_aggregate_receipt/1`, BDF-010). |

## Determinism Lane Matrix (PO-NUM-3, §43.1)

| Lane | Target Triple | Build Mode | Runner | Determinism Classes Compared |
|---|---|---|---|---|
| `L1` | `x86_64-unknown-linux-gnu` | `debug` | `trj` | `Exact`, `BitwisePortable` |
| `L2` | `x86_64-unknown-linux-gnu` | `release` | `trj` | `Exact`, `BitwisePortable` |
| `L3` | `aarch64-apple-darwin` | `debug` | `mmini` | `Exact`, `BitwisePortable` |
| `L4` | `aarch64-apple-darwin` | `release` | `mmini` | `Exact`, `BitwisePortable` |

`DeterministicPerIsa` outputs remain uncertified across ISAs until OPEN-SUB-11 tolerance rows land at M3. `ThreadVariant` outputs are profiling-only and never certified or stored as authority (`INV-SUB-23`).

## Roster-First & Fail-Closed Rules

1. **Roster admission.** The lane checks for modified or untracked files and ignored checkout Cargo configuration before running Cargo. The std-only xtask bootstraps the gate. The lane runs `check-roster` and `check-ci --check-runner` before building covered code. M0 includes `asupersync` through `fpline-runtime` and `fsqlite` through `fpline-projection`. The metadata guard checks covered packages across features and requires the supplied operator and model family to have covered CI scope under OPEN-001 (b).
2. **Tool admission.** The driver sets `BD004_REQUIRE_CARGO_DENY=1` and checks the SHA-256 and version of the exact `cargo-deny 0.20.2` archive before using its binary.
3. **BDF-010 aggregation.** All four receipts must agree on candidate, plan, lock, toolchain, declared and resolved profiles and determinism outputs. The verifier checks the candidate, plan, lock and roster against the checkout. It also verifies that the completed dsr runs used the reviewed recipes, the expected native hosts and the exact collected lane JSON bytes. A missing, stale, failed or inactive lane blocks qualification. The aggregate requires the BD-009 plan-lint checks.

## Run and collect the native lanes

The owner maintains `/Users/jemanuel/projects/franken_pipelines-dsr` as a build-only Git clone. Both recipes use it as `local_path` and as the native `mmini` checkout. dsr syncs source from that clone to `/data/dsr-build-root/franken_pipelines` on `trj`. Before each run, fetch the candidate commit into the build clone, detach at its SHA, and confirm that `git status --porcelain --untracked-files=all` is empty.

```sh
candidate='FULL_CANDIDATE_SHA'
cd /Users/jemanuel/projects/franken_pipelines-dsr &&
    git fetch /Users/jemanuel/projects/franken_pipelines "$candidate" &&
    git checkout --detach "$candidate" &&
    checkout_status=$(git status --porcelain --untracked-files=all) &&
    test -z "$checkout_status"
```

After the checkout check succeeds, install exact copies of the candidate's two configurations as `franken_pipelines-ci-debug.yaml` and `franken_pipelines-ci-release.yaml` under `~/.config/dsr/repos.d/`. Both recipes pass `owner claude` as explicit runner arguments. Run both from the build clone and retain each final dsr manifest and its matching `state.json`. The run state stores `context.repo_config_sha256`, the hash of the installed recipe. By default the state is under `~/.local/state/dsr/builds/<tool>/<version>/<run-id>/state.json`.

```sh
export DSR_BUILD_TIMEOUT=21600 BASH_COMPAT=50
dsr build --repo franken_pipelines-ci-debug --targets linux/amd64,darwin/arm64
dsr build --repo franken_pipelines-ci-release --targets linux/amd64,darwin/arm64
```

dsr stops a build after an hour unless `DSR_BUILD_TIMEOUT` (in seconds) says otherwise, and a lane can need longer. `BASH_COMPAT=50` avoids a bash 5.3 heredoc deadlock in dsr. dsr's snapshot leaves out `.beads` and `*.log` files even when Git tracks them. The driver puts those back from the candidate's index, only where they are missing, and then refuses a snapshot that differs from the candidate in any other way.

Extract `L1-ci-receipts.tar.gz` through `L4-ci-receipts.tar.gz` into one fresh evidence directory outside the checkout. Each archive contains the lane JSON and its profile, BD-012 and BD-013 evidence. Copy the four standalone dsr-collected `L1.json` through `L4.json` into the evidence root. Copy the debug run's original files to `dsr/debug/manifest.json` and `dsr/debug/state.json` under that root. Do the same for the release run under `dsr/release/`. For failed builds, `DSR_KEEP_BUILD_STAGES=1` retains the worker staging directory and the driver prints the path to its receipt directory. Failure before xtask bootstrap yields a missing lane and a dsr failure log.

After roster admission the driver builds the M0 daemon for the lane's target and mode. The CLI contract test receives that binary and its BLAKE3 digest. Each successful native lane pins its own `<lane_id>-bd012/summary.json` as `core_summary_digest`. Keep the summary and `testlog.ndjson` together. The reader checks the candidate, recipe, observed target and profile, log bytes, run and step counts, and KA-SUB-12 result against the golden manifest and the independent rerun. The controller binds the DSR run ID when it collects the standalone lane JSON.

Keep each lane's `<lane_id>-checks.kv` at the evidence root. Inside `<lane_id>-bd012/`, retain `ka-sub-12.txt` and `ka-sub-12.bin` from the independent rerun. Each transcript identifies the lane and candidate and must contain exactly one successful probe report. The verifier hashes the 10,000 ordered nine-byte records with BLAKE3 and SHA-256 and checks both against the candidate's golden manifest. A legacy archive with shared filenames needs a fresh run because extracting all four would overwrite earlier results.

Keep the three original files in each `<lane_id>-formats/` directory together. The lane's `formats_summary_digest` pins `testlog-summary.json`, which identifies the run and exact bytes of `testlog.ndjson`. The final codec step binds `receipt.json` before its trailing newline. The verifier checks all 15 steps and recomputes the expected encoder outputs from the 11 quantity records, the protocol sample and the version 3 dispatch record. Regenerate older lanes that lack the summary pin.

Use the xtask binary collected from the Darwin build to verify the populated directory on the same candidate checkout.

```sh
XTASK_BIN=/path/to/xtask bash tests/ci/bd-008-aggregate.sh /path/to/receipts "$(git rev-parse HEAD)"
```

For BD-107 cite the four native receipts, the aggregate, and the paired dsr manifests and run states. The lane receipts carry `live_ci`, `dsr_reported` and a digest of the committed configuration. The aggregate's `dsr_run_evidence` cites each lane's run UUID and the SHA-256 digests of the manifest, state, installed recipe and lane receipt. Historical workflow receipts are ineligible for native qualification. The GitHub workflow is disabled.

Local synthetic checks cover matrix completeness, roster refusal, pinned driver and recipe integrity, ADR provenance and planted failures. They carry `local_synthetic` and supply no native execution evidence. Review and repin changed driver or recipe bytes in `xtask/src/check_ci/dsr_lanes.rs`.
