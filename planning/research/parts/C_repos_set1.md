## Supporting suite libraries (set 1: numerics, data, docs, media, systems)

Survey date 2026-11-27, read-only. LOC = all `*.rs` excluding `target/`, `.claude/` worktrees and `.git` (includes tests, fuzz, artifacts and scratch files, so it overstates library size). Tests = count of `#[test]` attribute lines. Cross-cutting facts:
- **Toolchains:** every repo pins a dated nightly in `rust-toolchain.toml`, mostly `nightly-2026-08-31`. The outliers are frankensympy (`2026-08-20`), franken_node (`2026-09-21`) and frankentts (`2026-07-05`). One franken_pipelines workspace has to pick one nightly that builds every sibling it links.
- **asupersync version skew (local `/Users/jemanuel/projects/asupersync` is 0.7.0, HEAD 9c64d5d, 2026-11-27):**
  - 0.7.0: franken_numpy (exact `=0.7.0`), frankenpandas, franken_node, frankenfs, frankentts.
  - Path dependency on HEAD: frankensympy.
  - Git revs: franken_nlp at `362dc5b` and franken_manim at `a5d23e8` (around v0.6.0).
  - 0.6.2: franken_markdown.
  - 0.5.0: frankenjax, frankengit, franken_whisper (exact `=0.5.0`), and frankenlibc via `asupersync-conformance`.
  - None: frankenredis (an adapter was evaluated and rejected) and frankenmermaid.
  - Consequence: Cargo treats 0.5, 0.6 and 0.7 as incompatible, so linking several of these crates into one binary builds duplicate runtimes whose `Cx` and lab types do not interoperate. franken_pipelines should depend only on crates that agree with its asupersync version, or on crates with the asupersync feature turned off.
- **License:** all 15 `LICENSE` files are "MIT License (with OpenAI/Anthropic Rider)". The rider says derivative works must carry it unmodified, and it bars use by, or provision to, the named Restricted Parties, including "benchmarking ... evaluation harness". An agent gym is exactly that kind of harness, so the rider governs who the gym can be shown or given to. Some Cargo manifests still say plain `license = "MIT"` (frankenjax, franken_manim).

### franken_numpy (`fnp-dtype`, `fnp-ndarray`, `fnp-iter`, `fnp-ufunc`, `fnp-linalg`, `fnp-random-core`, `fnp-random`, `fnp-io`, `fnp-conformance`, `fnp-runtime`, `fnp-python`) — /Users/jemanuel/projects/franken_numpy
- **Purpose:** Clean-room NumPy in safe Rust. The 10 core crates use `#![forbid(unsafe_code)]`; `fnp-python` reaches 499/499 of `numpy.__all__`, partly through native routes and partly by falling back to NumPy.
- **Key crates/APIs:**
  - `fnp-ufunc::UFuncArray`: stores `Vec<f64>` plus an `IntegerSidecar` for integers above 2^53.
  - `fnp-linalg`: pure-Rust QR, SVD, eig, Cholesky, `solve`/`lstsq`/`pinv`/`expm`, about 100 functions.
  - `fnp-random`: PCG64DXSM bit-exact against NumPy, `SeedSequence::spawn`, 40+ distributions.
  - Financial `fv/pv/pmt/npv/irr/mirr`; datetime64 `busday_*`; FFT, polynomials, masked arrays.
  - `fnp-runtime`: Strict/Hardened modes plus `EvidenceLedger`.
- **asupersync / sibling deps:** `asupersync =0.7.0`, optional, `default-features=false`. It is used only in `fnp-runtime`/`fnp-conformance`, for conformance and RaptorQ pipelines, and never schedules kernels. Optional `ftui 0.11`. No other siblings (root `Cargo.toml`).
- **Maturity:** 723K LOC, ~9.9K tests, v0.6.0, 8,433 commits, last commit 2026-11-27 ("fix(linalg): match NumPy matrix power multiplication order"). Gaps from README §Limitations:
  - No PyPI release.
  - No BLAS; GEMM above about 2000x2000 is slower than OpenBLAS.
  - `UFuncArray` integer math rounds through f64 except for 10 ops.
  - No sparse matrices; those live in frankenscipy, which is not in this set.
- **Pipeline-sim relevance:** High.
  - Dense state vectors and small or medium Jacobian solves for steady-state hydraulic Newton iterations.
  - Seeded, spawnable RNG streams per stochastic process (demand, outages, meter noise), which suits deterministic replay.
  - `npv/irr/pmt` for capex and M&A screens; `busday_*` for nomination and settlement calendars.
