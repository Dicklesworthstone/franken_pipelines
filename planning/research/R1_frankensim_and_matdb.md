# frankensim digest for franken_pipelines

**Scope.** What frankensim offers a bottom-up simulator and agent gym for US oil and gas pipeline companies (gathering, processing, transmission, liquids, storage, terminals), split into implemented and planned, and what is missing. This was a read-only inspection: nothing in any repo was modified and no cargo builds were run.

**Snapshot.** frankensim `main` at `fa79f7eb05` (2026-11-27), 20,956 commits in total. 10,896 of those commits landed after `20463525d` (2026-10-26), the commit franken_mining pinned. franken_mining was read at its working tree on 2026-11-27.

**Path convention.** Unless a path is absolute, it is relative to `/Users/jemanuel/projects/frankensim`. Line references are `file:line`. LOC figures are raw line counts (`cat | wc -l`) over `src/**/*.rs`. Test counts are files under `tests/`. These figures measure size, not correctness.

---

## TL;DR

1. **frankensim's center of gravity is not pipelines.** It is a very large agent-written Rust workspace: 199 crate directories, and `fs-couple` alone has about 1.05 M src LOC. Its mature verticals are cooling/CHT, musical instruments, kitchens, rigid-body demos and mining chemistry. No crate, card or test mentions pipeline transmission, linepack, pigging, batch tracking, SCADA, leak detection, cathodic protection, B31G, API 579, API 5L, AGA-8 or GERG-2008. Every keyword sweep I ran for these returned nothing (§D).
2. **Gas-dynamics code exists and is better than the primary plan says.** `crates/fs-gas` (225 k src LOC, layer L3) has:
   - 1-D HLLC/HLL Euler, with ideal gas (`Euler1d`) and Peng–Robinson real gas with MUSCL (`RealGasEuler1d`);
   - finite-plenum branch networks (`GasNetwork1d`, `MixtureNetwork1d`);
   - Colebrook wall friction, wall heat, gravity, pressure-actuated orifices and valves;
   - steady equilibrium compressor/expander endpoints and Joule–Thomson throttling.

   All of it is labelled `Estimated` and sits behind feature flags (`experimental-euler`, `material`). The primary plan still says "compressible flow: not started" (`COMPREHENSIVE_PLAN_FOR_FRANKENSIM.md:387`). Neither the Euler solver nor the EOS has a capability-maturity entry.
3. **The most reusable thermodynamics live in `fs-thermochem` (L1).** It has Peng–Robinson with mixing, fugacity, PT flash, stability, saturation and departure calorics; NASA-9; IAPWS saturation; Wilke viscosity mixing; and an embedded GRI-Mech 3.0 (53 species, NASA7 thermo). It has no GERG-2008, no AGA-8 and no SRK. Its dependency closure is 8 crates with **no asupersync and no FrankenSQLite**, so it can realistically be used as a direct dependency.
4. **The materials database is architecturally excellent and nearly empty for pipelines.**
   - Architecture: `fs-matdb` is L1 and asupersync-free (7-crate closure). It holds immutable, content-addressed claims with provenance, validity domains, uncertainty, typed refusals and replayable usage receipts.
   - Contents: 873 seed card directories, about 6,321 property claims, plus 118 kitchen packs.
   - There are no API 5L grades, line-pipe steels, duplex, PA11/PE4710, FBE/3LPE coatings, anode alloys, soils, crude/NGL/condensate fluids, H₂S or C₂H₆ EOS cards, CVN/K_IC or line-pipe Paris constants.
   - 6,152 of the 6,321 uncertainty records are `unstated`.
   - Closest templates: ASTM A572 Gr 50 with specified-minimum yield/tensile on thickness axes, A36, A500, HDPE DR720, NBR N0674, EPDM E3609, PVC-U pipe, and Peng–Robinson propane/butane/CO₂ model cards.
5. **The extension mechanism is clear and well-gated.** You author TSV source records (`manifest.tsv` plus `properties.tsv`, `interface.tsv` or `constitutive.tsv`). The offline compiler (`cargo run -p xtask -- matdb-pack`) turns them into canonical binary packs. `fs-matdb-store` ingests and seals them, and `fs_material::state_point::ResolvedMaterialStatePoint` resolves them for executable physics. Adding API 5L X42–X80, coatings, seals and PE pipe is data work plus, for new laws, an L3 law node.
6. **Liquid lines exist as incompressible graph models only.** `fs-airflow` provides Colebrook, PHS inertance and pump head data. `fs-duct` gives linear frequency-domain liquid lines with compliant walls. There is no water hammer or method of characteristics, no batch tracking, no drag-reducing agent (DRA) model and no steady gas nodal solver (Weymouth, Panhandle or Newton–Hardy-Cross).
7. **Integrity physics are thin.**
   - Present: a normalized Paris/Walker crack-growth law (`fs-material`), rainflow/Miner, Fatemi–Socie, J2/Chaboche plasticity, and cohesive/ductile Johnson–Cook damage.
   - Absent: CO₂/H₂S corrosion kinetics, any electrode kinetics (no Tafel or Butler–Volmer, hence no cathodic protection), B31G/RSTRENG/API 579, dent and SCC models, soil–pipe interaction, and a buried-pipe heat-loss shape factor.
8. **Doctrine a downstream project must honor:**
   - the three-colour epistemic types (Verified, Validated, Estimated) with no laundering;
   - the Five Explicits: units, seeds, budgets, versions, capabilities;
   - determinism classes, and typed refusals that carry fixes;
   - since 2026-11-09, "compose, do not enumerate" through `fs-ports::Component` plus `fs-system`, behaviour computed rather than put in, and never-compiled code kept off `main`;
   - RULE 1.1: at most 16 GiB, 8 cores and 1 hour per run.
9. **franken_mining's consumption model is "lift, pattern, bridge later".**
   - Lift: it copies files with provenance headers, golden-hash guard tests and a `lifts.toml` registry (14 lifts plus 5 analogues).
   - Bridge later: no Cargo dependency until GATE-FSIM-RECONV passes.
   - Its "format-compatible" matdb export is actually a SHA-256 JSON manifest. frankensim's manifest is TSV with BLAKE3 packs, so the two are **not** byte-compatible.
10. **Recommended pipeline posture (§E.6):**
    - Pin by commit.
    - Depend directly only on the asupersync-free L1/UTIL leaves: `fs-matdb`, `fs-thermochem`, `fs-evidence`, `fs-eproc`, `fs-voi`, `fs-robust`, `fs-sparse`, `fs-surrogate`.
    - Author pipeline cards in frankensim's TSV grammar and compile them with the pinned `xtask`.
    - Lift or pattern-copy fs-gas and fs-airflow kernels into pipeline-native solvers (implicit, network-scale).
    - Use the frankensim binary out-of-process for heavy physics.

---

## (A) Doctrine and architecture a downstream project must honor

### A.1 Layering

- **Layer stack** (`COMPREHENSIVE_PLAN_FOR_FRANKENSIM.md:116-151`):
  - L0 SUBSTRATE: executor, arenas, SIMD, determinism.
  - L1 BEDROCK: `fs-la`, `fs-sparse`, FFT, `fs-ivl` intervals, `fs-ad`, `fs-rand`.
  - L2 MORPH: geometry charts.
  - L3 FLUX: physics.
  - L4 ASCENT: optimization and UQ.
  - L5 LUMEN: rendering.
  - L6 HELM: IR, sessions, ledger, CLI.
  - UTIL: `fs-qty`, `fs-evidence`, `fs-govern`.
- **How layers are declared and enforced.** Each crate declares its layer in `Cargo.toml` as `[package.metadata.frankensim] layer = "L1"` (for example `crates/fs-matdb/Cargo.toml`, `crates/fs-material/Cargo.toml` with `layer = "L3"`). `cargo run -p xtask -- check-layers` enforces the direction. Each crate ships a `CONTRACT.md` with ten required sections (`AGENTS.md:836-848`): purpose/layer, public types, invariants, error model, determinism class, cancellation, unsafe boundary, feature flags, conformance tests, no-claim boundaries.
- **Constellation-only runtime dependencies** (P1, `COMPREHENSIVE_PLAN_FOR_FRANKENSIM.md:64`): std, asupersync, FrankenSQLite, FrankenNumpy, FrankenTorch, FrankenScipy, FrankenPandas, FrankenNetworkx. There is no BLAS, C or FFI. `xtask check-deps` enforces this.
- **Pins.** `constellation.lock` pins exact git heads, for example asupersync 0.5.0 @ `7a0f2f55`.
- **Sibling layout.** 47 crates use out-of-repo relative sibling paths such as `asupersync = { path = "../../../asupersync" }` in `crates/fs-exec/Cargo.toml:26`. A consumer must reproduce that layout, which `tools/bootstrap` does.
- **Toolchain.** `rust-toolchain.toml` pins `nightly-2026-07-06`, because `fs-qty` uses `#![feature(generic_const_exprs)]` (`crates/fs-qty/src/lib.rs:20`). franken_mining pins `nightly-2026-08-31` (`/Users/jemanuel/projects/franken_mining/rust-toolchain.toml`).

### A.2 The Decalogue (`COMPREHENSIVE_PLAN_FOR_FRANKENSIM.md:62-84`) and what each principle means for pipelines

| # | Principle | Pipeline implication |
|---|---|---|
| P1 | Pure safe Rust, Franken-only deps | A gym that links frankensim inherits this policy for the linked crates. |
| P2 | Determinism as a contract: bit-identical across runs and thread counts on an admitted ISA/toolchain; cross-ISA is a stronger, separately evidenced class | Gym episodes (agent actions → plant state) must be replayable from seed + ledger entry. Use counter-based RNG keyed by logical identity (`fs-rand` Philox). |
| P3 | Everything differentiable or certifiable | Adjoint or interval hooks for hydraulic/thermal solvers. `fs-adjoint` has the IFT gate. |
| P4 | Budgets first; Error and Time Ledgers | Each simulated hour of a pipeline costs a declared budget. |
| P5 | Structure preservation | Conservative, energy-audited networks. fs-gas already audits mass and energy per step. |
| P6 | Matrix-free, roofline-honest | — |
| P7 | Cancellation-correct, resumable solvers | Pausable and forkable world states, which is essential for agent "what-if" branching. |
| P8 | Complexes and cochains | Mostly irrelevant to 1-D networks. A graph is a 1-complex. |
| P9 | Provenance-complete, content-addressed | Every nomination, operating decision and computed QoI becomes a ledger artifact. |
| P10 | Agent-first; the Five Explicits; structured errors with suggested fixes | This is the gym's action/observation contract (A.6). |

The relevant Big Bets (`COMPREHENSIVE_PLAN_FOR_FRANKENSIM.md:86-114`):

- **Bet 3** — port-Hamiltonian, Dirac-structure coupling. Its passivity claims were narrowed by the ratification register (`:21-46`).
- **Bet 5** — anytime-valid e-processes (`fs-eproc`).
- **Bet 9** — surrogates only inside conformally certified bands; this is certify-or-escalate (`fs-surrogate`).
- **Bet 10** — the FrankenSQLite Design Ledger.
- **Bet 12** — self-optimizing planner (`fs-plan`).

### A.3 Extension Doctrine D1–D12 (`COMPREHENSIVE_PLAN_TO_EXTEND_FRANKENSIM_TO_NEW_DOMAINS.md:200-285`)

The principles that bind a pipeline extension:

- **D2 — Matter is a typed constitutive graph.** Storage laws, transport laws, interface laws and path-dependent internal variables are distinct typed maps. No property is an ad-hoc scalar in a kernel.
- **D5 — Typed ports and explicit constitutive relations.** Coupling uses typed ports with open-system mass, energy and entropy balances. No solver reaches into another's state.
- **D6 — Correlations are Validated or Estimated, never promoted by code verification** (`:244`). Beggs–Brill, Weymouth, AGA fully-turbulent, de Waard–Milliams and API 579 Level 1 would all be model cards with validity domains.
- **D7 — Reduced fidelity is a lane, not a lie.** 0-D/1-D network models are first-class. This fits pipeline practice exactly.
- **D8 — Every solver ships its adjoint or an explicit no-claim excuse.**
- **D9 — Verification ≠ validation** (`:263`).
- **D10 — Real machines age and vary.** Corrosion, fatigue, wear and degradation are state.
- **D11 — Closed-loop operation is part of the plant.** Controllers, sensors, delay, saturation and faults are simulated with the same discipline.
- **D12 — One unproven mechanism per proof lane** (`:279`).

The extension plan's status banner (`:3`) says it was superseded as an independent feature plan by the convergence epic `frankensim-rc-1109-root-3gc12`. New coupled physics must land as Components, interface laws or assembly descriptions.

The relevant domain charters are all planned rather than delivered:

- §5.8 gas/thermochemistry (`:1670-1735`). Tier 0 species and NASA-9; Tier 1 0-D control volumes; Tier 2 1-D reactive gas networks with MUSCL–HLLC as the `Estimated` baseline plus an entropy-stable lane; Tier 4 multi-D in `fs-flux`.
- §5.9 hydraulic/pneumatic networks (`:1760-1769`). A funded companion lane covering compliant lines, accumulators, pumps/compressors, valves, **water hammer**, dissolved gas and cavitation, with "fluid bulk modulus, vapor pressure … typed material inputs, never generic constants".
- §5.10 matdb and tribology (`:1771-1874`).
- §5.12 degradation, life and reliability (`:1939-1979`). Paris/NASGRO, corrosion-fatigue, FORM/SORM baselines, RUL distributions and inspect/repair/retire policy. It says explicitly: "A standards formula earns `StandardConformance`; … Regulatory certification remains outside the evidence color system."
- §5.13 porous media (`:1981-2016`). Darcy/Brinkman, Klinkenberg and Richards are listed as planned.
- §3.8 entropy-stable compressible flux ledger (`:698-720`).
- §6 `fs-couple` v2 (`:2018-2080`). Superdense time, transactional windows (`propose → solve → audit → commit`), and typed identity (`EntityId`, `SourceByteId`, `WireContentId`, `ProblemSemanticId`; bare `ContentId` forbidden at authority boundaries).
- §7.3 `fs-qty` six base dimensions including mol, plus quantity kinds (`:2116-2144`). Absolute vs difference temperature, pressure vs stress, mass/molar bases.

### A.4 Epistemic type system (addendum Layer 2, `COMPREHENSIVE_ADDENDUM_TO_FRANKENSIM_PLAN.md:360-567`)

**Three colours (Proposal 3, `:366`).** Implemented as `fs_evidence::Color` (`crates/fs-evidence/src/color.rs:209-235`):

- `Verified { lo, hi }`: an interval bound.
- `Validated { regime: ValidityDomain, dataset }`.
- `Estimated { estimator, dispersion }`.

The composition rules are verified⊕verified→verified, validated stays validated only inside its regime, and anything⊕estimated→estimated. They are enforced by `compose` (`color.rs:848`) and `check_regime` (`:974`). Registry entry `evidence.colour-algebra` is at L2: "composition cannot outrank its weakest operand" (`capability-maturity.json`).

**Value carriers.**

- `Evidence<T>` (`crates/fs-evidence/src/lib.rs:927`) carries `value`, `qoi`, `numerical: NumericalCertificate`, `statistical`, `model: ModelEvidence`, `sensitivity`, `provenance: ProvenanceHash` and `adjoint_ref`.
- `Certified<T>` (`:964`) cannot be forged; its only constructor is `Evidence::certified`, and downgrading requires an explicit call.
- `ValidityDomain` is at `lib.rs:472` and `ModelCard`/`ModelRegistry` at `cards.rs:40,157`.
- `ClaimClass` (`claim_class.rs:9`) has eight claim families: RootOrEventTime, ShortHorizonReachability, ConservedQuantity, LocalStability, LongHorizonMeanLoad, BroadbandSpectrum, DutyCycleReliability, ExactLongChaoticTrajectory. The pipeline uses map cleanly: linepack balance is ConservedQuantity, surge limits are ShortHorizonReachability, integrity probability of failure is DutyCycleReliability.

**Objective epistemics (Proposal F, `:393`).** Loads, hazards and cost models are coloured evidence, and the headline number takes the colour of its weakest input. `fs-robust` implements `weakest_color`, `ColoredObjective` and `robust_optimum` (CVaR). For a pipeline gym this means demand and nomination forecasts, gas/NGL price paths, outage hazards and tariff schedules must be coloured inputs. An optimal dispatch under an Estimated demand forecast is itself Estimated.

**Other Layer 2 and adjacent proposals.**

- Falsifier pairing (Proposal 6, `:415`): no certificate ships without an executable falsifier portfolio.
- Goodhart Guard (D, `:537`): optimizer endpoints trigger escalated falsification. This is the defence against agents gaming the gym.
- Evidence packages (12, `:553`): `fs-package` plus the standalone `fs-checker` re-verify packages without rerunning; registered at L2.
- Value of information (C, `:726`): `fs-voi`.
- The flywheel (Layer 1, `:228-336`): certified speculation (9), tolerance-aware incremental recompute (2), version control for physics (10), and swarm memory with contracts and **tombstones** of falsified hypotheses (E).
- Declarative queries against physics (8, `:336`), for example "is max von Mises < 180 MPa at 95% for < $50". This is a natural gym query form.

**Capability maturity** (`docs/MATURITY_LEVELS.md`, enforced by `xtask check-maturity`) has five levels: L1 experimental, L2 numerically verified, L3 integrated e2e with a fresh retained receipt, L4 experimentally validated, L5 supported. Of the 27 registered capabilities, 10 are L1 and 17 are L2. **None is L3, L4 or L5** (`README.md:118-131`; `capability-maturity.json`). `thermal.conduction-solve` was demoted from L3 to L2 on 2026-11-24 because its receipt was stale. Neither fs-gas, fs-thermochem nor fs-matdb has its own entry: matdb appears only inside `cli.cooling-cht` and `cli.electrothermal` at L2.

### A.5 Agent interface (HELM, `COMPREHENSIVE_PLAN_FOR_FRANKENSIM.md:517-584`)

- **FrankenScript IR** (§11.1) is the canonical interface. It has isomorphic s-expression and JSON syntaxes and static admission before execution: six-base dimensional analysis, semantic quantity kinds, chart compatibility, budget feasibility and capability sufficiency. It is implemented in `crates/fs-ir` (53.7 k LOC, L6): `Node`/`Span`, `sexpr::parse/print`, `json::parse/print`, `Study::from_node`, `lower::lower` for high-level verbs, and `IrError` carrying "span + stable kind code + detail + fix hint". There is also a `machine` Machine-IR module (E0 PR-1 to PR-5).
- **The Five Explicits** (units, seeds, budgets, versions, capabilities) are mandatory on every op (`AGENTS.md:572`). `fs-ledger::begin_op` validates them field by field.
- **Sessions** (`crates/fs-session`, 26.9 k LOC). A `CapabilityToken` grants op globs, core-seconds, memory and wall time. A `Governor` enforces budgets. Submissions carry idempotency keys (`submission_request_id`). `estimate(study, cost_models, cores)` is a dry run returning p10/p50/p90 wall time. Long jobs are handled by `long_job`.
- **Errors as guidance** (`COMPREHENSIVE_PLAN_FOR_FRANKENSIM.md:565-569`) look like `{"error":"BudgetInfeasible","stage":…,"need":…,"have":…,"fixes":[{action, est_wall, est_qoi_impact}]}`. This is a good template for gym action rejection.
- **Design Ledger** (§11.2; `crates/fs-ledger`, L6, on FrankenSQLite). Six tables: artifacts, ops, edges, metrics, tune, events. Supports time travel `at(t)`, forkable worlds and `explain(artifact)`. **Maturity is L1**: four GC tests are red because of an upstream FrankenSQLite ON DELETE CASCADE ordering bug (`capability-maturity.json`, `ledger.design-ledger`).
- **`fs-plan`** provides `CostModel`, `ErrorLedger`, `TimeLedger` and `SealedCostModel`.
- **CLI** (`crates/fs-cli`, `README.md:311-423`): `frankensim validate|import|solve|run|compare|discover|study|report|package`. Experimental verbs include `cooling-network`, `cooling-cht` and `electrothermal`. Other CLI paths include `frankensim system <scene.json>` for lumped `fs-system` elements and a Python SDK that runs strictly out-of-process over JSON lines (ADPT-2026-07, `docs/QUICKSTART.md:193`).

### A.6 Operating rules that bind contributors (`AGENTS.md:233-330`, ratified 2026-11-09)

1. **Compose, do not enumerate.** Coupled physics lands only as one of three things:
   - an `fs-ports::Component`;
   - a connection or interface law;
   - an assembly description plus an oracle test.

   No new `*_with_*` pairing functions are allowed. The rule exists because `fs-couple/src` gained 822,563 lines in two weeks that way. `xtask check-enumeration` ratchets the count of `fn *_with_*`, `*Candidate` and `*Error` items against `enumeration-ratchet.json`.
2. **Behaviour is computed, never put in.** No rate, threshold or event time may be chosen from the expected result. Fitted values are named as fitted in their card.
3. **Source that was never compiled does not land on `main`.** Commit messages must include the exact compile/test commands and their results.
4. **Large files must not be written back after a partial read.** Big contracts are split into an index plus `contracts/part-NN.md` (fs-couple, fs-material, fs-lbm).
5. **No deletion without written owner approval** (RULE NUMBER 1, `:119`).

Two further rules:

- **RULE 1.1 (`:127`).** No run on any host may exceed 16 GiB RAM, 8 cores or 1 hour wall time without written owner approval. Every run starts under `timeout`. This directly bounds gym episode size if frankensim compute runs on the owner's machines.
- **ADPT-2026-07 (`:407-419`).** Foreign tools are allowed only as quarantined out-of-process adapter binaries, never as link-time dependencies.

### A.7 Naming and vocabulary conventions to copy

| Convention | Detail |
|---|---|
| Crate names | Flat `fs-*` namespace. Ambition tags `[S]/[F]/[M]`; `[F]/[M]` stays behind feature flags until Gauntlet evidence exists (`AGENTS.md`, "Ambition Tags"). |
| "Card" | Immutable data (`MaterialCard`, `InterfaceSystemCard`, `ConstitutiveModelCard`, `CorrelationCard`). |
| "Law" / "owner" | Executable code that consumes cards. |
| "Receipt" | A replayable record of a query or step (`PropertyUsageReceipt`, `Receipt`). |
| "Refusal" / "no-claim" | Typed failure; explicit boundary of what is not claimed. |
| "Estimated" | Colour label for model-form uncertainty. |
| "Source-bound" / "original" | Data stays bound to its source; "original" means the source's own law, unmodified. |
| Identity strings | Domain-separated, e.g. `org.frankensim.fs-matdb.property-claim.v1`. |
| Determinism classes | `docs/DETERMINISM_CLASSES.md`: one-host < same-ISA < cross-ISA. |
| Gauntlet tiers | G0 algebraic laws, G1 manufactured/analytic, G2 benchmark, G3 metamorphic, G4 chaos, G5 replay. |

---

## (B) Materials database deep dive

### B.1 Component map

| Piece | Layer | Role | Evidence |
|---|---|---|---|
| `crates/fs-matdb` | L1 | Immutable typed schema, fail-closed insertion, cards, interface cards, queries returning `Evidence<PropertySample>` + `PropertyUsageReceipt`, binary pack codecs, PCB laminate homogenization | 28 k lines incl. tests; `CONTRACT.md` 1,396 lines; deps only fs-blake3, fs-evidence, fs-ivl, fs-qty (`Cargo.toml`); 7-crate closure with **no asupersync/FrankenSQLite** |
| `crates/fs-matdb-store` | L6 | FrankenSQLite-backed discovery index plus a canonical-bytes vault: `open`, `ingest_bundle`, `seal_corpus`, `discover`, `evaluate_typed` (`src/lib.rs:965,1033,1198,1597,1560`) | 2,001 src LOC, `tests/store.rs` 1,915 lines; depends on `fsqlite` and `fs-material` |
| `crates/fs-material` | L3 | Executable laws (`LawNode` trait `src/graph.rs:178`, `LawRegistry` `:994`, `ConstitutiveGraph` `:1080`) and the card→physics bridge `state_point::ResolvedMaterialStatePoint` (`src/state_point.rs:843`, `at_query_point` `:906`) | 633,693 src LOC in 1,527 files; 491 test files; contract split into `contracts/part-01..04.md` |
| `crates/fs-mbd-material` | L3 | Compiles material plus volume moments into `fs-mbd` spatial inertia, with hydrostatics and creeping flow. Not a material DB. | `CONTRACT.md:1-15` |
| `xtask/src/matdb_pack.rs` | tooling | The **only** pack compiler: TSV/NASA-9/species/kinetics/constitutive/interface sources → `FSMATPK`/`FSINTPK`/`FSMCDPK`/`FSMODPK`/`FSSPCPK` | 8,951 lines; grammar doc `:1-44`; CLI `xtask/src/main.rs:8571` (`matdb-pack`) and `:8581` (`matdb-catalog`) |
| `data/matdb/seed-v1` | data | Human-reviewable sources. "Generated binary packs are deliberately not committed" (`README.md:4`). | 873 manifest-bearing card directories, 49 guide `.md` (44 `MINING_*.md`), 3,120-line README |
| `data/matdb/kitchen-v1` | data | 118 packs: foods, oils, dielectrics, kinetics, refrigerants, LPG gases, cookware surfaces | `constitutive.tsv`-heavy (2,466 `parameter` rows) |
| `data/matdb/textile-examples` | data | 2 synthetic FrankenTextiles JSON fixtures | `docs/FRANKENTEXTILES_INTEGRATION.md` |

