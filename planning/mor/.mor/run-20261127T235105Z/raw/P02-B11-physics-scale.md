RESULT_STATUS: MATERIAL_INCREMENT

# P02-B11-physics-scale — Fermi estimation with sensitivity (B11 + C5) on PQ-2

Run `20261127T235105Z`. Operator: quantitative decomposition with ranges, dominant terms and flip thresholds. No
throughput figure below is measured. fs-gas has no throughput benchmark (C1). Every cost per unknown or per cell is an
ASSUMED range, and the conclusions are stated so that they survive the stated range or name the number that would
flip them.

## WHAT I CHECKED

- Read `PASS_BRIEF_COMMON.md` and all of `MOR_CASE.md`.
- **R1 digest.** Read the TL;DR, §A.6 (RULE 1.1 and the compose rules), §C.1–C.6 and §D.1–D.8 (E016, E020, E022,
  E025).
- **R2 digest.** Read §0 item 8 and lines 386–406 on frankenscipy numerics (E032), plus the build list at
  lines 1040–1058.
- **R6 digest.** Read §19.1–19.2 on Northern Border's attributes and the ingestion phases (E044, E048), and lines 58
  and 244 on Form 2 pp.508–509 (E053).
- **Refining R4 (E072).** Read §6.6, which sets the step as "hourly for operations, daily for scheduling", and the
  anti-gaming row, which re-runs finalists at a halved time step (line 674 and the table that follows). Also read
  line 301 and owner question 4 at line 910, which ask whether RULE 1.1 applies to episodes.
- **frankensim primary source,** checked out at `3da30373cc` (2026-11-27 18:38). This is newer than R1's
  `fa79f7eb05`.
  - `AGENTS.md:127-145` (RULE 1.1 text).
  - `crates/fs-gas/src/dynamics.rs:51`.
  - `crates/fs-gas/src/dynamics/network.rs:38-41, 222, 252-289, 359-361`.
  - `crates/fs-gas/src/dynamics/network/step.rs:38-45`.
  - `crates/fs-gas/src/dynamics/evolve.rs:66-82, 466-470`.
  - `crates/fs-gas/CONTRACT.md:1377, 1843, 2398-2406, 2887, 4350-4358`.
  - `crates/fs-gas/Cargo.toml`.
  - A grep for `rayon|std::thread|par_iter` over `crates/fs-gas/src`, which found nothing.
  - A grep for `low.mach|precondition|all-speed` in the fs-gas contract, which found no low-Mach flux fix.
