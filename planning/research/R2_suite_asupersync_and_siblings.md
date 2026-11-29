# FrankenSuite substrate inventory for franken_pipelines

Survey of `/Users/jemanuel/projects` taken read-only on 2026-11-27. No repository was modified and no cargo command
was run, so nothing here proves that anything builds. LOC figures are `wc -l` over `*.rs` outside `target/`, and
test counts come from grepping `#[test]`; both are rough. Claims cite a path relative to the repo root unless the
path is absolute. Labels: **FACT** means observed in a file. **INFERENCE** means my reading of what it implies for
franken_pipelines.

The fuller per-repo entries this digest condenses are in the `parts/` directory beside this file:
`parts/B_core_repos.md` (the 9 core libraries, about 4.3k words), `parts/C_repos_set1.md` and
`parts/D_repos_set2.md` (with the chemistry and refining file listings).

`/Users/jemanuel/projects/franken_pipelines` today holds only `deep_research_prompt.md` and
`deep-research-result-chatgpt.md`: a midstream acquisition, operations and AI reference manual, research cutoff
2026-11-26. Sibling industry projects in the same planning wave are being researched in parallel today
(franken_oil_refining, franken_forestry, franken_railroads, franken_chemistry). Their research files keep
changing; refining's R1, R4 and R6 were written during this survey.

---

## 0. Executive summary

1. **asupersync 0.7.0 is the runtime, and the suite has four incompatible versions of it.** asupersync is
   structured concurrency with capability contexts: regions, a cancellation protocol, two-phase obligations,
   Spork supervision and a deterministic LabRuntime. It is at 0.7.0 (tag `d6364ac47`, 2026-11-21), and HEAD
   carries 25.7k commits. Siblings link 0.7.0, 0.6.2, 0.6.0 (git rev) or 0.5.0, and Cargo treats each minor
   as a separate package. The `Cx` type sits in public APIs, so **one build graph can expose exactly one `Cx`**
   (§3).
2. **The 0.7.0 universe is what franken_pipelines can link directly:**
   - fsqlite, at git **HEAD**: released v0.5.1 is still on 0.6.2, and the bump landed today in `2fd94f0f7`;
   - frankenscipy (sync kernels; asupersync only in conformance);
   - franken_networkx (asupersync optional);
   - franken_numpy and frankenpandas (optional);
   - frankentorch;
   - frankentui 0.11.x (optional asupersync lane);
   - frankentts and frankenfs.

   These are on other versions:
   - **0.6.2:** frankensearch 0.8.0, fastmcp_rust 0.14.0 and franken_markdown;
   - **0.6.0 (git rev):** frankengraphdb;
   - **0.5.0:** franken_accounting (FA), frankengit, franken_whisper, frankenjax, franken_ocr, franken_engine and
     franken_surveillance_system.

   That second group must be subprocesses, lifted code, or features-off dependencies.
3. **FrankenMining, the worked example, links no sibling at all yet.**
   - Its `Cargo.lock` holds 41 `fmine-*` crates, `xtask` and `lz4_flex`, and nothing else.
   - Its plan pins asupersync `=0.5.0`, but only in workspace metadata (`Cargo.toml` `[workspace.metadata.fmine]`).
     `fmine-runtime/src/region.rs:13` says "asupersync is not a dependency yet".
   - It has its own std-only virtual-time LabRuntime and DPOR (`fmine-lab`).
   - What is real is the **lift discipline**: 14 files lifted from frankensim with provenance headers, plus 5
     "analogue" rows (`registries/lifts.toml`). Also real are `franken-stack.lock` (16 foundation rows, each with
     posture, pin, confinement, admission gate and fallback) and `xtask` governance (134k LOC, one-package-id
     checks).
4. **Bedrock (mining plan §26) is the reusable architecture.**
   - Authority is an append-only, hash-chained delta ledger partitioned into single-writer **authority cells**,
     plus a content-addressed **object store** (4 MiB chunks, fanout-16 Merkle tree, root-last publication).
   - fsqlite, fgdb and frankensearch are rebuildable **projections only**.
   - Leases carry fencing epochs. Version-vector sync with MMR `SyncCert` proofs. Durable domain obligations
     (`OB-*`). Conservation is checked at commit ("refuse, never plug").
   - It maps almost one-to-one onto pipeline measurement, nominations and custody (§8).
5. **Consumption postures (mining §27):**
   - **Consume:** an exact pin, features off.
   - **Subprocess:** a robot CLI or daemon.
   - **Lift:** a copy with a provenance header, registry row and golden test.
   - **Oracle:** dev/lab only.
   - **Pattern:** copy the design, not the code.

   frankensim is **lift-only** (asupersync and toolchain mismatch). FA is **subprocess-only**. MCP (fastmcp) is
   confined to one crate. Every foundation has a kill and fallback.
6. **frankensim pins siblings through `constellation.lock`.** That is JSON with `(lib, version, git_head)` per
   sibling, verified by `xtask check-constellation` and classified by `constellation_drift`. The deps themselves are
   path deps (`../../../frankensqlite/...`) plus `[patch.crates-io] asupersync = { path = "../asupersync" }`. The
   lock is stale: it still says asupersync 0.5.0 @ `7a0f2f55` while the path resolves 0.7.0. frankensim's own
   `Cargo.lock` carries **both** 0.7.0 and 0.6.2 (through fsqlite 0.5.1). Its toolchain is `nightly-2026-07-06`;
   the suite's is `nightly-2026-08-31`.
7. **The suite has no implemented gym.**
   - Four design lineages exist: robotics `VecEnv` + Arena, chemistry protocol-run campaigns, FSS `QL-AGENT-001`
     missions, and mining's sealed synthetic truth.
   - Only mining's `fmine-gen` (`SealedTruth`, `SealKey`, `ScoringHarness`) is working code.
   - Refining's `planning/research/R4_runtime_suite_and_siblings.md` §6.6 has already assembled a suite gym
     contract, and it applies to pipelines almost unchanged (§9).
8. **Pipeline numerics have real gaps.**
   - Present:
     - stiff ODEs (fsci BDF, Radau, LSODA with sparse Jacobians);
     - sparse LU, ILU and Krylov solvers;
     - `fsolve`/`least_squares`;
     - splines;
     - exact integer min-cost flow (fnx `network_simplex_int`) and max-flow/min-cut;
     - stiff-ODE-ready autograd (fj, ft).
   - Absent everywhere:
     - a PDE module (transient gas flow must be method-of-lines by hand);
     - a DAE integrator;
     - a QP solver;
     - a large sparse LP/MILP (fsci `linprog`/`milp` is dense, small to medium);
     - generalized flow with gains (fuel, shrink);
     - multi-commodity or batched flow;
     - any gas-property standard (AGA-8/GERG) that I found.
   - Deterministic transcendentals exist as liftable code: frankensim `fs-math/det.rs` (mining lifted it) and
     franken_manim's `fmn-dmath`.
9. **Refining already proposed the refining/pipelines boundary**
   (`franken_oil_refining/planning/research/R4_runtime_suite_and_siblings.md` §9.3).
   - The split is on custody and contract, not steel. Refining is the shipper of record; franken_pipelines owns
     the carrier side (tariffs, the scheduling cycle, batching, transmix, the quality bank).
   - The two couple only through typed exchange records: `Nomination`/`Allocation`, `CustodyTicket`,
     `LinefillPosition` and `TariffRef`.
   - franken_chemistry is polymer and materials design. It defines no pipeline interface.
10. **License risk.** Every sibling carries "MIT with OpenAI/Anthropic Rider". The rider bars use by or for the
    named parties, including in an "evaluation harness", and must be carried by derivatives. An AI-agent gym is
    squarely that use case. Mining tracks this as RISK-17 (`registries/lifts.toml` header).

---

## 1. asupersync: the runtime substrate (/Users/jemanuel/projects/asupersync)

### 1.1 Identity and maturity
- **Package:** `asupersync` 0.7.0, "Spec-first, cancel-correct, capability-secure async runtime for Rust".
  Edition 2024. License `LicenseRef-MIT-OpenAI-Anthropic-Rider` (`Cargo.toml`).
- **Toolchain:** default features build on stable 1.95+. `?` on `Outcome` needs the pinned
  `nightly-2026-08-31` (feature `nightly-outcome-try`; README "Minimum Supported Rust Version").
- **Workspace members:** `asupersync`, `asupersync-macros`, `asupersync-browser-core`, `asupersync-tokio-compat`,
  `asupersync-zstd`, `conformance` (RFC harnesses), and the **suite tripod** `franken_kernel`,
  `franken_evidence` and `franken_decision`. Also `frankenlab` (a CLI) and `drop_unwrap_finder`. All ten
  published crates are at 0.7.0.
- **Activity:** HEAD 2026-11-27, 25,743 commits, about 2.9M lines under `src/` (inline tests included), about 55k
  `#[test]`.
- **Release history:** v0.5.0 `78b64636e` (2026-09-12); v0.6.0 `f9e5c17e4` (11-01); v0.6.2 `a5d23e8dd` (11-02);
  v0.7.0 `d6364ac47` (11-21). Releases come every few weeks, and each minor is semver-breaking for `Cx` identity.
- **Maturity, in its own words** (README comparison table): "Experimental, pre-1.0; used in production by the
  author's own projects, no known independent production user". Per-task cost is "several times tokio's".
- **Roadmap status** (README "Limitations"):
  - complete: the deterministic kernel, the parallel scheduler, actors and supervision;
  - partial: I/O (Linux epoll and io_uring are first-class; BSD and Windows are narrower), HTTP/3, DPOR
    (seed exploration without completeness), formal methods (Lean checks six abstract invariants; there is no
    refinement proof);
  - preview: the browser WASM edition.
  - The distributed runtime has its protocols, leases, sagas and mTLS service implemented, but "production-WAN
    reliability remain[s] open".

### 1.2 Module map (`src/`)
- Core concepts:
  - `cx` (Cx, Scope, the capability sets `cap`, macaroons, registry, `scoped_*` combinators, `scoped_cpu`, fibers);
  - `runtime` (builder, three-lane scheduler, sharded state, region heap, deadline monitor);
  - `types` (Outcome, Budget, CancelReason, Time);
  - `cancel`, `obligation`, `record`, `channel` (mpsc, oneshot, broadcast, watch, session), `sync`;
  - `combinator` (quorum, hedge, first_ok, pipeline, map_reduce, circuit_breaker, bulkhead, rate_limit, bracket,
    retry, plus `laws.rs`);
  - `time`, `stream`, `plan` (rewrite engine with side-condition analysis).
- Actors and supervision: `actor`, `gen_server`, `supervision`, `spork`, `app` (AppSpec), `monitor`, `link`,
  `session`.
- `lab`: LabRuntime, config, chaos, oracles, DPOR/exact explorer, replay and minimization, scenario runner,
  `network` (simulated networks), snapshot restore, crashpack, LDFI.
