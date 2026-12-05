# Crate Contract: `xtask`

- **Crate:** `xtask`
- **Layer (§42.2):** `T` (dev-only workspace tooling; never shipped in production closures; `publish = false`)
- **Subsystem (§42.3):** `Coupon (checks and scoped bootstrap capture)`
- **kLOC TARGET (§42.3, §0.7 rule 3, A-11, BUDGET-AMEND-001):** `32.0` *(amended from `8.0` via `BUDGET-AMEND-001` in `registries/budgets.toml`; counting non-test Rust; LOC never shows completion)*
- **First-ship milestone (§42.3, §42.4):** `M0`
- **Authoring bead:** `BD-001`
- **Earliest consuming bead (§42.4 timing rule):** `BD-002`

## Purpose

`xtask` owns the repository's dev-only CI discipline checks and scoped bootstrap public-data capture for `franken_pipelines` (§42.2, §42.3, §56.3 WP-00). It enforces workspace invariants before product crates or covered runtime dependencies are admitted:
- `check-roster` and workspace scaffold verification (BD-001);
- `check-contract` and `check-budgets` for the ten-section §0.2 `CONTRACT.md` template and the 75-row `registries/budgets.toml` crate map (BD-002);
- `check-layers` and `check-scope` for GATE-SCOPE-01 (BD-003);
- `check-deps` for `deny.toml`, L-4 bans, and the single-`asupersync` rule (BD-004);
- `check-stack-lock` and `check-cx` (BD-005);
- `check-names` and `check-lifts` for GATE-NAME-01 (BD-006);
- `check-flags` and `check-claims` for D-02 hard-false flags and typed boundaries (BD-007);
- `capture` for scoped bootstrap HTTPS retrieval via a pinned external `curl` binary (BD-232).

`xtask` is strictly dev-only (`Layer T`, `publish = false`). Production binaries (`fpline`, `fplined`, `fpline-scored`, `fpline-mcp`, `fpline-tui`), domain kernels (`K`), engines (`E`), and sans-I/O adapters (`V`) never depend on `xtask`.

## Inputs

- Workspace manifests and configuration files: root `Cargo.toml`, `rust-toolchain.toml`, `franken-stack.lock`, `deny.toml`, `docs/delivery/roster.toml`, `registries/budgets.toml`, `registries/build_profiles.toml`, and `registries/lifts.toml`.
- Crate contract documents (`CONTRACT.md`) for every active crate, plus the canonical template `docs/templates/CONTRACT.md`.
- Pinned golden and fixture artifacts under `data/golden/bd-001/`..`bd-010/` and `data/fixtures/bd-001/`..`bd-010/`, verified by BLAKE3 digest.
- For `capture` (BD-232): approved source/terms manifests and pinned external `curl` identity (absolute path, pinned version, executable digest).
- Dependencies: `std` only (no third-party crates in `xtask/Cargo.toml`), plus external `curl` invocation restricted to `capture` under §42.3's bootstrap HTTPS contract.

## Outputs

- Process exit codes (`0` on pass, non-zero on check failure) and deterministic human-readable or `--json` CI diagnostic reports naming the exact failing file, row, cell, or rule.
- For BD-002's library exports inside `xtask`: parsed and validated `BudgetRegistry`, `BudgetRow`, `LayerTotals`, `MilestoneTotals`, and `ContractValidationError` structures consumed directly by BD-003 (`check-layers`, `check-scope`) and BD-006 (`check-names`).
- Structured `fpline.testlog/1` (`FMT-TESTLOG-1`) NDJSON step logs produced by the companion scripts under `tests/e2e/bd-00*.sh` (imported into CAS by digest once BD-024 lands).
- `xtask` emits CI diagnostics rather than product `Claim` or `LegalFact` envelopes and carries no `verbs.toml` entry (§44).

## Invariants

- **Std-only workspace tool (§42.3):** `xtask` links only Rust `std` and sets `publish = false` (D-32); it carries no `asupersync`, `fsqlite`, or `frankensim` code (`L2-01`, `D-12`).
- **No unsafe or unstable features (L-3):** `#![forbid(unsafe_code)]`, zero `#![feature]` attributes.
- **Fail-closed contract and registry checks (L-5, L-7):** rejects missing, duplicate, or out-of-order §0.2 contract headings; rejects missing fields, invalid layers (`S0|R|K|E|V|H|U|T|satellite`), duplicate crates, active rows without a valid `CONTRACT.md`, undeclared 76th crates lacking a `BUDGET-AMEND-` reference, cell-level drift from §42.3, or total-sum drift from §42.4.
- **Oracle independence (§51.3):** never regenerates pinned goldens or expected answers from candidate code; verifies pinned golden digests (BLAKE3) before reconciliation.
- **Secret and lane hygiene (INV-SUB-33, PO-CORE-02):** logs and diagnostics never emit secrets, credentials, or non-public bytes.
- **Runtime protocols:** `xtask` executes synchronous single-process CLI checks and participates in no async or distributed `LabRuntime` protocol (cancellation/crash/partition/replay applies to runtime `R`/`H` crates, not synchronous `xtask` static checks).

## Refusals