- **Cautions:** README §Determinism Guarantees says shape, dtype, RNG and IO are bit-exact; linalg is bit-deterministic only per platform and toolchain. `rayon` is non-optional in `fnp-ufunc`/`fnp-linalg` and parallelizes reductions above size gates. Verify the results do not change with thread count before relying on bit-replay. Large networks will need sparse solvers from elsewhere.

### frankenpandas (`frankenpandas` facade, `fp-types`, `fp-columnar`, `fp-dot-kernel`, `fp-frame`, `fp-index`, `fp-expr`, `fp-groupby`, `fp-join`, `fp-io`, `fp-runtime`, `fp-conformance`, `fp-bench`, `fp-frankentui`, `fp-python`) — /Users/jemanuel/projects/frankenpandas
- **Purpose:** pandas API in safe Rust, workspace-wide `forbid(unsafe_code)`. It runs a differential conformance check against a pinned pandas 2.2.3 (1,387 packets). The PyO3 binding is "not yet a drop-in".
- **Key crates/APIs:**
  - `DataFrame`/`Series`; typed `DatetimeIndex` with `tz_localize`/`tz_convert`, `PeriodIndex`, `MultiIndex`.
  - `rolling`/`expanding`/`ewm`/`resample`; `asof`, `between_time`.
  - `merge_asof_with_options(MergeAsofOptions{tolerance, by, allow_exact_matches})`; GroupBy with `ohlc` and `agg_named`; `eval`/`query`.
  - `DataFrameIoExt`: CSV, Parquet, Feather/IPC, Excel, SQL via the `SqlConnection` trait (sqlite, mysql, Tokio-free postgres), HTML, Markdown, LaTeX.
  - `PlotSpec::to_svg()`.
- **asupersync / sibling deps:** `asupersync 0.7.0`, optional (`fp-runtime/asupersync`, default off). No sibling crate deps.
- **Maturity:** 850K LOC, ~9.9K tests, v0.7.1, 9,860 commits, last commit 2026-11-27. Gaps from README §Limitations, line 1791:
  - 38 documented divergences in `DISCREPANCIES.md`.
  - Datetime columns are stored as Int64 ns; mixed naive/tz-aware `parse_dates` falls back to strings.
  - ORC, SPSS and GBQ are deferred.
  - No pooled parallelism.
- **Pipeline-sim relevance:** High.
  - SCADA historian tag series: resample, rolling, irregular-to-regular conversion.
  - `merge_asof` to align meter tickets and chart readings with SCADA snapshots.
  - Groupby allocations: imbalance, LAUF, fuel.
  - Monthly settlement and billing statements exported to Markdown, Excel or Parquet for agent reports.
- **Cautions:**
  - Heavy dependency tree: arrow and parquet 60.2, calamine, optional hdf5, mysql, and bundled C SQLite through the default `sql-sqlite` feature.
  - Requires nightly cargo `profile-rustflags`; release builds use `+avx2,+fma` for `fp-dot-kernel` and SSE4.1 for `fp-columnar`.
  - `std::thread::scope` fan-out (142 sites) needs a check that float reductions are order-stable.
  - The repo root is cluttered with agent scratch files (`chk*.txt`, `do_commit*.sh`).

### frankenjax (`fj-core` (pkg `frankenjax-core`), `fj-lax` (`frankenjax-lax`), `fj-ad`, `fj-api`, `fj-trace`, `fj-dispatch`, `fj-egraph`, `fj-interpreters`, `fj-cache`, `fj-ledger`, `fj-runtime`, `fj-backend-cpu`, `fj-backend-gpu`, `fj-ffi`, `fj-py`, `fj-conformance`, `fj-test-utils`) — /Users/jemanuel/projects/frankenjax
- **Purpose:** Clean-room Rust version of JAX transform semantics: a Jaxpr IR plus `jit`, `grad`, `vmap`, and JVP/VJP for all 157 V1 local primitives. 861 conformance fixtures are checked against JAX 0.9.2.
- **Key crates/APIs:**
  - `fj-api`: `jit`, `grad`, `vmap`, `value_and_grad`, `jacobian`/`jacfwd`/`jacrev`, `hessian`, `lax`, `random`.
  - `fj-trace::make_jaxpr` traces Rust closures.
  - Control flow (`cond`, `scan`, `while_loop`, `fori_loop`) with AD support.
  - Linalg (Cholesky, QR, SVD, LU, Solve) and FFT, with AD rules.
  - `fj-egraph` optimizer; ThreeFry2x32 PRNG; `fj-backend-cpu` dependency-wave Rayon executor.
