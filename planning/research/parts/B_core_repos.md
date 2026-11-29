## Core suite libraries (detailed)

Snapshot of local checkouts under `/Users/jemanuel/projects`, taken read-only on 2026-11-27. Paths in citations are relative to each repo root. LOC counts every `*.rs` file outside `target/`, `.git/` and `legacy_*`. Test counts are a `#[test]` grep, so they are approximate and include harness crates. "On crates.io" means the `.crate` tarballs are in `~/.cargo/registry/cache/index.crates.io-*` and/or the README says so. A cross-cutting asupersync/toolchain table follows the entries.

### frankensqlite (`fsqlite`, `fsqlite-*`): /Users/jemanuel/projects/frankensqlite
- **Purpose:** A ground-up Rust reimplementation of SQLite that keeps the SQLite 3.x file format. It replaces the single WAL writer lock with page-level MVCC (`BEGIN CONCURRENT`, Page-SSI) (README.md:19-30).
- **Key crates / APIs:** A 28-member workspace (Cargo.toml).
  - `fsqlite` facade: async `Connection::open(path).await`, `execute`, `execute_with_params`, `prepare` + `query_with_params`, and `compat::TransactionExt::transaction()` / `commit()` (README.md:1397-1530).
  - `fsqlite::blocking` mirrors rusqlite (`params!`, `query_row`, `OptionalExtension`, scalar UDFs). Not there yet: aggregate/window UDFs, backup, blob I/O and hooks.
  - `ConnectionEnv::new_with_root_cx` + `Connection::open_with_env` root the connection's Cx lineage.
  - Layers: `-vfs/-pager/-wal/-mvcc/-btree/-ast/-parser/-planner/-vdbe/-func/-core`.
  - Live extensions: `-ext-fts5` (BM25), `-ext-json` (JSON1 incl. `json_each/json_tree`), `-ext-rtree` (+geopoly), `-ext-icu`, `-ext-misc` (`generate_series`, uuid, decimal). `-ext-session` (changesets) is a library facade only; `-ext-fts3` is helper-only.
  - Also: `fsqlite-cli`, `fsqlite-c-api`, `fsqlite-wasm` (experimental), and `fsqlite-harness`/`fsqlite-e2e` (differential tests against rusqlite).
  - Features: `default=[native, linux-asupersync-uring, json, fts5, rtree, icu, misc]`; `async-api` gives a worker-backed AsyncConnection (crates/fsqlite/Cargo.toml:47-66).
- **asupersync coupling:** Hard. Registry dep `asupersync = { version = "0.7.0", default-features = false }`. The Cargo.toml comment says `Cx` is in public APIs and mixing runtime minors splits the types. Every I/O, lock or blocking trait method takes `&Cx`. The VDBE polls cancellation every N opcodes. Tests use lab reactor/DPOR (README.md:1127-1180). Plain `Connection::open` uses a lazily initialised process-global `RuntimeContext`, so a lab-runtime sim must open through `ConnectionEnv`. The Cargo.toml comment saying "Asupersync 0.6 throughout" is stale.
- **Maturity:**
  - Size and activity: ~2.20M lines / 2,008 files, ~28.6k tests, 11,577 commits, last 2026-11-27 (SQL-lane bead notes).
  - Release: v0.5.1 is tagged and on crates.io (cache holds 0.4.0 through 0.5.1).
  - Conformance: parity target is C SQLite 3.52; the oracle is rusqlite's bundled 3.54.1. The SLT corpus is "still a single smoke file" and GitHub Actions is off (README.md:1557-1575). "No numeric performance result is claimed" (README.md:1598).
  - Runtime is a hybrid: the planner crate is not yet on the main path, and `MemDatabase` is still used in fallback paths (README.md:192-205).
  - Gaps: `FOR SYSTEM_TIME AS OF` works for `:memory:` only (256-snapshot ring; README.md:1777-1815). The write-merge ladder is dormant, so page conflicts abort and retry. Concurrent-writer certification is still gated. Native/ECS mode is design plus partial code. No loadable extensions. 0.3.x and 0.4.x engines must never share a WAL database (README.md:3116-3256).
- **Pipeline-simulator relevance:** The authoritative ledger store:
  - Nominations, confirmations and scheduling cycles; tariff and rate tables; contract terms (MVCs, dedications); meter tickets; imbalances; billing reconciliation; filing metadata.
  - Stock-format `.db` files mean agents and humans can inspect state with `sqlite3`.
  - FTS5 for text search over filings and SOPs. JSON1 for event payloads. R-tree/geopoly for segment bounding boxes and HCA/class-location polygons.
  - Session changesets for per-tick state diffs and replay checkpoints. In-memory COMMITSEQ time travel for "state at tick N" inside an episode.
  - `BEGIN CONCURRENT` lets parallel agent tasks write disjoint pages.