`xtask` checks prior to product verb wiring emit structured CI diagnostics rather than product `FMT-ENV-1` refusal envelopes:
- `check-roster` (BD-001): CI diagnostics for missing/unadmitted `owner_decision_ref` or uncovered Restricted-Party runner scope.
- `check-contract` and `check-budgets` (BD-002): CI diagnostics naming the exact failing file, heading, row, crate, and cell (missing/duplicate/out-of-order heading; duplicate crate; missing `first_ship`; invalid `layer`; active crate without `contract` or with invalid contract; undeclared crate without `BUDGET-AMEND-`; cell mismatch against §42.3; total mismatch against §42.4; pinned golden digest mismatch).
- Downstream `xtask` subcommands emit specific registered refusal codes in their diagnostics where mandated by the plan: `FPLINE-REF-500` (stack-lock mismatch, BD-005), `FPLINE-REF-501` (duplicate `asupersync` package id, BD-004), and `FPLINE-REF-502` (`Cx` outside the eight D-27 crates, BD-005).

## Determinism class

- `Exact` for all static checks (`check-roster`, `check-contract`, `check-budgets`, and upcoming WP-00 static checks), TOML/Markdown parsing, internal pure-Rust BLAKE3 hashing, row-by-row reconciliation, and total recomputation. Outputs and digests are bit-for-bit identical across `x86_64-linux` and `aarch64-darwin` debug and release builds (PO-NUM-3, §43.1).
- `capture` (BD-232, external HTTPS) interacts with external public servers; once bytes are retrieved, receipt formatting and digest computation are `Exact`.
- No `ThreadVariant` output is produced or certified (INV-SUB-23).

## Evidence class of outputs

- All static `xtask` check verdicts are deterministic CI verification diagnostics backed by pinned repository inputs and BLAKE3-pinned goldens.
- Target figures in `registries/budgets.toml` (`653` kLOC planned total, `751` kLOC 1.15× ceiling, `≈115` kLOC M0 slice, per-crate `kloc_target`) remain explicitly labeled `TARGET`s and are never promoted to completion claims or `FACT`s (A-11, §0.7 rule 3).
- Pre-CAS test logs produced by `tests/e2e/bd-00*.sh` conform to `fpline.testlog/1` and remain subject to independent re-validation when BD-042, BD-276, and BD-097 land.

## Validity domain

- Local git checkout of `franken_pipelines` built with the pinned suite toolchain (`nightly-2026-08-31`, FD-RUST-00) on `x86_64-linux` or `aarch64-darwin`.
- Covers repository layout, crate contracts, budget/name/layer/dependency/flag/claim registries, and scoped bootstrap public-data capture.
- Explicit no-claim boundaries: passing `xtask` checks proves workspace hygiene and structural conformance only; it never proves domain physics accuracy, regulatory compliance, or capability completion without the remaining §0.2 conditions (oracles, typed `Claim`/`LegalFact` outputs, `LabRuntime` protocols, CLI exposure, and gate PASS records).

## Oracles

- Pinned §42.3 crate-map golden: `data/golden/bd-002/crate-map-42.3.md` (extracted verbatim from `COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md` §42.3 and pinned by BLAKE3 digest).
- Pinned §42.4 layer and milestone totals golden: `data/golden/bd-002/totals-42.4.json` (independent recomputation of 75 crates / 653 kLOC total and 31 crates / 290 kLOC at M0, verified against §42.4).
- Official BLAKE3 reference test vectors (input lengths 0, 1, 64, 1024, 1025, 2048 bytes) verifying the internal std-only BLAKE3 digest engine bit for bit.
- Seeded violation fixtures under `data/fixtures/bd-002/` (filled contract, omitted-section mutation, undeclared 76th crate, swapped-milestone mutation, equal-and-opposite kLOC mutation, dropped `fpline-fa-bridge` dependency clause), exercised end to end by `tests/e2e/bd-002-contract-budgets.sh` with `fpline.testlog/1` NDJSON logging.
- Gate records: BD-010 (`GATE-SCOPE-01` seeded-violation proof over every `xtask` check) and downstream `GATE-NAME-01` (BD-006 / BD-102).

## Known gaps

- **Current implementation status (§0.2):** `BD-001` through `BD-007` are implemented and closed (`check-roster`, `check-contract`, `check-budgets`, `check-layers`, `check-scope`, `check-deps`, `check-stack-lock`, `check-cx`, `check-names`, `check-lifts`, `check-flags`, `check-claims`, `check-security`, `profile-activation`, and `capture`).
- **Remaining open WP-00 / M0 items:**
  - `BD-010` (`GATE-SCOPE-01` unified seeded-violation gate record) remains open until live M0 BuildProfile verification closes.
  - `BD-950` (`check-deps --live`): `deny.toml` admits `fsqlite` plus all 14 `fsqlite-*` sibling rider crates and `check-stack-lock` proves algebraic feature-DAG leaf closure for `FD-CORE-00` (`blake3 =1.8.2`), but live `m0` and `m0-kill-fsql` dependency checks remain blocked on an owner ruling for upstream `asupersync =0.7.0` (`nkeys -> rand`, plus missing `LICENSE` files and `-With-` license spelling in `franken-{decision,evidence,kernel} =0.7.0`) and `fsqlite-func` (`rand`) against unconditional `L-4` / `ADR-RNG-01`.
  - `BD-232` (`capture`): harness and loopback E2E pass, while the 4 manual public-terms readings and live RM26-6 workbook URL capture remain open.
- **OPEN-001 (licence rider question (b)):** Owner decision `odr_open_001_b_20261202_01` was recorded on `2026-12-02` in `docs/delivery/roster.toml` covering M0–M2 non-`frankensim` crates; `xtask` itself remains strictly uncovered (`std`-only, zero `asupersync`/`fsqlite`/`frankensim` code).