- **asupersync / sibling deps:** `asupersync 0.5.0`, optional in `fj-runtime` (`asupersync-integration`, default off) and a test-internals dependency in `fj-conformance`. Optional `ftui 0.2.1`. franken_whisper depends on `fj-lax`/`fj-core` by path.
- **Maturity:** 494K LOC, ~9.4K tests, v0.1.0, 4,491 commits. Last commit 2026-10-26, about a month behind the rest of the suite. pmap collectives fail closed; the "GPU" backend is CPU-emulated multi-device.
- **Pipeline-sim relevance:** Medium-high.
  - Differentiable steady-state and transient hydraulics: Jacobians for Newton solves of nodal mass balance, `scan` for time-stepped linepack or transients.
  - Gradient-based calibration of roughness, compressor efficiency and heat transfer against SCADA.
  - Setpoint optimization, such as minimizing compressor fuel.
  - Learned surrogates for fast agent rollouts.
- **Cautions:** Its asupersync 0.5.0 conflicts with the 0.7.0 core. Rayon wave parallelism and `numerically_unsafe_rules()` fast-math rewrites must stay off for bit replay. It is early (0.1.0) and less actively maintained than the other numerics repos.

### frankensympy (`frankensympy` root plus 29 `fsym-*`: `fsym-core`, `fsym-polys`, `fsym-calculus`, `fsym-solvers`, `fsym-simplify`, `fsym-matrices`, `fsym-proof-kernel`, `fsym-numeric-consumer`, `fsym-durable`, `fsym-runtime`, `fsym-python`, ...) — /Users/jemanuel/projects/frankensympy
- **Purpose:** A proof-carrying CAS meant as a drop-in SymPy 1.14.0 replacement. Architecture: a Python object shell over a deterministic Rust term DAG, plus an evidence graph. README banner: "implementation in progress, pre-certification ... no compatibility profile is certified" (`/Users/jemanuel/projects/frankensympy/README.md` line 5).
- **Key crates/APIs:**
  - Rust root modules `session`, `objective`, `optimization`, `parametric`, `scalar_bracket`, `certification` (`src/lib.rs`).
  - Development Python API `compile_residual_system`: checked sparse Jacobians, sparse nonlinear root solving up to 256 variables, nonlinear least squares with bounds and fixed parameters, certified scalar root brackets and isolation, compiled derivative or Hessian programs, Lambert-W.
- **asupersync / sibling deps:**
  - `asupersync = { path = "../asupersync" }`, so it tracks HEAD; used in `fsym-runtime`, `fsym-durable` (optional) and `fsym-python`.
  - `fnp-linalg` path `../franken_numpy-pin/...` and `fsci-opt` path `../frankenscipy-pin/...`. **Neither pin directory exists** under /Users/jemanuel/projects; `registries/dependencies.toml` expects `/data/projects/franken_numpy-pin`.
  - `publish = false`.
- **Maturity:** 440K LOC, ~5.5K tests, v0.1.0, 1,633 commits, last commit 2026-11-27. Status is `implemented_uncertified`; all validated and certified gates are open.
- **Pipeline-sim relevance:** Medium-high.
  - Derive and check closed-form hydraulics: Weymouth, Panhandle A/B, AGA fully-turbulent, Darcy-Weisbach/Colebrook, compressor polytropic head, pump affinity laws.
  - Produce compiled residual and Jacobian programs for network solvers.
  - Use certified root brackets to double-check simulator results inside agent-grading tests.
- **Cautions:** The workspace will not resolve on this host without the missing pin worktrees. The asupersync path dependency floats, which is unreproducible. Examples are Python-surface development APIs, and the Rust facade is unstable. Do not put it in the hot sim loop; use it offline for derivations and verification.

### franken_node (`frankenengine-node` (bin `franken-node`), `franken-security-macros`, `frankenengine-verifier-sdk`) — /Users/jemanuel/projects/franken_node
- **Purpose:** A "trust-native" JavaScript/TypeScript runtime product layer: trust cards, revocation-first execution, signed incident-replay bundles, migration autopilot, and a fleet quarantine control plane. The VM, parser and GC live in the sibling `franken_engine`.
- **Key crates/APIs:** `franken-node` CLI (`trust scan`, `migrate`, `fleet serve`/`agent`, replay `--execute`). Verifier SDK `frankenengine_verifier_sdk::honesty_manifest::verify_honesty_manifest`. Decision receipts and incident bundle schemas.
- **asupersync / sibling deps:**
  - `asupersync 0.7.0` via the `asupersync-transport` feature, which is **on by default**; the fleet server runs on fastapi_rust and asupersync.
  - `tokio` (sync, time) is also a dependency.
  - Path deps `../franken_engine/crates/franken-engine` and `franken-extension-host` (default `engine` feature), `../frankentui/crates/ftui`, and `fsqlite 0.1.19` (its root `Cargo.toml` documents a two-fsqlite hazard).