- **Determinism / integration cautions:**
  - `Connection` is `!Send + !Sync`. Use one connection per task and drive several on one thread with `Cx::spawn_local_in` / `JoinSet::spawn_local` (README.md:1520-1530).
  - Callers must retry on `is_transient()` errors.
  - RaptorQ WAL repair runs on background threads; it is off by default (`PRAGMA raptorq_repair_symbols=0`).
  - Rolled-back work can leave rowid gaps.
  - Deps include parking_lot, crossbeam-epoch, dashmap and rand. Debug builds need about 2 MiB of stack per statement.
  - Toolchain is pinned `nightly-2026-08-31`. Library crates are verified on stable for x86_64 Linux only.
  - Store money and volumes as INTEGER fixed-point.
  - `unsafe` is confined to `fsqlite-vfs` and `fsqlite-c-api`.

### frankensearch (`frankensearch`, `frankensearch-*`, CLI `fsfs`): /Users/jemanuel/projects/frankensearch
- **Purpose:** Two-tier hybrid local search (README.md:421-440, 1028-1047):
  - lexical BM25, using the native Quill engine (Tantivy is kept as a conformance oracle);
  - a fast semantic tier (Model2Vec potion-128M);
  - a quality tier (MiniLM);
  - RRF fusion and an optional cross-encoder rerank.
- **Key crates / APIs:**
  - Facade `frankensearch` 0.8.0 (frankensearch/Cargo.toml). Index and search with `EmbedderStack::auto_detect_semantic_with(Some(dir))`, `IndexBuilder::new(dir).with_embedder_stack(s).add_document(id, text).build(&cx).await`, `TwoTierIndex::open(dir, TwoTierConfig)`, and `TwoTierSearcher::new(idx, fast).with_quality_embedder(q).search_collect(&cx, query, k)`.
  - Lexical arm: `open_hybrid(&cx, dir, cfg)` + `LexicalRead::search` (README.md:1259-1340). Result phases are `Initial`, `Refined`, `RefinementFailed` and `Reranked`.
  - Crates: `-core`; `-embed` (hash/model2vec/fastembed/native); `-index` (FSVI f16 mmap vectors, SIMD top-k, optional HNSW via frankenhnsw, IVF); `-quill` (FSLX segments); `-lexical` (Tantivy oracle); `-fusion`; `-rerank` (frankentorch native cross-encoder); `-storage` (fsqlite metadata, dedup, embedding queue); `-durability`; `-fsfs` 1.13.0; `-tui`; `-ops` (experimental, nothing depends on it).
  - Features: default `hash`; `semantic`, `hybrid`, `persistent`, `durable`, `full`, `full-fts5` (README.md:1730-1757).
- **asupersync coupling:** Hard. The async index and search APIs take `&Cx`. Pins `asupersync = 0.6.2` with `proc-macros` (Cargo.toml; same in the lockfile). `frankensearch-storage` pulls `fsqlite 0.5.0` from crates.io with `native, async-api, fts5` (crates/frankensearch-storage/Cargo.toml:13).
- **Maturity:**
  - Size and activity: ~1.26M lines / 755 files, ~14.7k tests, 6,508 commits, last 2026-11-27.
  - Releases: crates.io frankensearch 0.8.0 and fsfs 1.13.0, published 2026-11-21 (README.md:1544-1560).
  - Measured BEIR nDCG@10 on SciFact: BM25 0.653, Initial 0.590, Refined 0.689. Initial is sometimes worse than BM25, and rerank results are mixed (README.md:1217-1246).
  - Semantic indexes have needed rebuilds across 1.7, 1.8, 1.9 and 1.10 (README.md:70-80).
- **Pipeline-simulator relevance:**
  - Agent retrieval over the regulatory and operating corpus: tariffs, FERC orders, PHMSA rules and advisories, O&M and emergency procedures, integrity reports, contracts.
  - Hybrid search handles both exact tokens (docket numbers, "Rate Schedule FT-1") and intent queries.
  - Ties break deterministically, with `doc_id` as the last key (README.md:1122-1126). Indexes persist on disk.
  - PDF text extraction (`pdf-extract`) is in `fsfs` only (crates/frankensearch-fsfs/Cargo.toml:131), not in the library.
- **Determinism / integration cautions:**
  - The quality tier runs under wall-clock deadlines: 500 ms for quality, 300 ms for rerank. Whether a result is Initial or Refined therefore depends on host speed. Use fast-only or lexical-only mode, or virtual time, for replay.
  - The fastembed/ort ONNX path downloads native binaries and ~621 MB of models. Embedding floats can differ across hosts.
  - rayon is used in embed, index, fusion and quill. The `hash` embedder is deterministic but not semantic.
  - `fsfs search --expand` sends queries to api.anthropic.com or api.openai.com when an API key is set. Keep it off.
  - Version skew: asupersync 0.6.2 and fsqlite 0.5.0 here, against 0.7.0 and 0.5.1 elsewhere. A combined build would contain two `Cx` types.
  - Pinned nightly despite `rust-version = 1.95`. Lint is `unsafe_code = "deny"`, not forbid.