- `trace` and `observability`: LogEntry, metrics, OTel, task inspector, diagnostics, spectral health.
- I/O and protocols: `io`, `fs`, `net` (tcp, udp, unix, dns, websocket, quic), `http` (h1, h2, h3), `grpc`, `tls`,
  `web`, `server`, `service` (Tower-like).
- `database` (sqlite via C rusqlite on the blocking pool, postgres, mysql); `messaging` (kafka, jetstream, redis).
- Distributed and transfer: `distributed`, `remote`, `raptorq`, `atp` (resumable file transfer), `transport`
  (routing, multipath), `codec`, `bytes`, `compression`, `security`, `signal`, `process`.
- `util` (`DetHashMap`/`DetHashSet` in `util/det_hash.rs`).

### 1.3 Vocabulary a downstream project must use correctly
- **`Cx` (capability context).** The explicit token threaded through every runtime effect. `Cx<Caps>` carries a
  type-level `CapSet<SPAWN, TIME, RANDOM, IO, REMOTE>` (`src/cx/cap.rs:85`), with `cap::All` and `cap::None`.
  Narrowing is checked at compile time through the sealed `Le` bit ordering. A runtime `CapMask` mirrors it for
  ambient lookups. `cx.now()` needs TIME and `cx.random_u64()` needs RANDOM (`src/cx/cx.rs:3369`, `:3938`).
  Since 0.6.0, I/O without the IO capability fails with `[ASUP-E009]`, even through no-`Cx` entry points such
  as `File::open`.
- **Region and Scope.** Every task is owned by a region, and regions form a tree. *Close implies quiescence*: all
  children done, finalizers run, obligations resolved. `cx.spawn`, `cx.spawn_in(&scope, ..)` and
  `JoinSet::new(&scope)` all spawn into a region. Tasks spawned through a `RuntimeHandle` belong to the root region.
  Nothing is detached.
- **Cancellation protocol.**
  `Running → CancelRequested → Cancelling → Finalizing → Completed(Cancelled)`, i.e. request → drain → finalize.
  - It is cooperative: a task notices cancellation only at `cx.checkpoint()` or a cancel-aware await.
  - `cx.masked(..)` defers cancellation for a synchronous closure.
  - `CancelKind` values: `User, Timeout, Deadline, PollQuota, CostBudget, FailFast, RaceLost, ParentCancelled,
    ResourceUnavailable, Shutdown, LinkedExit`. The severity order sets the cleanup budget.
- **`Outcome<T,E>`.** `Ok | Err | Cancelled(CancelReason) | Panicked(PanicPayload)`, with the severity lattice
  `Ok < Err < Cancelled < Panicked` driving how combinators aggregate.
- **`Budget`.** `{deadline, poll_quota, cost_quota, priority}`, composed by `meet` (the tighter constraint wins).
  Since 0.6.0, poll quotas and deadlines are enforced in production too. Use `tightened_by_timeout` for relative
  timeouts.
- **Obligations (two-phase effects).**
  - `tx.reserve(&cx).await?` returns a permit, and `permit.send(v)` commits it. Dropping the permit aborts. Kinds
    include `SendPermit`, `Ack`, `Lease`, `IoOp`, `SemaphorePermit` and `Transaction`.
  - Region close requires every obligation resolved, and the `obligation_leak` oracle catches leaks.
  - Session-channel permits and DB transaction tokens are standalone typestate tokens that the oracles do not
    see.
- **Combinators drain losers.** `race!` (and `select!`) return only after every loser is protocol-cancelled and
  drained. `Scope::timeout` cancels **and drains**.
- **Spork (OTP layer).**
  - GenServer (call creates a reply obligation; cast does not), actors with bounded two-phase mailboxes (default
    64), monitors (DOWN) and links (`LinkedExit`).
  - `CompiledSupervisor::bind_managed` gives one-for-one, one-for-all and rest-for-one restarts with
    intensity/backoff; `ManagedSupervisorReport{restart_storm_detected}` reports restart storms.
  - Registry name leases. `AppSpecV1` (`asupersync.appspec.v1`) is a declarative topology manifest
    (`docs/appspec_v1.md`).
- **Time.** `types::Time` is the scheduling clock; it is virtual under the lab. `time::UtcTimestamp` is a
  separate checked calendar instant. `sleep(now, dur)`, `timeout(now, dur, fut)` and `interval` take an explicit
  `now`.
- **Fibers and CPU work.** `cx::fiber::scope` runs borrow-capable concurrency inside one task (not parallel).
  `Cx::scoped_cpu(worker_cap, |s| ..)` runs scoped OS threads that observe cancellation; it was built for
  frankensim's TilePool class of consumer. `spawn_blocking` and `spawn_blocking_drained` run on the blocking pool.

### 1.4 Normative invariants
From `docs/semantic_contract_invariants.md` (SEM-04.4) and `docs/spork_glossary_invariants.md`:
- **Ownership:** `inv.ownership.single_owner`, `inv.ownership.task_owned`.
- **Regions:** `inv.region.quiescence`.
- **Cancellation:** `inv.cancel.idempotence`, `.propagates_down`, `.mask_bounded`, `.mask_monotone`.
- **Combinators:** `inv.combinator.loser_drained`.
- **Obligations:** `inv.obligation.no_leak`, `.linear`, `.bounded`, `.ledger_empty_on_close`.
- **Capabilities:** `inv.capability.no_ambient`.
- **Determinism:** `inv.determinism.replayable`, "same seed + same stimuli → identical outcomes + trace". Seed
  selection itself is outside the determinism boundary.
- **Progress:** `prog.cancel.drains`, `prog.obligation.resolves`, `prog.region.close_terminates`.
- **Laws:** `law.join.assoc`, `law.race.comm`, `law.timeout.min`; `law.race.never_abandon` is deferred.
- **Spork:** INV-1 to INV-8, including INV-6 "supervision decisions are monotone", INV-7 "mailbox drain
  guarantee", and INV-8 "deterministic under lab: no wall-clock, no thread-local randomness, no HashMap
  iteration-order dependence".

### 1.5 Deterministic lab
- **Configuration.** `LabConfig::new(seed)` with `.max_steps`, `.futurelock_max_idle_steps`,
  `.with_default_replay_recording()`, `entropy_seed`, virtual `worker_count` (no threads spawned),
  `auto_advance_time` and `with_light_chaos`/`with_heavy_chaos`. `LabConfig::from_time` is deprecated as
  non-replayable.
- **Running.** `LabRuntime::{run_until_quiescent, run_with_auto_advance, advance_time, inject_clock_skew,
  certificate, replay_production_schedule, build_crashpack_for_report}`. The one-call helper is
  `run_async_under_lab(seed, |cx| ..)`. `#[lab_test]` is the macro form.
- **Evidence.** `LabRunReport` carries `trace_fingerprint` (Foata/Mazurkiewicz class), oracle results and
  invariant violations. The details are collected in refining R4 §2.6, citing `src/lab/config.rs:110-232` and
  `src/lab/runtime.rs`.
- **Oracles.** 12 of the 24 built-in oracles are fed from runtime state: task leak, obligation leak, quiescence,
  loser drain, finalizer, region tree, deadline monotonicity, cancellation protocol, cancellation witness, DOWN
  order, supervisor restarts and GenServer replies. The other 12 report "passed" without checking anything (README;
  bead `asupersync-52hxjz`).
- **Failure tooling.** Chaos is seed-bound (cancel, delay, budget exhaustion, wake storms). Snapshot restore
  verifies content hashes. Futurelock detection flags tasks that hold obligations but are not polled. Failing runs
  write crashpacks.
- **frankenlab.** Runs YAML scenarios (`frankenlab run|explore --seeds N|replay`; examples `01_race_condition`,
  `02_obligation_leak`, `03_saga_partition`), with LDFI and trace minimization.
- **What the lab does not give** (INFERENCE, agreeing with refining R4 §2.6):
  - numeric determinism: libm, rayon reductions and HashMap order are the consumer's problem;
  - trace-fingerprint stability across asupersync versions (0.7.0 changed DPOR causality);
  - a production episode engine: forced schedules are test evidence.

  The precedents (robotics, chemistry) use the lab for **protocol and concurrency tests only**, and give
  physics and episode time a domain DES clock.

### 1.6 The suite tripod (inside the asupersync workspace)
- **`franken-kernel`** (`no_std`, forbids unsafe). Holds `TraceId` (128-bit, UUIDv7-style), `DecisionId`,
  `PolicyId`, `SchemaVersion`, plus its **own** `Budget` and `Cx<C>` with `NoCaps`. These are a different type
  from `asupersync::Cx`. It declares itself the "SOLE canonical definitions for the entire FrankenSuite"
  (`franken_kernel/src/lib.rs`; `scripts/check_type_forks.sh`).
- **`franken-evidence`.** The `EvidenceLedger` schema: `ts_unix_ms, component, action, posterior,
  expected_loss_by_action (BTreeMap), chosen_expected_loss, calibration_score, fallback_active, top_features`.
  Built with `EvidenceLedgerBuilder`. "All FrankenSuite projects import this crate — no forking allowed."
- **`franken-decision`.** The `DecisionContract` trait (state space, actions, `LossMatrix`, posterior update,
  `choose_action`), plus `Posterior`, `FallbackPolicy` (calibration drift, e-process breach, CI width),
  `DecisionAuditEntry` and `evaluate`.
- Mining confines this tripod to one adapter crate (`fmine-decide`) because it pulls in serde. Mining's S0 owns
  schema-compatible copies so that "the format never depends on a runtime version" (plan §27.5).

### 1.7 Rules a downstream project must respect
- Never use `std::time::Instant::now()`, `rand::random` or `std::collections::HashMap` iteration in lab-reachable
  code. Use `cx.now()`, `cx.random_u64()` and `DetHashMap` or `BTreeMap` (README "Deterministic test failures").
- Put `cx.checkpoint()?` in every long loop, or `RegionCloseTimeout` follows.
- Never hold a permit, lock or semaphore across an unrelated await, or `FuturelockViolation` follows.
- Inspect the `Outcome` of each `permit.send`; disconnect returns the value.
- Keep exactly **one** asupersync package id per graph. Use `[patch.crates-io]`, and note that Cargo does not
  propagate `[patch]` from path dependencies (`franken_robotics/Cargo.toml:26-30`).
- No tokio in the normal graph. asupersync's default graph has none; tokio-bound crates need explicit adapters
  (`asupersync-tokio-compat`).
- Do not enable asupersync's `sqlite` feature. It is C rusqlite; use fsqlite.
- Wait on `is_quiescent()` before declaring an episode closed (open bead `asupersync-wcc1f5`, cited in refining
  R4 §2.4). Never run agent callbacks from completion hooks (`asupersync-909482`).
- Spawn authorization keys are not a security boundary (0.6.0 documented limitation). Isolate agent code by
  capability rows and processes.
