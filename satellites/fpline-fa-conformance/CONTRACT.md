# Crate contract for fpline-fa-conformance

- **Layer** — satellite, Ledger subsystem, 3 kLOC target (§42.3)
- **First ship** — M2 integration tests only
- **Authoring beads:** `BD-196` (matrix), `BD-1006` (posting keys), `BD-1009` (fuel controls)
- **Earliest consuming bead:** `BD-1011` (`fpl-bd-1005-km9n.6`)

## Purpose

Compare synthetic pipeline workpapers and the shadow executor with an isolated
franken_accounting (FA) process. BD-1011 consumes the posting-key work for
service exports. BD-214 owns later bridge admission. No M0–M2 delivery gate
depends on the result.

## Inputs

The compiler takes signed FMT-OUTBOX-1 documents, a signing secret on stdin,
the exact book and principal, or synthetic month, fuel, chart, recovery and
Page 700 inputs. The March gas examples use integer USD cents. Quantities,
contract identities and dates stay in the workpapers.

The private Cargo workspace and lock resolve the local `fpline-` crates
`books`, `claim`, `core`, `cos`, `fa-bridge`, `formats`, `lab`, `money`,
`registry`, `stamp`, `time` and `units`. The Python driver uses the service's
`fa_process.py` adapter. FA, fad and fa-verify are separate executables
with build-manifest pins. No product crate links this test harness.

## Outputs

The example and BD-196 integration test share `run_compiler`. It writes
canonical JSON to stdout without posting. The driver retains source detail,
requests, receipts, replay comparisons and `admission.json` in a fresh private
run directory. FMT-TESTLOG-1 records bind the inputs, steps and log digest.
The subprocess results are diagnostics for INT-FA-PL-001.

## Invariants

D-12 and D-30 keep FA out of the main workspace and all production posting
paths. Only balanced money legs enter the simulated books. Preserve each
original key, signed payload, principal and book through lookup. A lost
reply or a late writer cannot authorize another dispatch. Recover by reading
the prior slot and matching plan, entry, workpaper and certificate. Simulated
reviewers carry no independent authority. Rust forbids unsafe code.

## Refusals

This test-only surface emits no product refusal codes. A missing FA tool
reports `NOT-RUN` with `fa_unreachable`. A pin mismatch blocks use of that
tool. Restore the expected build inputs before retrying. A measured mismatch
fails the comparison. Keep any unresolved dispatch for read-only recovery.
Required posting-key and fuel checks fail if their independently pinned
compiler example or other required inputs are absent.

## Determinism class

Exact for the same source bytes, key, scope, seed and sample. Compare money
by account and dimension to the cent. LabRuntime seeds 42 and 43 replay the
two acknowledgement orders. Fresh secrets, process timing, throughput and
temporary paths are run-specific observations.

## Evidence class of outputs

Synthetic simulation evidence only. The internal fold remains
`ShadowUncertified`. An offline preflight, reference replay or unavailable
matrix grants no bridge admission. GATE-FA-01, KILL-FA-FIT and KILL-FA-SCALE
are separate triggers for later review.

## Validity domain

Use fresh isolated USD books, Part 201 gas and Part 352 liquids charts,
the synthetic March 2026 gas flows and 2021–2025 annual Form 6 cases. The
example can also inspect supplied authenticated documents offline. No
operator book, public filing or live cash transfer is in scope.

## Oracles

`tests/e2e/fa_conformance_harness.sh` checks the signed compiler on 50
synthetic months, recovery schedules and five Stamp years even without FA.
With eligible tools it compares actual FA responses and retained evidence.
`tests/controls.py` exercises adverse cases. The repository-relative source
pins below use BLAKE3.

| Input | Digest |
|---|---|
| `registries/charts/ferc_part_201.toml` | `9dceae555f7386939eb4df0d96e088917fce54b99465beaf7d5403140f575f9d` |
| `registries/charts/ferc_part_352.toml` | `db23a9cfc02dcc5d80c7512f285c9d0d9b7d179d31f9c87062f222047ddb052e` |
| `fixtures/stamp/keystone_p700_2021_2025.toml` | `03f0c24c101404a462170d7ca5ed3265b0ea3028c22d9eb627b4f111c2c382fe` |
| `registries/ferc_xbrl_concepts/2025-v0.toml` | `b429a5a3f83a43e8e0d504a4d8abb20982d4df481244538562bba06f90458d47` |

## Known gaps

Partial implementation. The full pinned matrix, Generated-grade promotion,
F-1 unit coverage, cancellation, partition and crash qualification including
1,000 daemon interruptions, and release-scale measurements remain open.
The smaller Rust footprint reflects reuse of the shadow executor and
Python subprocess driver, with qualification still pending. No certified
evaluation or production bridge is claimed.