### frankentui (`ftui`, `ftui-*`): /Users/jemanuel/projects/frankentui
- **Purpose:** A terminal UI kernel (README.md:16-95):
  - Elm-style runtime;
  - Buffer, then Diff, then Presenter rendering, so output is deterministic;
  - an inline mode that keeps scrollback while UI chrome stays fixed;
  - 70 widget implementations across 55 types;
  - pane workspaces and a WASM web backend.
- **Key crates / APIs:**
  - App model: the `Model` trait (`update(msg) -> Cmd<Msg>`, `view(&self, &mut Frame)`) and `App::new(m).screen_mode(ScreenMode::Inline{ui_height}).run()` (README.md:170-225).
  - Rendering primitives: `BufferDiff::compute`, the `TerminalWriter` one-writer rule, and `TerminalSession` RAII cleanup.
  - Headless testing: `ftui_runtime::ProgramSimulator` runs a model with no terminal (`init`, `send`, `capture_frame(w,h)`; crates/ftui-runtime/src/simulator.rs:1-20). `ftui_harness::assert_snapshot!` and `ShadowRun::compare()` cover snapshot and shadow-run checks.
  - Widgets (crates/ftui-widgets/src): table, tree, list, log_viewer, json_view, sparkline, progress, command_palette, modal, toast, tabs, textarea, virtualized, file_picker.
  - Charts in `ftui-extras` (crates/ftui-extras/src/charts.rs): `LineChart`, `Series`, `BarChart`, `Sparkline`, `heatmap_gradient`. Canvas, markdown and mermaid rendering are there too.
  - Crates: ftui, -core, -render, -style, -text, -layout, -runtime, -widgets, -extras, -backend, -tty, -web, -showcase-wasm, -harness, -pty, -a11y, -i18n, -simd, plus demo/doctor.
- **asupersync coupling:** Optional. `ftui-runtime` feature `asupersync-executor` adds `asupersync 0.7.0` (crates/ftui-runtime/Cargo.toml:57,82). The default "Structured" lane uses CancellationToken subscriptions. The asupersync lane only changes how `Cmd::Task` closures run (README.md:747-760).
- **Maturity:**
  - Size and activity: ~1.16M lines / 1,020 files, ~28.9k tests, 4,429 commits, last 2026-11-27.
  - Release: workspace v0.11.1. 17 library crates are on crates.io (cache holds ftui 0.2.1 through 0.11.0).
  - Status badge says "WIP". "Stable public API: Not yet (post-v1)" (README.md:1570-1590).
  - Platforms: Windows uses the Crossterm backend; `ftui-tty` is Unix-only.
- **Pipeline-simulator relevance:**
  - A control-room / SCADA-style operator console for human observers: station and segment tables, pressure/flow sparklines and line charts, an alarm log viewer, a nomination grid, a command palette.
  - Inline mode suits streaming sim logs under a fixed status strip.
  - `ProgramSimulator` plus snapshot tests let the console itself be tested deterministically.
  - `ftui-web` can serve the same console in a browser.
- **Determinism / integration cautions:**
  - Keep it outside the sim core and have it read sim snapshots.
  - The checkout builds only on the pinned nightly, because `.cargo/config.toml` passes `-Z` flags (README.md:52-70).
  - The default runtime runs tasks and subscriptions on threads. For golden tests use the simulator and `FTUI_DEMO_DETERMINISTIC` / `E2E_DETERMINISTIC=1 E2E_SEED=…`.
  - Leave the adaptive heuristics off (Bayesian diff, BOCPD resize, conformal budgets are env opt-ins).
  - Headless use: `default-features = false, features = ["runtime"]`.

### frankengraphdb (`fgdb`, `fgdb-*`, `fgdbd`): /Users/jemanuel/projects/frankengraphdb
- **Purpose:** An embedded property-graph database plus server and CLI (README.md:1-55):
  - GQL (ISO/IEC 39075) with an openCypher compatibility surface;
  - MVCC and time-travel history over a RaptorQ content-addressed commit stream;
  - incremental standing queries and subscriptions;
  - in-database fnx analytics and hybrid ANN + BM25 + graph retrieval.
- **Key crates / APIs:**
  - Open and create: `Database::create(cx, path, DatabaseKeys).await`, `Database::open(cx, path, keys)` and `Database::open_memory(cx, keys)` (crates/fgdb/src/lib.rs:2907-3037).
  - Query: `query`, `query_write` (crates/fgdb/src/query.rs:791) and `query_with_branch_resolver`.
  - Other surfaces: `MemVfs`, `SUBSCRIBE TO MATCH …` standing queries, and `EXPLAIN (CERTIFICATE)` plan certificates.
  - There are 27 examples, e.g. crates/fgdb/examples/gql_time_travel.rs, standing_reachability.rs, embedded_sync.rs.
  - Procedures: `fnx.pagerank`, `fnx.connected_components`, `fnx.bridges`, `fnx.topological_sort`, `fnx.louvain_communities`, `fnx.label_propagation_communities`, `fnx.is_directed_acyclic_graph`, plus `hybrid.search`.
  - 31 crates, including -gql, -chronicle (durability), -strata (graph LSM), -prism (fnx bridge), -beacon (HNSW/BM25), -sim (lab runtime with crash injection), -bolt, -protocol, -server, -warden, and -unsafe-{arena,simd,vfs}.