- **Maturity:** 1.55M LOC, ~29.9K tests, v0.2.0, 6,418 commits, last commit 2026-11-27. Pre-1.0: the CLI and JSON shapes are stable, internal APIs are not.
- **Pipeline-sim relevance:** Low-medium.
  - Only matters if agent-authored plugins, scenario scripts or operator UIs run as sandboxed JS/TS extensions.
  - Its signed decision receipts, replay bundles, counterfactual re-evaluation and honesty-manifest pattern are worth copying for an auditable agent-action ledger.
- **Cautions:** Very large. Path dependencies on sibling checkouts pin nothing. It mixes tokio and asupersync. It is not a numerics or sim dependency; borrow its patterns rather than link it.

### frankenredis (`fr-protocol`, `fr-command`, `fr-store`, `fr-expire`, `fr-persist`, `fr-repl`, `fr-sentinel`, `fr-eventloop`, `fr-runtime`, `fr-server`, `fr-config`, `fr-fec`, `fr-simd`, `fr-uring`, `fr-conformance`, `fr-bench`; bin `frankenredis`) — /Users/jemanuel/projects/frankenredis
- **Purpose:** Clean-room Redis 7.2.4 speaking RESP2/3. It implements all 242 commands and 150 subcommands, has a 5,076-case differential corpus, and runs Redis's own Tcl suite against itself. Sentinel failover is included.
- **Key crates/APIs:**
  - `fr_store::Store`, an in-process engine. Every mutator takes an explicit `now_ms: u64`, so a virtual clock drives TTL and LFU decay.
  - `fr_protocol::parse_frame_with_config` and `RespFrame`.
  - `fr-persist` RDB/AOF replay outside the server; runtime drivable without a socket (README §Embedding).
  - Streams (`XADD`), pub/sub with deterministic unsubscribe ordering, keyspace notifications.
- **asupersync / sibling deps:** None. It uses `mio`; README Roadmap item 5 says an asupersync adapter "was evaluated and rejected" and the `fr-runtime` stubs are empty. No siblings.
- **Maturity:** 626K LOC (inflated by many root-level `test_*.rs` scratch files), ~5.8K tests, v0.3.0, 8,906 commits, last commit 2026-11-27. Gaps: no multi-node cluster sharding, plaintext only, RaptorQ automatic repair disabled.
- **Pipeline-sim relevance:** Medium.
  - Embed `fr-store` in-process as a deterministic KV and streams store for SCADA tag "current value" tables, alarm and event streams (`XADD`), and nomination queues.
  - Or run `frankenredis` as a pub/sub bus when the sim service is multi-process and agents connect with stock Redis clients.
- **Cautions:**
  - Not on asupersync, so the server's own event loop sits outside lab-runtime control. For determinism, use only the `fr-store` API driven by sim time.
  - Eviction samples keys at random; confirm the RNG is seedable.
  - The root directory hygiene is poor.

### frankenfs (`ffs`, `ffs-core`, `ffs-ondisk`, `ffs-block`, `ffs-journal`, `ffs-mvcc`, `ffs-btree`, `ffs-alloc`, `ffs-inode`, `ffs-dir`, `ffs-extent`, `ffs-xattr`, `ffs-fuse`, `ffs-repair`, `ffs-ext4`, `ffs-btrfs`, `ffs-fat`, `ffs-ntfs`, `ffs-zfs`, `ffs-cli`, `ffs-tui`, `ffs-harness`, `ffs-ops`, ...) — /Users/jemanuel/projects/frankenfs
- **Purpose:** Userspace Rust filesystems (ext4, btrfs, FAT16/32, NTFS, ZFS) via FUSE and offline-image tools, with block-level MVCC and RaptorQ repair. README: "All profiles remain experimental."
- **Key crates/APIs:** `OpenFs`, `ffs-cli` (`mount`, `mount-write`, `tui`, `scrub`, `format`, `resize`), `ffs-mvcc`, `ffs-repair`.
- **asupersync / sibling deps:** `asupersync 0.7.0` with `simd-intrinsics`, a required dependency across about 20 crates (241 source files reference it). Lab and test-internals usage appears in `ffs-mvcc`, `ffs-block`, `ffs-core` and `ffs-fuse`. Also `ftui 0.11`; vendored `fuser`.
- **Maturity:** 1.22M LOC, ~13.8K tests, `ffs` v0.2.0 (`ffs-core` 0.1.0), 10,405 commits, last commit 2026-11-27. Gaps: writable profiles are evidence-gated, there is no hardware power-loss qualification, and multi-device btrfs RW is missing.
- **Pipeline-sim relevance:** Low as a dependency; the sim does not need filesystem emulation. Worth reading as the most thorough real-world example of asupersync `Cx` budget and cancellation threading plus lab-runtime tests (`crates/ffs-mvcc`). Its MVCC and RaptorQ patterns could inform durable scenario or snapshot storage.
- **Cautions:** FUSE and Linux-centric. Its README admits context propagation is incomplete. Do not link it.