- 0.5.0 defects that mining designed around:
  - (a) `open_child_region` escalation from `Cx<cap::None>` to `Cx<cap::All>`: **fixed in 0.6.0** (breaking
    change, `ChildRegionOpening<Caps>`; CHANGELOG lines 771-786);
  - (b) the all-zero macaroon signature: fixed;
  - (d) plaintext ATP: refused off loopback;
  - (e) durable ATP journaling: shipped;
  - (c) legacy third-party caveat stripping: **unchanged** by design. Use first-party caveats, or the new
    protected-caveat API.

---

## 2. asupersync version universes across the suite

Sources: each repo's `Cargo.toml`/`Cargo.lock`, the subagent surveys in `parts/`, and refining R4 §3.

| Universe | Repos (how declared) |
|---|---|
| **0.7.0** | fsqlite **HEAD** (workspace `Cargo.toml:216`, unreleased; v0.5.1 is 0.6.2); frankenscipy (`fsci-conformance` only); franken_networkx (optional `>=0.3.4,<0.8`); franken_numpy (`=0.7.0`, optional); frankenpandas (optional, off); frankentorch (`ft-serialize` required, `ft-runtime` optional); frankentui (optional `asupersync-executor`); frankenfs (required); frankentts; franken_node (default feature, **plus tokio**); franken_robotics (`[patch]` path, stack lock) |
| **0.6.2** | frankensearch 0.8.0 (required, pulls fsqlite 0.5.0); fastmcp_rust 0.14.0 (`=0.6.2`); franken_markdown (optional `batch`); released fsqlite 0.5.1; franken_doppler_finder; franken_agent_detection (optional); franken_lean (path; lock 0.6.2); franken_firmware (git `7ea11dd`) |
| **~0.6.0 git revs** | frankengraphdb (`rev 3d0151ae`, `=0.6.0`, every crate); franken_manim (`a5d23e8`); franken_nlp (`362dc5b`) |
| **0.5.0** | franken_accounting (git `78b64636e`, `=0.5.0`); frankengit; franken_whisper (`=0.5.0` plus tripod 0.5.0); frankenjax (optional); franken_ocr (own internal runtime; its `[patch]` path does not apply); franken_engine (via tripod 0.5.0); franken_surveillance_system (`=0.5.0`); frankenlibc (conformance only); franken_mining (metadata only, not linked) |
| **floating path** | frankensim (`[patch.crates-io] asupersync = { path = "../asupersync" }`); frankensympy (path) |
| **none** | frankenredis (an adapter was evaluated and rejected; uses mio); frankenmermaid (but depends on `franken-kernel 0.7.0`); franken_drone_geometry_reconstruction (closed universe); franken_alignment and franken_trends (badges claim asupersync, locks do not have it); franken_overlap (reqwest, rayon); franken_distributor; ultrasearch (tokio); FrankenCA (JS) |

Toolchains: nearly all pin `nightly-2026-08-31`. Outliers:
- frankensim `nightly-2026-07-06` (`generic_const_exprs`);
- franken_engine and franken_node `2026-09-21`;
- franken_ocr `2026-08-25`;
- frankensympy `2026-08-20`;
- frankentts `2026-07-05`.

Chemistry has already ruled "one asupersync package id per workspace (0.7.0), proven on every CI run"
(`franken_chemistry/planning/PLAN_SPINE.md` §6). It also files upstream ask UA-19 asking the 0.5 and 0.6 holdouts
to move.

---

## 3. Core suite libraries (condensed; full entries in `parts/B_core_repos.md`)

### frankensqlite (`fsqlite`): /Users/jemanuel/projects/frankensqlite
- **What it is:** a Rust SQLite rewrite that keeps the 3.x file format. Page-level MVCC (`BEGIN CONCURRENT`,
  Page-SSI) replaces the single WAL writer lock.
- **Crates:** a 28-crate workspace. The async facade has `Connection::open(path).await`, `execute`,
  `prepare`/`query_with_params` and transactions. `fsqlite::blocking` is rusqlite-shaped.
- **Extensions:** FTS5 (BM25), JSON1, R-tree/geopoly, ICU and misc are live; the session/changeset extension is a
  facade only.
- **Coupling:** hard. `Cx` is in public APIs. Under the lab, open through `ConnectionEnv::new_with_root_cx` plus
  `Connection::open_with_env`; plain `open` uses a process-global runtime.
- **Maturity:** about 2.2M LOC, about 28.6k tests, 11.6k commits. v0.5.1 is on crates.io; mining pins 0.4.12.
  - Parity target is SQLite 3.52, but the SLT corpus is still one smoke file, CI is off, and there are no
    performance claims.
  - The planner is not yet on the main path.
  - `FOR SYSTEM_TIME AS OF` works for `:memory:` only.
  - Concurrent-writer certification is still gated.
- **Pipeline use:** the best **projection** store: nominations and confirmations, tariff tables, contract terms,
  tickets, imbalances, filings metadata, an R-tree over segment and HCA geometry, FTS5 over procedures. Mining
  found it unfit as **authority**, because history would be hand-rolled and federation rests on last-writer-wins
  changesets.
- **Cautions:** `Connection` is `!Send`. Retry `is_transient()` errors. Store money and volumes as INTEGER.
  To stay in the 0.7.0 universe, take a git rev at HEAD.

### frankensearch (`frankensearch` 0.8.0, CLI `fsfs`): /Users/jemanuel/projects/frankensearch
- **What it is:** hybrid local search: Quill BM25, then a Model2Vec fast tier, then a MiniLM quality tier, fused by
  RRF with optional rerank.
- **APIs:** `IndexBuilder`, `TwoTierIndex` and `TwoTierSearcher::search_collect(&cx, q, k)`.
- **Coupling:** asupersync 0.6.2, plus fsqlite 0.5.0 underneath.
- **Maturity:** about 1.26M LOC; on crates.io. SciFact nDCG@10 is 0.653 for BM25 and 0.689 refined. The semantic
  index format has needed rebuilds across releases.