- **asupersync coupling:** The deepest in the suite. `Cx` is everywhere. Every crate pins `asupersync = { git = ".../asupersync", rev = "3d0151ae…", version = "=0.6.0" }` (e.g. crates/fgdb/Cargo.toml:12). fnx comes in as a git dep at rev `9d710b1c` (crates/fgdb-prism/Cargo.toml:16-18). The dependency universe is closed: std, asupersync, fnx, and design-level reuse of fsqlite (README.md:435).
- **Maturity:**
  - Size and activity: ~1.85M lines / 2,607 files, ~15.6k tests, started 2026-07-15, 6,804 commits, last 2026-11-25.
  - No releases and not on crates.io: "not yet a released graph-database product" (IMPLEMENTATION_STATUS.md:7-11).
  - The README is written "as if" the 1.0 design were complete (README.md:23). IMPLEMENTATION_STATUS.md is the truth source.
  - That file has 110 sections marked "qualification pending" and 96 "UNRUN" mentions, meaning compile/tests were not run after an execution-host loss.
  - On 2026-11-24, 6 of 11 quick-example statements ran. Graph creation by name, branch mutation/merge and named-graph PageRank are design-only (README.md:95-101).
  - Full SSI and full ISO GQL are not done.
- **Pipeline-simulator relevance:**
  - An asset/topology store (segments, valves, meters, stations, interconnects, laterals) with history. `FOR SYSTEM_TIME AS OF SEQ n` answers "what did the network look like then" audits.
  - Maintained directed-reachability subscriptions (e.g. `SUBSCRIBE TO MATCH (s)-[:FLOWS*]->(t) RETURN DISTINCT s,t`) could track which delivery points are cut off by valve closures.
  - `fnx.bridges` finds single-point-of-failure segments; `hybrid.search` covers asset documents.
  - Gaps: no flow/capacity procedures; SHORTEST is hop-based BFS, not weighted; branches for what-if runs are read-only selectors today.
- **Determinism / integration cautions:**
  - Highest integration risk in the suite: unreleased, many paths unqualified, and asupersync pinned at a git rev of 0.6.0, which does not match the 0.7.0 used by fsqlite, fsci, ft and ftui.
  - Determinism strengths: byte-identical results including order are a design rule; `open_memory`, `MemVfs` and `fgdb-sim` (virtual time, seeded scheduling) exist.
  - Creating a database needs key material (`DatabaseKeys`).
  - Unsafe code lives in islands, each with a scalar fallback. Pinned nightly-2026-08-31.

### franken_networkx (`fnx-*`; PyPI `franken-networkx`): /Users/jemanuel/projects/franken_networkx
- **Purpose:** A Rust port of NetworkX that treats observable behaviour (iteration order, tie-breaks, exceptions) as the contract. It ships mainly as a Python package (PyPI 0.4.1, ABI3 wheels) and as a `networkx` backend (README.md:1-30).
- **Key crates / APIs:** 12 crates (README.md:257-275).
  - `fnx-classes`: `Graph`, `DiGraph`, `MultiGraph`, `MultiDiGraph`, with IndexMap adjacency and BTreeMap attributes. Construction and edits: `Graph::new(CompatibilityMode)`, `Graph::strict()`, `add_node`, `add_edge`, `add_edge_with_attrs` (crates/fnx-classes/src/lib.rs:849-2708).
  - `fnx-algorithms`, max flow and cuts: `preflow_push(&FlowNetworkInput, value_only)` (src/preflow_push.rs:503), `max_flow_edmonds_karp[_directed]`, `minimum_cut_edmonds_karp`, `minimum_st_edge_cut_edmonds_karp`, edge/global connectivity, `minimum_node_cut`, `gomory_hu_tree`, Stoer-Wagner.
  - `fnx-algorithms`, min-cost flow: `min_cost_flow(&DiGraph, demand_attr, capacity_attr, weight_attr) -> Option<MinCostFlowResult>` uses successive shortest paths with Bellman-Ford over f64 (src/lib.rs:46560-46580). `network_simplex_int(demands, src, tgt, cap, wt)` is an exact i64 primal network simplex, re-exported for Rust callers (src/network_simplex_int.rs:799).
  - `fnx-algorithms`, shortest paths: `shortest_path_weighted[_directed]`, `multi_source_dijkstra`, `bidirectional_dijkstra_*`, `bellman_ford_*`, `all_shortest_paths_weighted`, all-pairs.
  - `fnx-algorithms`, other families: MST, branchings, matching, centrality, community, planarity.
  - `fnx-readwrite`: read/write for edgelist, adjlist, GraphML, GML, GEXF, node-link JSON and Pajek, in strict and hardened modes.
  - Others: `fnx-generators`, `-views`, `-convert`, `-cgse` (`TieBreakPolicy`, Blake3 `ComplexityWitness`), `-runtime`, `-durability`, `-conformance`, `-python` (PyO3).