### frankengit (48 `fgit-*` crates incl. `fgit-lab`, `fgit-runtime`, `fgit-chronicle`, `fgit-authority`, `fgit-authority-fsqlite`, `fgit-git-object`, `fgit-pack`, `fgit-wire`, `fgit-raptorq`, `fgit-forge`, `fgit-agent`, `fgit-cli` (bin `fg`)) — /Users/jemanuel/projects/frankengit
- **Purpose:** Clean-room pure-Rust Git-compatible forge. Its truth model is an immutable `RepositoryDecisionBatch` stream plus a tiny CAS-selected `RepositoryAuthorityHead`. README status: "not yet a general-purpose Git server, a production-ready forge, or a GitHub replacement."
- **Key crates/APIs:**
  - `fgit-lab`: "deterministic protocol laboratory: virtual time, seeded entropy, enumerable failpoints, controlled schedules, composed fault models, and byte-identical logical traces" (`Lab`, `LabConfig`, `ReplayClass`).
  - `fgit-runtime`: asupersync node profile with budget and capability policy.
  - The `fg` one-node CLI accepts stock Git push and clone over raw, HTTP and SSH.
- **asupersync / sibling deps:** `asupersync 0.5.0`, `default-features=false`, used in 77 files including `fgit-lab` (`asupersync::cx::cap`). `fsqlite =0.4.10`; `constellation.lock` pins `sqlmodel-frankensqlite 0.5.0` and `ftui 0.10.0`.
- **Maturity:** 1.40M LOC, ~13.3K tests, crates v0.0.1, 5,814 commits, last commit 2026-11-27. It has executed one-node push/PR/backup-restore workflows; team deployment and release qualification remain open.
- **Pipeline-sim relevance:** Medium, mostly as a design reference.
  - `fgit-lab` is the closest existing template for franken_pipelines' deterministic fault-injection harness: virtual time, seeded entropy, failpoints and byte-identical traces.
  - The decision-stream plus CAS-head model fits an append-only agent-action and regulatory-record ledger.
  - It could later host versioned scenario packs, but plain Git is the pragmatic choice for now.
- **Cautions:** Version 0.0.1. Its asupersync 0.5.0 conflicts with 0.7.0. The workspace is huge, with strict pedantic and nursery lints. It is source-available, not OSI open source.

### franken_nlp (`franken_nlp`; bins `fnlp`, `franken_nlp`) — /Users/jemanuel/projects/franken_nlp
- **Purpose:** Pure-Rust CPU inference engine for a single model, Nanbeige4.2-3B in custom int4/int8 formats. It wraps the model in an NLP toolbox:
  - Schema-valid-by-construction extraction.
  - Source-grounded NER and entity resolution.
  - Classification and dimensional sentiment.
  - Redaction.
  - Cited summaries and passage QA.
  - Pairwise, rubric and faithfulness judgment.
  - Durable corpus jobs and a batch daemon.
- **Key crates/APIs:** `fnlp candidate source-int4 ...` routes (generation/chat, extraction, NER, QA, redaction, jobs), `fnlp pull`, `fnlp batch` NDJSON daemon, `robot schema|health`. Cargo features: `asupersync-runtime`, `frankentorch-leaves`, `metadata-store` (fsqlite).
- **asupersync / sibling deps:** asupersync at git rev `362dc5b`, optional (`asupersync-runtime`), 35 files. frankentorch `ft-core`/`ft-kernel-cpu`/`ft-serialize` at rev `523aaf8`. frankensqlite `fsqlite` at rev `5676cb9`. All are git-pinned and optional.
- **Maturity:** 474K LOC, ~8.7K tests, v0.1.0, 1,542 commits, last commit 2026-11-27.
  - The README says it is "written in the present tense, as if the entire design ... is fully realized", so most of its tables describe the 1.0 target.
  - Real routes are under `candidate` and require the `asupersync-runtime` feature.
  - `WIRING.md` records build authority as **BLOCKED** until a DSR receipt exists.