- **Web (generic queries), accessed 2026-11-27.**
  - TC Energy's Northern Border page, which gives "1,412-mile (2,272-km)" and the 50/50 TC Energy/ONEOK ownership
    (https://tcenergy.com/operations/natural-gas/northern-border-pipeline).
  - CRS R44201 (2025-05-07 version), Table 1, which cites PHMSA: 2023 hazardous-liquid transmission 225,637 mi; gas
    transmission 298,851 mi; gas gathering 378,242 mi
    (https://www.everycrsreport.com/files/2025-05-07_R44201_0c6a72e5a4eab76953162d263010f08eee1dcc67.html).
  - Search summaries only (secondary sources, not fetched):
    - EIA: 1,201 mainline compressor stations in 2006, later stated as "more than 1,400";
    - an archived EIA page: about 215,000 mi interstate gas;
    - API/LEPA 2022: about 85k mi crude, 64k mi products and 75k mi propane/NGL;
    - Rextag: 19 Northern Border stations; Hart Energy: 17.
  - The BTS, gem.wiki, Rextag and Hart Energy pages refused fetches (403 or connection refused).
- **Calculations.** Two scripts, run with `python3 -I`, in
  `/Volumes/SANDISK_SSD/tmp/claude-501/-Users-jemanuel-projects-franken-pipelines/5c9fdd00-2fd9-405c-b900-e7fcdbe94fbf/scratchpad/mor_repro/P02-B11-physics-scale/`.
  - Commands: `python3 -I fermi.py | tee fermi_out.txt` and `python3 -I fermi2.py | tee fermi2_out.txt`.
  - Each input is a triple (fast, central, slow). The corners multiply extremes, so they overstate the spread. The
    central column is the point estimate.

### Scale inputs (all ranges; S2 and node counts are ASSUMED)

| Scale | Gas pipe km | Liquids km | Network nodes / segments | Basis |
|---|---|---|---|---|
| S1 Northern Border | 2,272 (mainline, verified) – 3,200 (with laterals/loops, assumed) | 0 | 60–400 | TC Energy page; 17–19 stations [S, unresolved, ≈10% effect on node count, immaterial to compute] |
| S2 regional | 15,000–80,000 | 0 | 10³–10⁴ | ASSUMED (10–30 pipelines) |
| S3 US interstate gas + major liquids | 346,000 (≈215k mi interstate [S, 2008]) – 481,000 (298,851 mi all gas transmission, 2023) | 182,000–363,000 (50–100% of 225,637 mi HL, 2023) | 2×10⁴–2×10⁵ | CRS R44201 (PHMSA); EIA [S]; nodes ASSUMED |

### Central results (simulated days per wall hour; one core unless stated)

| Level | S1 | S2 | S3 | Notes |
|---|---|---|---|---|
| L-0 capacity/transport flow, daily (proposed rung) | ~7×10⁵ | ~2×10⁴ | ~10³ (10²–10⁴) | arcs·log(arcs) cost model, ASSUMED |
| L-a steady nodal, daily solve | ~1.2×10⁶ | ~6×10⁴ | ~3,000 (200–24,000) | 10 Newton iterations at 2 µs per unknown |
| L-a steady nodal, hourly quasi-steady | ~5×10⁴ | ~2,500 | ~125 | |
| L-b implicit MoL (Δx 5 km, Δt 15 min, 3 vars) | ~4,000 (8 cores ≈16,000) | ~260 (≈1,000) | ~26 (≈100) | fast corner (Δx 10 km, Δt 1 h, isothermal, 0.5 µs): S3 ≈ 2,200 (≈13,000 on 8 cores) |
| L-c explicit fs-gas (Δx 1 km, CFL 0.4) | ~16 | ~1 | ~0.1 | S1 fast corner (Δx 5 km, 0.1 µs/cell-stage) ≈ 2,400; S2/S3 exceed the 4,096-branch cap; S3 slow corner exceeds MAX_EULER_CELLS |
| L-d batch tracking, quasi-steady (15-min step) | — | — | ~480 (14–40,000) | ~1,900 at 1-h step |
| L-d MoC continuous over all liquids | — | — | ~0.04 | infeasible; event-scoped only |
| L-e surrogate, evaluation only | ~4×10⁷ | ~4×10⁶ | ~4×10⁵ | excludes training and escalation (C10) |

### Gym requirements (derived)

- **One episode in one run.** Fitting one H-year episode into one ≤1-hour run needs 365·H simulated days per hour:
  3,650 for 10 years and 7,300 for 20.
- **Central campaign.** 10 agents × 30 seeds × 2 arms × 10 years = 2.19×10⁶ simulated days. Over 24 one-hour
  8-core runs that is ≈91,000 per run-hour; over 168 runs it is ≈13,000.
- **RL with 10⁷ hourly steps.** That is 4.2×10⁵ simulated days.
- **LLM agents.** A 10-year episode with daily decisions at 20 s per decision takes 20.3 h of wall time. With monthly
  decisions it takes 0.7 h.

### Physical timescales (Northern Border-like section)

Assumptions: 2.4 Bcf/d [S], about 578 kg/s; D ≈ 1.03 m (ASSUMED 42-inch); μ = 1.2×10⁻⁵ Pa·s; c ≈ 400 m/s.

- **Mach number and velocity.** Mach is 0.022–0.043, with u = 8.7–17.3 m/s for ρ = 80–40 kg/m³.
- **Reynolds number.** Re = 4ṁ/(πDμ) = 6.0×10⁷, which does not depend on density.
- **Acoustic transit.** About 1.6 h for the whole line and about 316 s per 126-km station section.
- **Friction-diffusion relaxation.** K = 2Dc²/(λu) ≈ 2.3–6.9×10⁶ m²/s, which gives τ = L²/K ≈ 0.6–1.9 h per section.
- **Line inventory.** About 2.3 days of throughput.

### Memory (16 GiB cap)

- **Solver memory.** At the L-b S3 slow corner (≈9.6×10⁵ unknowns), the Jacobian plus LU fill is about 0.7 GiB.
- **One full-state checkpoint.** About 7 MiB.
- **Full hourly state history over 10 years.** About 0.6 TiB.
- **Hourly log of 2×10⁴ observation points over 10 years.** About 13 GiB.

## CANDIDATE CLAIMS

### P02-B11-physics-scale-C1

- **Type:** observation (NEW EVIDENCE, primary source).
- **Statement:** Six facts about fs-gas set its usable envelope.
  1. Its network limits apply to the whole network:
     - `MAX_EULER_CELLS = 1_048_576` is the sum of branch cells and plenums (`dynamics.rs:51`; `network.rs:222`,
       `:284-289`);
     - branches and plenums are each capped at 4,096 (`network.rs:39-41`).
  2. All branches advance on "one accepted common SSP RK2 step" (`network/step.rs:38`). The CFL defaults to 0.4
     with a hard maximum of 0.45 (`evolve.rs:70-80`, `:466-467`).
  3. The network holds a single `FrozenGas` for every branch ("network branches must retain the identical frozen gas
     source", `network.rs:274-279`, `:359-361`).
  4. A grep found no threading in `crates/fs-gas/src`.
  5. Colebrook walls require Re in 4,000–10⁸ and Mach ≤ 0.3 (`CONTRACT.md:4353-4358`).
  6. The contract states that its results are "not a throughput benchmark" and "not a wall-clock speedup"
     (`CONTRACT.md:1377`, `:1843`, `:2887`).

  RULE 1.1 (`frankensim/AGENTS.md:127-145`) adds: "When a check would need more than this, the answer is a cheaper
  method (fewer nodes, a coarser mesh, a smaller solver...), not a bigger run."
- **Scope:** frankensim `3da30373cc`, 2026-11-27. frankensim churns quickly (E026).
- **Evidence:** E016, E022, E025 (D11, D36); the primary lines above.
- **Inference:** Direct reading. "No threading" is the absence of a grep hit, not proof.
- **Assumptions:** That the snapshot holds at the commit the plan pins.
- **Alternative/defeater check:** R1 §C.2 reports the same caps. Checking the source found two things R1 does not
  state: the cell cap counts the whole network, and the network has one global step. `MixtureNetwork1d` may carry
  composition but was not checked for real-gas networks.
- **Resolution:** Re-grep at the pinned commit.
- **Materiality:** High. It bounds which roles fs-gas can play (C2).
- **Uncertainty:** Low for the constants. Moderate for the threading absence.

### P02-B11-physics-scale-C2

- **Type:** deductive.
- **Statement:** Explicit HLLC/MUSCL (L-c, fs-gas) cannot be the physics for company episodes or operations episodes
  at any of the three scales. It is feasible only for event-scoped windows of minutes to hours on at most one
  system: rupture, blowdown, valve slam and station piping.
  - **S1.** The central estimate is ≈16 simulated days per hour. Even the fast corner (Δx 5 km, 0.1 µs per
    cell-stage) gives only ≈2,400, short of the 3,650 that one 10-year episode per 1-hour run needs.
  - **S2 and S3.** Both exceed the 4,096-branch cap. S3 at Δx < 0.46 km also exceeds the cell cap. fs-gas has no
    threading, so 8 cores do not help.
- **Scope:** Simulated multi-day to multi-year horizons under RULE 1.1.
- **Evidence:** C1; E016; E022; derivation in `fermi_out.txt`.
- **Inference:** Cost per day ∝ (L/Δx)·(86,400·(|u|+c)/(CFL·Δx))·2·c_cell, so T ∝ L·Δx⁻². To reach 3,650 per hour,
  S1 needs c_cell ≈ 2 ns (from 0.5 µs) or Δx ≈ 15 km (from 1 km).
- **Assumptions:**
  - c_cell ranges from 0.1 µs (frozen ideal gas) to 3 µs (Peng–Robinson); this is unmeasured;
  - pipe length as tabled.
- **Alternative/defeater check:**
  - *Coarse cells.* Δx ≥ 15 km reaches the target at S1. But at Mach 0.02–0.04 a Godunov scheme with no low-Mach
    fix (none found by grep) is strongly dissipative, and 15-km cells cannot resolve the events L-c exists for.
  - *Upstream implicit solver.* An upstream implicit fs-gas would defeat this claim. R1 D11 lists it as a gap, not
    a capability.
  - *Event windows.* In event-scoped use, a 2-hour window at Δx 1 km on S1 costs 2/24 × 230 s ≈ 19 s, which is
    feasible.
- **Resolution:** Measure c_cell on a 2,600-cell S1 network. If it is below 5 ns, or fs-gas gains implicit or local
  time stepping, revisit this claim.
- **Materiality:** High. It rules out "lift fs-gas as the twin" and keeps fs-gas as the event and verification
  oracle.
- **Plan text must assert:** fs-gas explicit Euler is an event-tier and cross-check oracle (Estimated), not the
  episode engine.
- **Uncertainty:** The conclusion is robust across a 30× range in c_cell.

### P02-B11-physics-scale-C3

- **Type:** deductive.
- **Statement:** In normal operation, gas transmission transients are friction-dominated and diffusive. The figures
  for a Northern Border-like line (from the timescales above):
  - Mach number 0.02–0.04, far below fs-gas's 0.3 ceiling;
  - acoustic transit about 5 min per 126-km section;
  - friction-diffusion relaxation τ ≈ 0.6–1.9 h per section;
  - inventory about 2.3 days of throughput.

  So an implicit Δt of 5–15 min resolves operational dynamics, with τ/Δt ≈ 2.5–23. Δt = 1 h captures only linepack
  trends. The explicit acoustic step (≈1 s at Δx 1 km) spends 300–900× more steps than the physics needs. The Mach
  ≤ 0.3 friction cap is not binding in normal operation.
- **Scope:** Large-diameter high-pressure transmission. It excludes ruptures and choked flow.
- **Evidence:** E016; C1; standard isothermal-Euler friction-dominated reduction (∂p/∂t ≈ ∂ₓ(K ∂ₓp),
  K = 2Dc²/(λ|u|)); arithmetic in `fermi_out.txt`.
- **Inference:** Comparison of timescales.
- **Assumptions:**
  - D ≈ 1.03 m (ASSUMED; Northern Border's diameter was not verified);
  - 2.4 Bcf/d [S];
  - λ ≈ 0.0095.
- **Alternative/defeater check:**
  - *Re ceiling.* Re = 4ṁ/(πDμ) reaches 10⁸ only at about 4.0 Bcf/d in a 42-inch line. The Re ≤ 10⁸ Colebrook
    ceiling could therefore refuse on the highest-flow lines. This is a HYPOTHESIS with low materiality, because
    the fix is easy.
  - *Linepack under an ideal gas.* An ideal-gas network understates linepack mass by a factor of Z. At 70–100 bar
    that is about 12–18% for Z ≈ 0.82–0.88 (standard knowledge). This matters if fs-gas `GasNetwork1d` (frozen
    ideal gas) were used for linepack.
- **Resolution:** Verify Northern Border's diameter and flows from Form 2 and the CP23-543 docket (E053, R6 §19.1).
- **Materiality:** High. It justifies L-b as the transient rung and sets its Δt.
- **Uncertainty:** Moderate (inputs are ±30%). The order-of-magnitude separation survives.

### P02-B11-physics-scale-C4

- **Type:** deductive and forecast.
- **Statement:** Implicit method of lines (L-b) is feasible across scales as follows.
  - **S1.** Feasible at operational resolution (Δx 5 km, Δt 15 min, non-isothermal): about 4,000 simulated days per
    hour on one core and about 16,000 on 8 cores. That fits one 10-year episode per run, and a central campaign over
    about 168 runs.
  - **S2.** Feasible only at coarse settings (Δx 10 km, Δt 1 h, isothermal). The central settings give about 260 per
    hour, 14× short.
  - **S3.** Infeasible for multi-year episodes except at the fast corner (about 13,000 per hour on 8 cores, with
    every parameter at its cheap end). The central figure is 26 per hour, 140× short.
- **Scope:** Multi-year episodes under RULE 1.1.
- **Evidence:**
  - E020 and E025 (D11, the implicit network solver, is absent);
  - E032 and R2:400–404 (fsci BDF/Radau with sparse Jacobians and `splu`; no PDE module; fs-sparse LDLᵀ is
    symmetric-only, while the gas Jacobian is unsymmetric);
  - `fermi_out.txt` and `fermi2_out.txt`.
- **Inference:** T ∝ L·Δx⁻¹·n_vars·Δt⁻¹·N_newton·c_u. Every factor is linear. The widest ranges are c_u (20×) and Δt
  (12×).
- **Assumptions:**
  - c_u = 0.5–10 µs per unknown per Newton iteration (EOS, assembly and sparse LU on tree-like fill), unmeasured;
  - 2–6× parallel speedup on 8 cores from decomposing by pipeline (ASSUMED);
  - determinism rules (R2:404, fsci's CASP portfolio) may lower that speedup.
- **Alternative/defeater check:**
  - *Faster linear algebra.* A block-tridiagonal per-pipe solve with a Schur complement at junctions, plus a
    tabulated EOS, could cut c_u to about 0.1–0.3 µs. That would make S2 central feasible, but S3 central still
    reaches only about 130–500 per hour.
  - *Costly EOS.* Calling GERG-2008 directly per cell per iteration would raise c_u above the slow end. A custody-grade
    EOS belongs in measurement (L-a, Prover), not inside every transient iteration.
- **Resolution:** Measure c_u and the Newton count on the S1 topology (C11).
- **Materiality:** High. It sets where the plan must switch fidelity.
- **Plan text must assert:**
  - L-b is a TARGET at S1 and a HYPOTHESIS at coarse S2;
  - at S3, L-b is used only on scoped subnetworks;
  - all L-b throughput figures stay HYPOTHESIS until measured.
- **Uncertainty:** Two orders of magnitude at the corners. The S1/S3 contrast survives the central-to-fast range.

### P02-B11-physics-scale-C5

- **Type:** deductive.
- **Statement:** Steady nodal (L-a) solved once per gas day is feasible for multi-year episodes at S1 and S2 with
  wide margin: about 10⁶ and 6×10⁴ simulated days per hour.
  - **S3, daily.** Marginal: about 3,000 per hour central (range 200–24,000). Day-to-day warm starts would reduce the
    10-iteration assumption.
  - **S3, hourly quasi-steady.** About 125 per hour, so infeasible for campaigns.
  - **Linepack.** L-a carries no linepack, so it needs lumped per-segment linepack bookkeeping to support the
    balance identity in E008.
- **Scope:** Company and commercial episodes.
- **Evidence:** E020 (no Weymouth/Panhandle nodal solver exists); E032; E008; `fermi2_out.txt`.
- **Inference:** T ∝ solves per day × N_newton × N_nodes × c_u.
- **Assumptions:** S3 nodes 2×10⁴–2×10⁵ (ASSUMED; the EBB location masters under E051 and the Form 2 station lists
  under E053 can count them).
- **Alternative/defeater check:** Compressor and regulator control-mode switching can raise the iteration count
  (the slow corner allows 30). Compressor dispatch optimisation on top of L-a costs more than the simulation, and
  that cost belongs to the agent or baseline, not to physics.
- **Resolution:** Count S3 nodes from public EBB location data. Benchmark L-a on S1.
- **Materiality:** Medium-high.
- **Uncertainty:** Moderate.

### P02-B11-physics-scale-C6

- **Type:** deductive.
- **Statement:** Wall time is the binding constraint, not memory or cores.
  - Memory peaks below 1 GiB for every level at every scale (L-b S3 slow corner ≈0.7 GiB), against a 16 GiB cap.
  - The throughput targets are:
    - one 10-year episode per 1-hour run: 3,650 simulated days per hour;
    - the central campaign: about 13,000–91,000 per run-hour, for 168 or 24 runs;
    - RL at 10⁷ hourly steps: 4.2×10⁵ simulated days.
  - The anti-gaming re-run of finalists at a halved time step (E072 §6.6) adds at least 2× on finalists. So whatever
    rung scores an episode needs at least 2× headroom below its own budget.
- **Scope:** Gym design under RULE 1.1.
- **Evidence:** E022, E031, E072, and the figures above.
- **Inference:** Arithmetic.
- **Assumptions:** The campaign sizes are ASSUMED illustrations: 5–20 agents, 20–100 seeds, 2 arms (null-arm per
  E031), 5–20-year horizons.
- **Alternative/defeater check:** Several hosts in parallel would scale campaigns linearly. RULE 1.1 bounds each run,
  not the number of hosts. But the owner's "machine-hogging" intent may limit concurrency (C8).
- **Resolution:** Owner-set campaign sizes and the RULE 1.1 interpretation.
- **Materiality:** High.
- **Plan text must assert:** each gym tier states its target throughput in simulated days per run-hour, labelled
  TARGET, and the audit headroom it leaves.
- **Uncertainty:** The campaign size is a choice, not a fact.

### P02-B11-physics-scale-C7

- **Type:** deductive.
- **Statement:** For LLM agents, decision latency dominates episode wall time, not physics.
  - With daily decisions at 5–60 s each, a 10-year episode takes 5–61 h of agent wall time. At S1, L-b physics for
    the same episode takes about 0.9 h on one core.
  - Decisions at each of the five NAESB cycles per day take 25–304 h.
  - With monthly or event-driven decisions, the episode takes 0.2–2 h.

  So multi-year company episodes must be multi-rate. The agent decides at weekly, monthly or event cadence:
  contracts, capex, rate filings, standing orders and setpoint schedules. Scripted controllers and baseline policies
  execute those decisions at hourly or NAESB-cycle cadence. Operations episodes, lasting days to weeks with
  per-cycle decisions, must be separate from company episodes.
- **Scope:** LLM-driven gym episodes. It does not apply to fast RL or scripted policies.
- **Evidence:** E072 (hourly operations step, daily scheduling step); E031 (two-level episodes and campaigns);
  NAESB WGQ's five nomination cycles (standard industry knowledge, not fetched).
- **Inference:** Decisions × latency.
- **Assumptions:** Latency of 5–60 s per agent decision (ASSUMED).
- **Alternative/defeater check:**
  - *Concurrency.* Running episodes concurrently hides latency for campaign throughput, but not for each episode's
    wall time against the 1-hour run cap.
  - *Faster agents.* Small fast models (about 1 s) would make daily cadence feasible for 10-year episodes (about
    1 h).
- **Resolution:** Measure agent step latency in the first gym prototype.
- **Materiality:** High. It reshapes the gym contract's time model and shows that physics speed beyond about
  10³–10⁴ simulated days per hour does not help LLM-agent episodes.
- **Plan text must assert:**
  - agent cadence is decoupled from physics cadence;
  - company episodes use event-driven or periodic decision points;
  - each episode declares its decision cadence.
- **Uncertainty:** The latency range is wide. The conclusion holds above about 1 s per decision.

### P02-B11-physics-scale-C8

- **Type:** question (owner-only).
- **Statement:** Does RULE 1.1 bound a gym episode, a process run, or wall time spent waiting on remote agents? Must
  multi-hour episodes be chunked into checkpoint-resumable runs of at most 1 hour each? May several 8-core runs
  execute concurrently on one host?
- **Scope:** Applies to the whole gym.
- **Evidence:** E022; `frankensim/AGENTS.md:127-145` ("No run on any host..."; bigger runs need written owner
  approval); refining R4:301 and :910, which raise the same question (E072).
- **Inference:** The C7 figures (5–300 h per episode) make the answer decisive. A full S3 checkpoint is about
  7 MiB, so chunking is cheap technically.
- **Assumptions:** None beyond those of C7.
- **Alternative/defeater check:** None identified after a bounded check. The rule text does not mention episodes.
- **Resolution:** The owner rules on it.
- **Materiality:** High.
- **Plan text must assert:** this as OPEN (owner). The design must be resumable whichever way the owner rules.
- **Uncertainty:** Not applicable (a decision).

### P02-B11-physics-scale-C9

- **Type:** design_option.
- **Statement:** Adopt a fidelity ladder in which the rung follows decision cadence and the timescale of the
  phenomenon, and the scale limits each rung.
  - **F0, capacity/transport network flow.** Pipes are capacity arcs and fuel is a loss factor. Use it for S3
    campaigns, the commercial layer and LP/MILP baselines. Central cost is about 10³ simulated days per hour at S3
    with large uncertainty. Warm starts help.
  - **F1, steady nodal (L-a) once per gas day, with lumped linepack.** Company episodes at S1–S2 and S3 (marginal).
  - **F2, implicit MoL (L-b).** Operations episodes: S1 at full resolution, S2 coarse, S3 on scoped subnetworks only.
  - **F3, event tier.** Lifted fs-gas explicit (L-c) for rupture, blowdown and station events on one system. MoC
    water hammer (L-d) on one liquid line between pump stations. Event windows run from minutes to hours: about
    27 s central for 1,000 km over 2 h. The slow corner (2,000 km, Δx 100 m, 6 h) costs about 1.6 h, so the window
    must be scoped to the surge-affected reach. At about 1,150 m/s a surge crosses 1,000 km in about 15 min.
  - **Liquids batch tracking (L-d) on quasi-steady hydraulics.** All liquid scales. S3 central gives about 480
    simulated days per hour at a 15-min step and about 1,900 at 1 h. Continuous MoC over all S3 liquids is
    infeasible (about 0.04 per hour).
  - **L-e surrogates.** Trained on F2. Used where F1 cannot represent the dynamics and F2 is too costly: S2–S3
    intra-day linepack.

  Switch rules:
  - decision cadence of a day or longer → F0/F1;
  - intra-day linepack or compressor dispatch → F2 or L-e;
  - a phenomenon timescale below the segment acoustic transit (about 5 min per 126 km of gas; about 2 min per
    150 km of liquid line) → F3.
- **Mechanism:** One topology and state spine with level-specific solvers. Each level emits Claims with its rung
  label (E005, E022). Crossing a level is an explicit, receipted state projection.
- **Dependencies:**
  - E020 and E025 gaps D10, D11, D15, D17 and D36;
  - E032 gaps: generalized flow with gains, large sparse LP;
  - a real-gas EOS for F1 and F2 (D1);
  - fs-surrogate certify-or-escalate (R1 §C.5).
- **Cheapest prototype:** F1 and F2 on the S1 Northern Border topology from Form 2 and EBB data (E048, E053). Use
  synthetic pipe attributes and report measured c_u.
- **Promotion thresholds:**
  - S1 F2 at Δx 5 km and Δt 15 min reaches at least 7,300 simulated days per run-hour (3,650 × 2 headroom);
  - S1 F1 reaches at least 10⁵;
  - an F1/F2 cross-check on steady states agrees within the declared tolerance.
- **Retirement threshold:** Demote F2 to scoped use if S1 F2 measures below 1,000 per run-hour.
- **Materiality:** High.
- **Uncertainty:** F0 costs are the least grounded. The structure does not depend on them.

### P02-B11-physics-scale-C10

- **Type:** deductive.
- **Statement:** At S3, surrogates (L-e) are viable only if escalation is rare and local. With the central S3 F2
  costs, escalating to a re-solve of the whole S3 network allows these maximum escalated fractions:
  - 2.8% of simulated days to meet 3,650 per run-hour;
  - 0.09% for the central campaign over 24 runs;
  - 0.8% for the central campaign over 168 runs.

  Escalating instead to a subnetwork covering 1% of S3 raises those limits to about 280%, 8.7% and 77%.
- **Scope:** L-e at S3 with fs-surrogate certify-or-escalate.
- **Evidence:** R1 §C.5 (`fs-surrogate`: POD, DEIM, conformal bands, certify_or_escalate); E025 D36;
  `fermi2_out.txt`.
- **Inference:** Budget per day = surrogate cost + f × escalation cost.
- **Assumptions:** A surrogate evaluation costs 10–1,000 µs per step at S3 (ASSUMED). Training cost is excluded.
- **Alternative/defeater check:** The surrogate could escalate to F1 instead of F2, which is much cheaper. That
  changes what "escalate" certifies.
- **Resolution:** Measure the escalation rate on S1 or S2 hindcasts.
- **Materiality:** Medium-high.
- **Plan text must assert:**
  - escalation is local;
  - the escalation rate is a gated metric with a ceiling;
  - surrogate outputs carry ModelledCalibrated or ModelledUncalibrated status (E005) and are never Measured.
- **Uncertainty:** Moderate.

### P02-B11-physics-scale-C11

- **Type:** recommendation.
- **Statement:** Make a measured physics-cost benchmark an early gate, before the plan commits the S2/S3 ladder or
  the gym throughput targets.
  - Measure c_u, Newton counts and simulated days per run-hour for F1 and F2 on the S1 topology.
  - Measure c_cell for lifted fs-gas on a 2,600-cell network.
  - Record the results as Claims.
  - Until the gate passes, every throughput figure in the plan is labelled HYPOTHESIS.
- **Supporting claims:** C1, C2, C4, C5, C9, C10.
- **Cost:** Small. These are bounded runs well under RULE 1.1.
- **Reversibility:** Full.
- **Acceptance test:** A recorded gate report that gives the following, each with seeds and versions (Five
  Explicits, E022):
  - measured c_u (µs per unknown per iteration) and the median and p95 Newton count;
  - simulated days per run-hour for F1 and F2 at S1 under `timeout 3600`;
  - measured c_cell for L-c.

  Pass: S1 F2 reaches at least 7,300 simulated days per run-hour. If it does not, the C9 retirement rule applies.
- **Materiality:** High.
- **Uncertainty:** Low that it is worth doing.

### P02-B11-physics-scale-C12

- **Type:** deductive.
- **Statement:** Gym replay and logging cannot store state histories at S2–S3.
  - Full hourly S3 state over 10 years is about 0.6 TiB per episode.
  - Hourly logs of 2×10⁴ observation points come to about 13 GiB per episode, or about 7.8 TiB for a 600-episode
    campaign.

  Replay bundles (E031) must therefore hold seeds, actions and periodic checkpoints (about 7 MiB each at S3) and
  rely on deterministic re-simulation. Observation logs must be decimated or aggregated. That makes bit-level solver
  determinism under parallelism a precondition (R2:404 CASP caution; C1-class determinism in E072).
- **Scope:** Gym contract.
- **Evidence:** E031; E072; `fermi_out.txt`.
- **Inference:** Arithmetic.
- **Assumptions:** 8-byte values; observation-point counts as stated.
- **Alternative/defeater check:** Compression (lz4 is already in mining's lockfile, E014) gives perhaps 2–5×, which
  does not change the conclusion.
- **Resolution:** None needed. The conclusion is arithmetic.
- **Materiality:** Medium.
- **Uncertainty:** Low.

## NULL OR BLOCKED RESULT

The competent null was that "all candidate levels are feasible at all scales with margin, so scale does not
constrain the design". It is refuted. It fails for:

- L-c at every scale (C2);
- continuous L-d MoC at S3;
- L-b at operational resolution beyond S1 (C4).

It holds only for L-a daily at S1–S2 and for L-e evaluation, with L-e's escalation caveat (C10).

Not resolved:

- Northern Border's station count (17 vs 19; immaterial to compute);
- its diameter;
- S3 node counts;
- every per-unknown and per-cell cost, which is unmeasured and is the main flip parameter.