- **asupersync coupling:** Minimal and optional. Only `fnx-runtime` has it, behind feature `asupersync-integration` with `asupersync >=0.3.4,<0.8` (crates/fnx-runtime/Cargo.toml:11-19). Algorithms are synchronous and take no `Cx`.
- **Maturity:**
  - Size and activity: ~313k Rust lines / 124 files, 9,588 commits, last 2026-11-26. fnx-algorithms/src is about 103k lines, mostly a single lib.rs.
  - Tests: ~2.4k Rust tests, plus ~1,100 Python parity test files (68k passing). NetworkX 3.6.1's own suite gives 6,815 passes with fnx as the backend.
  - Release: fnx-* 0.4.1 on crates.io (cache holds 0.2.2, 0.3.0, 0.4.1).
  - Some Python paths still run NetworkX code (weighted Louvain, simple_cycles, k_components, bipartite matching), and drawing/layout is delegated (README.md:2386-2400).
- **Pipeline-simulator relevance:**
  - `network_simplex_int` gives exact, deterministic integer min-cost flow for nomination scheduling and allocation (Dth or bbl as i64).
  - Max-flow/min-cut for capacity screening and constraint-point identification.
  - Gomory-Hu and connectivity for resilience analysis.
  - Weighted shortest paths for zone and mileage tariff routing.
  - GraphML/JSON for topology interchange.
  - Gaps: no generalized flow with gains (fuel, shrinkage), no multi-commodity flow (batched products), no nonlinear/hydraulic flow, and undirected min-cost flow delegates to NetworkX.
- **Determinism / integration cautions:**
  - `MinCostFlowResult.flow` is a `std::collections::HashMap`, which iterates in random order. Sort it before hashing or serialising.
  - fnx-algorithms depends on rayon, mt19937 and rand_core (seeded).
  - Node IDs are strings, so intern them.
  - The Rust API is thinly documented next to the Python one.
  - The giant lib.rs means long compiles. `forbid(unsafe_code)`. Pinned nightly.

### frankenscipy (`fsci-*`): /Users/jemanuel/projects/frankenscipy
- **Purpose:** A clean-room Rust reimplementation of SciPy, differential-tested against live SciPy 1.17.1. Dense solves go through a "Condition-Aware Solver Portfolio" (CASP) that picks the solver and returns a certificate (README.md:1-60).
- **Key crates / APIs:** 19 crates.
  - `fsci-linalg`: `solve_with_casp(a: &[Vec<f64>], b, SolveOptions, &mut SolverPortfolio)` (crates/fsci-linalg/src/lib.rs:4327); LU/QR/Cholesky/SVD/Schur/QZ; `expm`; Riccati/Lyapunov.
  - `fsci-sparse`: CSR/CSC/COO/BSR/DIA/DOK/LIL; `spsolve(&CsrMatrix, …)`, `splu(&CscMatrix, …)`, `spilu` (crates/fsci-sparse/src/linalg.rs:5936-6173); Krylov solvers (CG, GMRES, LGMRES, BiCGSTAB, MINRES, LSQR, LSMR) with a rule-based selector; eigs/eigsh/svds; csgraph.
  - `fsci-integrate`: `solve_ivp(&mut f, &SolveIvpOptions)` with `SolverKind::{Rk23, Rk45, Dop853, Radau, Bdf, Lsoda}`, a `jac_sparsity` option and dense output (src/api.rs:67-74, 242, 1598); `odeint`, `solve_bvp`, the QUADPACK `quad` family.
  - `fsci-opt`, local and global: `minimize` (Nelder-Mead through SLSQP, trust-constr, COBYLA, L-BFGS-B); differential evolution, basinhopping, dual annealing, SHGO; `linear_sum_assignment`.
  - `fsci-opt`, roots and fitting: `root`, `fsolve`, `newton`, `brentq`, broyden/anderson; `least_squares` (TRF, dogbox, LM; bounds, robust losses, sparse Jacobians).
  - `fsci-opt`, LP/MILP: `linprog` uses a bounded revised simplex or a Mehrotra interior-point method and returns HiGHS's result shape; HiGHS itself is not linked (src/linprog.rs:1-40, 208). `milp` is branch-and-bound with gap reporting (src/lib.rs:1670-1686).
  - `fsci-interpolate`: interp1d, CubicSpline, PCHIP, Akima, BSpline, RegularGridInterpolator, griddata.
  - `fsci-signal`: windows, butter/cheby/ellip/bessel design, filtering, spectral analysis.
  - `fsci-stats`: 95+ continuous and 10+ discrete distributions, plus hypothesis tests.
  - Others: `-fft`, `-special`, `-spatial` (KDTree, Delaunay), `-cluster`, `-ndimage`, `-io` (MAT files), `-odr`, `-constants`, `-runtime` (CASP), `-arrayapi`, `-conformance`.