### B.2 Schema (as implemented, `crates/fs-matdb/CONTRACT.md:110-…` and `src/`)

- **`PropertyKey`** (`src/lib.rs:581`): (name, `fs_qty::Dims`). Reusing a name with different dimensions refuses.
- **`Provenance`** (`:739`): source citation + license + optional artifact `ContentHash`. Empty source or license refuses: "a bare value is not a datum".
- **`ObservationDataset`** (`:779`): specimen/process record, method/instrument, observation artifact hash, covariance/censoring caveats, provenance. A claim with no observations is *citation-only* and can never be Validated-class downstream.
- **`PropertyValue`** (`:823`) has three forms:
  - `Scalar { value, dims }`;
  - `Curve { abscissa, abscissa_dims, knots, dims }` with strictly increasing abscissae and at least 2 knots;
  - `Surface2D { axes, axis_dims, samples, triangles, dims }`, which has analytical gradients and path queries (`CONTRACT.md:21-96`).

  Tensor components reuse these payloads.
- **`UncertaintyModel`** (`:946`): `Unstated` (admitted and marked, never laundered into a band), absolute `HalfWidth`, or `RelativeHalfWidth`, each with confidence in (0, 1).
- **`InterpolationPolicy`** (`:1010`): `LinearInside`, `ConstantWithinValidity` or `TabulatedOnly`. **Extrapolation is never implicit.**
- **`PropertyClaim`** (`:1024`): key + value + `fs_evidence::ValidityDomain` (the single validity type) + uncertainty + interpolation + observation refs + provenance. It is content-addressed over exact float bits.
- **`ClaimSet`** (`:1194`): append-only. Conflicting claims coexist, and fusion happens only as an explicit query-time policy.
- **`JointStatistics` and `NormalizationReceipt`.**
  - Covariance/correlation blocks are packed lower-triangle, PSD-checked and bound to observations.
  - A receipt records the hash of every source literal plus the affine `si = source*scale + offset` transform.
  - `query_joint` either returns the admitted covariance submatrix or names exactly why the correlation is unknown. "Assuming independence silently is not an output the API can produce" (`CONTRACT.md:13-19`).
- **Cards** (`src/cards.rs`): `LawId` (`:46`), `InitialStatePolicy` (`:51`), `ConstitutiveModelCard` (`:71`; law id/version, canonical dimensioned parameter block, `StateSchemaVersion`, validity, source hashes), `MaterialStateId` (`:428`; chemistry + phase + temper/process + revision) and `MaterialCard` (`:456`).
  - `assemble` (`:602`) creates revision 0 only.
  - `supersede` (`:631`) creates revision +1 bound to the predecessor's hash; the predecessor stays immutable.
  - `with_authored_scalar_overrides` (`:511`) derives a research successor marked as authored, which drops source uncertainty.
- **`InterfaceSystemCard`**: an *ordered* pair of surfaces with their medium, third body, environment and texture frame (contract §PR-3). Wetting is a solid–liquid–gas system, not a material pair.
- **Query** (`src/query.rs`):
  - `QueryPoint` (`:223`) holds named typed axes.
  - `SelectionPolicy` (`:310`) is `SingleClaimOnly` or `PreferObservationBacked`; two or more in-domain candidates cause a typed refusal.
  - Explicit pinning is available through `query_pinned` (`:1818`).
  - `PropertySample` (`:486`) carries value, dims, `QuantitySpec` and uncertainty.
  - `PropertyUsageReceipt` (`:506`) records schema, property, query point, axis quantities, **considered**, **in_domain**, **selected**, policy, decision, `observation_backed`, evaluator version and source hashes. `verify_receipt` (`:2030`) replays it.
  - `query_envelope_typed` proves the same claim covers an entire box. This is how "valid across 0–60 °C, 0–10 MPa" would be asserted.
- **Binary packs.** `FSMATPK\0` v1 (claims), `FSINTPK\0` (interface), `FSMCDPK\0` (named material card, v2 with nested model pack), `FSMODPK` (model cards) and `FSSPCPK` (species). Each has a `from_bytes_verified` that pins the whole-pack identity and byte-reproduces on decode (`CONTRACT.md:140-209`). The aggregate pack bound is 256 MiB.
- **Store** (`crates/fs-matdb-store/CONTRACT.md:15-120`).
  - It indexes for discovery only (`materials_with`, `valid_at`, `properties_of`).
  - Every evaluation decodes the canonical bytes and delegates to the same `ClaimSet::query` + `verify_receipt` path.
  - `seal_corpus` computes a domain-separated BLAKE3 digest; any drift refuses with `FS-MATDB-STORE-CORPUS-CHANGED`.
  - `discover(&DiscoveryRequest, &LawRegistry)` evaluates complete property/model bundles per candidate, and never borrows a property from another material condition.

### B.3 Source grammar (what you actually write)

The grammar is documented at `xtask/src/matdb_pack.rs:17-44`. A manifest begins with a header line, then records:

```
frankensim.matdb-manifest.v3
pack_id	steel-a572-grade50-millplate-ssab-reference
redistribution	permitted	<terms>
citation	<full citation + URL + access date>
license	<license id>
source	<logical-id>	properties.tsv	material-tsv-v1
property	<source-name>	<vocab-target>	<quantity-kind|dimensional>
axis	<source-axis>	<vocab-axis>	<kind>          # v3 adds axis kinds
```

**Manifest versions in the corpus.** v1 has 228 cards, v3 has 637, v5 has 3 (adds `sample` rows), v6 has 1 and v9 has 4 (adds `surface2d`).

**Source profiles.**

- `material-tsv-v1` (814 `properties.tsv`)
- `interface-tsv-v1` (35 `interface.tsv`)
- `species-v1` (10 + 2)
- NASA-9 (8 `nasa9.tsv`)
- `kinetics-v1` (first-order Arrhenius `k = A exp(−T_a/T)`)
- `constitutive-v1` (116 `constitutive.tsv`, mostly kitchen)

**`properties.tsv` record kinds across seed-v1** (counted with `cut -f1 */properties.tsv`): 2,696 `observation`, 5,545 `scalar`, 736 `curve`, 37 `sample`, 3 `surface2d`, 6,321 `uncertainty` and 30,393 `validity`. There are also a few `frame` and `joint` records.

Representative rows (`data/matdb/seed-v1/steel-a36-onlinemetals-reference/properties.tsv`):

```
observation	guide	A36 hot-rolled carbon steel, UNS K02600	Supplier product-guide reference values	<long caveat text>
scalar	yield-strength	guide,strength	tensile_yield_strength	328879922.88413084	Pa	constant
uncertainty	yield-strength	unstated	-	-	-	-
validity	yield-strength	engineering_reference_model	1	1	1
validity	yield-strength	source_specimens_matched	0	0	1
```

Temperature-dependent curve (`stainless-316-nist-cryogenic/properties.tsv`):

```
curve	thermal-conductivity-77-300k	nist-316-k-fit	thermal_conductivity	temperature	K	W/m/K	77:7.92,100:9.22,…,300:15.31	linear
```

Bounded uncertainty (several cards):

```
uncertainty	yield-strength	absolute	21.728	MPa	0.95	1
uncertainty	conductivity-fit	relative	0.015	1	0.95	1
```

Constitutive model card (`data/matdb/kitchen-v1/gases/lpg-propane-pr-eos/constitutive.tsv`):

```
frankensim.constitutive-source.v1
model	pr_eos	peng-robinson-pure	1	0	zero	bounded
parameter	pr_eos	critical_temperature	369.89	K
parameter	pr_eos	critical_pressure	4251200	Pa
parameter	pr_eos	acentric_factor	0.1521	1
parameter	pr_eos	molar_mass	0.0440956	kg/mol
parameter	pr_eos	peneloux_volume_shift	-4.739282e-06	m^3/mol
validity	pr_eos	T	200	2500	K
validity	pr_eos	P	10000	5000000	Pa
```

Species association (`seed-v1/methane/species.tsv`): `species CH4 16.04246 g/mol gas ideal-gas 100 kPa NASA-TP-2002-211556-reference-elements-298.15K-1bar`.

Interface card (`seed-v1/atkins-1964-ss304-ground-1p2um-vacuum-interface/interface.tsv`): `surface_a`, `surface_b`, `context` and then the claim grammar, for example a contact-resistance curve against `normal_pressure`.

Commands (`data/matdb/seed-v1/README.md:343,409,617`):

```
cargo run -p xtask -- matdb-pack --manifest data/matdb/seed-v1/<card>/manifest.tsv --out /tmp/<card>.fsmatpk
cargo run -p xtask -- matdb-catalog --search <term> --property <prop>
cargo run -p xtask -- matdb-catalog --pack <pack_id> [--at AXIS=V] [--range AXIS=LO:HI]
```

### B.4 Provenance and uncertainty model, in practice

- **License gate.** It is load-bearing at compile time, in the store, and on re-ingest. Observed license patterns include `Work-of-the-US-Government-Public-Use-Permitted`, `CC-BY-4.0`, `CC0-1.0-NIST-…` and `Attributed-Numerical-Facts-Only-No-Source-Document-License`. The last one is used for supplier and standards-derived values: "Selected attributed numerical facts … no source document, prose or table layout is redistributed" (A36/A572 manifests). This is the pattern that would let API 5L SMYS/SMTS numbers enter without redistributing the standard.
- **Validity axes encode epistemics, not just physics.** The A36 card gates every claim on `engineering_reference_model=1`, `source_specimens_matched=0`, `source_test_temperature_known=0` and so on. A consumer must explicitly accept "engineering reference, unmatched specimen" to use it. Its observation text forbids transfer to welded or heat-treated steel.
- **Uncertainty is mostly unstated.** 6,152 of 6,321 records are `unstated`, 166 are `absolute`, 2 are `bounded` and 1 is `relative` (counts from `awk` over the third column of the `uncertainty` records). UQ on material inputs will therefore mostly need franken_pipelines-authored distributions, flagged as authored.
- **Observation-backed vs citation-only** controls whether a downstream result can ever be Validated.
- **Joint covariance** exists in the schema but is rare in the data.

### B.5 Temperature (and other) dependence

- There are 736 curves in seed-v1. The common abscissae are temperature, normal pressure and frequency. Interpolation is `linear` (486) or `tabulated` (766); 5,029 scalars are `constant`.
- `Surface2D` (two coordinates, for example T and p) appears in 3 claims, with analytic gradients for solvers (`CONTRACT.md:21-96`).
- Path queries across simultaneous T and p changes are supported by `ClaimSet::query_path_pinned_typed` (`CONTRACT.md:73-90`).
- Most structural steel cards are single-temperature or temperature-unknown. Thermal curves are abundant (NIST cryogenic sets and the 316 warm set over 273–400 K).

### B.6 Versioning and citation

- There are three layers of versioning:
  - the manifest schema (`frankensim.matdb-manifest.vN`) and source schema (`frankensim.matdb-source.vN`);
  - pack wire formats (`FSMATPK` v1 and so on, with `normalized-material-card-pack.v2`);
  - `MaterialCard` revisions with `supersedes` content-hash lineage.
- Everything is content-addressed, BLAKE3 via `fs-blake3`.
- Usage receipts bind source hashes, and the store seal binds the corpus.
- Citation is a free-text but mandatory field. The convention is author, year, title, report or standard number, table, URL and access date.
- Binary packs are reproducible from the sources and are not committed. Mining's plan notes "matdb's pack schema is versioned upstream (v8 at `20463525d`)" (`/Users/jemanuel/projects/franken_mining/COMPREHENSIVE_PLAN_FOR_THE_DESIGN_OF_FRANKENMINING.md` §13.10). frankensim-side schema changes are therefore governed upstream changes.

### B.7 Inventory relevant to pipelines

**Family distribution of the 873 seed cards.** Classified heuristically by directory name with `scratchpad/scripts/classify.py`:

| Family | Cards |
|---|---|
| wood | 127 |
| mineral/solid thermochemistry | 98 |
| building/insulation/foam/ceramic/glass | 89 |
| copper/nickel/other metals | 86 |
| aqueous species | 61 |
| polymers/adhesives | 56 |
| gas species/transport/NASA-9 | 42 |
| steels/irons | 34 |
| Al/Mg/Ti | 31 |
| interfaces | 31 |
| instrument strings/varnish | 27 |
| composites | 14 |
| oils/lubricants/coolants | 10 |
| elastomers | 7 |
| other | 160 |