- **Pipeline-sim relevance:** Medium, offline or async only.
  - Parse FERC tariffs, 49 CFR 192/195 sections, TSA directives, gas transportation agreements and incident narratives into typed records such as rate schedules, MDQ and penalties.
  - Grade agent-written filings for faithfulness against source text.
  - Redact PII in generated documents.
- **Cautions:**
  - Downloads a model artifact of about 2 GB, and conversion needs about 8.3 GB of source weights.
  - CPU-heavy; keep it out of the deterministic sim tick.
  - Determinism is scoped to greedy decoding under a declared numerics profile.
  - The README overstates current capability.

### franken_markdown (`franken_markdown` (lib + bins `fmd`, `fmd-lsp`), `fmd-font`, `fmd-math`) — /Users/jemanuel/projects/franken_markdown
- **Purpose:** Clean-room Markdown renderer to self-contained HTML, compact tagged PDF (including PDF/A), SVG, EPUB and WASM, sharing one AST. On crates.io at 0.9.0 (released 2026-11-25).
- **Key crates/APIs:**
  - `parse_markdown`, `render_html_document`, `render_html_document_to_writer`, `render_pdf_document`, `render_pdf_with_diagnostics`.
  - `FontAssets` and `PdfImageAsset`: the caller supplies bytes, and the core never touches files or the network.
  - `src/diagrams.rs` is a "zero-dependency pure-Rust diagram compiler" covering Mermaid flowchart, state, class, ER, sequence, pie, timeline and ASCII. It also draws frankenmermaid SVGs as PDF vectors.
  - `fmd-math` TeX math.
- **asupersync / sibling deps:** `asupersync 0.6.2`, optional (`batch` feature: bounded workers, cancellation, deterministic receipts). No other siblings. franken_manim and frankentts consume `fmd-math`/`fmd-font`.
- **Maturity:** 539K LOC, ~7.7K tests, v0.9.0, 2,547 commits, last commit 2026-11-27. Core is `forbid(unsafe)` and denies `unwrap`/`expect`/`panic`. Gaps: PDF pagination (widow/orphan control) is still maturing, and arbitrary CSS does not render in PDF.
- **Pipeline-sim relevance:** High. Agent-written outputs map onto its library API and render to HTML or PDF:
  - Operator shift reports, PHMSA annual and incident (F 7100/7000-style) drafts, integrity management summaries, rate-case exhibits, settlement statements.
  - Fixed input plus `SOURCE_DATE_EPOCH` yields stable bytes, which allows golden-file tests of reports.
  - Inline Mermaid handles simple network and process diagrams.
- **Cautions:** Its asupersync 0.6.2 does not match 0.7.0; leave the `batch` feature off and drive rendering from the sim's own runtime. Low risk otherwise.

### frankenmermaid (`fm-core`, `fm-parser`, `fm-layout`, `fm-render-svg`, `fm-render-canvas`, `fm-render-term`, `fm-wasm`, `fm-cli`, `fm-regression-harness`) — /Users/jemanuel/projects/frankenmermaid
- **Purpose:** Mermaid-compatible diagram engine with 32 diagram types and 18 layout algorithms plus Auto. Renders SVG, terminal, Canvas2D/WASM and an opt-in WebGPU path. The README says it renders 2K–10K-node graphs on which mermaid-js 11.15 stack-overflows.
- **Key crates/APIs:**
  - `fm_parser::parse` never errors; it recovers and returns diagnostics.
  - `fm_layout::layout_diagram_with_config(LayoutConfig{algorithm, cycle_strategy})`, `fm_render_svg::render_svg_with_layout`, `fm-render-term`.
  - Diagram types of interest: flowchart, architecture-beta, block-beta, gantt, sankey, state, timeline, xyChart, C4.
  - `MermaidLayoutDecisionLedger::to_jsonl()`.
- **asupersync / sibling deps:** No asupersync. `franken-kernel 0.7.0`; franken_networkx `fnx-*` git deps at rev `cb8bdb5` (optional `fnx-integration`); also `good_lp`, `nalgebra`, `chumsky`.
- **Maturity:** 394K LOC, ~5.7K tests, v0.6.1, 3,790 commits, last commit 2026-11-27. Gaps: sequence diagrams are partial, xyChart dual-axis is incomplete, the npm package is unpublished, and FNX directed analysis is still in canary.
- **Pipeline-sim relevance:** High for UIs and reports.
  - Pipeline system maps and station schematics: flowchart or architecture with cycle-aware layout.
  - Sankey charts for gas balance: receipts, deliveries, fuel, LAUF.
  - Gantt charts for outages, ILI runs and turnarounds; state diagrams for control logic.
  - Terminal rendering for a TUI control room; Canvas/WASM for a web operator UI.