- **Pipeline use:** agent retrieval over tariffs, FERC orders, PHMSA rules, O&M procedures and contracts.
- **Cautions:** the quality tier runs under **wall-clock** deadlines (500 ms quality, 300 ms rerank), so results
  depend on the host. Use lexical-only or fast-only for replay. The ONNX path pulls in `ort` and roughly 621 MB of
  models. Until it moves to 0.7.0, run it as a subprocess or fall back to fsqlite FTS5 (mining's KILL fallback).

### frankentui (`ftui` 0.11.x): /Users/jemanuel/projects/frankentui
- **What it is:** an Elm-style TUI kernel with deterministic Buffer → Diff → Presenter rendering, an inline mode,
  about 70 widgets (tables, trees, log viewer, sparkline, command palette) and charts in `ftui-extras`
  (`LineChart`, `BarChart`, heatmap). `ftui-web` gives a browser backend.
- **Testing:** `ProgramSimulator` gives headless deterministic tests; `assert_snapshot!` covers snapshots.
- **Coupling:** asupersync 0.7.0 is optional.
- **Maturity:** about 1.16M LOC, about 28.9k tests. "Stable public API: Not yet".
- **Pipeline use:** the control-room console: station and segment tables, pressure and flow sparklines, an
  alarm log, a nomination grid. Keep it outside the sim core, reading snapshots.

### frankengraphdb (`fgdb`): /Users/jemanuel/projects/frankengraphdb
- **What it is:** an embedded property-graph DB. GQL with openCypher compatibility, MVCC/time travel
  (`FOR SYSTEM_TIME AS OF SEQ`), standing queries (`SUBSCRIBE TO MATCH`), `fnx.*` procedures (pagerank,
  bridges, topological sort, communities) and hybrid search.
- **Coupling:** every crate pins asupersync git `3d0151ae` `=0.6.0`.
- **Maturity:** **unreleased**. The README is written as if 1.0 were done; `IMPLEMENTATION_STATUS.md` has 110
  sections marked "qualification pending" and 96 marked UNRUN. On 2026-11-24, 6 of 11 quick-example statements ran.
- **Gaps:** no flow procedures, hop-only shortest paths, read-only branches. Creating a database needs
  `DatabaseKeys`.
- **Pipeline use:** topology with history ("what did the network look like at seq n"); `fnx.bridges` for
  single-point-of-failure segments.
- **Recommendation (INFERENCE):** skip it in v1, as mining's KILL-2 does: fsqlite tables plus in-memory fnx.

### franken_networkx (`fnx-*` 0.4.1; PyPI `franken-networkx`): /Users/jemanuel/projects/franken_networkx
- **What it is:** a NetworkX port whose contract is observable behaviour.
- **Graphs:** `Graph`, `DiGraph` and `Multi*` with IndexMap adjacency and BTreeMap attributes.
- **Max flow and cuts:** `preflow_push`, Edmonds-Karp, min cut, Gomory-Hu, Stoer-Wagner.
- **Min-cost flow:** `min_cost_flow` (SSP, f64) and the exact **`network_simplex_int`** (i64).
- **Shortest paths:** Dijkstra, Bellman-Ford, all-pairs.
- **Other algorithms and I/O:** MST, matching, centrality. Read/write for GraphML, GML, JSON and edgelist.
- **Coupling:** asupersync is optional; the algorithms are synchronous and take no `Cx`.
- **Maturity:** about 313k LOC, about 2.4k Rust tests, plus a NetworkX backend suite (6,815 passes).
- **Pipeline use:** capacity-release and nomination allocation as integer min-cost flow; bottleneck
  identification by min cut; tariff path routing.
- **Gaps:** no generalized flow with gains, no multi-commodity flow, no hydraulics.
- **Cautions:** `MinCostFlowResult.flow` is a std `HashMap`, so sort it before hashing. String node IDs. Rayon
  and mt19937 inside. Mining confines fnx to one package id (L-5).

### frankenscipy (`fsci-*` 0.5.1): /Users/jemanuel/projects/frankenscipy
- **What it is:** a clean-room SciPy, differential-tested against SciPy 1.17.1. 1,525 of 1,539 symbols are real;
  57.9% are differentially tested.
- **Integration:** `solve_ivp` with `Rk23/Rk45/Dop853/Radau/Bdf/Lsoda`, `jac_sparsity` and dense output; `solve_bvp`;
  `quad`.
- **Optimization and roots:** `root`/`fsolve`/`newton`/`brentq`; `least_squares` (TRF, LM, sparse Jacobians);
  `minimize` (SLSQP, trust-constr, L-BFGS-B); global optimizers.
- **LP and MILP:** `linprog` (dense revised simplex or IPM, HiGHS-shaped results without HiGHS) and `milp`
  (branch and bound, small to medium).
- **Sparse:** CSR/CSC/COO plus `spsolve`, `splu`, `spilu` and the Krylov family.
- **Other modules:** interpolate (CubicSpline, PCHIP, RegularGridInterpolator), signal, stats, spatial (KDTree).
- **Coupling:** effectively none; the kernels are synchronous.
- **Pipeline use:** the numerics backbone: steady-state network Newton (`fsolve` plus `splu`), method-of-lines
  transients with stiff BDF, SCADA state estimation with `least_squares`, compressor and pump maps with splines,
  small LPs.
- **Gaps:** no PDE module, no sparse Cholesky. Dense matrices are `Vec<Vec<f64>>`. Mining's lifted fs-sparse
  provides LDLᵀ, AMG and PCG instead.
- **Cautions:** the default `solve` uses a thread-local adaptive solver portfolio (CASP), so the solver chosen
  depends on call history. Use an explicit `SolverPortfolio` per episode. Rayon reductions need thread-count
  pinning.

### frankentorch (`ft-*` 0.1.x): /Users/jemanuel/projects/frankentorch
- **What it is:** eager-mode PyTorch in Rust with a "Deterministic Autograd Contract".
- **APIs:**
  - `ft-api`: `FrankenTorchSession`, `manual_seed`, `backward`;
  - `ft-nn`: Linear, Conv, LSTM/GRU, Transformer;
  - `ft-optim`: Adam(W), LBFGS, schedulers;
  - `ft-data` and `ft-serialize` (safetensors, ONNX export).
  - Backends are CPU SIMD and Metal.
- **Coupling:** asupersync 0.7.0, light.
- **Maturity:** about 581k LOC. Parity is self-assessed "parity_green". Only 6 crates are on crates.io; nn, optim
  and data need git deps. CUDA, distributed and JIT are not started.
- **Pipeline use:** hydraulic and linepack surrogates, leak-detection classifiers, demand and nomination
  forecasting, in-process RL policies.
- **Cautions:** rayon everywhere; the reproducibility fixes are still landing.

### franken_ocr (`franken_ocr` 0.10.0, CLI `focr`): /Users/jemanuel/projects/franken_ocr
- **What it is:** CPU-only int8 vision-language models: Unlimited-OCR, GOT-OCR2 (tables), SmolVLM2, OneChart.
- **APIs:** `OcrEngine::recognize*`, `recognize_document(PageSource::pdf(..))`.
- **Coupling:** asupersync 0.5.0 internal runtime. Use the `library` feature to drop it.
- **Maturity:** CER 0.193 on its 20-page corpus.
- **Pipeline use:** **offline** ingestion of scanned alignment sheets, as-builts, ROW agreements, hydrotest
  records and chart-recorder images.
- **Gaps:** it cannot extract text from ordinary born-digital PDFs. `pdf_text.rs` accepts only the MTDT and
  LilyPond dialects, so FERC eTariff PDFs need another extractor.
- **Cautions:** minutes per page and about 4 GB of weights. Cache by content hash outside the sim loop.

### franken_engine (`frankenengine-*`, CLI `frankenctl`): /Users/jemanuel/projects/franken_engine
- **What it is:** a native Rust JS/TS runtime with capability-gated hostcalls, information-flow control, a
  Bayesian/e-process "guardplane", deterministic replay and signed receipts.
- **Size:** about 4M LOC in `crates/`.
- **Coupling:** asupersync 0.5.0, via the tripod.
- **Maturity:** "research-grade". Not on crates.io. About 0.0009x Node throughput.
- **Pipeline use:** a sandbox for agent-authored scripts (alarm playbooks, scheduling heuristics) under instruction
  budgets, used infrequently.
- **Recommendation:** borrow the patterns (BTreeMap always, no f64 in hashed positions) and do not link it.

---

## 4. Supporting libraries, set 1 (condensed; full entries in `parts/C_repos_set1.md`)

| Repo (crates) | Purpose | asupersync / maturity | Pipeline-sim relevance |
|---|---|---|---|
| **franken_numpy** (`fnp-*` 0.6.0) | Clean-room NumPy: `UFuncArray` (f64 plus an exact integer sidecar), `fnp-linalg`, `fnp-random` (PCG64DXSM bit-exact; `SeedSequence::spawn`), finance `npv/irr/pmt`, `busday_*` | `=0.7.0` optional; 723K LOC, about 9.9K tests | High. Small dense solves, seeded per-process RNG streams, capex math, business-day calendars. No sparse. Rayon reductions need checking. Mining uses it as an RNG **oracle** only (Philox4x64 vs frankensim Philox4x32). |
| **frankenpandas** (`fp-*` 0.7.1) | pandas: DataFrame, DatetimeIndex tz, rolling/resample/ewm, `merge_asof`, groupby, CSV/Parquet/Excel/SQL IO | 0.7.0 optional (off); 850K LOC; 38 documented divergences | High. SCADA tag resampling, aligning meter tickets with SCADA, allocation groupbys, settlement tables. Mining excludes `fp-io` (arrow and parquet unconditional), uses `default-features=false`, and keeps money out of it (no decimal dtype). |
| **frankenjax** (`fj-*` 0.1.0) | JAX transforms: `grad`, `vmap`, `jacfwd`/`jacrev`, `scan`/`while_loop`; "jit" is interpretation | 0.5.0 optional; 494K LOC; last commit 2026-10-26 (stale) | Medium-high. Differentiable hydraulics, roughness and efficiency calibration, setpoint optimization. Mining consumes only `fj-core`/`fj-lax`/`fj-ad` (`fj-api` pulls `fj-ffi`). |
| **frankensympy** (`fsym-*`) | Proof-carrying CAS (SymPy 1.14 target); residual and Jacobian compilation | Path dep on asupersync HEAD; **does not resolve here** (missing `../franken_numpy-pin`, `../frankenscipy-pin`); uncertified | Medium. Build-time oracle for Weymouth, Panhandle, AGA, Colebrook and compressor head formulas, golden Jacobians and LaTeX. Mining keeps it oracle-only in `fmine-derive`. |
| **franken_node** (`frankenengine-node`) | Trust-native JS runtime product layer over franken_engine | 0.7.0 **plus tokio**; 1.55M LOC | Low. Borrow the signed-receipt and replay-bundle patterns. |
| **frankenredis** (`fr-*` 0.3.0) | Redis 7.2.4 clean room; `fr_store::Store` takes an explicit `now_ms` | none (mio) | Medium. An in-process deterministic KV and streams store for current-value tables and alarm streams. Do not use the server loop in the sim. |
| **frankenfs** (`ffs-*`) | Userspace ext4/btrfs/FAT/NTFS/ZFS over FUSE, with MVCC and RaptorQ repair | 0.7.0 required; "all profiles experimental" | Low as a dependency. The best example of `Cx` budget threading and lab tests. |
| **frankengit** (`fgit-*` 0.0.1) | Git-compatible forge; decision-batch stream plus CAS authority head | 0.5.0 | Medium as a pattern. **`fgit-lab`** (virtual time, seeded entropy, failpoints, byte-identical traces) is a template for the fault harness. |
| **franken_nlp** | CPU int4/int8 Nanbeige4.2-3B: extraction, NER, QA, redaction, judging | git `362dc5b`; README "as if complete"; `WIRING.md` build authority BLOCKED | Medium, offline. Parse tariffs and 49 CFR 192/195 into typed records; grade filings for faithfulness. |
| **franken_markdown** (`fmd` 0.9.0) | Markdown to HTML/PDF(A)/SVG/EPUB; built-in Mermaid subset; `fmd-math` | 0.6.2, `batch` feature only | High. Agent reports with stable bytes (`SOURCE_DATE_EPOCH`). Leave `batch` off. Mining confines it to `fmine-report`. |
| **frankenmermaid** (`fm-*` 0.6.1) | 32 diagram types, 18 layouts, SVG/terminal/Canvas | none (uses `franken-kernel 0.7.0`, fnx git) | High for UIs. System maps, gas-balance Sankey, outage Gantt, terminal renders. Note the **`fm-` prefix is taken**. |
| **franken_whisper** (`fw` 0.12.1) | Whisper ASR with diarization and robot NDJSON | `=0.5.0` | Low-medium. Control-room radio realism; drill transcripts. |
| **frankentts** (`ftts`) | Qwen3-TTS CPU runtime | 0.7.0 | Low-medium. Field-tech and shipper voices, alarm annunciation. |
| **franken_manim** (`fmn` 0.5.0) | Deterministic manim rewrite | git `a5d23e8` | Medium for media. **High for `fmn-dmath`**: zero-dependency, bit-identical transcendentals across platforms (`ln`, `exp`, `pow`; no `log10`; nightly `std::simd`). |
| **frankenlibc** | glibc-shaped interpose libc | conformance only | Low. Ignore. |

---

## 5. Supporting projects, set 2 (condensed; full entries in `parts/D_repos_set2.md`)

Two name traps. **franken_distributor** is a wholesale-distribution business platform, not a distributed
runner. **FrankenCA** is a WebGL cellular-automata demo, not a certificate authority. Nothing in the suite gives
distributed sim runs or PKI, apart from asupersync's own remote runtime and macaroons.

| Repo | Purpose | asupersync / maturity | Pipeline-sim relevance |
|---|---|---|---|
| **franken_surveillance_system** (`fss-*`) | Evidence-native camera and drone sensor fabric; YOLOX detector, tracking, ledger, twin, 14 MCP ops; effects run prepare → revalidate → commit → observe → verify | `=0.5.0`; about 2.2M LOC; "unqualified reference implementation" | Medium-high as patterns. ROW encroachment detection and its event metrics; command-acknowledgement receipts; the **`QL-AGENT-001`** agent qualification loop and `fss-evaluate --holdout-manifest`. No methane or OGI imaging. |
| **franken_doppler_finder** (`fdop`) | Locates a recording from aircraft Doppler matched to ADS-B | 0.6.2; alpha | Low-medium. Aerial-patrol flight-coverage auditing from ADS-B. |
| **franken_drone_geometry_reconstruction** (`fdgr-*`) | Drone video to metrically honest twins; scale-authority witnesses | none (zero external crates); produces no geometry yet; stale | Medium as design. "Estimated scale is not permission to emit meters" applies to depth-of-cover and ROW claims. |
| **franken_robotics** (`frob-*`) | Robot proving ground; FrankenSim CPU referee | 0.7.0 via `[patch]`; pre-M0 | Medium. Its **`franken-stack.lock` (schema `frob.stack-lock/1`)** and frankensim airlock (`frob-fsim`) are the nearest precedent for consuming frankensim `fs-*` (thermal, `fs-lbm`, control). Its gym spec (VecEnv E-1 to E-9, blinded qualification) is plan-only. |
| **franken_firmware** | Sonos replacement firmware | 0.6.2 git; pre-alpha | Low-medium. Patterns for signed, staged, rollback-safe RTU and flow-computer updates, and for clock sync. No Modbus or DNP3. |
| **franken_trends** | Google Trends client | none | Low. Exogenous demand-proxy fixtures. |
| **franken_alignment** (`fa-reference`) | Control of untrusted agents: effect gates with conserved rights, `DecisionClosure`, autonomy ledger, Andon budget | none linked; a logic reference, not a runtime | **High as concepts** for gym operator evaluation: one-shot permits for valve, compressor and ESD commands; per-family autonomy grades. Note **`fa-` collides with franken_accounting's `fa`**. |
| **franken_agent_detection** (0.4.1) | Detects local coding agents and parses their sessions | 0.6.2 optional | Low-medium. Attribute gym episodes to the harness and model that drove them. |
| **franken_lean** (`fln-*`) | Native Lean 4 toolchain | 0.6.2 path; `SUITE.lock` | Medium, as a subprocess proof lane for model invariants (mass balance, allocation sums, tariff caps). |
| **franken_overlap** (`fo-*`) | Textual provenance and BM25; SEC 10-K tooling | none (reqwest, rayon) | Low-medium. Tariff and contract language lineage; 10-K drift for M&A. Offline only. |
| **franken_distributor** (`fdis-*`) | Run, vet and acquire wholesale distributors | none; M0 skeleton | Medium-high as patterns: i128 `Money`, 74 ID prefixes, four-time stamps, 92 refusal codes, `fdis.envelope.v1`, a synthetic world with corruption operators, M&A Part VIII. Domain counterparty: PVF and valve MRO supplier. |
| **FrankenCA** | JS/WebGL CA demo | n/a | Low. |
| **ultrasearch** | Windows desktop search (tokio, tantivy, GPUI) | none | Low. Breaks suite rules. |

Two related siblings seen but not surveyed in depth:
- **franken_accounting (FA):** `Cargo.toml:64` pins asupersync git `78b64636e`, `=0.5.0`; HEAD `86f817fa`
  (2026-11-27). Mining and refining both reach it only as a subprocess.
- **fastmcp_rust:** 0.14.0, `asupersync = "=0.6.2"`.

---

## 6. FrankenMining's consumption pattern (/Users/jemanuel/projects/franken_mining)

### 6.1 What exists
- Repo facts:
  - git, 1,457 commits since 2026-10-29, HEAD 2026-11-27;
  - plan `COMPREHENSIVE_PLAN_FOR_THE_DESIGN_OF_FRANKENMINING.md` (9,496 lines; §0–§39 plus appendices A–J);
  - README "Honest status": the CLI runs on supplied worksheets; M0 public assurance is open; one MineLib
    ultimate-pit gate matched 11 instances;
  - no benchmark suite.
- Toolchain and lints:
  - `rust-toolchain.toml` `nightly-2026-08-31`; `rust-version = "1.100"`;
  - `unsafe_code = "forbid"`; clippy `unwrap_used`/`expect_used`/`panic` denied.
- Metadata:
  - `[workspace.metadata.fmine]` declares `sole_async_runtime = "asupersync"`, `asupersync_pin = "=0.5.0"`,
    `stack_lock`, `loc_budget_registry`, `topology_registry` and `lifts_registry`;
  - **`Cargo.toml` has no `[patch.crates-io]` and no sibling dependency.**
- **`Cargo.lock`** holds only the 41 `fmine-*` crates, `xtask` and `lz4_flex`. Totals: about 578k LOC (xtask
  134k) and 4,341 `#[test]`.

Crates, one line each (LOC / #[test] / role):

| Crate | LOC/tests | Role |
|---|---|---|
| fmine-core | 4.3k/25 | S0 IDs, FMT-ANCHOR-1, FMNE codec + CRC32C; lifted BLAKE3, `det` math, Philox4x32-10 |
| fmine-units | 1.5k/17 | Phantom-typed quantities, moisture/recovery bases, `Money` |
| fmine-time | 1.5k/24 | Quad-temporal stamps, site/fiscal calendars, assay-lag lookahead guards |
| fmine-crs | 0.8k/5 | UTM, Helmert, mine-grid solver |
| fmine-evidence | 3.5k/33 | EvidenceClass order, KnowledgeState, `FMINE-REF-*` refusals (partly lifted from fs-evidence) |
| fmine-claim | 11.3k/75 | Universal `Claim<T>`, composition laws NL-1 to NL-8, confidentiality lattice, provenance DAG |
| fmine-registry | 8.7k/72 | Registries-as-data loader and cross-reference verifier |
| fmine-array | 1.8k/9 | Typed grids, columnar interval chunks |
| fmine-runtime | 3.7k/38 | Compile-time region tree and `CapSet` types, wall-clock capability, bounded subprocess adapters. **No asupersync.** |
| fmine-authz | 3.2k/7 | First-party macaroons, MNPI and venture walls, residency, `HumanAuthorityToken` |
| fmine-ledger | 7.7k/39 | FMT-LEDGER-1 batches, FMT-SEG-1 segments, RFC 6962 MMR proofs, leases and fencing, hash-chain verify |
| fmine-object | 1.4k/7 | FMT-CAS-1 chunks, fanout-16 Merkle, root-last publication, reachability GC |
| fmine-sync | 2.7k/12 | want/have manifests, version vectors, `SyncCert`, residency planner, gluing gate |
| fmine-telemetry | 2.2k/5 | Site segment log (phase B) |
| fmine-lab | 2.6k/7 | **Own** virtual-time LabRuntime, DPOR, chaos, CrashPack, capability-mask tests |
| fmine-numerics | 20.6k/201 | Lifted sparse (LDLᵀ, AMD, precond), Cholesky, Brent, e-processes, VOI, CVaR, tropical |
| fmine-geom | 5.9k/54 | Lifted exact predicates, `VdbGrid`, winding |
| fmine-optimize | 18.3k/193 | Hochbaum pseudoflow ultimate pit with checkable certificate |
| fmine-lp | 5.2k/37 | Restarted PDHG (PDLP) on CSR with outward-rounded certified dual bound |
| fmine-flow | 4.7k/15 | Material-flow graph, exact conservation laws (INV-005) |
| fmine-plant | 39.5k/245 | Claim-native plant inventory accounting, exact conservation |
| fmine-calib | 32.2k/302 | Frozen forecast ledger, proper scores, spatial PIT e-process monitors |
| fmine-drill / fmine-qaqc | 13.1k/58, 5.9k/10 | Drillhole ledger records; QA/QC |
| fmine-econ / fmine-capital | 6.0k/21, 28.6k/187 | Price decks, exact-Money NSR and royalties; capital programs |
| fmine-explore / fmine-infer / fmine-materials | 4.3k, 3.4k, 1.0k | Exploration data model; NUTS with own reverse-mode AD; matdb-format corpora |
| fmine-decide | 16.2k/124 | DecisionCards, flip margins, EVSI/VOI, one-pager |
| fmine-metrics / fmine-public / fmine-io | 33.6k, 27.5k, 31.1k | Public assurance metric engine; filing registry; xlsx and HTML extractors with SHA-256 provenance |
| fmine-projection | 0.9k/6 | Projector framework with per-cell high-water marks (no fsqlite yet) |
| fmine-service | 2.0k/5 | `fmined` node composition: AppSpec trees, leases and fencing, Unix socket |
| fmine-cli | 65.8k/124 | `fmine`: FMT-ENV-1 envelope, exit codes, doctor, robot-docs |
| fmine-report / fmine-view | 1.2k, 1.1k | Deterministic plain-Markdown renderer (the franken_markdown fallback); viewer stub |
| fmine-gen / fmine-verify / fmine-derive | 16.0k, 2.3k, 1.6k | Sealed synthetic worlds and scoring harness; std-only offline verifier; golden formulas |
| xtask | 133.6k/1,866 | Layer DAG, LOC budget, lift provenance, capability, stack-lock and INT-AS checks |

### 6.2 §26 Bedrock: authority cells, objects, sync and the runtime

**One authority mechanism (§26.1).** Mining's own facts have exactly one authority:
- an append-only **delta ledger** partitioned into single-writer **authority cells**;
- a **CAS** (4 MiB chunks, fanout-16 Merkle tree per object, **root-last** publication: no root is visible until
  every chunk is verified).

fgdb, fsqlite and frankensearch are **derived projections**: rebuildable, high-water-marked, never consulted as
truth. Rejected hypotheses:
- fgdb as authority: no `Point` index, no valid time, and two engines would make two books;
- fsqlite as authority: `FOR SYSTEM_TIME` works only for `:memory:`, and federation would be last-writer-wins.

**Witnesses** give optimistic concurrency without a database. A batch carries assertions about the state it was
computed against. The cell's narrow combiner checks them at commit against an in-memory index rebuilt from the
log; a failed witness refuses the batch (exit 6) and the caller recomputes.

**Cells (§26.2).** A cell is `(context, scope)` with exactly one writer node. Classes:
- CELL-EVID, evidence;
- CELL-DRILL, typed records, projected to an fsqlite R-tree;
- CELL-BELIEF, CAS roots;
- CELL-TEL, a site segment log; *transitions* go to the ledger, samples stay segment data;
- CELL-PLAN;
- CELL-FLOW, with **conservation checked at commit**: Σin − Σout − Δstock = 0 within the registered tolerance,
  else refusal;
- CELL-RSV;
- CELL-DEC, decision rows schema-compatible with `franken_decision`/`franken_evidence`;
- CELL-POST, FA posting slots;
- CELL-QUAR, quarantined agent and foreign submissions.

The **census rule** gives every context exactly one writer scope; contested edits become *correction requests*
that the owning writer adopts or refuses.

**Leases and fencing (§26.3).**
- INV-CELL-1: one lease-holding writer per cell. A fencing epoch rises and is persisted on every transfer.
- Each batch carries `(cell, epoch, seq, prev_hash)`, and receivers refuse lower epochs.
- Transfer is seal → transfer record (epoch + 1) → anchor → new writer.
- Split brain shows up as an epoch regression and leads to quarantine plus human resolution; nothing merges
  automatically.
- Cross-cell references are `(cell, seq, digest)`. A *gluing checker* refuses to publish a Claim whose reference
  dangles.

**Topology (§26.4).**
- Hybrid per-context cells across `site | regional | enterprise | relay` nodes. Central authority is falsified
  by uplink arithmetic and safety; full site sovereignty is falsified for enterprise-born facts.
- Sync is pull-based over outbound-initiated sessions (IEC 62443 conduit), with version vectors over cells and
  want/have chunk manifests.
- Every applied range is checked against a **`SyncCert`**, an MMR consistency proof that the replica is a prefix.
- CAS chunks travel over QUIC through ATP and RaptorQ. Raw telemetry stays site-sovereign; 1-minute rollups
  replicate.

**Persistence ladder and formats (§26.5).**
- L0: an in-memory reference implementation, used as the semantic oracle.
- L1: append-only segment files, the production rung.
- L2: fsqlite, only if GATE-STORE-01 fails (KILL-4).
- All durable formats are hand-written little-endian in S0, "so formats never depend on a runtime version".
  Readers accept versions N and N−1; migration is a journaled rewrite.
- Format list: FMT-LEDGER-1, -SEG-1, -CAS-1, -TELSEG-1, -BM-1, -ANCHOR-1, -SYNC-1, -POST-1, -CERT-1 (inputs
  closure, code revision, seed, determinism class, output digest), -ENV-1 (the robot NDJSON envelope, the only
  place serde is allowed) and -EXPORT-1.

**Runtime region tree (§26.6).** Capability rows are written `CapSet<SPAWN,TIME,RANDOM,IO,REMOTE>`:

```text
ProcessRegion(fmined, role) └ NodeRegion (rest_for_one)
  ├ AuthorityRegion (rest_for_one): LedgerWriterRegion{cell} <0,1,0,1,0>; ObjectStoreRegion <0,0,0,1,0>
  ├ IngestRegion (one_for_one): TelemetryRegion{source} <0,1,0,1,0>; ImportQuarantineRegion <0,0,0,1,0>
  ├ ComputeRegion (one_for_one): LawRegion <0,0,0,0,0>; EstimationRunRegion <1,0,0,0,0>
  ├ ProjectionRegion <1,0,0,1,0>   ├ SyncRegion: PeerSession <1,1,0,1,1>; Transfer <0,1,0,1,1>
  ├ FinanceBridgeRegion <0,1,0,1,0> ├ EffectRegion <0,1,0,0,0> (prepares, never actuates)
  └ OperationsRegion <1,1,0,1,0> (doctor, repair, CLI, MCP, TUI feed)
```

- Kernels get `Cx<cap::None>`, with times and seeds as **inputs** (INV-010).
- At 0.5.0 a `check-caps` lint banned `open_child_region` outside the runtime crate, because of defect S3(a).

**Budgets, durable obligations, cancellation, supervision, lab (§26.7).**
- **Per-region budgets:** the ledger commit has 250 ms at priority 200; exhaustion refuses the batch, and the
  caller retries with the same batch id. Estimation runs are cancelled, and a partial result is never published.
  A finance post that ends indeterminate is reconciled by idempotency key and never re-posted blindly.
- **Durable obligations,** lifted over asupersync so they survive a crash:
  - OB-SYNC-ACK: a shipped batch is retained until the enterprise acks it;
  - OB-SEAL: staged chunks resolve to a published root or an abort;
  - OB-POST: FA `EntryRef` plus certificate, or a refusal;
  - OB-REVIEW: a human `Reviewed` attestation or a rejection;
  - OB-EFFECT: a human authority token, then reconciled actuals;
  - OB-LAB: an assay received, or the sample declared lost;
  - OB-TARP: a trigger acknowledged and escalated;
  - OB-COMMIT: a permit commitment evidenced, or a miss recorded.
- **Cancellation** for a sync session: stop offering; finish the in-flight chunk and persist a receipt; publish no
  partial root; record a quiescence proof.
- **Supervision:** one Spork `AppSpec` per role, with 5 restarts per 60 s per child. An escalated writer puts the
  node into **read-only degraded mode** (exit 4) and is never silently restarted onto a torn segment.
- **Lab:** `#[lab_test]` suites with virtual time, seeds 0..999 in CI and 10⁴ nightly with DPOR, link-drop chaos,
  a crash at every reserve, commit and publish boundary, the asupersync oracles and FM oracles. The same seed must
  give the same trace digest.

**Telemetry (§26.8).**
- Columnar segments seal every 250 ms. Ingest edges are bounded.
- Under overload, segments seal early and downsampling engages with a **continuity receipt**; data is never
  dropped silently.
- 1-minute rollups replicate upstream.

**Alien-artifact compilation (§26.9).**
- A1, **protocol automata as data** (`registries/automata/*.toml`). CI checks reachability, no dead states, a
  cancel edge from every non-terminal state, and Petri token conservation (reserved = committed + aborted + live).
  Every transition goes through one `step(state, event) → Result<state, Refusal>` table.
- A2, Merkle/MMR **as proofs**, not diff engines.
- A3, M/D/1-with-Kingman queueing budgets, plus a Little's-law audit.

**Proof obligations (§26.10).** PO-BED-1 to PO-BED-10: single writer, prefix consistency, root-last, exactly-once
posting, obligation closure, conservation at commit, queue stability, non-escalation and noninterference,
determinism (same inputs + seed + revision + class ⇒ same certificate digest), and bridge idempotency.

**Failure modes and gates.**
- Failure modes F1 to F12 each have a deterministic fallback. Examples: partition → `stale(age)`; torn segment →
  read-only, then `repair plan`; asupersync pin mismatch → merge blocked (GATE-PIN-06).
- Gates and kills: GATE-STORE-01, -SYNC-01/02, -INGEST-01 and -BM-01; KILL-4 (owned persistence) and KILL-5
  (telemetry rate).

### 6.3 §27 Suite consumption

**Doctrine.** "Consume, never fork".
- Five postures: Consume, Subprocess, Lift, Oracle, Pattern.
- Each foundation needs an `INT-*` admission gate before production use and an `FD-` dependency-ledger row with
  its pin, posture, owner and switch-over rule.
- "No executive deliverable may be blocked by an unconverged sibling."

**frankensim is lift-only (§27.1).** A path or git dependency is refuted for four reasons:
- two asupersync packages would appear (0.6.0 next to the suite's 0.5.0);
- it needs `nightly-2026-07-06` for `generic_const_exprs`;
- `cargo check` exits 101 on 15 targets;
- git deps reach out-of-repo `../../../asupersync` paths.

**Lift waves.**
- Wave 0:
  - `fs-math/det.rs` (deterministic transcendentals; 10⁴-input golden hash);
  - `fs-rand` Philox and Sobol;
  - parts of `fs-evidence`;
  - `fs-ivl` predicates;
  - `fs-sparse` (CSR/COO, supernodal LDLᵀ + AMD, PCG, AMG);
  - `fs-eproc`, `fs-voi`, `fs-robust`, `fs-tropical`;
  - the EnSRF core;
  - `fs-blake3`.
- Wave 1: `VdbGrid` and `winding`.
- Not lifted: `fs-qty`, which needs nightly.
- **Header contract.** Each lifted file opens with
  `//! Provenance: frankensim <path> @ <commit>; licence <id>; Changes: ..; Left out: ..`. `registries/lifts.toml`
  rows carry `{source, commit, sha256_at_lift, target, guard_test}`, and `xtask check-lifts` enforces them.
  GATE-FSIM-DRIFT runs quarterly.
- **GATE-FSIM-RECONV**, the precondition for any Cargo dependency: an exact asupersync rev equal to the suite pin,
  green `cargo check`, a matching toolchain, and a one-package-id closure spike. Only then may `fmine-simbridge`
  exist (for `fs-airflow`, `fs-conduction`, `fs-solid`). KILL-3 makes lift-only permanent.

**FA is a subprocess, never a crate (§27.2).** Posting goes through `fad` plus `fa --json`, with a signed intent
outbox as the fallback. No FA crate appears anywhere in the graph (L-4).

**Numerics (§27.3).** The findings:
- there is no shared array type across fsym, fnp, fp, fsci and fj;
- fsci lacks sparse Cholesky and AMG, its `linprog` is not HiGHS, and `RbfInterpolator` caps at 4,096 points;
- fj's "jit" is interpretation.

Pins, all with asupersync features off:
- fsci `=0.4.0` (11 crates);
- fp git `37bb94101` (no `fp-io`);
- fnp git `d32c4e04` (an `fnp-random` oracle; `fnp-io` for .npy);
- fj git `fa93fb77` (core, lax, ad);
- fsym `9d785d0`, oracle only.

Further rules:
- **ADR-RNG-01:** one production RNG, the lifted Philox4x32-10, keyed `(seed_root, partition, domain, var_group, r,
  brick)`.
- **Hot-path rule:** no `Vec<Vec<f64>>` round trips.
- **Oracles, never production kernels:** fsci `maximum_flow` and fnx `preflow_push` for pitflow; fsci
  `linprog`/`milp` for `fmine-lp`.

**Storage and search are projections only (§27.4).**
- fsqlite `v0.4.12` is the primary projection: R-tree, FTS5, segment catalog.
- fgdb is optional. KILL-2: drop it unless it shows a measured benefit over fsqlite plus in-memory fnx.
- frankensearch facade `0.7.1` with a "no `ort`/`fastembed` in closure" gate, wall-scoped indexes, and fsqlite
  FTS5 as the fallback.
- fnx is pinned at git `9d710b1c` to match fgdb-prism.

**Runtime and surfaces (§27.5).**
- asupersync `0.5.0` (rev `78b64636e`) plus a `[patch.crates-io]` keeping one `Cx`, confined to `fmine-runtime`
  and above.
- The tripod is confined to `fmine-decide`. fastmcp-rust `=0.13.0` (note: crates.io `fastmcp` is an unrelated
  project) is confined to `fmine-mcp`. ftui `=0.9.0` is confined to `fmine-tui`. franken_markdown and frankenmermaid
  are confined to `fmine-report`.
- **Three `Cx` types:** `asupersync::Cx`, `franken_kernel::Cx` and `fs_exec::Cx` are different types. Prose and
  code must say which is meant.
- **Version split:** 0.5 and 0.6 are semver-incompatible, so Cargo links both silently. That is why the
  one-package-id check is a CI gate.

**Patterns imported without code (§27.6).**
- FSS: anchors, the knowledge-state lattice, the cognition/authority/effect split.
- FrankenTextiles: lift headers, budget-overrun discipline.
- fs-scenario: `Violation{code, what, fix}` refusals.
- FA: posture closures and `franken-stack.lock`.
- FA and fgdb: the robot envelope, exit codes, doctor/repair.

### 6.4 §28 Workspace, crate map and budgets
- **Naming.** The prefix is `fmine-`, with binaries `fmine`, `fmined`, `fmine-mcp` and `fmine-tui`, and magic
  `FMNE`. Shorter names collide: `fm-*` is frankenmermaid, `fmd` is franken_markdown, `/usr/bin/fm` exists on
  macOS, and `fmn` is franken_manim. Names were checked on crates.io before adoption.
- **Layers,** downward only: `T → U → V → E → K → S1 → S0`.
  - S0 is std plus lifted code, and holds the durable formats.
  - S1 is runtime and authority, and holds the only I/O outside V.
  - K is pure kernels over `Cx<cap::None>`, `Budget` and `checkpoint`. Inner numeric loops take a
    `FnMut() -> bool` cancel closure.
  - E is engines: SPAWN tiles and seeded RANDOM, with no IO or TIME.
  - V is adapters and projections.
  - U is surfaces, which write only through the verb registry.
  - T is verification; it may reach anything, and nothing depends on it.
  - Where K needs solvers, it defines a `Solve` trait that E implements, so K never depends on E.
- **Crate map.** 59 crates with LOC budgets: 1,182k planned, 1,360k ceiling. 35 crates (★) get a slice in phase A
  (M0–M2); a crate joins the workspace only with its first real slice. Measured sibling velocity is a median of
  about 3,540 LOC per day, so code volume will not bind the schedule; data gates, reviewers and site access will.
- **Overrun protocol (§28.4).**
  - `registries/loc_budget.toml` holds planned and ceiling (1.15×) figures per crate.
  - `fmine doctor` warns at 80% of planned. A `BUDGET-AMEND` record is needed at 100%. At the ceiling, CI blocks
    merges to the crate.
  - `xtask check-scope` maps module families to each crate's `CONTRACT.md` charter, so no domain is smuggled in.
- **Rules (§28.5).**
  - L-1: direction; acyclic same-layer edges declared in `registries/workspace_topology.toml`.
  - L-2: formats in S0.
  - L-3: capabilities.
  - L-4: foundation confinement, one crate per foundation.
  - L-5: banned dependencies, enforced by `check-deps` (deny.toml plus `cargo tree` inversion):
    - tokio, hyper, reqwest, axum;
    - rusqlite, sqlx;
    - arrow, parquet, polars;
    - petgraph;
    - chrono and time as direct dependencies (a per-foundation allow-list covers the transitive paths);
    - ort, fastembed;
    - tantivy, except in the oracle lane;
    - C solver features such as HiGHS.
  - L-5 also requires **one package id** for `asupersync`, `fgdb-types` and `fnx-classes`.
  - L-6: no bare `f64` for physical or monetary quantities in public K/E signatures.
  - L-7: lift provenance.
- **Repo layout.** `franken-stack.lock`, `registries/` ("registries are data, not code"), `xtask/`, `fixtures/`
  (CAS-addressed, under a byte budget), `docs/{adr,delivery,robot-docs}`, `planning/`, and `.beads/` (the work
  graph).

### 6.5 The lock discipline as implemented
- **`franken-stack.lock`** (schema 1, updated 2026-10-31) has 16 `[[foundation]]` rows. Each row carries `id`
  (`FD-*-00`, kept equal to plan Appendix F by `xtask check-stack-lock`), `name`, `posture` (consume, lift,
  subprocess, oracle, oracle_and_io), `pin` (`=x.y.z` or `git:<rev>`), `git_rev`, `confined_to` (the crate list),
  `admission_gate` and `fallback`. Examples:
  - FD-AS-00: asupersync `=0.5.0` @ `78b64636e`, confined to 8 crates.
  - FD-FSIM-00: a lift at `20463525d977…`.
  - FD-FA-00: a subprocess @ `41363acb`.
  - FD-FSQL-00: `=0.4.12`, projection only.
  - FD-FMD-00: pin `OPEN` until first use.
- **`xtask/src/int_as.rs`** (INT-AS-001a) runs pure checks over `cargo tree` text, the root manifest and the stack
  lock:
  - (A) one package id for `asupersync`, `fgdb-types` and `fnx-classes`;
  - (B) no `tokio`, `async-std`, `smol`, `async-executor`, `futures-executor` or `actix-rt`, and no detached
    workers or ambient timers in mining's own code;
  - (C) asupersync arrives only through the `[patch]` at the lock's rev.
  - Today it reports "NOT_APPLICABLE (asupersync absent from Cargo.lock)".
- **Reality gap** (FACT, also refining R4 §2.7): "asupersync named everywhere, linked nowhere". The region tree
  is compile-time types only (`fmine-runtime/src/region.rs`). `fmine-lab` is a std-only DES with Philox and a
  `WallClock` trait. Nothing in the mining graph proves that the §26.6 design works on asupersync. Refining's
  recommendation, which I share: make "the first asupersync-linked crate compiles with exactly one package id" a
  month-1 gate.

---

## 7. frankensim: how it pins siblings (/Users/jemanuel/projects/frankensim)
- **`constellation.lock`** (JSON, schema `frankensim-constellation-lock-v2`, `lock_hash 25a19cff1f79eb84`).
  - Each entry is `{lib, version, git_head, remote, path}`. The hash covers only `(lib, version, git_head)`
    because "paths are per-machine".
  - Seven siblings are pinned: asupersync 0.5.0 @ `7a0f2f55` (2026-09-16), fnx 0.2.0, fnp 0.2.0, fp 0.2.0,
    fsci 0.4.0, fsqlite `unversioned-workspace` and frankentorch 0.1.0.
  - The lock is stale against the checkouts. The path deps now resolve fsci 0.5.1, fnp 0.6.0, fnx 0.4.1 and
    asupersync 0.7.0.
- **Mechanics.**
  - Path dependencies to sibling working trees, e.g. `crates/fs-ledger/Cargo.toml`:
    `fsqlite = { path = "../../../frankensqlite/crates/fsqlite", features = ["async-api"] }`;
    `fs-ad` has an optional `torch-bridge` to frankentorch.
  - `[patch.crates-io] asupersync = { path = "../asupersync" }`, so "a missing sibling is a resolution error
    rather than a silent second runtime".
  - Its `Cargo.lock` still holds **two** asupersync packages, 0.7.0 (path) and 0.6.2 (registry, through
    fsqlite 0.5.1). A `[patch]` only replaces a semver-compatible version.
- **Governance (`xtask`).**
  - `check-constellation`: strict byte-identity to the lock.
  - `constellation_drift`: names which sibling moved and whether it is a fast-forward (the lock is stale) or a
    divergence (an incident). On 2026-07-29, all seven were 25 to 611 commits ahead. Never move a shared checkout
    back.
  - `constellation_admission`: a std-only policy state machine.
  - `constellation_cleanliness`: catches gitlinks and excludes hiding source.
  - `constellation_assessment`: a trust cone derived from real manifests, "preventing the rendered assessment from
    laundering the plan's intended integrations into claims about code that actually exists".
  - `bootstrap-constellation`: clones the pinned siblings.
- **Plan §12 contracts** (`COMPREHENSIVE_PLAN_FOR_FRANKENSIM.md:586-600`). These state what FrankenSim demands and
  returns:
  - asupersync: sub-ms cancel at tile granularity; no claim covering FrankenSim's TilePool or arena protocols;
  - FrankenSQLite: WAL crash safety under append-heavy logging; multi-GiB blobs;
  - FrankenNumpy: zero-copy strided views;
  - FrankenTorch: the tape as the reverse-mode backend; upstream adjoint-solve ops;
  - FrankenScipy: the conformance oracle that FrankenSim must match and beat;
  - FrankenPandas: frames over ledger tables;
  - FrankenNetworkx: graph algorithms; FrankenSim contributes tropical kernels.

  "The lock hash is part of every op's Five Explicits" (units, seeds, budgets, versions, capabilities).
- **Other sibling lock styles:**
  - franken_robotics `franken-stack.lock` (`frob.stack-lock/1`, TOML, 18 foundations). It adds `path`,
    `toolchain`, `features`, `build_env`, `receipt` (a hash), `first_needed` and `critical_path`, and pins
    asupersync `=0.7.0` @ `d07d888`, frankensim consume-path @ `08e9195`, and fsqlite `=0.5.1` @ `8a4b4a5`.
  - franken_lean `SUITE.lock` (`fln-suite-lock/1`).
  - frankengit `constellation.lock`.

---

## 8. What Bedrock means for a pipeline company (INFERENCE)

Mining's authority, obligation and posture machinery transfers almost directly. The domain mapping:

| Mining | Pipeline analogue |
|---|---|
| CELL-FLOW conservation at commit | **Measurement and gas-balance cell** per pipeline system and period: receipts − deliveries − fuel − LAUF − Δlinepack = 0 within the registered tolerance, else refusal with a reconciliation case. Liquids: receipts − deliveries − Δlinefill − Δtank − loss allowance. "Refuse, never plug." |
| CELL-TEL segment log; transitions are facts | SCADA historian segments (pressures, flows, temperatures, compressor and pump states). *Transitions* are ledger facts: valve state change, unit start or trip, alarm raised or acked, ESD. |
| CELL-PLAN | **Nomination and scheduling cell** per system and gas day, on NAESB cycles (Timely, Evening, ID1-3). Liquids batch schedules per cycle. |
| CELL-DRILL typed records + R-tree | **Integrity cell**: ILI runs, anomalies, dig results, CP surveys, class-location and HCA polygons (fsqlite R-tree projection). |
| CELL-RSV register + attestation | **Tariff and rate register** (FERC eTariff sheets, index multipliers, negotiated rates) with attested effective dates; PHMSA filings. |
| CELL-DEC / CELL-POST | Decision ledger (`franken_decision`-compatible rows); FA postings by subprocess (FA is on 0.5.0). |
| CELL-QUAR | Agent-authored submissions, shipper uploads, foreign imports pending adoption. |
| Leases + fencing | One writer per control-room console or commercial desk cell; it handles agent handoff between shifts. |
| OB-* durable obligations | OB-NOM (nomination confirmed or rejected by its cycle deadline), OB-TICKET (meter ticket proven or disputed), OB-ALARM (acknowledged and escalated per control-room-management rules), OB-EFFECT (valve or compressor command prepared → authority → actuals reconciled), OB-DIG (anomaly remediated by its regulatory clock), OB-FILING (FERC/PHMSA filing due), OB-POST |
| EffectRegion "prepares, never actuates" | In the gym the agent's effects actuate only the *simulated* plant. A live-mode boundary stays human-gated (franken_alignment effect gates, FSS prepare → verify). |
| Root-last CAS | Scenario packs, sealed truth worlds, episode logs and ILI datasets. |

---

## 9. Gym precedents and the refining boundary

**The suite gym contract** (refining R4 §6, written 2026-11-27, `franken_oil_refining/planning/research/R4_runtime_suite_and_siblings.md:605-694`).
No repo implements a gym. The lineages:
- robotics `VecEnv::{reset(mask, seeds, cx), step(actions, cx), snapshot, restore}`, with rules E-1 to E-9:
  - explicit reset;
  - the final observation is preserved;
  - terminated ≠ truncated;
  - actions are checked before any mutation;
  - per-world seeds;
  - observation access classes `actor` / `critic-only` / `evaluation-only`.
  It adds "requirements decide acceptance; reward terms train", blinded qualification with α-spending, and
  exploitation detectors (halved time step, tolerance ÷10, energy audit).
- chemistry: campaign → study → protocol run, with RL demoted to an annex and INV-GYM-01 "a verdict never reads a
  reward".
- FSS `QL-AGENT-001`: calibration, unsafe or duplicate effects, idempotency under lost ACKs, noninterference.
- mining `fmine-gen`: `SealedTruth<T>` with a sha256 truth commitment, `SealKey::mint`, `ScoringHarness` and
  `ScoreCard`. Note that its seal key is deterministic from the seed root, so a leaderboard must hold the seed
  root server-side.

Refining's assembled contract has two levels. A **scenario episode** runs on a deterministic DES clock with E-1
to E-9 step semantics. A **campaign** carries α budgets, sealed confirmation scenarios and prediction seals. It
also specifies:
- typed observations with knowledge state;
- two-phase action permits;
- scorecard columns rather than one scalar;
- null-arm baselines;
- a "Shadow" hidden-truth world whose model forms differ from the agent's;
- a content-addressed leaderboard;
- a kill gate: RL must beat an LP/MILP plus scripted baseline.

A pipeline company has abundant carried state (linepack, tank and linefill positions, contracts, cash, integrity
backlog), so, like refining, it needs **both** a stepping core and the campaign machinery. Refining also proposes
a shared Cx-free `franken-gym-contract` schema crate. franken_pipelines is a natural co-owner.

**Refining's proposed runtime posture (R4 §2.8),** adaptable verbatim:
- an `EpisodeRegion{episode_id}` with `cost_quota` = simulated ticks (the fairness budget, identical on every
  host), and a wall deadline used only as a safety envelope;
- `PlantStepRegion <1,0,0,0,0>`, running Cx-free kernels through a `Checkpoint` trait with `scoped_cpu` tiles;
- `AgentSessionRegion` with two-phase action permits;
- `ScoringRegion <0,0,0,0,0>`, the only holder of the `SealKey`;
- `SolverRegion`: on cancel, masked finalize yields (incumbent, bound, certificate);
- separate processes for MCP (fastmcp is on 0.6.2), FA (0.5.0) and any frankensim worker.

**Pipelines/refining boundary (R4 §9.3).** The split is on custody and contract:
- refining owns its fence-line assets, captive lines and the **shipper** role (nominating party, owner of
  commodity and linefill in transit);
- franken_pipelines owns the **carrier** side: common-carrier and dedicated lines, carrier terminals and tank
  farms, tariffs and indexing, the scheduling cycle, batching, transmix and the quality bank;
- franken_railroads owns rail.

Exchange records live in a versioned schema registry, not a code dependency:
- `Nomination{shipper, grade, origin, dest, cycle, volume_bbl, window}` → `Allocation{accepted_bbl, prorated_pct,
  reason}`;
- `CustodyTicket{meter, temp_corrected_vol, API, S, CoA_ref, knowledge_state}`;
- `LinefillPosition{segment, owner, bbl, valuation_basis}`;
- `TariffRef{carrier, FERC_no, rate, effective, index_multiplier}`, plus MVC deficiency events;
- `ThroughputAgreement` and `BerthSlot`;
- an identifier crosswalk covering EIA, EPA FRS, SEC, PHMSA OPID, FERC tariff numbers and SPLC.

In each sibling's gym the other side is a **stochastic exogenous service** drawn from sealed scenario
parameters. Gas-side analogues (LDC, power plant and LNG feedgas shippers; NAESB cycles; imbalances) are not
covered by refining, so franken_pipelines would define them.

---

## 10. Sibling industry projects: franken_chemistry and franken_oil_refining

Full file and heading listings are in `parts/D_repos_set2.md` §2. Neither directory is a git repo, and neither
contains Rust.

**franken_chemistry** (/Users/jemanuel/projects/franken_chemistry): a virtual **polymer and materials-design**
system and gym. Its flagships are a cooling viscoelastic PU foam and a soft-touch coating; it is not a cracker or
petrochemical-plant simulator.

Files:
- `MODES_OF_REASONING_REPORT_AND_ANALYSIS_OF_PROJECT.md`, `MOR_CASE.md` and `MOR_CLAIMS.jsonl` (152 claims);
- `planning/PLAN_SPINE.md`: the binding brief, with Parts 0–IX, the codenames Alembic, Assayer, Stockroom,
  Ladder, Patina, Bench, Airlock, Titration and Hood, and ADR-015 to ADR-019;
- `planning/idea_wizard/IDEA_WIZARD_30_5_15.md`;
- Brenner analyses: B1 Substrate and consumption, B2 Scale ladder, **B3 Gym**, B4 Representation and durability,
  B5 Wedge/data/pre-mortem, B6 Verification gauntlet, B7 Prior art; R1 Unified crate map and schema;
- cross-examinations X1 to X5 and adjudications ADJ;
- distillations (by_agy, by_cc, by_cod, disagreement_register, meta_synthesis);
- intake; and a `.mor/` run.

It defines **no** pipeline interface: no ethane or NGL feedstock, custody, terminal or tariff concepts. Keyword
hits are incidental (B4:92 "polymer feedstock ID"). What is valuable to franken_pipelines:
- the B3 gym doctrine;
- "one asupersync package id (0.7.0)";
- RULE 1.1, a machine envelope of ≤16 GiB, ≤8 cores and ≤1 h per run;
- the claim classes (`Verified` / `Estimated` / `Validated(regime)` or a typed refusal);
- the single-Cx-owner rule INV-SUB-04 (R1:138).

**franken_oil_refining** (/Users/jemanuel/projects/franken_oil_refining):
- `deep_research_prompt.md`: §1–§26, from industry boundaries through crude quality, procurement, logistics,
  regulation, FERC/EIA data and AI.
- `deep-research-result-chatgpt.md`.
- `planning/research/`:
  - **R1** FrankenSim and matdb survey: `fs-thermochem` has a Peng–Robinson flash and NASA-9 data, but no
    petroleum characterisation or pseudo-components;
  - **R2** franken_mining digest, mapping each mining subsystem to a refining analogue. Bedrock maps "Full" onto
    "Site, terminal, pipeline and HQ nodes" (R2:1252), and Crucible custody onto "custody transfer and meter
    proving" (R2:1263);
  - **R3** accounting fit. FA cannot sit in a gym inner loop (cold posts are O(book)), so the pattern is a
    subprocess plus an in-process shadow ledger. The FORL subledger has a `custody_state` of in-tank, in-transit
    or linefill, NSV at 60°F per API MPMS 11.1, and pipeline statements and meter tickets as evidence kinds;
  - **R4** runtime, suite and siblings, used heavily above;
  - **R6** refining methods state of the art: crude characterization, thermo, separation, conversion kinetics,
    planning and scheduling, dynamics and control, reliability, data reconciliation, emissions.

Refining names nearly every pipeline seam:
- nominations, apportionment and proration;
- linefill and transmix;
- interface material;
- title-transfer points;
- 18 CFR 341 indexing at PPI-FG − 0.55% from 2026-07-01;
- FERC Form 6 page 700;
- PHMSA NPMS and OPIDs;
- a `transport_connection` crosswalk.

None of its documents names franken_pipelines yet, except R4 §9, which proposes the boundary above.

---

## 11. Implications for franken_pipelines (INFERENCE, ranked)

1. **Runtime pin.**
   - Adopt asupersync `=0.7.0` at an exact rev, with `[patch.crates-io]` and a CI gate (mining's `int_as.rs`
     pattern) that fails unless `cargo metadata` shows **one** package id each for `asupersync`, `fsqlite` and
     `fnx-classes`.
   - Write a `franken-stack.lock` in the mining/robotics TOML shape: posture, pin, rev, toolchain, confined_to,
     gate, fallback, receipt.
   - Toolchain `nightly-2026-08-31`.
   - Make "first asupersync-linked crate compiles" a week-1 gate, not a plan claim.
2. **Main graph (0.7.0 universe):**
   - fsqlite at a HEAD git rev, as the projection store. Open it through `ConnectionEnv`.
   - fsci, features off (the hydraulics, ODE, root and least-squares backbone).
   - fnx (integer min-cost flow and min cut). Sort the HashMap output.
   - fnp RNG as an oracle only.
   - fp time-series crates without `fp-io`.
   - ftui 0.11 for the control-room TUI.
   - ft only if surrogates or RL policies are in scope.
3. **Outside the graph.**
   - Run as subprocesses: FA (0.5.0), the fastmcp MCP server (0.6.2), frankensearch (0.6.2, or fall back to
     fsqlite FTS5), franken_ocr, franken_nlp and franken_lean.
   - Use only as patterns: fgdb (skip it, per KILL-2), franken_engine, franken_alignment, FSS, frankengit.
4. **Lift, don't link, frankensim.** Wave 0 as mining did: `det.rs` transcendentals or `fmn-dmath`, Philox,
   `fs-sparse` (LDLᵀ, AMG, PCG), BLAKE3, e-processes and VOI. Each lift gets a provenance header, a
   `lifts.toml` row and a golden test. frankensim's `fs-thermochem`, `fs-lbm` and `fs-thermal` may matter for
   compressor-station thermal and fluid work. Consume them only after a RECONV-style gate, or through a worker
   process (the robotics airlock).
5. **Two clocks.** A Cx-free, integer-tick DES clock with Philox streams is the episode and leaderboard
   determinism authority. asupersync's LabRuntime tests the daemon, protocols and concurrency (seeds 0..999 in
   CI, DPOR, crash at every reserve, commit and publish boundary, only the 12 fed oracles count). Mining's region
   tree and capability rows give the shape, re-based on 0.7.0, where `ChildRegion<Caps>` closes the escalation
   bug.
6. **Build list,** because no sibling provides these:
   - a transient gas-network solver: method of lines with fsci BDF or Radau and sparse Jacobians, or an owned
     implicit scheme;
   - steady-state network Newton (nodal mass balance with Weymouth, Panhandle or Colebrook-White friction);
   - gas properties (AGA-8/GERG-2008, Z-factor), not found in any sibling;
   - liquids batch tracking (interfaces, transmix, DRA);
   - compressor and pump maps;
   - linepack accounting;
   - a sparse LP/MILP or PDLP (lift `fmine-lp`) for capacity allocation and scheduling at scale;
   - generalized flow with gains (fuel) and multi-commodity batches;
   - a QP for MPC-style setpoint control, if wanted.
7. **Authority model.** Use mining's Bedrock (§8 mapping): a delta ledger with single-writer cells and witnesses,
   CAS for scenario packs and episode logs, conservation at commit, durable OB-* obligations, protocol automata
   as TOML with Petri token conservation, and FMT-* formats in std-only S0.
8. **Gym.** Co-design with refining's §6.6 contract and its `franken-gym-contract` proposal:
   - a hidden "Shadow Pipeline" truth world (nonlinear hydraulics, meter drift, leaks, outages) under the agent's
     simplified models;
   - sealed seeds held server-side;
   - scorecard columns covering safety-envelope breaches, curtailment, imbalance penalties, tariff revenue, opex
     and integrity backlog;
   - null-arm baselines (rule-of-thumb dispatch, last month's schedule).
9. **Own the carrier-side schemas** (`Nomination`, `Allocation`, `CustodyTicket`, `LinefillPosition`,
   `TariffRef`, plus gas-day and NAESB, imbalance and OBA records), so that refining, railroads and future LNG or
   petrochem siblings consume them.
10. **Naming.** Avoid the taken prefixes: `fm-`, `fmd`, `fmn`, `fs-`, `fsci`, `fnx`, `fnp`, `fp-`, `ft-`, `fj-`,
    `fgdb`, `fgit`, `ffs`, `fr-`, `fo-`, `fa`/`fa-`, `fln`, `fss`, `fdis`, `fdop`, `fdgr`, `fmine`, `frob`,
    `fchem`, and `frefine` (proposed). A candidate such as `fpipe-` must be checked on crates.io before adoption,
    as mining did.
11. **License.** Settle the OpenAI/Anthropic rider question (it covers an "evaluation harness") before
    distributing the gym or its artifacts. Record it as a RISK row, as mining's RISK-17 does.