**Property vocabulary (top terms, from manifest `property` records).** thermal-conductivity 275, density 248, specific heat 241, molar-mass 126, standard molar formation enthalpy 123, formation Gibbs 109, standard molar entropy 81, tensile-strength 74, Young's modulus 46, electrical resistivity 39, yield strength (various) about 15, Poisson 23, emissivity 11, Charpy (one "strict lower guideline bound", on a polymer), creep strain rates (2), surface tension, sound speed, viscosity (dynamic/kinematic/Sutherland). The corpus is thermal- and thermochemistry-heavy.

**Present and useful (directory names under `data/matdb/seed-v1/`):**

- **Carbon and structural steels:**
  - `steel-a36-onlinemetals-reference`;
  - `steel-a572-grade50-millplate-ssab-reference`, with `tensile-yield-strength-specified-minimum`, `tensile-strength-specified-minimum` and `elongation-at-break-specified-minimum` on axes `plate-thickness`, `plate-width` and `gauge-length` — the best API 5L template;
  - `steel-a500-grade-c-hss-sti-2021`, `steel-a572-grade50-rate-murray2020`, `steel-a992-web-rate-murray2020`;
  - `steel-1018-…`, `steel-4130-sheet-normalized-mil-hdbk-5j`, `aisi-1045-cold-drawn`, `aisi-4140-rc33`, `aisi-52100…`, `aisi-9310…`;
  - `carbon-steel-cast-c033-nbs-c447` (Brinell only);
  - `nickel-steel-fe2p25ni/fe5ni/fe9ni-nist-thermal-reference`.
- **Stainless, nickel and copper alloys:**
  - `stainless-304-nist-cryogenic`, `stainless-304l-…`, `stainless-316-…` (three sets), `stainless-14401-thyssenkrupp-2017`, `stainless-14404-thyssenkrupp-reference` (316L), `stainless-347…`, `stainless-310…`, `stainless-17-4ph-h1025…`, `stainless-301…`;
  - `inconel-625-special-metals-2013`, `inconel-718…`, `inconel-x750…`, `monel-400-special-metals-2005`, `nickel-200/201…`, `cupronickel-c70600-cda-reference`.
- **Polymers (pipe and liner adjacent):**
  - `hdpe-dr720-abbasgholi2022` (density, Cp, diffusivity, derived k);
  - `ldpe-2420e02…`, `lldpe-22b02…`, `sabic-ldpe-2102tx00`;
  - `ensinger-tecafine-pe300/pe1000…` (modulus, yield);
  - `pp-zr340r…`, `mcam-proteus-homopolymer-pp…`, `iplex-pvc-u-pipe-engineering-reference`;
  - `ensinger-tecamid-6/66/12…` (PA6/66/12), `ensinger-tecaflon-pvdf-natural`, PTFE, PEEK;
  - FSRI cone-calorimetry polymers (`fsri-hdpe/ldpe/pp/pvc/nylon-unconditioned-…`).
- **Elastomers (seal adjacent):** `parker-n0674-nbr-2024` (density, tensile, elongation, stress at unit strain, compression set at 100/125 °C), `n0602-001-nitrile-jp8-compatibility`, `parker-e3609-epdm-2023`, silicones (`dowsil-732…`), `smooth-on-vytaflex40…`.
- **Concrete, cement, rock:** `concrete-normalweight-cfast-sp1041`, `concrete-nsc-mix-iv-nistir6475`, `quikrete-5000-concrete-1007-2022`, `cement-mortar-…`, `granite-jining-chen-yin-2024`, quartz and calcite. These are thermal or compressive only; no soil cards exist.
- **Fluids and gases:**
  - `water-liquid-iapws-sr6-08`, `water-vapor-…` (NASA-9, Sutherland, IAPWS transport), `air-dry-ussa1976`, `nist-srm-1720-northern-continental-air`;
  - `methane` (molar mass only);
  - `carbon-dioxide-nasa9-mcbride2002`, `carbon-dioxide-transport-laesecke2017-huber2016`;
  - nitrogen, oxygen, argon, helium (NASA-9 and Lemmon transport), carbon monoxide, `sulfur-hexafluoride-nasa9…`;
  - `hydrogen-sulfide-aqueous-nbs1989` (an aqueous species, not a gas EOS);
  - `nasa-cr-115153-water-ethylene-glycol`, gear and bearing oils, `shell-heat-transfer-oil-s2-2011`.
- **Kitchen-v1:** Peng–Robinson model cards for propane, n-butane and the refrigerants R290, R134a, R404A, R448A and **R744 (CO₂)**, plus LPG species. The PR card shape is reusable for C1–C7+ natural-gas components.
- **Embedded in code:** GRI-Mech 3.0 (53 species, NASA7 converted to NASA-9; `crates/fs-thermochem/src/kinetics/gri30.rs:1-25`). This includes ideal-gas Cp/h/s for CH₄, C₂H₆, C₃H₈, N₂, CO₂, H₂O, H₂, CO, O₂ and Ar at 300–3000 K, but not as matdb cards.

**Absent (pipeline-critical):**

- **Line pipe:** API 5L PSL1/PSL2 grades B, X42 through X80 (and X100/X120); ASTM A106/A53/A333/A333-6; weld metal and HAZ.
- **CRAs and pipe products:** duplex 2205, super duplex 2507, 13Cr/S13Cr, clad and lined pipe, coiled tubing.
- **Polymer pipe:** PE2708/PE3408/PE4710/PE100 pipe-grade resins with HDB/MRS and SDR; PA11/PA12 for flexible pipe and liners; PVDF barrier with permeation data; RTP and composite spoolable pipe.
- **Coatings and insulation:** FBE, 3LPE, 3LPP, coal-tar enamel, asphalt enamel, tapes, heat-shrink sleeves, concrete weight coating, PUF or syntactic insulation for pipe.
- **Cathodic protection:** galvanic anode alloys (Mg, Zn, Al-Zn-In) with driving potential and capacity, MMO and impressed-current anodes, coke breeze.
- **Ground:** soil and backfill thermal, mechanical, resistivity and corrosivity data.
- **Hydrocarbons and products:** NGL and condensate components, C7+ pseudo-components, crude oils and refined products (API gravity, viscosity–temperature, pour and wax appearance point), produced water and brines.
- **EOS cards:** H₂S, C₂H₆ and i/n-C₄₊ for natural gas (only kitchen propane and n-butane exist).
- **Fracture and fatigue data:** CVN energy and K_IC/J_IC; Paris constants for line pipe in air or sour service; S-N weld classes (DNV/BS 7608); SSC/HIC test data.
- **Interfaces:** pipe-wall equivalent roughness as an interface card (it is currently an *authored solver input*, deliberately never inferred from a material; see `crates/fs-gas/CONTRACT.md:4358`).

franken_mining independently recorded the same class of gap for its domain: "The matdb seed corpus has no rock, ore, soil or tailings bundles" (mining plan §13.9 item 11).

### B.8 Exactly how a new family would be added

Steps, which apply to all of the examples below:

1. Create one directory per **named material condition**. Do not create one per grade label. For example, `api5l-x65-psl2-q-<mill>-<year>-<source>/` should carry `manifest.tsv` (v3, or v9 if a T–p surface is needed) and `properties.tsv`. Grade-level minima and measured coupons go in **separate** packs or claims, and conflicts are kept: "Conflicting observations remain separate `PropertyClaim`s" (`COMPREHENSIVE_PLAN_TO_EXTEND_FRANKENSIM_TO_NEW_DOMAINS.md:1797-1801`).
2. Fill in the manifest:
   - `citation`: standard or source, table, edition, URL, access date;
   - `license`: the actual redistribution basis. For API 5L the realistic one is `Attributed-Numerical-Facts-Only-…`, which A36/A572 already use; for open data use the CC/USG patterns;
   - `redistribution`: `permitted` with terms;
   - `property` records mapping source names onto vocabulary targets (reuse existing names such as `tensile-yield-strength-specified-minimum` where they fit);
   - `axis` records with kinds (`absolute-temperature`, `dimensional`, and so on).
3. Write `properties.tsv` with:
   - `observation` rows that state specimen, process, delivery condition (for example PSL2 `Q`/`M`/`N`), orientation, test standard and what may not be transferred;
   - `scalar`/`curve`/`sample`/`surface2d` claims with explicit units;
   - `uncertainty` rows, stated where the source supports it, otherwise `unstated`;
   - `validity` rows on every axis that matters (wall thickness range, test temperature, PSL, product form, `engineering_reference_model`, `source_specimens_matched`).
4. For **laws** rather than numbers, add `constitutive.tsv` (`frankensim.constitutive-source.v1`) with `model`/`parameter`/`validity` rows. Examples: a Ramberg–Osgood or Y/T stress–strain law, a Paris/Walker fit in the normalized form `fs-material` expects (`crates/fs-material/src/fatigue/crack_growth.rs:1-37`), a PE rate-process-method HDB law, or a Peng–Robinson component card. An executable law must exist in L3 (an `fs_material::graph::LawNode` registered in a `LawRegistry`) before `discover` can admit it: "the CLI registers no executable law yet, so nothing is admitted as a model" (`README.md` command table, `discover`).
5. For **surfaces and coatings**, use `interface.tsv` (`interface-tsv-v1`) with exactly one `surface_a`, `surface_b` and `context`. Examples:
   - FBE on X65 grit-blasted, in soil at a given temperature, giving cathodic disbondment radius versus time and potential;
   - pipe–soil axial friction factor for a 3LPE surface in sand;
   - pipe wall/gas equivalent roughness.
6. Compile with `cargo run -p xtask -- matdb-pack --manifest <dir>/manifest.tsv --out <pack>`. Inspect with `matdb-catalog --pack … --at temperature=… --range …`. Ingest with `MaterialStore::ingest_bundle` and then `seal_corpus`.
7. Add a consumer test that queries through `ResolvedMaterialStatePoint` (`crates/fs-material/src/state_point.rs:1-9`) at an explicit condition. Per Operating Rule 3, any data a test reads is covered by that test.

Worked sketches:

- **API 5L X42–X80 (PSL2).**
  - One grade-minimum pack per grade or delivery condition: SMYS, maximum YS, SMTS, maximum Y/T, minimum elongation formula inputs, and CVN minimum as a `sample` keyed by size and temperature. Validity axes: wall thickness band, `psl`, `delivery_condition`, `test_temperature_known`.
  - Separate measured-coupon packs from open literature (for example published X65/X70 tensile and CVN datasets) with stated uncertainty.
  - Elastic and thermal properties come from existing generic carbon-steel cards only if the consumer explicitly accepts the condition mismatch. The A36 card's observation text forbids silent transfer.
- **Coatings (FBE/3LPE).** Bulk claims cover density, k, Cp, dielectric strength and volume resistivity, which are CP-relevant. Interface claims cover adhesion, cathodic disbondment and soil stress. Validity covers temperature (for example an FBE Tg window), thickness and cure.
- **Elastomer seals (NBR/HNBR/FKM/FFKM).** Hardness, compression-set curves versus T (the NBR N0674 card is the template), swell in named fluids as an interface/compatibility claim (the `n0602-001-nitrile-jp8-compatibility` card is a fluid-compatibility precedent), rapid gas decompression ratings as a `sample`, and a T range.
- **PE gathering pipe.** Resin density and k; MRS/HDB as a law card (log-stress versus log-time with T); SCG (PENT/NCLS) as samples; SDR and pressure-rating axes; and squeeze-off and RCP data.
- **Natural-gas components.** One Peng–Robinson `constitutive-v1` card per component (Tc, Pc, ω, M, optional Peneloux shift), plus `species-v1` molar mass, plus NASA-9 (from NASA TP-2002-211556 or GRI30, both redistributable). Binary interaction parameters (kij) need a new mixture-pair card form, which does not exist yet. GERG-2008/AGA-8 coefficient sets would be `constitutive-v1` model packs whose executable law must be written in `fs-thermochem` (L1) or `fs-material`.

**Where the cards live.** There are three options:

- **Upstream PR into `data/matdb/seed-v1`.** This needs redistributable sources and is governed by upstream review and Operating Rule 3. frankensim has accepted domain tranches this way: the mining guides `data/matdb/seed-v1/MINING_*.md` landed upstream in Nov 2026, for example `git log` → `d6094c1a87 2026-11-02 feat(matdb): complete tenorite acid leaching…`.
- **franken_pipelines-local sealed corpus in the identical TSV grammar.** Compile it with the pinned upstream `xtask` to get byte-identical BLAKE3 packs. This is preferred for proprietary operator data such as mill test reports and ILI-derived properties.
- **A JSON "format-compatible" clone (mining's approach).** Not recommended, because it is not actually compatible (§E.4).

---

## (C) Per-crate capability table (pipeline-relevant)

Legend:

- **LOC** is src lines; **T** is test files.
- **Maturity** cites the registry entry if any, otherwise contract evidence.
- No surveyed crate contains `todo!()`, `unimplemented!()`, `TODO` or `FIXME` in `src/` (count from `rg`), so stub detection has to rely on CONTRACT no-claims and feature gating rather than markers.
- **Several crate names are false friends** (flagged).

### C.1 Data, units, evidence

| Crate | Layer | Purpose | LOC / T | Maturity evidence | Reusable types | Pipeline relevance |
|---|---|---|---|---|---|---|
| fs-qty | UTIL | Compile-time `Qty<m,kg,s,K,A,mol>`, runtime `QtyAny`, SI parser, semantic kinds, chemistry metadata | 8,950 / 2 | CONTRACT 296 lines; nightly `generic_const_exprs` | `Qty`, `Dims([i8;6])` (`src/lib.rs:42-50,245`), aliases `Pressure`, `MassFlowRate`, `MolarMass`, `Amount` (`:448-517`); `QtyAny`; `semantic` | High. **Parser is SI-only**: m, kg, s, K, A, mol, N, Pa, J, W, V, H, Ohm, S, F, T, Hz, L, min, h, rad, deg, % plus SI prefixes (`src/parse.rs:300-372`). No psi/bar/ft/in/mi/bbl/scf/MMscfd/Btu/°F/lbm/day. |
| fs-evidence | UTIL | Evidence/Certified, colours, model cards, validity domains, claim classes | 37,120 / 16 | `evidence.colour-algebra` L2 | `Color`, `Evidence<T>`, `Certified<T>`, `ValidityDomain`, `ModelCard`, `ClaimClass`, `compose`, `check_regime` | Core: every gym observation should be `Evidence<T>`. Contains large irrelevant `cinematic*` modules. |
| fs-matdb | L1 | Material data (§B) | ~13 k src | Covered under `cli.cooling-cht` L2 only | §B.2 | Core |
| fs-matdb-store | L6 | SQL discovery plus sealed vault | 2,001 / 2 | contract | `MaterialStore`, `CatalogPack`, `DiscoveryRequest` | High (corpus sealing) |
| fs-material | L3 | Executable constitutive laws, card→state bridge, identifiability | 633,693 / 491 | contracts part-01..04; no registry entry | `LawNode`, `LawRegistry`, `ConstitutiveGraph`, `ResolvedMaterialStatePoint`, `fatigue::crack_growth` (Paris/Walker), `fatigue::{strain_life, critical_plane::{fatemi_socie, findley, miner}}`, `plastic::{chaboche, voce, hill, porous}`, `ductile::source::johnson_cook`, `creep`, `cohesive`, `fluid_transport::{laminar_pipe, rheology::{pipe, annular, slit, yield_stress}}` (Herschel–Bulkley), `cavitation::{vapor, dissolved_gas}`, `phase::water` (IAPWS regional), `thermochemical_gas::nonideal` (PR) | Medium-high: fatigue/fracture laws, waxy-crude yield-stress pipe flow, IAPWS water. `coating.rs` is viscoelastic films for violin varnish, **not** pipe coatings. |
| fs-mbd-material | L3 | Material + volume → rigid-body inertia | — | contract | `resolve_body` | Low |

### C.2 Thermodynamics and fluids

| Crate | Layer | Purpose | LOC / T | Maturity evidence | Reusable types | Pipeline relevance |
|---|---|---|---|---|---|---|
| fs-thermochem | L1 | Species, NASA-9, mixtures, EOS, phase equilibrium, kinetics algebra | 113,871 / 4 (+ inline tests) | CONTRACT 4,636 lines; no registry entry; **8-crate closure, no asupersync** | `eos.rs` ideal gas `Z=1` (`src/eos.rs:1-7`); `eos::peng_robinson` with quadratic mixing, all cubic roots, fugacity (`peng_robinson.rs:1-8`); `flash` (PT VLE, Wilson K + tangent plane, `flash.rs:1-6`); `stability`, `saturation`, `phase_screen`, `caloric`/`partial_caloric` (departures); `eos::density` (Cp−Cv, sound speed from ρ(T,p) derivatives); `water.rs` IAPWS SR1-86 saturation; `transport.rs` Wilke viscosity mixing; `kinetics::gri30` | **Very high.** Base for gas composition and Z, HHV, dew point, NGL flash and JT. Missing GERG-2008/AGA-8/SRK, LBC/Pedersen viscosity, hydrate model. |
| fs-gas | L3 | Conservative gas dynamics and finite-rate reactors | 225,665 / 45 | CONTRACT 10,401 lines; `experimental-euler` gated; "All 154 focused native gas library tests pass on the pinned nightly" (`CONTRACT.md:1228-1229`); several later sections say native compile was unavailable (e.g. `:5996-5998`) | `dynamics::{FrozenGas (src/dynamics/eos.rs:40), Euler1d (evolve.rs:199), GasNetwork1d (network.rs:207), Plenum}`; `dynamics::nonideal::{RealGas (nonideal.rs:150), RealGasEuler1d (nonideal/evolve.rs:81)}` with PR and MUSCL on nonuniform meshes (`CONTRACT.md:386-397`); `multicomponent::{MixtureNetwork1d (network.rs:236), network::valve::Orifice (valve.rs:122), DissipatingNetwork1d, ReactingNetwork1d}`; wall drag Linear/Darcy/LinearQuadratic (`:3952-4000`); `CircularTurbulentWall` Colebrook, Re 4e3–1e8, ε/D ≤ 0.05, **Mach ≤ 0.3** (`:4344-4380`); pressure-actuated valves (`:5217-5240`); `material::phase_throttle` JT throttling (`:201-229`); `material::phase_machinery::adiabatic_mixture_machine` compressor/expander with authored η (`:5950-5999`); converging-nozzle choking (`:9765`); gravity-aware networks (`:5307`) | **Very high.** The nearest thing to a transmission-line transient engine. Constraints: explicit SSP-RK2 under an acoustic CFL; `MAX_EULER_CELLS = 1,048,576` (`src/dynamics.rs:51`); `MAX_NETWORK_BRANCHES/PLENUMS = 4096` (`network.rs:39-41`); plenum-only junctions; frozen ideal gas in `GasNetwork1d`; no implicit/isothermal network solver; no compressor maps. |
| fs-airflow | L3 | Fan curves, loss networks, certified operating points, liquid hydraulic graphs with PHS inertance, Colebrook, pumps, gravity, porous Darcy | 162,020 / 168 | CONTRACT 7,037 lines; registry: indirectly `cli.cooling-cht` L2 | `FanCurve` (`src/lib.rs:136`) with affinity scaling; `solve_operating_point` (interval Newton); `MaterialFlowResistance::circular_turbulent` (`CONTRACT.md:954-985`); `InertialGraph` + `TurbulentPipeLoss` (`:1-33`); `FiniteLiquidLoop` (`:1195-1240`); pump head-data matching (`src/graph/thermal/medium/series/hydraulic/pressure/pump.rs`); `PowerLimitedPumpOperatingPoint` | **High for liquid lines (steady/quasi-steady).** No compressible storage or water hammer (`CONTRACT.md:463`); a reversing flow refuses across transition (`:19-21`). Mining plans to bridge it later for ventilation. |
| fs-duct | L3 | 1-D viscothermal duct acoustics (musical), now with liquid/real-gas media and compliant walls | 119,715 / 58 | CONTRACT 5,923 lines | Transfer matrices; `WallModel`; `relaxation::RelaxingWaterDuct`; `FrozenHomogeneousMixture` | Medium: frequency-domain line resonance and surge screening. Explicitly **not** finite-amplitude water hammer (`src/fluid.rs:22`; `CONTRACT.md:320-322`). |
| fs-multiphase | L3 | Pool boiling/condensation closures, kitchen vessels, PR refrigeration cycle components | 10,326 / 3 | CONTRACT 271 lines | `BoilingCurveV1`, `CondensationModelV1`, `cycle::{RefrigerationCompressorComponent, ExpansionThrottleComponent, CondenserEvaporatorHXComponent}` | Low-medium: a cycle pattern for refrigeration/JT plants. **Not pipe multiphase flow** (no flow-pattern maps or holdup). |
| fs-porous | L3 | 1-D ALE deformable multiphase reactive porous solver (food/drying) | 12,053 / 2 | CONTRACT 234 lines | `solver1d`, `PorousBody1d` Component | Low (soil moisture or storage-reservoir analogues only) |
| fs-thermal | L3 | Enthalpy timelines, thermal networks as a Component | 122,378 / 3 | CONTRACT 4,820 lines | `component::ThermalTimeline`, implicit conduction graph | Medium: lumped soil/pipe/insulation thermal networks |
| fs-conduction | L3 | Steady (plus transient enthalpy) FEM conduction on tet complexes with card-backed k(T), contact, radiation | 110,406 / 240 | `thermal.conduction-solve` **L2** (demoted from L3 on 2026-11-24) | conduction solve, receipts | Medium: 2-D/3-D buried-pipe soil heat loss if soil cards are added (no shape-factor shortcut exists) |
| fs-convection | L3 | 12 validity-gated Nusselt `CorrelationCard`s (Dittus–Boelter, Gnielinski, Sieder–Tate, Churchill–Bernstein, Churchill–Chu, Shah–London…) | 9,179 / 17 | CONTRACT 889 lines | `CorrelationCard` | Medium: inside-film coefficients; mining copies the `CorrelationCard` pattern |
| fs-flux | L3 | Multi-D incompressible NS (H(div), divergence-free) | 236,198 / 99 | CONTRACT 12,174 lines | — | Low (station piping CFD) |
| fs-lbm | L3 | Lattice Boltzmann | 349,216 / 363 | — | — | Low |

### C.3 Structures, integrity, tribology, electromagnetics

| Crate | Layer | Purpose | LOC / T | Maturity evidence | Reusable types | Pipeline relevance |
|---|---|---|---|---|---|---|
| fs-solid | L3 | Elasticity through finite-strain hyperelasticity, B-bar, CutFEM, plasticity, shells (surrogate), fatigue/crack growth, stability/Koiter | 217,358 / 483 | CONTRACT 14,413 lines | `linear3`, `plastic3`, `fatigue::crack_growth`, `loads3::transient::crack_growth`, `stability`, `koiter` | Medium: local FE for dents/branches. No pipe elements (Barlow/hoop, ovalization, ELBOW), no burst or B31G. |
| fs-tribo | L3 | Dry contact, Hertz/Mindlin, Stribeck, journal bearings, rolling loss | 62,386 / 56 | CONTRACT 3,609 lines | — | Low: no erosion (Finnie/Oka/DNV-RP-O501); Archard is a mining lift candidate. |
| fs-em | L3 | Planar magnetostatics, eddy currents, electrothermal | 157,798 / 232 | `cli.electrothermal` L2 | — | **Not cathodic protection**: no electrolyte potential with Tafel/Butler–Volmer BCs; the only Nernst hits are osmosis/diffusion. |

### C.4 Composition, control, time, solvers

| Crate | Layer | Purpose | LOC / T | Maturity evidence | Reusable types | Pipeline relevance |
|---|---|---|---|---|---|---|
| fs-ports | L3 | Port vocabulary plus the **Component contract v0** | 12,529 / 7 | CONTRACT 523 lines; 11-crate closure incl. asupersync | `Component` trait (`src/component.rs:1537`: `ports`, `class`, `stored_energy_j`, `stored_mass_kg`, `stored_carried_quantity`, `carried_production`, `reaction_basis`, `limit_dt_s`, `next_event_s`, `propose`, `admit`, state codecs); `Class` (`:1431`); `PortSchema`, `StreamPort`, `WindowAuditReport` | **Core integration seam** for pipeline components (pipe segment, compressor, valve, storage) if frankensim is linked |
| fs-system | L3 | Composition kernel: atomic publication, interface solve, step negotiation, energy/mass/entropy window ledger | 32,855 / 41 | `coupled.multiphysics` **L1**; "Component contract … v0 until five kernel slices pass" (`CONTRACT.md:3-8`) | `SystemBuilder` with `common_effort`, `common_flow`, `bond`, `transformer`, `power_map` (`CONTRACT.md:23-80`); `elements::{node, resistance, stream, controlled_source, kitchen::utilities}` (includes a natural-gas service regulator `:834`) | **High as a pattern**: an effort/flow junction network is exactly a pipeline network |
| fs-couple | L3 | Legacy pairings plus the port-thermodynamic bus | 1,045,887 / 1,547 | `coupled.multiphysics` L1; the enumeration ratchet freezes growth | — | Avoid; frankensim itself is migrating off it |
| fs-control | L3 | Synchronous d/q motor current controller only | 971 / 5 | CONTRACT 95 lines | `SynchronousCurrentController` | **Low**: no PID, pressure/flow control, override selectors, ESD or SCADA |
| fs-time | L3 | Symplectic, Lie-group, generalized-α, IMEX, exponential, adaptive integrators | 32,506 / 44 | CONTRACT; plan notes implicit integrators were dense-only (`EXTEND…:194`) | `verlet_*`, `lie::*`, IMEX, RK45 | Medium |
| fs-solver | L3 | Resumable matrix-free CG/MINRES/FGMRES, Newton–Krylov, block operators, p-multigrid | 12,345 / 23 | `solvers.krylov` L2 | `LinearOp`, `CgState`, `FgmresState`, `NewtonKrylovState`, `LinearSystemVerifier` | High: implicit network solves |
| fs-sparse | L1 | CSR/BSR/SELL, deterministic assembly, AMG, supernodal LDLᵀ + AMD, PCG | 9,854 / 8 | `numerics.sparse-assembly` L2; 1-crate closure | `Coo`, `Csr`, direct LDLᵀ, `Precond` | High: nodal Jacobians. Mining lifted it. |
| fs-la | L1 | Dense LA, factorizations, eigensolvers | 22,946 / 25 | — | — | Medium |
| fs-ad | L1 | Forward-mode duals, `Real` trait | 2,917 / 2 | — | dual numbers | Medium |
| fs-adjoint | L3 | IFT adjoints, revolve, gradient gate | 10,125 / 7 | `gradients.adjoint-verification` L2 | gradient gate | Medium: adjoint-based optimization of pressure setpoints |

### C.5 UQ, inference, optimization, governance

| Crate | Layer | Purpose | LOC / T | Maturity evidence | Reusable types | Pipeline relevance |
|---|---|---|---|---|---|---|
| fs-uq | L4 | Karhunen–Loève, PCE, QMC, MLMC, LHS, seismic Kanai–Tajimi, chance constraints | 15,887 / 37 | CONTRACT 584 lines | `KlExpansion` (dense, isotropic), `fit_pce`, `mlmc_estimate`, `seismic::KanaiTajimi`, `chance_constrained_min` | Medium-high: demand/price UQ, seismic hazard |
| fs-assimilate | L4 | Linear-Gaussian beliefs, point sensors, robust observations, EnSRF (`nonlinear/ensemble.rs`) | 14,242 / 17 | CONTRACT 800 lines | `Belief`, `Observation`, `point_sensor`, `assimilate_all` | High: SCADA state estimation. Mining lifted EnSRF. |
| fs-voi | L4 | Value of information and ranking-flip probabilities | 1,723 / 2 | asupersync-free | `DesignEstimate`, `ranking_flip_probability`, `action_value` | Medium-high: inspection prioritization |
| fs-eproc | L4 | Betting e-processes, confidence sequences, e-BH | 1,399 / 7 | asupersync-free | `BettingEProcess`, `PairwiseRace`, `GaussianMixtureCs` | High: anytime-valid leak alarms and agent racing |
| fs-robust | L4 | CVaR and weakest-input colours | 570 / 1 | asupersync-free | `empirical_cvar`, `ColoredObjective`, `robust_optimum` | High: risk-aware dispatch |
| fs-surrogate | L4 | POD, DMD/Koopman, DEIM, conformal bands, certify-or-escalate | 13,448 / 7 | 1-crate closure | `pod`, `conformal_band`, `certify_or_escalate`, `koopman::dmd` | High: fast hydraulic surrogates for the gym |
| fs-opt | L4 | Optimization problem IR (typed graphs, manifolds) | 17,562 / 20 | CONTRACT | `ProblemBuilder`, `Problem::admit` | Medium |
| fs-ascent | L4 | L-BFGS, trust-region Newton–Krylov, augmented Lagrangian, Riemannian, Pareto | 22,692 / 53 | CONTRACT | `LbfgsState`, `trust_region_newton`, `augmented_lagrangian`, `pareto::*` | Medium: fuel-minimizing compressor scheduling |
| fs-dfo | L4 | CMA-ES, BIPOP, Nelder–Mead | 17,557 / 32 | — | — | Medium |
| fs-regime | L3 | Buckingham-π, scaling, solver-validity model cards | 2,277 / 2 | CONTRACT; `scaling.rs:25` placeholder per plan B5 | `pi_groups`, `standard_groups`, `assess` | Medium: Re/Ma/Fr regime gating |
| fs-scenario | L3 | Typed BCs, time signals, frames, payloads, assemblies | 51,238 / 33 | CONTRACT 2,043 lines | `signal::TimeSignal`, `payload`, `assembly` | Medium: boundary nominations and time series |
| fs-ledger | L6 | Design ledger on FrankenSQLite | 39,440 / 16 | `ledger.design-ledger` **L1** (red GC tests) | `Ledger`, `begin_op`, `put_artifact`, `record_metric` | High pattern, risky dependency |
| fs-session | L6 | Capability tokens, governor, idempotency, estimate | 26,913 / 10 | CONTRACT 1,010 lines | `CapabilityToken`, `Governor`, `estimate` | High pattern (gym API) |
| fs-plan | L6 | Cost/error models, Error/Time Ledger | 12,882 / 6 | CONTRACT | `CostModel`, `ErrorLedger`, `TimeLedger` | Medium |
| fs-ir | L6 | FrankenScript IR | 53,654 / 26 | CONTRACT 1,877 lines | §A.5 | High pattern (action language) |
| fs-cli | L6 | `frankensim` binary | 145,110 / 232 | `cli.cooling-cht`/`cli.electrothermal` L2 | verbs (§A.5) | Out-of-process use |
| fs-package / fs-checker | L6 | Evidence packages and standalone checker | 10,085 / 4; 4,090 / 3 | `evidence.packaging` L2 | `fs-checker` CLI | High for audit/regulatory-style deliverables |
| fs-vvreg | UTIL | V&V benchmark registry with pinned editions and licenses | 21,414 / 19 | 20 Level-A thermal rows; all capped `Estimated` | — | Pattern for pipeline benchmark corpora |
| fs-govern | UTIL | Machine-readable doctrine, proposals and risk | 24,895 / 25 | — | `adapter_policy` | Low |
| fs-schedule-e2e | L6 | Max-plus makespan plus Estimated VOI | 480 / 1 | thin | `Study`, `run_campaign` | Low (pattern) |
| fs-wedge | UTIL | Go-to-market vertical ranking data | 6,054 / 1 | — | — | None (no pipeline vertical) |
| fs-marquee | L6 | SDF shape-optimization demo | 5,283 / 10 | — | — | None |

### C.6 False friends and other names

| Crate | What the name suggests | What it actually is |
|---|---|---|
| fs-geocon (L4, 1,341 LOC) | Geotechnical constraints | **Geometric** constraints: min-thickness, draft, envelopes, certified volume |
| fs-vessel (L6, 6,153 LOC) | Pressure vessel | The **laminar-pour carafe** flagship (`CONTRACT.md:1-3`) |
| fs-atmo (L2, 15,139 LOC) | General atmosphere model | Wright-Flyer atmosphere (log-law wind, turbulence). Marginal relevance. |
| fs-claim | Claim crate | **Does not exist**. Claims live in `fs-evidence::claim_class`, `fs-package`, `fs-govern` and JSON registries (`kitchen-claims.json`, `instrument-claims.json`). |

---

## (D) Gap list: what franken_pipelines needs that frankensim lacks

Owner key:

- **UP**: should land upstream in frankensim (generic physics or data that other verticals benefit from).
- **LOCAL**: franken_pipelines-owned (domain-specific, operational, commercial, regulatory, or needs proprietary data).
- **BOTH**: a generic kernel upstream plus a domain wrapper locally.

Difficulty: S (days), M (1–3 weeks), L (1–3 months), XL (quarter or more, research risk).

### D.1 Thermodynamics, fluids, PVT

| # | Gap | frankensim status (evidence) | Owner | Diff. |
|---|---|---|---|---|
| 1 | GERG-2008 (ISO 20765-2) and AGA-8 DETAIL/GROSS EOS; custody-grade Z, density, sound speed | Absent (0 hits for `GERG`, `AGA8`). Ideal `Z=1` plus PR only (`fs-thermochem/src/eos.rs:1-7`, `eos/peng_robinson.rs`). | UP (fs-thermochem L1 law plus coefficient model packs) | L. GERG has 21 components and many coefficients; needs Helmholtz-explicit derivative machinery and verification against published tables. |
| 2 | SRK and PR-78 variants, volume translation per component, kij matrix cards | PR with optional binary interactions exists. No SRK (0 hits). No kij card form in matdb. | UP | M |
| 3 | Natural-gas component cards: PR Tc/Pc/ω for C1–C10, iC4, iC5, N₂, CO₂, H₂S, H₂O, He, H₂; NASA-9 for each; C7+ characterization (Whitson/Pedersen) | Only propane/n-butane (kitchen), CO₂ (R744), CH₄ molar mass. GRI30 thermo is embedded in code, not cards. | UP for pure components; LOCAL for plus-fraction characterization | S (pure); M (C7+) |
| 4 | HHV/LHV, Wobbe, specific gravity, standard conditions (60 °F, 14.696 psia; 15 °C, 101.325 kPa) per GPA 2172/ISO 6976 | Only a kitchen therm/m³ constant (`fs-system/src/elements/kitchen/utilities.rs:23`) | LOCAL (standards-specific); UP for the generic ideal-gas heating value | S–M |
| 5 | Hydrocarbon dew point and cricondentherm, phase envelope tracing | PR flash, stability and saturation exist (`eos/peng_robinson/{flash,stability,saturation}.rs`); no envelope tracer | BOTH | M |
| 6 | Gas hydrate formation (vdW–Platteeuw / CSMGem-style), inhibitor (MEG/MeOH) dosing | Absent (only salt-hydrate hits) | UP (generic phase equilibrium) or LOCAL | L–XL |
| 7 | Live viscosity of gas and oil mixtures (Lee–Gonzalez–Eakin, LBC, Pedersen CSP); crude viscosity–temperature (Walther/ASTM D341); wax appearance and pour point | Wilke dilute-gas mixing only (`fs-thermochem/src/transport.rs:1-6`); Herschel–Bulkley yield-stress pipe flow exists (`fs-material/src/fluid_transport/rheology/yield_stress.rs`) | BOTH | M |
| 8 | Crude, product and NGL fluid cards (API gravity, RVP, TVP, density(T), viscosity(T)); produced water and brine (Batzle–Wang) | Absent | LOCAL (data); UP (vocabulary) | M |
| 9 | Joule–Thomson across regulators and chokes in networks | JT throttling exists as a steady stream endpoint (`fs-gas/CONTRACT.md:201-229`), not embedded in network valves | BOTH | S–M |

### D.2 Gas transmission hydraulics

| # | Gap | frankensim status (evidence) | Owner | Diff. |
|---|---|---|---|---|
| 10 | Steady-state gas network nodal solver (Newton nodal / loop method, Weymouth/Panhandle A/B/IGT/AGA fully-turbulent and partially-turbulent flow equations, efficiency factors) | Absent (0 hits for `Weymouth`/`Panhandle`/`Hardy Cross`). fs-airflow interval-Newton operating points are for incompressible loss networks. | LOCAL (correlations as model cards); generic Newton/sparse from fs-solver/fs-sparse | M |
| 11 | Transient isothermal/non-isothermal gas pipeline solver at network scale: implicit (fully implicit or Crank–Nicolson on the isothermal Euler equations, or MoC), large Δt (minutes), linepack, thousands of km, valves/compressors/regulators as internal BCs | Explicit SSP-RK2 HLLC Euler with acoustic CFL; Mach ≤ 0.3 Colebrook; 1 M cell and 4,096 branch caps; plenum-only junctions; real-gas networks not evident (`GasNetwork1d` is frozen ideal gas). The plan's MoC network scope is open (`fs-gas/CONTRACT.md:2405-2406`). | BOTH (the implicit 1-D conservative scheme is generic and fits §5.8 Tier 2; network operations are LOCAL) | L |
| 12 | Compressor station models: centrifugal maps (head/efficiency against ACFM, speed lines, surge/stonewall, polytropic), reciprocating capacity steps, driver models (gas turbine heat rate, electric motor), fuel gas, anti-surge control, recycle, aftercoolers | Only a steady adiabatic equilibrium machine with authored η (`fs-gas/CONTRACT.md:5950-5999`). `FanCurve` with affinity laws is a pattern (`fs-airflow/src/lib.rs:136`). | LOCAL (UP for a generic turbomachine map card type) | L |
| 13 | Regulators, control valves (IEC 60534 Cv/Kv, choked flow, xT), check valves, relief valves (API 520/526), block valves with closure curves, meters (orifice per AGA-3, ultrasonic per AGA-9, turbine) | Orifice with Cd, choking and pressure-opening aperture, and no hysteresis or poppet inertia (`fs-gas/CONTRACT.md:5217-5240`) | LOCAL | M |
| 14 | Storage: depleted-reservoir/aquifer/salt-cavern inventory–deliverability curves, cavern thermodynamics, LNG peak-shaving | fs-gas finite plenums plus wall heat are a start for caverns; no reservoir deliverability | LOCAL | M–L |

### D.3 Liquid hydraulics and multiphase flow

| # | Gap | frankensim status (evidence) | Owner | Diff. |
|---|---|---|---|---|
| 15 | Liquid pipeline transient (water hammer, surge): MoC with wave speed from bulk modulus and pipe elasticity (Korteweg), column separation (DVCM/DGCM), surge relief, pump trip | Absent: `fs-airflow` has incompressible PHS inertance and "no water hammer" (`CONTRACT.md:463`); `fs-duct` is linear frequency-domain (`src/fluid.rs:22`). Plan §5.9 lists it as a funded companion lane (`EXTEND…:1760-1769`). | UP (generic, explicitly chartered) | M–L |
| 16 | Centrifugal pump curves with speed/impeller affinity, NPSH, efficiency, VFD; positive-displacement pumps | Pump head data matching exists in liquid graphs; "no pump head curve, efficiency … is inferred" (`fs-airflow/CONTRACT.md:817`) | BOTH | M |
| 17 | Batch tracking of products and crudes, interface mixing (Taylor/Austin–Palfrey), DRA performance, tank farms and terminals (tank levels, floating roofs, blending, truck/rail/marine loading) | Absent | LOCAL | M–L |
| 18 | Multiphase flow in gathering lines: Beggs–Brill, Mukherjee–Brill, Taitel–Dukler maps, Lockhart–Martinelli, OLGA-like drift-flux/two-fluid transient; slugging, liquid holdup, pigging liquid surge | Absent (the "Beggs"/"Brill" hits are unrelated); fs-multiphase is pool boiling | LOCAL (correlations as Estimated cards) plus UP for a generic drift-flux 1-D solver | L (steady correlations); XL (transient two-fluid) |
| 19 | Pigging: pig dynamics, bypass, liquid sweeping, ILI run scheduling | Absent | LOCAL | M |

### D.4 Heat transfer and thermal–mechanical

| # | Gap | frankensim status (evidence) | Owner | Diff. |
|---|---|---|---|---|
| 20 | Buried-pipe heat loss: soil shape factor, multilayer insulation, ground-temperature seasonality (Kusuda), soil moisture effects; heated-oil and LNG lines | No shape-factor or ground model. fs-conduction FEM could solve it given soil cards. Inside-film correlations exist (fs-convection). | BOTH (soil cards and shape-factor model card UP; seasonal ground LOCAL) | S–M |
| 21 | Thermal expansion: anchor forces, upheaval/lateral buckling, expansion loops | Absent (0 hits for upheaval/lateral buckling); fs-solid stability is generic | LOCAL (UP for a pipe-beam element) | M–L |

### D.5 Integrity, damage and corrosion

| # | Gap | frankensim status (evidence) | Owner | Diff. |
|---|---|---|---|---|
| 22 | Internal corrosion: de Waard–Milliams (1975/1991/1995), NORSOK M-506, scale/FeCO₃ protection, H₂S, top-of-line, MIC, inhibitor efficiency, erosion-corrosion (API RP 14E, DNV-RP-O501) | Absent (0 hits for `Waard`; the "corrosion" hits are no-claims) | LOCAL (Estimated model cards); UP for an aqueous-chemistry speciation hook (fs-thermochem has aqueous species/pH machinery from mining work) | M |
| 23 | External corrosion and **cathodic protection**: soil resistivity fields, coating holidays and disbondment, anode/rectifier, attenuation (Laplace in electrolyte with nonlinear polarization BCs), AC/DC interference, close-interval survey simulation | Absent (0 hits for `cathodic`, `Tafel`, `Butler–Volmer`). fs-em is magnetics; `fs-thermochem/src/stoichiometry/electrolysis.rs:9-12` disclaims corrosion. | UP (generic electrochemical BC on a Laplace/conduction operator, since fs-conduction's scalar diffusion is the operator twin) plus LOCAL (CP system models, NACE SP0169 criteria as Standard-Conformance cards) | L |
| 24 | Fitness-for-service: ASME B31G / modified B31G (0.85dL), RSTRENG effective area, DNV-RP-F101, API 579-1 Part 4/5 (metal loss), Part 9 (cracks, FAD), Part 12 (dents); Barlow/MAOP per 49 CFR 192.105/195.106; class location design factors | Absent (0 hits) | LOCAL (standards formulas earn `StandardConformance`, `EXTEND…:1975-1979`) | M |
| 25 | Crack growth for pipelines: fatigue from pressure cycling (Paris exists), SCC (near-neutral/high-pH) growth, sour-service HIC/SSC, weld S-N (BS 7608/DNV-RP-C203), rainflow on SCADA pressure histories | Paris/Walker law with tabulated Y(a) exists and is "Bounded Mode-I" (`fs-material/src/fatigue/crack_growth.rs:1-37`); rainflow/Miner and strain-life exist; no SCC or weld classes | BOTH (UP: weld S-N law node; LOCAL: SCC, pipeline SIF solutions for axial surface cracks per API 579 Annex 9B) | M |
| 26 | Dents, gouges, mechanical damage, ovalization, burst; fracture arrest (Battelle two-curve for running ductile fracture in gas lines) | Absent | LOCAL | M–L |
| 27 | Reliability, POF/COF and risk: FORM/SORM, ILI tool tolerance, growth-rate distributions, inspection/repair policy, HCA consequence (PIR per 49 CFR 192.903) | Plan §5.12 lists FORM/SORM and RUL as planned (`EXTEND…:1959-1971`); fs-uq has MLMC, LHS and chance constraints; fs-voi exists | BOTH | M–L |

### D.6 Geotechnics and geohazards

| # | Gap | frankensim status (evidence) | Owner | Diff. |
|---|---|---|---|---|
| 28 | Soil–pipe interaction: ALA/ASCE axial, lateral and vertical soil springs, Winkler pipe-beam FE, fault crossing, landslide, frost heave, liquefaction buoyancy; HDD pullback loads | Absent (0 hits for Winkler or soil springs; no Mohr–Coulomb). fs-uq has Kanai–Tajimi ground motion (`fs-uq` CONTRACT). Mining asked upstream for Mohr–Coulomb (FD-FSIM-02). | LOCAL (springs) plus UP (plasticity) | M–L |
| 29 | Soil, backfill and rock material cards (thermal k(moisture), resistivity, friction angle, cohesion, unit weight) | Absent ("no rock, ore, soil or tailings bundles", mining §13.9-11) | UP (redistributable data) or LOCAL | S–M |

### D.7 Units, controls, monitoring and the gym layer

| # | Gap | frankensim status (evidence) | Owner | Diff. |
|---|---|---|---|---|
| 30 | US customary and oilfield units: psia/psig (gauge vs absolute as a quantity kind), inH₂O, ft, in, mi, bbl, gal, scf/Mscf/MMscf at named standard conditions (an amount-of-substance basis), MMBtu/Dth, °F/°R, lbm, lbf, hp, day | SI-only parser (`fs-qty/src/parse.rs:300-372`). The `mol` base dimension exists (good for scf as an amount). Mining built its own exact statutory conversions (`fmine-units/src/lib.rs:336-360`). | LOCAL (wrapper) or UP (parser tokens are a stated upgrade, `EXTEND…:2116-2144`) | S |
| 31 | Control: PID with anti-windup, cascade, split-range, override/selector (high/low select), station sequencing, ESD/shutdown logic, SCADA polling, latency, quantization, sensor faults (D11) | Only a d/q motor current controller (`fs-control/CONTRACT.md:1-25`, 971 LOC) | LOCAL (UP for generic sampled PID policy runtime) | M |
| 32 | State estimation and leak detection: real-time transient model (RTTM, API 1130/1149), compensated mass balance, negative pressure wave, statistical leak detection (SPRT/CUSUM) | fs-assimilate (linear-Gaussian, EnSRF) and fs-eproc (anytime-valid) are good primitives; no pipeline estimator | LOCAL | M–L |
| 33 | Operations and commercial layer: nominations, scheduling, imbalances, tariffs (FERC), capacity release, gas day, contracts, NAESB cycles, measurement and allocation, regulatory compliance (PHMSA Part 192/195 integrity management, OQ, reporting) | Out of frankensim scope | LOCAL | L–XL |
| 34 | Network-scale data model and topology: GIS stationing, elevation profiles, class locations, HCAs, MAOP records, assets, ILI features | frankensim has none (the gas-network gravity profile is per-branch) | LOCAL | L |
| 35 | Gym API: episodes, actions (setpoints, valve moves, compressor starts), observations (SCADA-like with noise), rewards (throughput, fuel, risk, compliance), seeds, budgets, forkable worlds | Patterns exist (fs-session, fs-ir, fs-ledger, the Five Explicits, idempotency, `estimate`); no RL or gym abstraction | LOCAL | L |
| 36 | Performance at scale: 10⁴–10⁵ km of pipe, 10³ compressors, hours-to-years simulated time faster than real time | Caps: 1 M cells and 4,096 branches; explicit acoustic CFL; RULE 1.1 resource caps | LOCAL (implicit solvers, surrogates via fs-surrogate certify-or-escalate) | L |

### D.8 Materials data (summary of §B.7)

| # | Gap | Owner | Diff. |
|---|---|---|---|
| 37 | API 5L X42–X80 (PSL1/2), A106/A53/A333, weld/HAZ, CVN, K_IC | LOCAL corpus (licensing), optionally UP for public datasets | M |
| 38 | Coatings (FBE/3LPE/3LPP/CTE/tape/CWC), insulation | LOCAL/UP | M |
| 39 | Seals (NBR/HNBR/FKM/FFKM with RGD and fluid compatibility), gaskets | UP (generic) | S–M |
| 40 | PE4710/PE100, PA11/PA12, PVDF, RTP | UP | M |
| 41 | Anode alloys, soils, backfill | UP | S–M |
| 42 | Mixture-pair cards (kij), stated uncertainty for most claims | UP schema, LOCAL data | M |

---

## (E) How franken_mining consumes frankensim (patterns to copy and avoid)

All paths in this section are under `/Users/jemanuel/projects/franken_mining` unless absolute.

### E.1 Posture taxonomy and the stack lock

`franken-stack.lock` row `FD-FSIM-00` (lines 20-30):

```
name = "frankensim"
posture = "lift"
pin = "git:20463525d9775a18c1b237d2676f364f367175ab"
confined_to = ["fmine-core", "fmine-evidence", "fmine-numerics", "fmine-geom"]
admission_gate = "GATE-FSIM-DRIFT"
fallback = "KILL-3: Permanent lift-only with registries/lifts.toml provenance and golden-hash tests."
```

Other siblings use the postures `consume` (asupersync `=0.5.0`, frankenscipy, frankensqlite, frankenpandas…), `subprocess` (franken_accounting), `oracle`/`oracle_and_io` (frankensympy, franken_numpy) and `confined_to` lists. The plan §13.9 per-crate disposition table defines five postures:

- **Lift**: copy plus a provenance header plus a golden-hash test.
- **Bridge**: a gated dependency through `fmine-simbridge`.
- **Pattern**: copy the design, not the code.
- **Oracle**: dev-only.
- **Don't**.

**No franken_mining `Cargo.toml` depends on any `fs-*` crate.** `rg 'frankensim|fs-' --glob Cargo.toml` finds only a description string in `crates/fmine-materials/Cargo.toml:9`.

### E.2 Lift mechanics (`registries/lifts.toml`, 157 lines)

**Rows.** There are 14 `[[lift]]` rows, each with `source`, `commit`, `sha256_at_lift`, `licence`, `target` and `guard_test`. The lifted files:

| Source | Target |
|---|---|
| fs-math det.rs | fmine-core/src/det.rs |
| fs-blake3 | fmine-core/src/hash.rs |
| fs-rand philox.rs | fmine-core/src/rand.rs |
| fs-evidence color.rs, claim_class.rs, useful_bound.rs | fmine-evidence |
| fs-sparse lib.rs, direct.rs, precond.rs | fmine-numerics/src/sparse* |
| fs-math eft.rs, fs-ivl expansion.rs and predicates.rs | fmine-geom/src/exact/ |
| fs-rep-sdf vdb.rs | fmine-geom/src/vdb.rs |
| fs-rep-mesh winding.rs, with `atan2` swapped for a deterministic one | fmine-geom/src/winding.rs |

There are also 5 `[[analogue]]` rows for original code that has an upstream counterpart. Their header reads "Original FrankenMining code (not lifted). Upstream analogue: …":

- `fmine-evidence/src/lattice.rs`
- `fmine-numerics/src/{eproc,voi,risk,tropical}.rs`

**Header format** (`lifts.toml:3-6`): `//! Provenance: frankensim <source> @ <commit>; licence <licence>; Changes: <...>; Left out: <...>`.

**License.** `LicenseRef-MIT-OpenAI-Anthropic-Rider` is tracked as RISK-17. frankensim's `LICENSE` grants MIT terms but denies all rights to OpenAI and Anthropic.

**Enforcement.** `xtask check-lifts` runs in CI, and `check-lifts --upstream <path>` recomputes sha256 values. Guard tests pin golden behavior, for example `color::tests::test_compose_never_promotes` and `sparse::tests::test_spmv_matches_dense_reference`.

### E.3 Gates and rules (mining plan §13.9 and §27.1)

**GATE-FSIM-DRIFT** (quarterly) diffs each lifted source at frankensim HEAD against its pin. Any upstream change inside a lifted region opens a bead within 10 working days.

**GATE-FSIM-RECONV** is required before any Cargo dependency. All of these must hold:

1. frankensim pins asupersync by exact revision, equal to the suite pin.
2. `cargo check` is green on the consumed crates.
3. The toolchain matches.
4. A single asupersync package id appears in the posture closure.

Only then may `fmine-simbridge` exist. It is the only place `fs_exec::Cx` may appear, and it implements `fs_geom::Chart` for mining fields so that frankensim solvers (CutFEM, seepage via the fs-conduction operator twin, fs-airflow ventilation) can consume them.

**Rules** (mining plan §13.9):

- **R-1.** No mining authority type mentions a frankensim type; lifted code is re-owned.
- **R-2.** Kernels take an `FnMut() -> bool` cancellation/budget closure, which avoids a second `Cx` (the suite has three distinct `Cx` types).
- **R-3.** A single optional bridge crate, `fmine-simbridge`.

**Upstream asks** (mining plan F.2 table):

- FD-FSIM-01: rock, ore, tailings and liner bundles, or support for a sealed private corpus.
- FD-FSIM-02: Mohr–Coulomb and Hoek–Brown plasticity.
- FD-FSIM-03: Richards seepage.
- FD-FSIM-04: Bingham and Herschel–Bulkley in fs-lbm.
- FD-FSIM-05: selected inversion.
- FD-FSIM-06: workspace green, out-of-repo paths removed, and a stable-Rust fs-qty, as a P0 for any dependency.

franken_pipelines will hit the same FD-FSIM-06 issues. 47 frankensim crates still use `../../../` sibling paths, and nightly is still required.

**Units.** fs-qty was rejected ("Don't (nightly)"). `fmine-units` provides stable phantom-typed quantities with exact rational statutory conversions: troy ounce, pound, international foot and so on (`crates/fmine-units/src/lib.rs:336-360`, `ExactQty` at `:360`).

### E.4 Materials consumption: "pattern plus format-compatible export", which in fact is not compatible

**Plan intent** (§13.10). A sealed private corpus in the `frankensim.matdb-manifest.v1` format; correlation cards modelled on fs-convection's `CorrelationCard`; L4 domain-summary export for frankensim solvers; never editing frankensim's corpus.

**Implementation.** `crates/fmine-materials/src/corpus.rs` (1,006 LOC across the crate) declares `MATDB_MANIFEST_SCHEMA = "frankensim.matdb-manifest.v1"` (`:21`). However, `render_matdb_manifest` (`:230-270`) writes a **JSON** object (`{"schema":…,"corpus_id":…,"entries":[…]}`) sealed with **SHA-256**. frankensim's v1 manifest is a **tab-separated** text format (§B.3), and its packs are BLAKE3-hashed binary `FSMATPK`.

**Consequence.** The schema string is shared, but neither the bytes nor the parsing are. The xtask compiler would reject this file. For franken_pipelines: if interoperability matters, emit the real TSV and compile with frankensim's `xtask matdb-pack` at the pinned commit, or lift the `fs-matdb` crate itself. It is asupersync-free, with a 7-crate closure.

### E.5 Other consumption patterns in the suite

1. **Upstream domain tranches.** Mining-domain physics and data landed inside frankensim after mining's pin:
   - `fs-material/src/{cyanide_leach,comminution,slurry,solvent_extraction,…}`;
   - 44 `data/matdb/seed-v1/MINING_*.md` guides;
   - git history such as `47c4d89c50 2026-11-03 feat(material): add continuous gold cyanidation with shared equilibrium`.

   frankensim agents will build generic physics for a vertical. A pipeline project can request upstream lanes too (for example water hammer, which §5.9 already charters).
2. **FrankenTextiles importer** (`docs/FRANKENTEXTILES_INTEGRATION.md`). The sibling's catalog is converted offline by `scripts/import_franken_textiles.py` (stdlib only) into the TSV grammar, then compiled by `xtask matdb-pack`. Citation, license and redistribution are mandatory CLI flags. "No second material database … is introduced."
3. **Kitchen / FLDT two-plane out-of-process** (`COMPREHENSIVE_PLAN_FOR_COMMERCIAL_KITCHEN_DIGITAL_TWINS.md:527-560`).
   - Direct Cargo linking was rejected for five workspace incompatibilities: edition, resolver, nightly date, unsafe policy, and divergent asupersync/fsqlite pins plus `check-deps`.
   - Instead, the consumer emits opaque SI JSON (`fldt.physics.scene_request.v1`) and spawns a hash-pinned `frankensim` binary (`system|run <x.fsim> <ledger.db> --deterministic`, `surrogate compile`, `assimilate`).
   - It verifies the returned EvidencePackage with the standalone `fs-checker`.
   - It ingests quantized surrogate packs for <1 ms real-time evaluation.
4. **Python SDK** runs out-of-process over JSON lines (ADPT-2026-07, `docs/QUICKSTART.md:193-203`).

### E.6 Recommended posture for franken_pipelines (derived from the evidence)

| frankensim piece | Posture | Why |
|---|---|---|
| fs-matdb (+ fs-blake3, fs-evidence, fs-ivl, fs-math, fs-obs, fs-qty) | **Consume by pinned git rev** (7-crate closure, no asupersync/fsqlite) or Lift | Gives byte-compatible packs, receipts, refusals; nightly needed for fs-qty |
| xtask matdb-pack | Use at the pinned commit as an offline compiler | It is the only valid compiler |
| fs-thermochem | **Consume** (8-crate closure) or Lift the EOS modules | PR flash/stability/caloric and GRI30 thermo are the largest single win |
| fs-evidence colours/claim classes, fs-eproc, fs-voi, fs-robust, fs-sparse, fs-surrogate | Consume or Lift (≤ 6-crate closures, asupersync-free) | Epistemic types and decision statistics |
| fs-gas Euler/real-gas/network, fs-airflow Colebrook/pump/inertance | **Pattern or Lift with drift gate** | They pull asupersync via fs-exec (35–42-crate closures), are experimental-feature gated, and are not network-scale or implicit |
| fs-ports Component / fs-system kernel | **Pattern** now; Bridge after the Component contract freezes at v1 | Contract is v0 (`fs-system/CONTRACT.md:3-8`), `coupled.multiphysics` L1 |
| fs-ledger, fs-session, fs-ir | Pattern | Ledger is L1 with red tests; FrankenSQLite pin coupling |
| frankensim binary | Subprocess / out-of-process for heavy FEM/CFD (conduction for buried-pipe heat, fs-solid dent FE) | Avoids workspace incompatibility; inherits RULE 1.1 budgets |
| fs-qty | Pattern (or consume if nightly is acceptable) plus a local customary-units layer | SI-only parser |

---

## (F) Surprises and cautions

1. **The docs lag the code on compressible flow.** The constitution says compressible flow is "not started … retired from v1" (`COMPREHENSIVE_PLAN_FOR_FRANKENSIM.md:387`), and the extension plan's blocker B7 says no compressible transport exists (`EXTEND…:186`). Meanwhile `fs-gas` has 225 k LOC of HLLC/MUSCL ideal and real-gas Euler, networks, walls, valves and compressors. No capability-maturity entry covers any of it. Treat fs-gas as `Estimated` and unregistered.
2. **Scale and churn.** 10,896 commits landed between 2026-10-26 and 2026-11-27, roughly 350 a day. `fs-couple` is about 1.05 M src LOC across 1,547 test files, and `fs-material` is about 634 k. The owner froze pairing growth with an enumeration ratchet after 822 k lines entered fs-couple in two weeks (`AGENTS.md:238-262`). Anything you depend on can change daily, so commit-pinning plus a drift gate is mandatory.
3. **Unverified-code disclaimers inside contracts.** Several fs-gas sections say "Native compilation/execution was unavailable during this implementation; these regressions are not claimed passed". One adds "the shared build disk is exhausted" (`crates/fs-gas/CONTRACT.md:66-71,5996-5998`; first introduced 2026-11-01, commit `834c931924`). Similar phrases appear in the fs-solid, fs-lbm, fs-airflow, fs-material and fs-couple contracts. Operating Rule 3 (2026-11-09) now forbids this. Code from before Nov 9 may still contain never-compiled paths, so run the tests before trusting anything.
4. **No L3+ capability exists anywhere.** The only previously L3 capability (conduction) was demoted on 2026-11-24. The design ledger is L1 with red tests. "Verified" in frankensim means numerically verified, never validated against field data.
5. **The materials database is rich in architecture and thin in values.** About 97% of uncertainty records are `unstated` (6,152 of 6,321). Many steel cards are supplier-guide values with `source_specimens_matched=0` and `source_test_temperature_known=0`. Strictly honored, the receipts will force an agent to explicitly accept "engineering reference" conditions. That is good for honesty and costly for usability.
6. **Mining's "format-compatible" export is not compatible** (§E.4): it is a JSON/SHA-256 manifest carrying a TSV/BLAKE3 schema name.
7. **False-friend crate names.** `fs-geocon` is geometry, `fs-vessel` is a carafe, `fs-duct` is a musical-instrument duct (though it has liquid lines), `fs-material/src/coating.rs` is violin varnish, and `fs-multiphase` is cooking pots and refrigeration. `fs-claim` does not exist.
8. **The Peng–Robinson EOS lives in two places.** It is an L1 kernel in `fs-thermochem/src/eos/peng_robinson*` and an L3 `ThermochemicalPengRobinsonModel` in `fs-material/src/thermochemical_gas/nonideal*` (70 files mention PR in fs-material). fs-gas uses the L3 one. Know which owner you bind to.
9. **Roughness is deliberately not a material property.** Colebrook paths require authored equivalent sand roughness and refuse to infer it from a material name (`fs-gas/CONTRACT.md:4356-4359`; `fs-airflow/CONTRACT.md:960-963`). Pipeline roughness must be a declared per-segment input or an interface claim.
10. **Built-in compressibility guards.** The gas Colebrook wall requires **Mach ≤ 0.3** and is "not … a high-compressibility correction" (`fs-gas/CONTRACT.md:4357,4376-4377`). The airflow turbulent laws refuse reversing flow because it crosses transition (`fs-airflow/CONTRACT.md:19-21`). Gym scenarios with flow reversal (common in looped transmission systems during transients) will hit these refusals.
11. **License rider.** frankensim's MIT license carries an OpenAI/Anthropic exclusion rider (`LICENSE:12-32`). franken_mining tracks it as RISK-17. Any lift into franken_pipelines inherits it.
12. **The toolchain is split across the suite.** frankensim is on `nightly-2026-07-06`; franken_mining (and FLDT) are on `nightly-2026-08-31`. Direct linking means harmonizing toolchains, the `generic_const_exprs` feature, and asupersync/fsqlite pins. That is the kitchen plan's five-incompatibility finding.
13. **Natural-gas data hides in code, not cards.** CH₄/C₂H₆/C₃H₈ thermo is available through the embedded GRI-Mech 3.0 (`fs-thermochem/src/kinetics/gri30.rs`) with its Cantera license file, but not as matdb cards. Meanwhile the `methane` card holds only molar mass.
14. **Kitchen natural-gas utility element.** `fs-system/src/elements/kitchen/utilities.rs:23,834` models natural-gas service at 7″ W.C. regulated to 4″ W.C., with a therms/m³ HHV constant. It is a tiny but real precedent for gas-distribution elements on the composition kernel.
15. **The kitchen plan is the best internal analogue for a "domain gym".** Its claims registry rows are `(subsystem, numerical_image, qoi)` with gates `ungated|green|refused`, budget rows bounded by RULE 1.1, and a non-waivable "NoRegulatoryCertification" boundary (`kitchen-claims.json` doctrine). A pipeline equivalent would put PHMSA/ASME conformance behind `StandardConformance`, never Validated.
16. **Mining grew upstream quickly.** Within about a week of being a lift-only consumer, its domain chemistry was being implemented inside frankensim. Upstream is willing to absorb domain-generic physics. Requests framed as generic Components, interface laws or cards (Operating Rule 1) are the path of least resistance.