- **asupersync coupling:** Effectively none. All kernels are synchronous. `asupersync 0.7.0` is used only by `fsci-conformance` for RaptorQ artifact encoding (crates/fsci-conformance/Cargo.toml:43; README FAQ).
- **Maturity:**
  - Size and activity: ~1.58M `.rs` lines repo-wide (the README counts ~753k under crates/*/src and 11,458 tests), ~18.4k `#[test]` by grep, 10,152 commits, last 2026-11-27.
  - Release: v0.5.1 for every crate, on crates.io (README.md:140).
  - SciPy coverage: 1,525 of 1,539 applicable symbols are real, and 891 (57.9%) have differential tests (README.md:657-660).
  - Pre-1.0. CPU only, no BLAS/LAPACK FFI, no GPU (README.md:2123-2135).
- **Pipeline-simulator relevance:** The core physics and economics numerics:
  - Steady-state network hydraulics: Newton via `root`/`fsolve` with sparse `spsolve`/`splu`.
  - Transient linepack and pressure waves: discretise the PDE yourself (method of lines), then integrate with stiff `solve_ivp(Bdf|Radau)` and `jac_sparsity`. There is no PDE module.
  - SCADA state estimation with `least_squares`.
  - Compressor/pump maps and gas-property tables via splines and RegularGridInterpolator.
  - Leak-detection filtering and statistics.
  - LP/MILP for scheduling, capacity release and capex selection on small-to-medium problems.
- **Determinism / integration cautions:**
  - Dense matrices are `Vec<Vec<f64>>`.
  - The `linprog` basis is a dense LU refactorised every 50 updates, and `milp` is rated "small to medium", so large network LPs will be slow.
  - `solve`, `inv` and `lstsq` use a persistent thread-local CASP portfolio. It updates its posteriors from past outcomes, so solver choice can depend on call history. Use an explicit `SolverPortfolio::new(RuntimeMode::Strict, n)` per episode and checkpoint it.
  - rayon is used in `fsci-linalg` and `fsci-sparse`, so float reduction order may vary with thread count. Pin the thread count and verify.
  - The API is synchronous: call it inline in a tick or on the asupersync blocking pool.
  - Pinned nightly.

### frankentorch (`frankentorch-*` / `ft-*`): /Users/jemanuel/projects/frankentorch
- **Purpose:** A clean-room Rust reimplementation of eager-mode PyTorch. Its "Deterministic Autograd Contract" (DAC) means gradient graphs replay exactly, with evidence of how each gradient was produced (README.md:1-30).
- **Key crates / APIs:** 13 crates.
  - `ft-api`: `FrankenTorchSession::new(ExecutionMode)`, `manual_seed(u64)`, `tensor_variable`, `zeros`/`full`/`randn`, `backward(root) -> BackwardReport` (crates/ft-api/src/lib.rs:1377, 1423, 2277, 55925). Ergonomic handles: `TensorContext` / `Tensor` with operator overloads.
  - Execution: `ft-autograd` (tape), `ft-kernel-cpu` (wide SIMD with AVX2/AVX-512-VNNI/NEON), `ft-kernel-metal` (Apple GPU).
  - `ft-nn` modules: Linear, Conv1d/2d/3d, BatchNorm/LayerNorm/RMSNorm, Embedding, RNN/LSTM/GRU, MultiheadAttention, Transformer encoder/decoder, about 25 losses.
  - `ft-optim`: SGD, Adam, AdamW, RMSprop, Adagrad, RAdam, NAdam, Adamax, Adadelta, ASGD, Rprop, SparseAdam, Muon, LBFGS; 15 LR schedulers; GradScaler.
  - Data and serialisation: `ft-data` (TensorDataset, DataLoader); `ft-serialize` (state dicts, safetensors, ONNX export).
  - `ft-core` dtypes: F64, F32, F16, BF16, complex, QInt8/QUInt8.
- **asupersync coupling:** Light. `asupersync 0.7.0` (default-features off) is required by `ft-serialize`. It is optional in `ft-runtime` via `asupersync-integration`, which adds `run_with_cx` / `check_cx_checkpoint` (crates/ft-runtime/Cargo.toml:16-21; docs/planning/FEATURE_PARITY.md:35).
- **Maturity:**
  - Size and activity: ~581k lines / 818 files (`ft-api` alone ~267k), ~6.8k tests, 6,455 commits, last 2026-11-27 (latest commit: "make stable decomposition kernels reproducible").
  - Release: workspace 0.1.0, no git release tags. Only frankentorch-core, -dispatch, -kernel-cpu, -autograd, -api and -runtime 0.1.0 are on crates.io. `ft-nn`, `ft-optim`, `ft-data` and `ft-serialize` are path-only, so consumers need a git or path dep.
  - The README is thin (211 lines). FEATURE_PARITY.md marks almost every feature family "parity_green" (self-assessed).
  - Known gaps there: CUDA, distributed training and JIT are not_started; sparse tensors are partial; AMP backward runs in F64 (FEATURE_PARITY.md:178-189).
- **Pipeline-simulator relevance:**
  - Learned surrogates (fast hydraulic/linepack emulators trained on fsci output).
  - SCADA leak-detection classifiers (Conv1d, LSTM, Transformer).
  - Demand and nomination forecasting.
  - In-process RL policy and value networks for gym agents, with no Python.
  - The seeded xoshiro256++ PRNG plus DAC replay suit reproducible training episodes.
- **Determinism / integration cautions:**
  - CPU only, plus Metal on macOS.
  - rayon is used in kernel-cpu, autograd, nn and optim. Verify bitwise reproducibility across thread counts; the latest commits are still fixing reproducibility.
  - Parity claims are self-assessed.
  - The crates are very large, so compiles are long.
  - A `block` git patch is needed for Metal (Cargo.toml `[patch.crates-io]`).
  - Lint is `unsafe_code = "deny"`. Stable 1.95 is claimed for the core, kernel, serialize and runtime crates; the dev toolchain is a pinned nightly.

### franken_ocr (`franken_ocr`, CLI `focr`): /Users/jemanuel/projects/franken_ocr
- **Purpose:** A pure-Rust, CPU-only runner for a small set of hand-ported vision-language models, using int8 `.focrq` weight files (README.md:1-90):
  - Baidu Unlimited-OCR (default document OCR);
  - GOT-OCR2 (structured output and tables);
  - SmolVLM2 (image description and VQA);
  - OneChart (chart to data);
  - TrOMR (sheet music).
- **Key crates / APIs:**
  - `OcrEngine::new()`, then `recognize(path)` for Markdown or `recognize_with_layout` for Markdown plus bounding boxes.
  - `recognize_with_figures`, `recognize_dynamic(DynamicImage)`, `recognize_batch`.
  - `recognize_document(model, PageSource::pdf(p)?.select(Some("1-20"))?, &DocumentOptions, …)` parses pages as one cross-page document; `recognize_pages` does one forward per page.
  - `request_shutdown` for cooperative cancellation (README.md:304-375).
  - Under the `library` feature, call `OcrModel` directly.
  - Single crate 0.10.0 (Cargo.toml), plus workspace members `focr-ios` and `focr-wasm`. Modules: src/pdf.rs (in-process rasteriser), pdf_text.rs, native_engine/, quant/, simd/, storage.rs (fsqlite run log), robot.rs (NDJSON output).
- **asupersync coupling:** `OcrEngine` owns its own internal asupersync runtime. The dep is `asupersync 0.5.0`, optional under `native`. `[patch.crates-io] asupersync = { path = "../asupersync" }` is declared, but that checkout is 0.7.0 and the lockfile resolves 0.5.0, so the patch does not apply. The `library` feature drops the runtime, CLI, fsqlite and network paths (README.md:345-352).
- **Maturity:**
  - Size and activity: ~183k lines / 147 files, ~2.0k tests, 985 commits since 2026-06-24, last 2026-11-08.
  - Release: tag v0.10.0 with binaries for 6 targets; franken_ocr 0.9.0 is on crates.io.
  - Quality: aggregate CER 0.193 on the 20-page corpus, with a known hard-page tail (page0590 CER 0.62) (README.md:44-46, 1145).
- **Pipeline-simulator relevance:**
  - Offline ingestion of scanned legacy records into Markdown/JSON for frankensearch and fsqlite: alignment sheets, as-builts, ROW/easement agreements, hydrotest records, inspection forms, chart-recorder images (OneChart).
  - GOT-OCR2 `--task tables` for scanned rate sheets and dig lists.
- **Determinism / integration cautions:**
  - CPU only. The 3B model is "minutes-per-page territory" and needs ~4 GB of weights (README.md:911-916). Run it as batch pre-processing outside the sim loop and cache results by content hash.
  - No general text extraction for born-digital PDFs: `pdf_text.rs` accepts only the MTDT and LilyPond dialects (src/pdf_text.rs:1-8). FERC tariffs and filings are mostly born-digital, so a separate extractor is needed.
  - Hard path deps on `../frankentorch` (ft-core, ft-kernel-cpu) and `../frankensqlite` (fsqlite 0.4.0) mean sibling checkouts are required.
  - The nested asupersync 0.5.0 runtime would conflict with a 0.7.0 sim; use the `library` feature.
  - Other: rayon, num_cpus, uuid v4 in the native build. Output is "deterministic under fixed sampling", and int8 kernels self-test bit-identical against a scalar oracle. Pinned nightly-2026-08-25.

### franken_engine (`frankenengine-*`, CLI `frankenctl`): /Users/jemanuel/projects/franken_engine
- **Purpose:** A native Rust JavaScript/TypeScript runtime for adversarial extension workloads, with no V8/JSC/QuickJS bindings (README.md:17-35, 124-150). Features:
  - capability-gated hostcalls and information-flow control;
  - a Bayesian/e-process "guardplane" that can allow, challenge, sandbox, suspend, terminate or quarantine;
  - deterministic replay;
  - Ed25519-signed evidence receipts.
- **Key crates / APIs:** 10 crates.
  - `frankenengine-engine` (crates/franken-engine): ~3.65M lines and 625 `pub mod`s. Binaries include `frankenctl` (compile, verify, run, replay), a React sidecar and bench tools.
  - The rest: `frankenengine-core`, `-extension-host`, `-metamorphic`, `-test-support`, deterministic derive/trait crates, `dp`.
  - The primary surface is the CLI: `frankenctl run --input x.js --extension-id id [--instruction-budget n] --out report.json` (examples/01_hello_world/README.md; README.md:1641).
  - Library entry points: `ExecutionOrchestrator::new(OrchestratorConfig)` and `.execute(...)` (crates/franken-engine/src/execution_orchestrator.rs:681, 2113, 2218, 3351).
  - Executed: ES2020 modules, classes, async functions and generators, try/catch, Promise, Map/Set (BTreeMap-backed), JSON, regex, BigInt.
  - Limited: Reflection and Proxy are partial; `eval`/`Function()` are restricted; WebAssembly runs on a separate lane; TypeScript is handled by type erasure (README.md:405-430, 787).
- **asupersync coupling:** Indirect. The default feature `asupersync-integration` pulls `franken-kernel`, `franken-decision` and `franken-evidence` 0.5.0, which live in the asupersync repo (`asupersync/franken_kernel`) (crates/franken-engine/Cargo.toml:4750-4770, 4915-4917). The lockfile resolves asupersync 0.5.0. The default `sibling-persistence` feature pulls sqlmodel-frankensqlite (fsqlite 0.4.10), and `sibling-service-api` pulls fastapi-core. `--no-default-features` gives a build with no siblings.
- **Maturity:**
  - Size and activity: ~4.0M lines in crates/ (3,515 files), ~149.7k tests, 11,452 commits, last 2026-11-27. Another 10,362 generated `.rs` files under artifacts/ are excluded; the raw repo-wide count is 17M.
  - Self-described as "research-grade infrastructure, not a packaged product".
  - Release: GitHub releases v0.1.0 and v0.2.0 (2026-10-04). Not on crates.io; consume it by path plus commit SHA (README.md:34-82).
  - Claim matrix: replay, guardplane and IFC are OBSERVED. Quarantine SLO, containment latency and throughput are TARGETED. Proof-carrying compilation and TEE are HYPOTHESIS.
  - The historical throughput ratio is about 0.0009x Node (README.md:133-150).
- **Pipeline-simulator relevance:**
  - A sandbox for agent-authored logic: scheduling heuristics, alarm-response playbooks, custom tariff calculators.
  - Scripts run with explicit capabilities into sim hostcalls, under deterministic instruction budgets.
  - Each run leaves a signed audit trail that can double as compliance evidence. Its replay model fits the sim's.
- **Determinism / integration cautions:**
  - About 1000x slower than Node, so use it only for infrequent decisions, never per-tick physics.
  - The embedding API is less documented than the CLI.
  - The huge crate means long builds.
  - Its nightly (2026-09-21) differs from the rest of the suite (2026-08-31).
  - Version skew: asupersync 0.5.0 and fsqlite 0.4.10.
  - Its rules are worth copying: BTreeMap, never HashMap, wherever order reaches a hash or output; no f64 in hashed positions (fixed-point millionths instead).

### Cross-cutting: resolved asupersync / fsqlite / toolchain (from each Cargo.lock and rust-toolchain.toml)
| Repo | asupersync (lock) | How declared | fsqlite (lock) | Toolchain |
|---|---|---|---|---|
| frankensqlite | 0.7.0 | registry, required, Cx in public API | 0.5.1 (self) | nightly-2026-08-31 |
| frankensearch | 0.6.2 | registry, required | 0.5.0 | nightly-2026-08-31 (rust-version 1.95) |
| frankentui | 0.7.0 | optional (`asupersync-executor`) | none | nightly-2026-08-31 |
| frankengraphdb | 0.6.0 | git rev 3d0151ae, `=0.6.0`, required | none (design reuse only) | nightly-2026-08-31 |
| franken_networkx | 0.7.0 | optional (`>=0.3.4,<0.8`) | none | nightly-2026-08-31 |
| frankenscipy | 0.7.0 | conformance-only | none | nightly-2026-08-31 |
| frankentorch | 0.7.0 | ft-serialize required; ft-runtime optional | none | nightly-2026-08-31 |
| franken_ocr | 0.5.0 | optional (`native`); own runtime | 0.4.0 (path) | nightly-2026-08-25 |
| franken_engine | 0.5.0 (via franken-kernel 0.5) | indirect, default feature | 0.4.10 | nightly-2026-09-21 |

Implication: a single franken_pipelines build that exposes `Cx` across crate boundaries can directly combine only the 0.7.0 crates: fsqlite 0.5.1, fsci, ft, fnx and ftui. frankensearch (0.6.2), frankengraphdb (0.6.0 git) and franken_ocr/franken_engine (0.5.0) each need an upgrade, version patching, or a process/ABI boundary.
