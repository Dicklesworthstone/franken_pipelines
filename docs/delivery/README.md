# Delivery Records (`docs/delivery/`)

Durable delivery controls, CI lane definitions, and BDF-010 receipt contracts for `franken_pipelines` (BD-001, BD-008; Plan §0.7 rule 1, §43.1, PO-NUM-3). Delivery records live here and never in the plan.

## Files

| File | Owner | Role |
|---|---|---|
| [roster.toml](roster.toml) | BD-001 | OPEN-001 (b) / L2-02 runner admission roster. Zero `[[decision]]` rows while OPEN-001 (b) is pending; no covered execution is admitted. |
| [lanes.toml](lanes.toml) | BD-008 | Authoritative 4-tuple PO-NUM-3 determinism matrix (`L1`–`L4`), pinned FD-RUST-00 toolchain (`nightly-2026-08-31`), declared BuildProfiles (`m0`, `m0-kill-fsql`), pinned `cargo-deny` (`0.20.2` + SHA-256), and required M0 checks. |
| [ci-receipt-schema.json](ci-receipt-schema.json) | BD-008 | Canonical JSON schema for per-lane receipts (`fpline.ci_lane_receipt/1`) and combined 4-lane aggregate receipts (`fpline.ci_aggregate_receipt/1`, BDF-010). |

## Determinism Lane Matrix (PO-NUM-3, §43.1)

| Lane | Target Triple | Build Mode | Runner | Determinism Classes Compared |
|---|---|---|---|---|
| `L1` | `x86_64-unknown-linux-gnu` | `debug` | `ubuntu-latest` | `Exact`, `BitwisePortable` |
| `L2` | `x86_64-unknown-linux-gnu` | `release` | `ubuntu-latest` | `Exact`, `BitwisePortable` |
| `L3` | `aarch64-apple-darwin` | `debug` | `macos-15` | `Exact`, `BitwisePortable` |
| `L4` | `aarch64-apple-darwin` | `release` | `macos-15` | `Exact`, `BitwisePortable` |

`DeterministicPerIsa` outputs remain uncertified across ISAs until OPEN-SUB-11 tolerance rows land at M3. `ThreadVariant` outputs are profiling-only and never certified or stored as authority (`INV-SUB-23`).

## Roster-First & Fail-Closed Rules

1. **Roster-first gate before covered builds (OPEN-001 (b)):** Every lane executes `xtask check-roster` and `xtask check-ci --check-runner` before any build. Currently the M0 workspace carries **no** `asupersync`, `fsqlite`, or `frankensim` dependencies (`covered_build_allowed = false`); `check-ci --check-runner` enforces this invariant by failing closed if any covered crate appears in `Cargo.toml` or `Cargo.lock` without covered OPEN-001 (b) admission for the runner's `(operator, model_family)`. The workflow definition confers no license permission of its own.
2. **Fail closed on missing tools:** `.github/workflows/ci.yml` sets `BD004_REQUIRE_CARGO_DENY=1` and downloads exact `cargo-deny 0.20.2` verified against pinned SHA-256 digests so a missing or tampered `cargo-deny` binary fails the lane instead of logging `NOT-RUN`.
3. **Strict 4-lane aggregation (BDF-010):** The `aggregate` job requires all four lanes (`L1`–`L4`) at the exact same `candidate_rev`, `plan_rev`, `stack_lock_digest`, `toolchain`, `declared_profiles`, `resolved_profiles`, `exact_digest`, and `bitwise_portable_digest`. Any missing lane, stale lock/rev, roster refusal, or seeded lane failure blocks a green aggregate.

## Separation of Evidence Classes (Honesty Floor)

A milestone PASS (`BD-107`) requires measured `live_ci` evidence tied to one candidate revision and one snapshot. Local verification and live CI prove different things and are always tagged explicitly via `evidence_class`:

1. **Locally verifiable (`evidence_class = "local_synthetic"`):**
   - `.github/workflows/ci.yml` YAML syntax, matrix completeness (`L1`–`L4`), roster-first ordering, `BD004_REQUIRE_CARGO_DENY=1` + pinned `cargo-deny 0.20.2` SHA-256 verification, and absence of covered builds.
   - `docs/adr/` completeness (naming ADR, `ADR-RNG-01`, `ADR-LEAD-01..08`), exact provenance pointers (`ASSEMBLY_NOTES.md` for `01..07`, `R9_LEAD_DECISIONS.md` L9-03 for `08`), verbatim golden-ruling parity against `data/golden/bd-008/lead-rulings.md`, and contradiction negatives.
   - `docs/delivery/lanes.toml` and `docs/delivery/ci-receipt-schema.json` schema integrity, receipt label enforcement, roster-first refusal on an absent runner, 4-lane aggregation failure on a missing lane or seeded L3 failure, and deterministic digest parity across re-runs.
2. **Proved ONLY by a live CI run (`evidence_class = "live_ci"`):**
   - Actual execution of `.github/workflows/ci.yml` on GitHub-hosted (or admitted self-hosted) `x86_64-unknown-linux-gnu` and `aarch64-apple-darwin` runners in both `debug` and `release` modes under `nightly-2026-08-31`.
   - Real cross-OS `Exact` and `BitwisePortable` artifact receipt production and upload/download across the GitHub Actions `lane` and `aggregate` jobs.
   - Real download, SHA-256 verification, and execution of `cargo-deny 0.20.2` on both OS targets inside the live CI environment.
