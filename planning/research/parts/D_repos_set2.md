## Supporting suite projects (set 2: sensing, robotics, agents, infra, sibling industries)

Method: read-only survey on 2026-11-27. LOC = `.rs` lines excluding `target/` (and, where noted, excluding agent
worktree copies or vendored trees). Test counts = `grep -c '#[test]'` (rough; excludes property/e2e harnesses).
Commit counts from `git rev-list --count HEAD`. No cargo was run, so nothing here proves anything builds.

**Two name traps up front.** `franken_distributor` is a wholesale-distribution business platform (an
operating, diligence and M&A system), not a distributed-simulation runner. `FrankenCA` is a WebGL cellular-automata
demo ("Smeared Life"), not a certificate authority. Neither gives pipelines distributed runs or PKI.

**asupersync version spread across this set:** =0.5.0 (FSS, crates.io); 0.6.2 (doppler, agent_detection, lean
path, firmware git rev `7ea11dd`); 0.7.0 (robotics via `[patch]` path + stack lock). None at all: drone_geometry,
alignment, trends, overlap, distributor, ultrasearch (tokio), FrankenCA (JS). The README badges for alignment and
trends claim asupersync, but neither repo's Cargo.lock contains it.

### franken_surveillance_system (`fss-*`, 27 crates) — /Users/jemanuel/projects/franken_surveillance_system
- **Purpose:** a pure-Rust, local-first, "evidence-native" sensor fabric for owner-authorized cameras and manually
  piloted capture drones. It covers RTSP/MJPEG capture, native JPEG/H.264/H.265 decode, a YOLOX-Nano detector,
  tracking, event candidates, a crash-safe ledger and a 3D twin (README.md:1-40).
- **Key crates/APIs:** `fss-codec-h264/h265`, `fss-container`, `fss-fusion`, `fss-geometry`, `fss-twin`,
  `fss-graph-algorithms` (cross-camera association, blind-spot cuts), `fss-ledger`, `fss-projection-store`,
  `fss-daemon`, and `fss-cli` with 14 MCP agent operations. Its concepts: an `EvidenceDeltaBatch` version universe,
  `SituationCapsule` agent context, and effects that run prepare -> revalidate -> commit -> observe -> verify.
- **asupersync / sibling deps:** `asupersync = "=0.5.0"` (crates.io, default-features off) in fss-cli,
  fss-reference, fss-daemon, fss-runtime and fss-ipc. The lock has `franken-decision/evidence/kernel`, which
  asupersync pulls in. Cargo.toml metadata sets `sole_async_runtime = "asupersync"`. It inherits patterns from
  frankensqlite, frankenfs, frankensearch, frankengraphdb, franken_networkx, frankentorch and fastmcp_rust
  (architecture/franken_imports.json).
- **Maturity:** v0.0.1; 5,838 commits; last commit 2026-11-27. About 2.18M LOC in `crates/` (the raw 17.6M
  includes 28k `.ntm/` worktree copies); about 16.9k tests. Self-labelled an "unqualified reference
  implementation". IMPLEMENTATION_STATUS.md says the newest regressions are unexecuted, because of disk exhaustion.
- **Pipeline-sim relevance:** medium-high, as patterns and possibly code. Uses:
  - right-of-way and station camera feeds: detection and tracking of encroachment (excavators, vehicles), with
    event-level metrics (AUPRC, recall at a false-alert budget, time-to-detect, abstention);
  - a calibrated twin and coverage model for station security;
  - prepare -> verify effect receipts as the model for SCADA command acknowledgement.
  It has no methane, thermal or OGI imaging.
- **Cautions:** its asupersync =0.5.0 pin conflicts with the suite's move to 0.7.0, so depending on it directly
  would mean two runtimes. The dependency constitution forbids tokio, ONNX and FFmpeg. README.md:726 explicitly
  excludes autonomous drone flight. The codebase is enormous and churns daily.

### franken_doppler_finder (`franken_doppler_finder` / bin `fdop`, plus `fdop-types/core/http/data/geo`) — /Users/jemanuel/projects/franken_doppler_finder
- **Purpose:** locates where an audio recording was made. It fits Doppler curves of propeller aircraft in the
  spectrogram and matches them against archived ADS-B tracks (adsb.lol), using weather and terrain. Output is a
  lat/lon, a radius and a ZIP code (README.md:15-20).
- **Key crates/APIs:** `fdop locate|selftest|doctor`; `src/pipeline.rs`, `ledger.rs` (a fsqlite run ledger);
  `fdop-geo`; `fdop-http` (asupersync HTTP/1.1 client over rustls).
- **asupersync / sibling deps:** asupersync 0.6.2 (crates.io, `tls-webpki-roots`); frankenscipy `fsci-fft/opt/
  spatial/stats` 0.4.0; frankenpandas 0.6.0; fsqlite 0.4.13. It also uses rayon, and needs ffmpeg for selftest.
- **Maturity:** v0.1.0; 452 commits; last commit 2026-11-27. About 93k LOC and about 921 tests. Status is
  "alpha, 1 real case validated". It has been wrong at medium grade on field recordings (README "Honest status").
- **Pipeline-sim relevance:** low-medium. The concrete hook is aerial patrol: pipeline right-of-way patrol is
  often flown in light fixed-wing aircraft, and ADS-B archive ingestion plus track-geometry matching could
  synthesize or audit patrol-flight coverage of a route. The STFT and tone-fit code is a weak analogue for
  acoustic leak signatures.
- **Cautions:** rayon parallelism and live HTTP fetches are not deterministic; fixtures would have to be captured.
  Its 0.6.2 asupersync differs from 0.7.0. Accuracy is not calibrated.

### franken_drone_geometry_reconstruction (`fdgr-*`, 30 workspace members, 33 crate dirs) — /Users/jemanuel/projects/franken_drone_geometry_reconstruction
- **Purpose:** an agent-native, evidence-grade substrate that turns manually flown drone video (DJI Flip) into
  metrically honest digital twins. Its 10-level evidence universe runs from L0 fenced effects to L9 campaigns
  (README.md:1-60).