- **Cautions:** README §Determinism: `fm-layout`/`fm-parser` use only BTreeMap and stable ordering, but floats are deterministic only per platform. The pressure-adaptive "global budget broker" allocates time as well as operation counts, so pin budgets and degradation level for byte-identical replay. Git deps on franken_networkx revs.

### franken_whisper (`franken_whisper`; bins `fw`, `franken_whisper`) — /Users/jemanuel/projects/franken_whisper
- **Purpose:** In-process pure-Rust Whisper ASR (large-v3-turbo) with Sortformer diarization, DTW word timestamps, NDJSON robot mode, live mic and pipe streaming (`fw robot listen`), and SQLite run history. The README claims it is 2.99x faster than whisper.cpp in a matched CPU test.
- **Key crates/APIs:** `orchestrator::{FrankenWhisperEngine, PipelineBuilder, PipelineConfig, CancellationToken}`, `model::{TranscribeRequest, TranscriptionResult, TranscriptionSegment, RunReport}`, `storage::RunStore`, `replay_pack::ReplayEnvelope`, `conformance::compare_segments_with_tolerance`.
- **asupersync / sibling deps:**
  - `asupersync =0.5.0` (exact pin) plus `franken-kernel`/`franken-evidence`/`franken-decision =0.5.0`.
  - Path deps on `../frankensqlite` (fsqlite 0.4.0), `../frankentorch` (ft-core, ft-kernel-cpu, ft-kernel-metal), `../frankentts/crates/ftts-kernels`, optional `../frankenjax` (`fj-oracle`) and optional `../frankentui`.
- **Maturity:** 386K LOC, ~5.9K tests, v0.12.1 (most release-mature of the media repos; GitHub releases plus crates.io), 3,983 commits, last commit 2026-11-25. Gaps: Sortformer is "development-uncertified"; single machine only.
- **Pipeline-sim relevance:** Low-medium. Useful for simulated control-room radio and phone traffic: a TTS-to-ASR loop for realism tests, human voice commands to the agent operator, or transcribing recorded tabletop or emergency drills into structured logs.
- **Cautions:**
  - Requires 1.6 GB (Whisper) plus 0.5 GB (Sortformer) model packages.
  - A source build needs `scripts/prepare_release_siblings.sh`.
  - The exact `=0.5.0` asupersync pin cannot coexist with a 0.7.0 dependency graph without duplication.
  - Audio I/O (`cpal`) is nondeterministic; replay should use recorded transcripts.

### frankentts (`ftts-core`, `ftts-model-qwen`, `ftts-kernels`, `ftts-artifacts`, `ftts-cli` (bins `ftts`, `franken_tts`), `ftts-video`, `ftts-voicecard`, `ftts-conformance`, `ftts-wasm`, `ftts-ffi`) — /Users/jemanuel/projects/frankentts
- **Purpose:** Pure-Rust CPU runtime for one TTS model, Qwen3-TTS-12Hz-0.6B-Base. Features: zero-shot voice cloning, 18 built-in voices, a FastEnhancer denoiser, `make-video`, and voice cards.
- **Key crates/APIs:**
  - `ftts say|enroll|voices|make-video|card`, `ftts robot schema|selftest`.
  - `ftts_kernels::route::optimized_default` is the int8 route; `FTTS_INT8=0` selects the bit-exact f32 reference route.
  - A C ABI for iOS (`ftts-ffi`) and WASM.
- **asupersync / sibling deps:** `asupersync 0.7.0`, `default-features=false`, in `ftts-core` (`wasm-browser-prod` profile on wasm32). `fmd-font 0.5.0` from crates.io.
- **Maturity:** 100K LOC, ~0.8K tests (smallest in this set), v0.1.12, 1,146 commits, last commit 2026-11-21. It measures 1.4–1.6x faster than real time on an M4 Pro, but there is no certified RTF row; a listening-based evaluation of the sampled path is still open.
- **Pipeline-sim relevance:** Low-medium.
  - Voice for simulated field technicians, shipper or schedulers' calls, and alarm annunciation in a control-room gym.
  - Narration for franken_manim explainer or incident-reconstruction videos.
- **Cautions:**
  - Default sampling uses temperature 0.9 and top-k 50. Reproducibility is "scoped to the same build, ISA, sampler version and seed" (`--seed`, default 0).
  - About a 2 GB model pull; the resident helper process listens on loopback.
  - Release builds use `panic = "abort"`.
  - It uses the same asupersync 0.7.0 as the core, which is good.

### franken_manim (`fmn`, `fmn-core`, `fmn-dmath`, `fmn-hash`, `fmn-geom`, `fmn-mobject`, `fmn-anim`, `fmn-render`, `fmn-text`, `fmn-tex`, `fmn-scene`, `fmn-studio`, `fmn-output`, `fmn-codec`, `fmn-runtime`, `fmn-platform`, `fmn-cli`, `fmn-python`, `fmn-wasm`, `fmn-conformance`, ... (24 crates + 2 spikes)) — /Users/jemanuel/projects/franken_manim
- **Purpose:** Deterministic pure-Rust rewrite of 3b1b manim. Native TeX-math through fmd-math (no LaTeX), analytic rasterization, and `--reproducible` renders that are bit-identical across linux-x86-64, linux-aarch64 and macos-aarch64 at any thread count.
- **Key crates/APIs:** `fmn` CLI, `fmn-python` (manimlib portal), Studio.
  - **`fmn-dmath`** is a zero-dependency crate, about 4.7K LOC, of "owned deterministic elementary functions": `exp`, `expm1`, `ln`, `log2`, `pow`, `powi`, `sin`, `cos`, `tan`, `asin`, `acos`, `atan`, `atan2`, `sinh`, `cosh`, `tanh`, `cbrt`, plus slice and SIMD variants.
  - It is built from FDLIBM-style reductions and fixed minimax coefficients, locked by mpmath vector files in `crates/fmn-dmath/vectors/`. Its `Transcendentals` table switches between the standard and certified modes.
- **asupersync / sibling deps:** asupersync at git rev `a5d23e8`, in `fmn-platform`, `fmn-runtime` and `fmn-cli`. Git-pinned siblings: franken_markdown (`fmd-font`, `fmd-math`, `franken_markdown`), franken_numpy (`fnp-*`), frankenpandas (`fp-types`, `fp-frame`), frankenscipy (`fsci-*`), franken_networkx (`fnx-classes`), frankentorch (`ft-kernel-metal`).
- **Maturity:** 620K LOC, ~6.3K tests, v0.5.0, 4,645 commits, last commit 2026-11-27. The README is written in "target tense" (the 1.0 design described as done). Python-scene coverage is 1,074 of 2,814 3b1b scenes, 38.2%. Windows is not bit-certified. ffmpeg is the only external tool.
- **Pipeline-sim relevance:**
  - Medium for media: explainer and training videos (hydraulics, surge, compressor maps), incident reconstructions and episode replays for human review.
  - **High for `fmn-dmath`.** Copying or vendoring it gives franken_pipelines cross-platform bit-reproducible transcendentals for Colebrook `ln`, compressor `pow` and Z-factor `exp`. Platform libm cannot offer that, and it is the main obstacle to cross-machine bit replay.
- **Cautions:**
  - `fmn-dmath` uses `std::simd` (nightly) and has no `log10`; use `ln(x)/LN_10`, which is not correctly rounded.
  - The repo pulls many git-pinned siblings, so take `fmn-dmath` alone.
  - The README overstates completeness.

### frankenlibc (`frankenlibc-membrane`, `frankenlibc-core`, `frankenlibc-abi` (`libfrankenlibc_abi.so`), `frankenlibc-fixture-exec`, `frankenlibc-harness`, `frankenlibc-bench`, `frankenlibc`, `frankenlibc_conformance`) — /Users/jemanuel/projects/frankenlibc
- **Purpose:** Clean-room glibc-shaped `libc.so` loaded via `LD_PRELOAD`, with an opt-in "Transparent Safety Membrane" (strict and hardened modes). All 4,119 exported symbols are classified: 71.6% are native Rust or raw syscalls and 28.4% wrap the host libc.
- **Key crates/APIs:** `frankenlibc-abi` (the interpose .so), `FRANKENLIBC_MODE=strict|hardened`, harness CLI.
- **asupersync / sibling deps:** `asupersync-conformance =0.5.0` (optional tooling) and `ftui-* 0.3.1`; there is no runtime asupersync.
- **Maturity:** 4.43M LOC. About 1.82M of that is archived source copies under `tests/conformance/closure_receipts/`; `crates/` is 2.61M. ~29.3K tests, v0.1.0, 13,112 commits (most in the suite), last commit 2026-11-27. The preload smoke run shows 360 pass / 0 fail. Only the interpose library ships; setuid binaries are out of scope.
- **Pipeline-sim relevance:** Low. At most an optional hardened substrate for Linux deployment of sim servers; there is no simulation-domain functionality.
- **Cautions:** Linux only (x86_64 primary, aarch64 bounded), so it does not run on the macOS dev host. Pinned nightly with `cargo-features = ["panic-immediate-abort", "profile-rustflags"]`. Ignore it for design purposes.