- **Key crates/APIs:** `fdgr-media-custody`, `fdgr-media-timeline`, `fdgr-clock` (affine clock fitting),
  `fdgr-calibration`, `fdgr-scale` (scale witnesses: relative, estimated, witnessed, surveyed),
  `fdgr-correspondence`, `fdgr-epipolar`, `fdgr-relative-pose`, `fdgr-pose-graph`, `fdgr-bundle-problem`,
  `fdgr-reprojection`.
- **asupersync / sibling deps:** none. The Cargo.lock holds only the 30 own packages: zero external crates and no
  asupersync. It is a "closed dependency universe" (DEPENDENCY_POLICY.md).
- **Maturity:** v0.0.1; 326 commits; last commit 2026-10-26 (stale for a month). About 27k LOC and about 123
  tests. It does **not** yet do joint bundle adjustment, metric pose, sparse or dense reconstruction, live DJI
  acquisition or semantics (README.md:7).
- **Pipeline-sim relevance:** medium as design, low as capability. It suggests:
  - drone right-of-way and facility surveys with explicit scale authority ("estimated scale is not permission to
    emit meters"), applicable to depth-of-cover, encroachment distances and ROW-width claims;
  - a media custody chain for inspection evidence.
- **Cautions:** it produces no geometry today, its authority is manual flight only, and it has had no recent
  activity.

### franken_robotics (`frob-core/cert/chronicle/cli/conformance/fsim/kernels/kir/lie/verbs` + `xtask`) — /Users/jemanuel/projects/franken_robotics
- **Purpose:** a robot proving ground, design studio and mission-query engine for AI agents. It plans legged,
  wheeled and tracked robots in generated worlds, with GPU batched physics and a FrankenSim CPU referee
  (README.md:15-30).
- **Key crates/APIs:**
  - `frob-fsim`, an airlock that takes FrankenSim by path;
  - `frob-lie`, SO(3)/SE(3) over `fs-ga`;
  - `frob-cert` / `frob-verify`, an independent certificate auditor;
  - `frob-conformance`, with `frob-e2e` and `frob-tenfold`.
  The planned Cortex is a `VecEnv` with on-device PPO; Arena holds tasks, requirements and blinded qualification;
  policies are compared with anytime-valid paired-episode tests.
- **asupersync / sibling deps:** `[patch.crates-io] asupersync = { path = "../asupersync" }`, resolving to 0.7.0
  in the lock. `franken-stack.lock` (schema `frob.stack-lock/1`) pins:
  - consumed: frankensim @`08e9195` (consume-path), asupersync =0.7.0 @`d07d888`, frankensqlite =0.5.1
    @`8a4b4a5`;
  - also listed with their postures: frankentorch, franken_numpy, frankenscipy, frankensympy, franken_lean
    (subprocess), fastmcp_rust, frankentui, franken_threed, fdgr, franken_firmware and FSS.
  Crates path-depend on about 60 `../../../frankensim/crates/fs-*` crates, among them `fs-thermal`, `fs-lbm`,
  `fs-control`, `fs-regime`, `fs-uq`, `fs-voi`, `fs-ledger` and `fs-time`.
- **Maturity:** v0.0.1; 440 commits; last commit 2026-11-27. About 224k LOC and about 1,510 tests. It is building
  M0: "No robot has been simulated yet." The plan has 36,990 lines and 3,658 beads, 6 of them closed as of
  2026-11-25.
- **Pipeline-sim relevance:** medium for architecture, low for domain:
  - its stack-lock format and FrankenSim airlock are the closest precedent for how franken_pipelines should
    consume FrankenSim (hydraulics/thermal via `fs-*`);
  - its gym and qualification doctrine (paired episodes, anytime-valid tests, blinded qualification) transfers.
  No in-pipe (ILI pig) or crawler robots are designed.
- **Cautions:** path deps on a sibling working tree, a pre-M0 state, and plan scale far ahead of code.

### franken_firmware (`franken-hal/platform/dsp/clock/stream/session/control/update/journal/speaker/...`, 18 crates) — /Users/jemanuel/projects/franken_firmware
- **Purpose:** replacement firmware for owned Sonos speakers on big-endian MIPS and PowerPC: a static-musl Rust
  userspace on the stock kernel (README.md:1-40).
- **Key crates/APIs:**
  - `franken-update`: signed staged artifacts with anti-rollback;
  - `franken-clock`: group clock and synchronized join;
  - `franken-stream`: authenticated framing, FEC and jitter handling;
  - `franken-journal` and `franken-atomic`: persistent state custody;
  - `franken-board-profile`.
- **asupersync / sibling deps:** asupersync git rev `7ea11dd` (0.6.2) with `slim-runtime-profile`, used only in
  `franken-speaker`. It has been probed under QEMU at 32/64 MiB on both ISAs (README "What is proven").
- **Maturity:** v0.1.0; 452 commits; last commit 2026-11-15. About 290k LOC in `crates/` (901k including
  `.local-real/` captures and `build/`) and about 3.2k tests. Research/pre-alpha, with 18 of 102 beads closed.
- **Pipeline-sim relevance:** low-medium, as patterns for field devices:
  - RTU and flow-computer firmware update campaigns (signed, staged, reversible activation with rollback triggers);
  - bounded asupersync on tiny devices;
  - time synchronization across devices, which matters for SCADA timestamp alignment.
  It has no Modbus, DNP3 or PLC code.
- **Cautions:** audio-domain code, a different asupersync pin, and nothing qualified on real hardware.

### franken_trends (`franken-trends-core`, `franken-trends-cli`) — /Users/jemanuel/projects/franken_trends
- **Purpose:** a pure-Rust Google Trends client, ported from pytrends. It supports interest over time, regions
  down to DMA and subdivision, and session snapshots (README.md).
- **Key crates/APIs:** `TrendsClient`, `TrendsRequest::builder`, `Timeframe`, `WidgetBindingReceipt`,
  `SessionSnapshot`.
- **asupersync / sibling deps:** none. It uses ureq and rustls; the workspace description says "Asupersync
  substrate", but the lock has no asupersync.
- **Maturity:** v0.1.0; 25 commits; last commit 2026-11-26. About 10k LOC and about 92 tests.
- **Pipeline-sim relevance:** low. Regional search interest could feed exogenous demand or sentiment signals:
  propane and heating demand proxies, or "gas smell" and odor-complaint proxies by DMA for public-awareness
  scenarios.
- **Cautions:** an undocumented upstream with network nondeterminism, so it is only usable as captured fixtures.
  Exported session files are credential material.

### franken_alignment (`fa-reference`, `fa-journal`, `xtask`) — /Users/jemanuel/projects/franken_alignment
- **Purpose:** evidence-carrying control for powerful, untrusted agents. Its components:
  - an external, one-directional helper "congress" with salted commit-reveal;
  - an effect gate with conserved rights (held + available + spent == total);
  - epistemic MVCC judgments with read witnesses;
  - `DecisionClosure`, which serves as permit, incident record, counterfactual baseline and regression test;
  - a graduated autonomy ledger, an Andon budget, and a typed consequence chain from Continue to SuspendRun.
  The design is a 9-layer tower, L0 identity to L8 governance (README.md:719-990).
- **Key crates/APIs:** `fa_reference::{Effect, Graph, Judgment, ReadWitness, Rights, Snapshot}`, with modules
  `perimeter`, `standing_oversight`, `situation_rehearsal`, `trace_independence` and `governance_assurance`. The
  planned CLI verbs are `fa situation|why-held|next|propose|explain|handoff`.
- **asupersync / sibling deps:** none in practice. The Cargo.lock has 3 packages and zero external deps, despite
  the "runtime: asupersync" badge.
- **Maturity:** v0.2.0; 1,268 commits; last commit 2026-11-27. About 950k LOC (2,627 files in `fa-reference`
  alone) and about 9.5k tests. The README is written in target-state present tense: "Only `fa-reference` and
  `xtask` exist today" (README.md:933). Many recent features are marked "remote execution qualification pending".
- **Pipeline-sim relevance:** high, for gym evaluation and alignment of AI operators:
  - effect gates and one-shot permits for valve, compressor and ESD commands;
  - an autonomy grade per effect family (scheduling versus control-room versus capex);
  - an Andon budget and helper congress as an independent "second operator" or monitor;
  - counterfactual branches with zero production authority as the gym/live separation;
  - control receipts for audit (and as an analogue for PHMSA control-room-management records).
- **Cautions:** it is a logic oracle, not a runtime, and there is little runtime code to consume. The huge
  monolithic reference crate is plausibly heavy to compile. Its vocabulary is dense; adopt the concepts and do
  not link the crate.

### franken_agent_detection (`franken-agent-detection` 0.4.1, on crates.io) — /Users/jemanuel/projects/franken_agent_detection
- **Purpose:** detects installed local coding agents (Claude Code, Codex, Gemini, Cline, OpenCode, Kiro and
  others) and reads their session histories, read-only, into one normalized conversation model. It is the
  parsing layer under `cass` (README.md).
- **Key crates/APIs:** `detect_installed_agents`, `AgentDetectOptions`, `InstalledAgentDetectionReport`, and
  feature-gated `connectors::*`.
- **asupersync / sibling deps:** optional asupersync 0.6.2 and fsqlite 0.5.1 (`frankensqlite`), used only to
  drive fsqlite futures in the SQLite connectors. The default build has no runtime.
- **Maturity:** v0.4.1, published; 447 commits; last commit 2026-11-27. About 106k LOC and about 1,832 tests.
  It is mature and narrowly scoped.
- **Pipeline-sim relevance:** low-medium. It can attribute gym episodes to the agent harness, model and session
  that drove the simulator through its CLI or MCP, and import those transcripts for post-hoc evaluation of
  operator-agent behaviour.
- **Cautions:** it reads only local tool stores; it does not detect "AI agents" in a broader sense.

### franken_lean (`fln-*`, 33 crates incl. `fln-kernel`, `fln-checker`, `fln-elab`, `fln-olean`, `fln-lake`, `fln-mcp`, `fln-server`) — /Users/jemanuel/projects/franken_lean
- **Purpose:** a native-Rust reimplementation of the Lean 4 toolchain. It is meant to be a drop-in replacement
  at the `.olean`, C ABI, LSP and CLI surfaces, with a kernel of 12 KLOC or less, proof certificates, and
  deterministic, declaration-granular builds (README.md:1-45).
- **Key crates/APIs:** live today, with bounded scope: `fln check-olean --receipts`, `check-source`, `run`,
  `audit --tcb`, `why-trusts`, `seal-capsule/verify-capsule`, `doctor`, and a partial `lake` personality.
  `serve-mcp`, `cache` and `replay` exit with status 5, "not implemented" (README.md:214).
- **asupersync / sibling deps:** `asupersync = { path = "../../../asupersync", slim-runtime-profile }`, 0.6.2 in
  the lock. `SUITE.lock` (schema `fln-suite-lock/1`) pins asupersync `b32c5ba`, frankensqlite, franken_networkx,
  frankensearch, frankentui, franken_markdown, fastmcp_rust, atp and frankentorch. Those pins use Linux host paths
  `/data/projects`, `/dp`.
- **Maturity:** 8,658 commits; last commit 2026-11-27. About 1.59M LOC in `crates/` (6.4M including a 4.8M-line
  `vendor/`) and about 16.6k tests outside vendor. The README is target-state; IMPLEMENTATION_STATUS.md is the
  truth source.
- **Pipeline-sim relevance:** medium, as an optional proof lane. Candidate invariants to state and machine-check
  in Lean:
  - linepack and mass-balance conservation in the scheduler model;
  - allocation and imbalance rules summing to measured totals;
  - tariff rate-computation monotonicity and caps;
  - pro-rata apportionment fairness;
  - MAOP and pressure-limit monotonicity of control policies.
  Running it as a subprocess, with the posture robotics uses, is the realistic route.
- **Cautions:** its MCP server is not shipped, and its asupersync is a different pin (0.6.2 path). Lean
  expertise is required, and proofs cover models, not the Rust code.

### franken_overlap (`fo-core/cli/conformance/bench/corpus`, `franken-overlap`) — /Users/jemanuel/projects/franken_overlap
- **Purpose:** explainable textual provenance: it finds where an edited, OCR-damaged, fragmented or reordered
  passage came from. It also offers fielded BM25 and hybrid lexical search, and ships SEC 10-K and Gutenberg
  corpus tooling (README.md).
- **Key crates/APIs:** `fo index`, `fo query --intent source-attribution`, `fo-corpus sec10k`, `fo-section`,
  `fo-sec-fetch`.
- **asupersync / sibling deps:** none; it uses rayon and reqwest (blocking). An optional frankenscipy backend
  builds from source.
- **Maturity:** v0.1.0, with Linux binaries released; 361 commits; last commit 2026-11-24. About 58k LOC and
  about 173 tests. Comparative advantage is "a hypothesis until a checked-in evidence suite demonstrates it"
  (README "Empirical status").
- **Pipeline-sim relevance:** low-medium. Uses:
  - lineage of tariff and contract language: FERC tariff sheets, GT&C revisions, transportation and storage
    agreements, precedent agreements;
  - 10-K risk-factor drift for M&A diligence;
  - edit-tolerant search over regulatory documents.
- **Cautions:** reqwest and rayon break the asupersync-only rule, so treat it as an offline tool or subprocess.

### franken_distributor (`fdis-types/contracts/model/evidence/economics/value/ingest/capital/testkit/report/program/cli`) — /Users/jemanuel/projects/franken_distributor
- **Purpose:** an operating, diligence and acquisition platform for U.S. merchant wholesale distributors
  (about $5M-$50M enterprise value). It is **not** distributed computing (README.md:1-5). The plan
  (COMPREHENSIVE_PLAN_FOR_FRANKEN_DISTRIBUTOR.md, 1.4 MB) has 10 parts, including:
  - Part V, accounting and capital truth;
  - Part VI, a FrankenSim operating twin;
  - Part VIII, acquisitions and integration;
  - Part IX, runtime and agents, including §49 on asupersync.
- **Key crates/APIs:**
  - in `fdis-types`: exact fixed-point `Money` (i128), 74 typed ID prefixes, a `Uom`/`Quantity` conversion
    registry, four-time temporal stamps (`captured_replay`, `restate`) and 92 `RefusalCode`s;
  - in `fdis-contracts`: the `fdis.envelope.v1` envelope and 233 `OperationDescriptor`s;
  - in `fdis-model`: `BusinessIR` and `ModelPackage`;
  - in `fdis-evidence`: a gate evaluator;
  - a deterministic synthetic distributor world with 9 corruption operators and an independent oracle.
- **asupersync / sibling deps:** none in Cargo (no asupersync in the lock). The plan references FrankenSim (103
  mentions), franken_accounting (94) and FrankenMining (24) as pattern sources.
- **Maturity:** v0.1.0; 52 commits; last commit 2026-11-27. About 88k LOC, about 158 `#[test]`, plus 37 e2e
  suites. It is an M0/M-1 walking skeleton: the ERP connectors, the FrankenAccounting integration and the
  discrete-event twin are "designed, not implemented".
- **Pipeline-sim relevance:** medium-high, as the closest pattern for "an agent runs a company, including M&A":
  - money, units and four-time semantics;
  - a synthetic world with corruption operators;
  - acquisition diligence and integration (Part VIII);
  - refusal-coded agent envelopes.
  It is also a domain counterparty: "Industrial PVF / valves / fittings" is one of its verticals
  (distribution_businesses.md:48), i.e. an MRO supplier to midstream.
- **Cautions:** it is Python-plan-tool-heavy and its plan runs far ahead of its code. Its posture has no
  asupersync. The name invites misreading.

### FrankenCA ("Smeared Life", JS/WebGL2/WASM) — /Users/jemanuel/projects/FrankenCA
- **Purpose:** an interactive web suite of continuous ("smeared") cellular automata: multi-scale blur CA, graph
  reaction-diffusion, adaptive links, hyperbolic fractional CA. It is GPU-rendered in the browser (README.md).
- **Key crates/APIs:** none in Rust. `smeared_life.html`, `app.js`, `gl/`, `glsl/`, `wasm/kernels.{c,wat,wasm}`,
  and `cma-es.js` (parameter search). Tests are Playwright scripts in package.json.
- **asupersync / sibling deps:** none; there is no Cargo.toml. It is Node/Bun/Wrangler-deployed.
- **Maturity:** 538 commits; last commit 2026-11-04. About 146k lines of JS/HTML/GLSL across 105 JS files and 0
  Rust. It is a live demo.
- **Pipeline-sim relevance:** low. At most, visual inspiration for field and plume rendering, such as
  reaction-diffusion gas-dispersion visuals. It is **not** a CA/PKI system; agent and SCADA identity must come
  from elsewhere (asupersync/ATP capability authority, or a new crate).
- **Cautions:** the name collision with "certificate authority", and it is outside the Rust and asupersync
  universe.

### ultrasearch (`ultrasearch/crates/{service,index-worker,ntfs-watcher,content-index,meta-index,semantic-index,scheduler,ipc,ui,cli,...}`) — /Users/jemanuel/projects/ultrasearch
- **Purpose:** a Windows desktop search engine: an NTFS MFT/USN filename index, Tantivy full-text content
  search, and a GPUI UI, in a multi-process service/worker architecture (README.md).
- **Key crates/APIs:** `service`, `index-worker`, `scheduler` (idle-aware), `content-extractor` and the `ui`
  (GPUI).
- **asupersync / sibling deps:** none. It uses tokio (rt-multi-thread), tantivy, gpui (git, zed) and the windows
  crate, with wildcard `*` versions.
- **Maturity:** v1.5.1, with an MSI release; 371 commits; last commit 2026-11-04. About 53k LOC and about 465
  tests.
- **Pipeline-sim relevance:** low. It is a document search for an operator's desktop, and Windows-only. For
  in-sim document search (tariffs, procedures, O&M manuals), frankensearch or franken_overlap fit the suite
  better.
- **Cautions:** it violates the asupersync-only and closed-dependency rules (tokio, wildcard versions) and is not
  a suite substrate.

**Set-2 takeaways for franken_pipelines.**
1. Copy the robotics stack-lock (`franken-stack.lock`) and FrankenSim-airlock posture. Pin asupersync 0.7.0 once
   and treat the 0.5/0.6 siblings as subprocess or pattern-only.
2. Take alignment's effect-gate, autonomy-ledger and Andon concepts for operator-agent evaluation.
3. Take the distributor and mining patterns for money, units, synthetic corrupted worlds and M&A.
4. Treat FSS and FDGR as ROW-surveillance patterns, not as code dependencies.
5. Nothing in set 2 provides distributed runs or PKI.

## Sibling industry projects: franken_chemistry and franken_oil_refining planning

Neither directory is a git repository and neither contains a single `.rs` file; both are planning-only. Neither has
its `COMPREHENSIVE_PLAN_*` written yet. Chemistry has a binding brief for one (`planning/PLAN_SPINE.md`).
Refining has only a research prompt, a ChatGPT deep-research result, and research tracks R2 and R3 (no R1 or R4
present). No doc in either repo mentions `franken_pipelines`. Elsewhere in the suite, `franken_forestry`'s suite
inventory lists it as "Empty: prompt and result ... AVOID"
(/Users/jemanuel/projects/franken_forestry/planning/research/R5_asupersync_and_franken_suite_inventory.md:91).

### franken_chemistry — files (bytes)

Content files:

| File | Bytes | Lines |
|---|---|---|
| MODES_OF_REASONING_REPORT_AND_ANALYSIS_OF_PROJECT.md | 94,887 | 751 |
| MOR_CASE.md | 72,068 | 305 |
| MOR_CLAIMS.jsonl | 502,516 | 152 claims |
| planning/PLAN_SPINE.md | 15,575 | 191 |
| planning/idea_wizard/IDEA_WIZARD_30_5_15.md | 72,865 | 710 |
| planning/brenner/analyses/B1_substrate_and_consumption.md | 74,126 | 588 |
| planning/brenner/analyses/B2_scale_ladder.md | 58,464 | 412 |
| planning/brenner/analyses/B3_gym.md | 76,005 | 729 |
| planning/brenner/analyses/B4_representation_and_durability.md | 70,660 | 210 |
| planning/brenner/analyses/B5_wedge_data_premortem.md | 98,907 | 463 |
| planning/brenner/analyses/B6_verification_gauntlet.md | 59,885 | 464 |
| planning/brenner/analyses/B7_prior_art_adopt_adapt_reject.md | 58,870 | 307 |
| planning/brenner/analyses/R1_unified_crate_map_and_schema.md | 49,371 | 555 |
| planning/brenner/analyses/X1_cc1_on_B4.md | 33,016 | 273 |
| planning/brenner/analyses/X2_cc2_on_B5.md | 35,179 | 230 |
| planning/brenner/analyses/X3_cc3_on_B2.md | 28,148 | 222 |
| planning/brenner/analyses/X4_cod1_on_B3.md | 30,187 | 163 |
| planning/brenner/analyses/X5_agy1_on_B1.md | 40,809 | 174 |
| planning/brenner/analyses/ADJ_cc2_X1_X4_X5.md | 43,250 | 238 |
| planning/brenner/analyses/ADJ_cc3_X2.md | 28,580 | 195 |
| planning/brenner/analyses/ADJ_cod1_X3.md | 36,580 | 136 |
| planning/brenner/distillations/by_agy.md | 35,007 | 170 |
| planning/brenner/distillations/by_cc.md | 35,479 | 383 |
| planning/brenner/distillations/by_cod.md | 32,260 | 160 |
| planning/brenner/distillations/disagreement_register.md | 39,260 | 545 |
| planning/brenner/distillations/meta_synthesis.md | 34,061 | 315 |
| planning/brenner/intake/question_of_record.md | 5,569 | 76 |
| planning/brenner/intake/MO-PASS-B1-B5.md | 9,658 | 95 |
| planning/brenner/intake/MO-X-cross-exam.md | 3,820 | 56 |
| planning/brenner/intake/MO-ADJ-B6-B7.md | 5,172 | 96 |
| planning/brenner/intake/MO-06-distill-reconcile.md | 5,146 | 103 |
| planning/brenner/.brenner_workspace/phase0_scope_decision.md | 2,253 | 50 |
| planning/brenner/.brenner_workspace/phase0_skill_inventory.json | 1,718 | |
| .mor/run-20261127T185330Z/raw/P00-BASELINE.md | 49,453 | 896 |
| .mor/run-20261127T185330Z/raw/P01-SD-fsim-buildability.md | 25,815 | 281 |
| .mor/run-20261127T185330Z/raw/P02-FM-durability-chains.md | 40,210 | 457 |
| .mor/run-20261127T185330Z/raw/P03-FQ-compute-budgets.md | 67,656 | 1,059 |
| .mor/run-20261127T185330Z/raw/P04-SB-calibration.md | 43,520 | 544 |
| .mor/run-20261127T185330Z/STATE.md | 1,325 | 15 |
| .mor/run-20261127T185330Z/RUN_ID | 17 | |
| .mor/run-20261127T185330Z/MOR_CLAIMS.normalized.jsonl | 282,242 | |
| .mor/run-20261127T185330Z/MOR_CLAIMS.pre-AUD04.jsonl | 479,728 | |
| .mor/run-20261127T185330Z/audit/AUD01-C001-C062.jsonl | 142,659 | |
| .mor/run-20261127T185330Z/audit/AUD02-C063-C116.jsonl | 103,477 | |
| .mor/run-20261127T185330Z/audit/AUD03-C117-C149.jsonl | 85,492 | |
| .mor/run-20261127T185330Z/audit/AUD04-C150-C152.jsonl | 14,938 | |

Tool-state files, aggregated:

| Path | Files | Bytes | Notes |
|---|---|---|---|
| planning/brenner/.beads/ | 69 | 1,421,242 | `issues.jsonl` (61,085 B, 32 beads), `beads.db` (446,464 B), WAL/locks, and `.br_history/` (50 files, 832,920 B of snapshots) |
| planning/brenner/.git/ | 18 | 27,259 | `git init` only: sample hooks, no commits |
| planning/brenner/.ntm/pipelines/*.yaml | 6 | 47,973 | brennerbot swarm configs; "pipeline" here means agent pipeline |
| .ntm/ | 5 | 1,791 | |
| .ee/ hook-state (3 copies) | 3 | about 180 each | |
| planning/brenner/.gitignore | 1 | 158 | |
| planning/brenner/.DS_Store | 1 | | |

Headings (H1/H2; line numbers in parentheses):
- MODES_OF_REASONING_REPORT_AND_ANALYSIS_OF_PROJECT.md: # FrankenChemistry — Audited Multi-Mode Analysis (1) ·
  Bottom Line (15) · Decision Contract (79) · Verified Material Findings and Decision Inputs (91) · Conditions and
  Pivotal Unknowns (337) · Recommended Actions and Experiments (361) · Synthesized recommendations (505) · Rejected
  Tempting Claims (539) · Tail Hypotheses (578) · Evidence and Provenance (645) · Limits (709) · Minimal Method
  Note (723).
- MOR_CASE.md: # MOR Case · Decision Contract (19) · Project Identity and Non-Negotiables (45) · Deployment and
  Use Context (57) · Evidence Index (66) · Directly Observed Facts (218) · Executions and Reproductions (239) ·
  Owner Facts (246) · Known Limitations (253) · Assumptions Requiring Validation (265) · Pivotal Unknowns (278) ·
  Source Access (300).
- planning/PLAN_SPINE.md: # PLAN SPINE (1) · 1 Deliverable and voice · 2 Thesis in five sentences · 3 Owner
  intent vs session defaults · 4 Fixed structure (Parts 0-IX + appendices) · 5 Codenames (Alembic, Assayer,
  Stockroom, Ladder, Patina, Bench, Airlock, Titration, Hood) · 6 Binding decisions (ADR-015..019) · 7 What
  "complete" must cover · 8 Required elements · 9 Drafter rules.
- planning/idea_wizard/IDEA_WIZARD_30_5_15.md: # Idea Wizard 30 -> 5 -> 15 · 0 One-screen summary · 1 Grounding ·
  2 The thirty ideas · 3 Winnowing · 4 The best five · 5 The next ten · 6 Scores · 7 Constraint conformance ·
  8 What the plan must not omit · 9 Phase 4 overlap check.
- B1_substrate_and_consumption.md: # B1 Substrate and consumption (PQ-1) · 0 Verdict table · 1 Executions ·
  2 Hypotheses · 3 Tests, refuter first · 4 Self-attack · 5 Recommended design · 6 Flagship check · 7 Residuals.
- B2_scale_ladder.md: # B2 Scale ladder · 0 Verdict table · 1 Competing hypotheses · 2 Refuter-first tests ·
  3 Self-attack · 4 Verdict table (detailed) · 5 Recommended design: the middle-out slot ladder · 6 Flagship check
  · 7 Residuals.
- B3_gym.md: # B3 The gym: unit of work, spaces, scoring, lanes, anti-exploitation, agent surface · 0 Verdict ·
  1 The paradox in gym terms · 2 Hypotheses · 3 Tests · 4 Self-attack · 5 Verdicts and bead updates ·
  6 Recommended design · 7 Flagship check · 8 Residuals.
- B4_representation_and_durability.md: # B4 Material representation and durability evidence · Hypotheses and
  refuter-first findings · Self-attack · Recommended representation · Durability evidence ladder · Flagship
  falsifier · Bets, gates and residuals.
- B5_wedge_data_premortem.md: # Pass B5 Wedge, Data, Build Order, Kill Criteria, 18-Month Pre-Mortem ·
  1 Verdict Table · 2 Competing Hypotheses · 3 Refuter-First Testing · 4 Wedge Decision Analysis · 5 Data
  Strategy, License Law, Minimum Validation Corpus · 6 Recommended Design · 7 Pre-Mortem · 8 Flagship Check ·
  9 Residuals.
- B6_verification_gauntlet.md: # B6 Verification gauntlet and chemistry invariants · 0 Verdict · 1 Hypotheses ·
  2 Refuter-first tests · 3 Self-attack · 4 Verdicts · 5 Recommended design · 6 Flagship check · 7 Residuals.
- B7_prior_art_adopt_adapt_reject.md: # B7 Prior-art survey · 0 Verdict table · 1 Constitutional rules for prior
  art · 2 Family-by-family survey · 3 Interoperability formats · 4 Minimum native pure-Rust implementations ·
  5 Bets, gates, kill criteria · 6 Residuals.
- R1_unified_crate_map_and_schema.md: # R1 Unified crate map, ID scheme, key schema and glossary · 0 Rulings ·
  1 Canonical crate map · 2 Name mapping · 3 ID scheme · 4 Key schema · 5 Glossary (62 terms) · 6 Contradictions.
- X1..X5 cross-examinations and ADJ adjudications all share one shape: Disposition summary/Bottom line · Locator
  audit · Attacks on surviving and killed verdicts · Integration incompatibilities · Lead re-verification ·
  Disposition table · Decisive premises · Bead updates. Exact H2s:
  - X1: 0-7;
  - X2: 0-8;
  - X3: 1-8;
  - X4: 1-7 (§5 "Interface reconciliation");
  - X5: Executive Summary, 1-6;
  - ADJ_cc2: 0 Result, 1 Premise checks, 2 Register, 3 Acceptance tests, 4 Cross-file consistency, 5 Bead updates;
  - ADJ_cc3: 0-6;
  - ADJ_cod1: 1-4.
- distillations:
  - by_agy: 0 Position summary · 1 Core architecture and scale · 2 Gym, representation, wedge · 3 Verification
    and prior art · 4 Expected disagreements · 5 Top 10 plan requirements;
  - by_cc: 0 Answer to Q-001 · 1 Pivotal questions · 2 B6 · 3 B7 · 4 Disagreements · 5 Top 10;
  - by_cod: H1s §1-§5, with H2 §2.1-§2.5 (PQ-1..5) and §3.1-§3.2;
  - disagreement_register: D-001..D-015, Settled, Residual doubts, Hygiene;
  - meta_synthesis: 0 Bottom line · 1 Answer to Q-001 · 2 Verdict per pivotal question · 3 Recommended
    architecture · 4 Build order · 5 Bets · 6 Owner decisions · 7 Residual risks · 8 What Phase 6 added.
- intake:
  - question_of_record: Question · Paradox · Falsifier · Scope · Out of Scope · Mode · Provenance · Stakes ·
    Initial paradox bead;
  - MO-PASS-B1-B5: Your assignment · Read first · Procedure · Output rules;
  - MO-X-cross-exam: Procedure · Rules;
  - MO-ADJ-B6-B7: Adjudication procedure · B6 · B7;
  - MO-06: Family distillation · Reconciliation R1 · Meta-synthesis.
- phase0_scope_decision.md: Roster · Skill inventory · Phase plan · Roster changes log · Fallbacks active.
- .mor raw:
  - P00: Decision model · Candidate claims · Null/blocked · Reproduction record;
  - P01, P02, P04: What I checked · Candidate claims · Null/blocked;
  - P03: the same plus an Appendix with measurement code.
  - STATE.md: a single H1.

**What franken_chemistry defines or implies for pipelines.** FrankenChemistry is a bottom-up virtual **polymer and
materials-design** system and gym. Its flagships are a cooling viscoelastic PU foam (J-A) and a soft-touch coating
that does not turn sticky (J-B) (PLAN_SPINE.md §2, §6). It is not a petrochemical-plant or cracker simulator.
Consequently it defines **no** pipeline interface:
- no ethane or NGL feedstock contracts;
- no custody transfer;
- no terminals or tariffs.
The keyword sweep found only incidental hits:
- "terminal" means an Indeterminate terminal state in B3_gym.md:238, a TUI console in IW-29
  (IDEA_WIZARD_30_5_15.md:151), and backlog states in ADJ_cod1_X3.md:29;
- "pipeline" means agent or licence pipelines in P00-BASELINE.md:517, the RDKit sanitization pipeline in
  B7_prior_art_adopt_adapt_reject.md:85, OPTIMADE pipelines at B7:298, and brennerbot YAML;
- the one "feedstock" hit is `IngredientRef` "polymer feedstock ID" (B4_representation_and_durability.md:92), a
  formulation ingredient rather than a hydrocarbon stream.
A pipelines-to-chemistry coupling would have to be invented: for example, a molecular-identity (`Alembic`
SR0) record for a purity-spec ethane, propylene or NGL stream, delivered as a polymer-grade feedstock lot.

The real value to franken_pipelines is **shared bedrock and doctrine**:
1. FrankenSim as the extended substrate. "Consume, never fork"; upstream asks (UA-*) for every FrankenSim
   change (ADR-019, PLAN_SPINE.md §6).
2. The claim model. `Verified` only for model-free enclosures, `Estimated` with an `EstimatedDeclaration`,
   `Validated(regime)` only through a deny-all `AdmissionVerifier`, else a typed refusal naming the deciding
   measurement (PLAN_SPINE.md §2.3; meta_synthesis.md §0).
3. Gym doctrine. A "protocol run" is the atom, with an ObservationRecord symmetric to a real record. A data-only
   null arm runs beside every claim. Foil audits, separate discovery and confirmation lanes, and an
   evidence-purchase/VOI campaign loop complete it. RL `VecEnv.step` is explicitly killed as the unit of work
   (B3_gym.md:12-31). That directly informs whether a pipelines gym should be step-RL or episode/evidence-based.
4. A RULE 1.1 machine envelope: 16 GiB or less, 8 cores or less, 1 h or less per run.
5. The asupersync package-id hazard. Suite requirements are split =0.5.0 / =0.6.0 / =0.6.2 / ^0.6.2 / 0.7.0, so
   linking FrankenSim Tier B with fastmcp_rust, frankengraphdb or franken_accounting yields two asupersync
   packages (MODES_OF_REASONING_REPORT_AND_ANALYSIS_OF_PROJECT.md:136-137; demonstrated as C019). Chemistry
   mandates "one asupersync package id per workspace (0.7.0), proven on every CI run" (PLAN_SPINE.md §6).
6. The plan-house template it shares with FrankenSim, FrankenMining and FrankenAccounting (PLAN_SPINE.md §1).
   MOR_CASE.md:15-16 records the mining and accounting commits read.

### franken_oil_refining — files (bytes)

| File | Bytes | Lines |
|---|---|---|
| deep_research_prompt.md | 46,435 | 299 |
| deep-research-result-chatgpt.md | 87,069 | 657 |
| planning/research/R2_franken_mining_digest.md | 101,049 | 1,315 |
| planning/research/R3_accounting_fit.md | 75,348 | 637 |
| .ee/hook-state/session_start_orient.last.json | 182 | |

Headings:
- deep_research_prompt.md, with no H1 and H2 sections §1-§26 (lines 9-278): 1 Industry boundaries · 2 Facility
  map and history · 3 Crude quality · 4 Heavy/light feedstock economics · 5 The physical refinery · 6 Yields,
  balances, bottlenecks · 7 Every product, coproduct, intermediate, waste · 8 Specifications and substitution ·
  9 Customers and channels · 10 Crude procurement and commercial coordination · 11 Pricing, crack spreads, realized
  margins · 12 Geography, transportation, market reach · 13 Storage, inventories, terminal networks · 14 Operating
  costs, accounting, returns · 15 Reliability, maintenance, turnarounds · 16 Executive decisions and consolidation
  · 17 Regulation and jurisdiction · 18 Renewable fuels and carbon policy · 19 Public data catalog · 20 EIA and
  FERC data in depth · 21 EPA, state, transport, corporate sources · 22 A reproducible refinery database and
  monitoring system · 23 AI, automation, optimization · 24 Worked examples and stress tests · 25 Historical
  lessons and scenarios · 26 Deliverables and standards of evidence.
- deep-research-result-chatgpt.md: # U.S. Petroleum Refining ... as of November 26, 2026 (1) · Executive synthesis,
  boundaries, asset map (11) · Physical refining, crude quality, yields, products, bottlenecks (81) · Commercial
  channels, crude procurement, geography, logistics, inventories, margins (231) · Cost structure, reliability,
  investment, acquisition economics (327) · Regulation, fuel policy, renewables (377) · Public data, identifier
  crosswalks, monitoring architecture (422) · AI, optimization, software opportunity portfolio (556) · Worked
  economics, stress tests, history, scenarios (604).
- R2_franken_mining_digest.md: # R2 FrankenMining structural digest for FrankenOilRefining · 0 Executive summary
  (14) · 1 The domain-subsystem template (55) · 2 Cross-cutting mechanisms (480) · 3 Is there a gym or simulation
  environment? (744) · 4 Delivery (825) · 5 What actually got built (1029) · 6 Process lessons (1164) · 7 Mapping:
  mining subsystem -> refining analogue (1246) · Appendix: sources (1295).
- R3_accounting_fit.md: # R3 Fit of franken_accounting for FrankenOilRefining · 0 Bottom line (17) · 1 FA in one
  page (38) · 2 FA capabilities relevant to refining (146) · 3 Proposed refining domain pack "forl-acctpack" (258) ·
  4 Bridge design `forl-fa-bridge` (309) · 5 Risks and open questions (571) · Appendix A citations (604).

Keyword hit counts:

| Term | prompt | ChatGPT result | R2 | R3 |
|---|---|---|---|---|
| pipeline | 16 | 39 | 2 | 9 |
| midstream | 1 | 0 | 0 | 0 |
| franken_pipelines | 0 | 0 | 0 | 0 |
| custody | 1 | 1 | 4 | 3 |
| tariff | 4 | 10 | 0 | 4 |
| terminal | 8 | 10 | 1 | 7 |
| feedstock | 22 | 29 | 0 | 2 |

**What franken_oil_refining defines or implies for pipelines.** Refining is franken_pipelines' most direct
downstream counterparty. No interface is specified yet, but the research names nearly every seam.

*Crude supply.* The prompt asks for crude acquisition "through producers, traders, pipelines, marine cargoes".
Its procurement topics include nomination cycles, title transfer, demurrage and inspection
(deep_research_prompt.md:102-106), and the consequences of "pipeline apportionment, or a missed cargo"
(deep_research_prompt.md:106). The ChatGPT result models crude scheduling on multiple clocks, with monthly
schedulers "nominat[ing] pipeline volumes" (deep-research-result-chatgpt.md:237). It also models
benchmark-plus-differential pricing with title-transfer point, quantity measurement and specification tolerances
(:239), and notes that pipeline specs impose crude-quality envelopes while the assay varies (:89).

*Product offtake.* The prompt covers batching, nominations, apportionment, linefill, interface material, transmix
and destination restrictions (deep_research_prompt.md:120-123). The result says "Interfaces become mixed
'transmix' ... Shippers must provide linefill ... Nominations can be prorated during apportionment"
(deep-research-result-chatgpt.md:272). It gives a netback formula with
T_linehaul/T_terminal/T_loss-interface terms (:253-262) and lists regional pipeline topology by PADD (:247-251).

*Regulation and data.* FERC regulates interstate oil-pipeline rates under 18 CFR 341, with an index of PPI-FG
minus 0.55% for the five years from 2026-07-01, and PHMSA owns pipeline safety
(deep-research-result-chatgpt.md:270, 388-389). The data sources are FERC eTariff and Forms 6/6-Q
(deep_research_prompt.md:175, 207-208; result :438-439) and PHMSA NPMS/annual reports (result :276, 446). A
proposed `transport_connection {site_id, carrier/operator, mode, origin/destination, tariff/service reference}`
schema plus a crosswalk ending in PHMSA pipeline OPIDs (result :490-529) is effectively a shared-schema proposal
that franken_pipelines could own. Monitor rows include "Pipeline tariff shock" and "Carrier stress" (result
:545-546), and a "Logistics / nomination / demurrage optimizer" is software idea #10 (result :573).

*Quality and custody.* Custody-transfer sampling and pipeline specifications appear as quality constraints
(deep_research_prompt.md:87, 89). R3 proposes a FORL hydrocarbon subledger:
- `location` includes "pipeline linefill (shipper-owned barrels in third-party lines)";
- `custody_state` spans in-tank, in-transit (with title-transfer point) and linefill;
- each record carries net standard volume at 60F per API MPMS 11.1 and provenance from ticket, BOL and meter
  proving (R3_accounting_fit.md:415-436, title balance at :436).
Pipeline statements and meter tickets are evidence kinds (R3:290). Intercompany pipeline tariffs post as paired
legs (R3:249, 285), and pipeline JVs are equity-method investees (R3:179, 286).

*Petrochemical feedstock.* Feedstock economics compare refinery naphtha with "ethane/NGL petrochemical
feedstocks" (deep_research_prompt.md:82; result :204, "steam-cracker feed competes with lighter NGL
feedstocks"). That is the NGL-pipeline and fractionation seam, though no chemistry-side counterpart exists (see
above).

*Bedrock with franken_mining.* R2 maps mining's **Bedrock** (delta-ledger cells, CAS, sync, anchors, runtime)
"Full" onto refining with "Site, terminal, pipeline and HQ nodes" (R2_franken_mining_digest.md:1252). It maps
**Crucible** custody onto "custody transfer and meter proving; product release refused without a valid
certificate of analysis" (R2:1263; mining FACT at R2:151-154). It also reuses `Additivity::NonAdditive{blend_rule}`
with "pipeline batch" as a support type (R2:366), and lists "custody-transfer ticket approval" among the human
acts the system must never sign (R2:1228). R2 finds that FrankenMining has **no** RL gym: only sealed synthetic
truth (`SealedTruth<T>`/`SealKey`/`ScoringHarness`), calibration ledgers and decision-regret fields. A refining
gym (episodes, action space, reward = margin minus safety, environmental and Goodhart penalties, a leaderboard
with CIs) "must be designed new" (R2:744-760, 810-825).

R3 adds a constraint that applies equally to pipelines: franken_accounting cannot sit in a gym's inner loop.
Cold posts are O(book), batch staging is O(m^2), its verdict is RED, and timed effects need wall-clock ticks. The
pattern is a pinned subprocess with monthly Merkle-folded summaries and an in-process shadow ledger for episodes
(R3_accounting_fit.md:17-37).

Implication: franken_pipelines should **define** the custody-transfer and nomination/scheduling schemas: meter
ticket, batch/interface, linefill ownership, apportionment notice, tariff/service reference, and a crosswalk to
FERC/PHMSA IDs. FORL's planned subledger and evidence kinds can then consume them instead of inventing their own.
