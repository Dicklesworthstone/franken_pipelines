#!/usr/bin/env python3
"""Writes the auditor-A2 B2-physics-scale audit JSONL. Run: python3 -I write_audit.py"""
import json

RUN = "20261127T235105Z"
BATCH = "B2-physics-scale"
AUD = "auditor-A2"
TS = "2026-11-28T02:31:20Z"
OUT = ("/Users/jemanuel/projects/franken_pipelines/planning/mor/.mor/run-20261127T235105Z/audit/"
       "B2-physics-scale.jsonl")
REPRO = "planning/mor/.mor/run-20261127T235105Z/repro/B2-physics-scale"
SCRIPT = f"{REPRO}/scripts/a2_fermi.py"
FOUT = f"{REPRO}/a2_fermi_out.txt"
FS = "/Users/jemanuel/projects/frankensim@3da30373cc (git show; fs-gas, fs-duct, AGENTS.md unchanged at HEAD 93cb0d8678)"
RUNCMD = f"python3 -I {SCRIPT} | tee {FOUT} (auditor-written; claimant's fermi.py/fermi2.py not imported or run)"
P02DIAG = ("scratchpad/mor_repro/P02-B11-physics-scale/fermi.py, fermi2.py, fermi_out.txt (read only after A2's own "
           "run, to diagnose discrepancies; not executed)")

recs = []


def add(cid, outcome, corrected, evidence, execution, resolution, alt, indep, unc, impact):
    recs.append({
        "run_id": RUN,
        "audit_id": f"A-{BATCH}-{cid}",
        "claim_id": cid,
        "auditor": AUD,
        "outcome": outcome,
        "corrected_statement": corrected,
        "evidence_inspected": evidence,
        "execution_performed": execution,
        "resolution_analysis": resolution,
        "alternative_or_defeater_check": alt,
        "independence_assessment": indep,
        "remaining_uncertainty": unc,
        "decision_impact": impact,
        "audit_timestamp_utc": TS,
    })


# ------------------------------------------------------------------ C006
add("C006", "PARTIALLY_SUPPORTED",
    "Without operator data, the system being modelled can be calibrated only at steady or quasi-steady "
    "daily-to-cycle resolution. Public observables are: per nomination cycle (scheduled quantities and OAC, posted "
    "'whenever capacity is scheduled', 18 CFR 284.13(d)(1)); daily (CER key points); and monthly, quarterly or "
    "annual (Form 2/3-Q pages). The only public hydraulic studies in certificate filings are design-day "
    "steady-state flow diagrams (Exhibits G, G-I and G-II under 18 CFR 157.14, with CEII handling), and they "
    "carry no time-resolved pressures. Operational transient fidelity of the modelled system can therefore be "
    "Verified (numerics) but not Validated against field data before operator data arrives. There is one narrow "
    "exception. Public accident-investigation records (NTSB reports and dockets, CPUC decisions) carry "
    "minute-scale SCADA pressure observations for isolated rupture events on other systems, such as San Bruno "
    "Line 132 in 2010. These could support event-tier (F3) validation for those historical events only. The "
    "two-axis framing (Shadow-world fidelity versus real-asset claim fidelity) follows.",
    ["E050: planning/research/R6_public_data_catalog_us_canada.md §18 L1472-1495 (row 3, L1478)",
     "E058: R6 §19.3 L1618-1630 ('Hydraulics | Approximate (steady state, calibrated to OAC)')",
     "E026: planning/research/R1_frankensim_and_matdb.md §F item 4",
     "E065: /Users/jemanuel/projects/franken_pipelines/deep-research-result-chatgpt.md L361",
     "R6 §12 L1018-1027 (NTSB CAROL and dockets)",
     "https://www.ecfr.gov/api/versioner/v1/full/2026-11-01/title-18.xml?part=157&section=157.14 (saved "
     f"{REPRO}/downloads/ecfr_157.14.xml): Exhibit G/G-I/G-II text and CEII clause",
     "https://www.ecfr.gov/api/versioner/v1/full/2026-11-01/title-18.xml?part=284&section=284.13 (saved "
     f"{REPRO}/downloads/ecfr_284.13.xml): (d)(1) and (d)(2)",
     "WebSearch 'NTSB San Bruno ... SCADA pressure data' -> https://www.ntsb.gov/investigations/AccidentReports/Reports/PAR1101.pdf, "
     "https://docs.cpuc.ca.gov/PublishedDocs/PUBLISHED/FINAL_DECISION/131209-02.htm (titles and snippets only; PDF not read)"],
    "curl --compressed of eCFR 157.14 and 284.13 (versioner API), parsed with python3 -I; one web search.",
    "Deductive chain checked. Premise 1 is that public observables are cycle, daily or coarser. R6 §18 row 3 "
    "says this, and the 284.13(d) text confirms it: scheduling-time postings, a monthly lag for no-notice "
    "volumes, and an annual peak-day filing. Premise 2 is that claims take the colour of their weakest input "
    "(NL-1). Hence real-asset transient outputs cannot be Validated. The claimant named one defeater, "
    "certificate hydraulic studies, and it is resolved in the claim's favour. Exhibit G is by regulation a "
    "'daily design capacity' flow diagram with pressures at stations and take-off points. It is a steady "
    "design-day study, not a time series, and CEII procedures apply. The 'any milestone' universal is too "
    "strong only because of accident records.",
    "Bounded check found one credible defeater the claimant did not identify: public accident-investigation "
    "SCADA records give time-resolved pressures for specific rupture events. It narrows the claim to "
    "operational transients of the modelled system; it does not overturn it. Not checked: whether any EBB "
    "(for example a Canadian system) posts intraday linepack or pressure.",
    ["A2-ecfr-primary-text", "A2-R6/R1-digest-reread", "A2-web-search-NTSB"],
    "The NTSB PDF was not read. Pressure-trace availability rests on search snippets plus the CPUC decision "
    "title. Whether NTSB-published operator SCADA counts as 'operator data' is a definitional choice. Per-system "
    "EBB postings of linepack were not surveyed.",
    "Keep the per-milestone real-asset fidelity ceiling (steady or quasi-steady, colour ModelledCalibrated at "
    "best). Optionally add a scoped event-tier validation track that uses public accident records. Do not plan "
    "operational transient validation of Northern Border before operator data.")

# ------------------------------------------------------------------ C007
add("C007", "HYPOTHESIS",
    "HYPOTHESIS, order of magnitude. Whether RULE 1.1 binds a one-system (Northern Border, 2,272 km) "
    "transient episode depends mainly on the per-unknown cost c_u and the discretisation. The spread across "
    "plausible values is about 100×. P00's arithmetic reproduces exactly, but its 10^5-10^6 flop per Newton "
    "iteration for about 4.5k unknowns implies only 22-220 ns per unknown-iteration. At its own grid (Δx 1 km, "
    "Δt 5 min, 2 vars, 3 Newton) a simulated year then costs 0.5-5 min. At c_u = 0.5 µs it costs about "
    "12 min and a 10-year episode about 2 h; at 2 µs, about 8 h. RULE 1.1 can therefore bind decade-long "
    "fine-grid transients, not only multi-decade ones, unless c_u ≲ 0.1-0.3 µs or the grid is coarsened "
    "(Δx 5 km and Δt 15 min cut cost about 15×). A daily quasi-steady 30-year campaign (10,950 nodal solves "
    "of 10^2-10^3 nodes) takes seconds to a few minutes, far below the cap. The directional conclusion "
    "survives: transient physics for short operational episodes, daily quasi-steady for multi-year horizons.",
    ["E022: R1 TL;DR 8 and §A.6", f"{FS}:AGENTS.md L127-146 (RULE 1.1)", "E031: R2 §9",
     "E095: https://tcenergy.com/operations/natural-gas/northern-border-pipeline (fetched; '1,412-mile (2,272-km)')",
     "E098 (diagnosis only): " + P02DIAG, SCRIPT, FOUT + " §3, §3b"],
    RUNCMD,
    "Forecast contract. The estimand is wall time per simulated year under RULE 1.1. The model is a "
    "flop-count Fermi estimate. The resolution is measured solver timings, and no scoring rule is registered. "
    "A2 re-derived 105,120 steps per year, 0.53-5.26 min per simulated year, and 0.26-2.63 h per 30 years "
    "(§3b). The defect is the flop premise, not the arithmetic: 22-220 ns per unknown-iteration excludes EOS "
    "evaluation, assembly and sparse-LU overhead. It is 2-450× below the c_u range (0.5-10 µs) that the P02 "
    "analysis (C057) assumes for the same physics. Under the higher costs the 'does not bind daily, binds "
    "multi-decade' split moves: decade-long transients at Δx 1 km and Δt 5 min also exceed 1 h. The 'well "
    "under a minute' quasi-steady figure holds only at the cheap end (5.5 s at 100 nodes, 5 iterations, "
    "1 µs; 219 s at 1,000 nodes, 10 iterations, 2 µs).",
    "Defeater checked: C057 uses Δx 5 km and Δt 15 min, which reconciles the two estimates. At equal "
    "per-unknown cost the coarser grid is 15× cheaper. The 'parallelises poorly' remark on a single line is "
    "consistent with A2's doubt about C057's 4× S1 speedup. NONE_IDENTIFIED_AFTER_BOUNDED_CHECK beyond this "
    "(R2 numerics lines, RULE 1.1 text and the P02 script were examined).",
    ["A2-independent-fermi-script", "A2-RULE1.1-primary-read"],
    "c_u is unmeasured and is the flip parameter. No implicit pipeline solver exists to time (E020, E025 D11).",
    "Treat every transient-episode wall-time figure as HYPOTHESIS until the benchmark gate (C064). Plan "
    "multi-year episodes on daily quasi-steady physics regardless.")

# ------------------------------------------------------------------ C014
add("C014", "VERIFIED",
    "At frankensim 3da30373cc (fs-duct and fs-gas are unchanged at HEAD 93cb0d8678), no *.rs source under "
    "crates/ genuinely mentions GERG, AGA-8 (or AGA-3/9), Weymouth, Panhandle, Hardy Cross, linepack, "
    "'method of characteristics' or 'compressor station'. The only regex hits for 'line pack' are "
    "substring false positives: 'offline pack' at fs-couple/tests/acoustic_assembly.rs:1554, 'offline-pack' "
    "at fs-govern/src/traceability.rs:1432, and 'inline package' at fs-obs/CONTRACT.md:264. fs-duct/src/fluid.rs:22 "
    "states that 'nonlinear water hammer … [is] outside these models'. The hyphenated 'water-hammer' also "
    "appears only as disclaimers (fs-couple/examples/legacy/cavitating_water_piston.rs:6 and fs-couple/src/legacy/cavitation/water_cell/piston.rs:13) and as benchmark decks "
    "in a requirement row whose status is 'proposed' (fs-govern traceability.rs:1632-1643, RQ-FLUID).",
    [f"{FS}: git grep -i -E 'GERG|AGA-?8|Weymouth|Panhandle|linepack|line pack|method of characteristics|water hammer' -- 'crates/*.rs'",
     f"{FS}: per-keyword counts for hardy.?cross, gas transmission, natural.gas pipeline, compressor station, "
     "isothermal euler, joukowsk, water.hammer, AGA.?(3|8|9), linepack|line.pack",
     f"{FS}:crates/fs-duct/src/fluid.rs L1-30", f"{FS}:crates/fs-govern/src/traceability.rs L1625-1644",
     "E082, E015, E020 (MOR_CASE.md rows)"],
    "git grep at 3da30373cc (read-only), listed in evidence_inspected.",
    "The observation reproduces at the stated commit. E082's two hits are confirmed: one true disclaimer and "
    "one false positive. A broader sweep, including CONTRACT.md files and hyphenated forms, found only further "
    "false positives, disclaimers and a proposed requirement row. 'Joukowsk' hits are Kutta-Joukowski "
    "aerodynamics.",
    "The physics could exist under other names. A2 checked Hardy-Cross, isothermal Euler, compressor station, "
    "gas transmission and the Joukowsky surge formula: none relevant. Generic gas dynamics (fs-gas) and an "
    "incompressible steady network solver (fs-airflow/src/graph.rs L1-18) do exist; the claim does not deny "
    "them (see C015).",
    ["A2-git-grep-at-pinned-commit"],
    "A keyword sweep cannot prove absence. frankensim churns, about 350 commits a day (R1 §F.2), so re-grep at "
    "whatever commit the plan pins.",
    "Confirms that frankensim provides no pipeline-transmission-specific physics to consume; the local "
    "ownership requirement in C015 stands.")

# ------------------------------------------------------------------ C015
add("C015", "PARTIALLY_SUPPORTED",
    "frankensim (3da30373cc) has no pipeline-transmission-specific physics: no GERG/AGA-8, nodal "
    "Weymouth/Panhandle solver, implicit network transient solver, linepack, MoC water hammer or batch "
    "tracking. 'Leverage and expand frankensim' can still mean four things, not three: (1) directly consume the "
    "asupersync-free leaves (fs-matdb, fs-thermochem, fs-evidence and others); (2) author pipeline material and "
    "fluid cards in the TSV grammar, compiled with the pinned xtask matdb-pack; (3) lift or pattern-copy "
    "existing generic kernels with a drift gate. These are fs-gas HLLC/MUSCL networks with Colebrook walls, "
    "valves and compressor endpoints; the fs-airflow steady incompressible Colebrook network; and fs-thermochem "
    "Peng–Robinson. They cannot be Cargo dependencies without the asupersync closure, because fs-gas → fs-la → "
    "fs-exec → asupersync. (4) Build network-scale pipeline hydraulics locally, or contribute generic pieces "
    "upstream. Upstream already charters a liquid-hydraulic network lane that includes water hammer (EXTEND "
    "plan L1763-1769), but with no date. Any milestone that depends on frankensim delivering pipeline physics "
    "therefore has an uncommitted, open-ended dependency.",
    ["E082/E015/E020 re-checked by A2 grep (see C014)",
     f"{FS}:crates/fs-gas/Cargo.toml; crates/fs-la/Cargo.toml (fs-exec dep); crates/fs-exec/Cargo.toml (asupersync dep)",
     f"{FS}: git grep fs_exec and fs_la:: usages in crates/fs-gas/src",
     f"{FS}:crates/fs-airflow/src/graph.rs L1-18",
     f"{FS}:COMPREHENSIVE_PLAN_TO_EXTEND_FRANKENSIM_TO_NEW_DOMAINS.md L1755-1770",
     "E016/E017/E023/E087: R1 TL;DR 1-10, §C.2, §D.2-D.3 (D10, D11, D15), §E.5, §E.6, §F.1, §F.16",
     "E019: R1 TL;DR 5"],
    "git show and git grep at 3da30373cc (read-only).",
    "The premise (C014) is verified. The inference that there are no existing transmission physics to consume "
    "holds. But the claim's own sources (R1 TL;DR 10 and §E.6) recommend 'Lift or pattern-copy fs-gas and "
    "fs-airflow kernels', and C062 itself proposes lifted fs-gas as the F3 event tier. So 'cannot mean "
    "consuming existing pipeline physics' is overstated if 'pipeline physics' includes generic compressible "
    "pipe flow. R1 calls fs-gas 'the nearest thing to a transmission-line transient engine'. A2 confirmed that "
    "fs-gas cannot be an asupersync-free direct dependency: its base dependency fs-la depends on fs-exec, which "
    "depends on asupersync. Lifting is therefore the only consumption route for fs-gas.",
    "Upstream build on request (R1 §E.5, §F.16: mining tranches landed within about a week) is an option with "
    "uncertain timing. It bounds the dependency empirically but not contractually, so it is not a defeater. "
    "The charter of the liquid-hydraulics lane is the same. NONE_IDENTIFIED_AFTER_BOUNDED_CHECK otherwise "
    "(dependency closure, extension plan §5.9 and E.6 posture table examined).",
    ["A2-git-grep-at-pinned-commit", "A2-cargo-closure-read", "A2-R1-digest-reread"],
    "Lift viability depends on fs-gas tests actually passing at the pin. R1 §F.3 reports never-compiled "
    "sections before 2026-11-09, and A2 ran no build.",
    "Add 'lift or pattern-copy generic kernels (fs-gas, fs-airflow, fs-thermochem PR) with a drift gate' as an "
    "explicit leverage mode, and keep a local owner for every pipeline-physics capability.")

# ------------------------------------------------------------------ C054
add("C054", "VERIFIED",
    "At frankensim 3da30373cc (crates/fs-gas unchanged at HEAD 93cb0d8678), six facts hold. (1) "
    "MAX_EULER_CELLS = 1_048_576 (dynamics.rs:51) bounds the sum of branch cells and plenums over the whole "
    "network (network.rs:222, :268-289). MAX_NETWORK_BRANCHES and MAX_NETWORK_PLENUMS are each 4,096 "
    "(network.rs:38-41). (2) All branches advance on 'one accepted common SSP RK2 step', and 'a trial failure "
    "halves the whole network step; no branch may publish independently' (network/step.rs:38-44). The CFL "
    "defaults to 0.4 and is refused above 0.45 (evolve.rs:70-80, :465-470). (3) GasNetwork1d requires 'the "
    "identical frozen gas source' (network.rs:276-279) and exposes one &FrozenGas (:359-361). FrozenGas wraps "
    "FrozenIdealGasMixtureModelV1, an ideal gas (eos.rs:34-46). MixtureNetwork1d is also ideal: MixtureGas "
    "wraps IdealGasEquilibriumV1 (multicomponent/eos.rs:12-18). Peng–Robinson exists only as single-branch "
    "RealGasEuler1d, and no real-gas network type was found. (4) git grep finds no "
    "rayon/std::thread/par_iter/thread::scope/crossbeam in crates/fs-gas/src. fs-exec (Cx) is used only in "
    "burner.rs and component.rs, and only fs_la::decay is imported. (5) CircularTurbulentWall requires Re "
    "within 4000..1e8, roughness/diameter in 0..0.05 and a Mach ceiling of at most 0.3 (CONTRACT.md:4353-4358). "
    "(6) CONTRACT.md says 'not a throughput benchmark' (:1377), 'not a throughput or scaling benchmark' (:1843) "
    "and 'not a wall-clock speedup' (:2887). There is no [[bench]] target and no low-Mach or preconditioned flux "
    "term. RULE 1.1 (AGENTS.md:142-144) reads: 'the answer is a cheaper method (fewer nodes, a coarser mesh, a "
    "smaller solver, a read of existing results), not a bigger run.'",
    [f"{FS}:crates/fs-gas/src/dynamics.rs L40-60", f"{FS}:crates/fs-gas/src/dynamics/network.rs L30-45, L207-380",
     f"{FS}:crates/fs-gas/src/dynamics/network/step.rs L30-50", f"{FS}:crates/fs-gas/src/dynamics/evolve.rs L60-90, L455-475",
     f"{FS}:crates/fs-gas/src/dynamics/eos.rs L20-70", f"{FS}:crates/fs-gas/src/dynamics/nonideal.rs L1-60",
     f"{FS}:crates/fs-gas/src/multicomponent/network.rs L225-300; multicomponent/eos.rs L10-20",
     f"{FS}:crates/fs-gas/CONTRACT.md L1372-1380, L1838-1846, L2396-2408, L2882-2890, L4345-4362",
     f"{FS}:crates/fs-gas/Cargo.toml", f"{FS}:AGENTS.md L127-146",
     f"{FS}: git grep threading and low-Mach patterns in crates/fs-gas", "E093, E094, E016, E022, E025"],
    "git show / git grep at 3da30373cc; git diff --stat 3da30373cc HEAD -- crates/fs-gas (empty).",
    "Every cited line was re-read at the stated commit and matches. A2 adds two facts. MixtureNetwork1d is "
    "ideal-gas too, so the claimant's open check about real-gas networks resolves negatively. fs-gas's "
    "dependency fs-la contains threaded code (gemm, eigen), but fs-gas uses only fs_la::decay. The ellipsis in "
    "the RULE 1.1 quote elides 'a read of existing results'; harmless.",
    "Checked for hidden parallelism through dependencies (fs-exec, fs-la), for local time stepping (the "
    "network halves globally) and for an implicit transport path (implicit only for wall thermal storage, "
    "network/thermal.rs:1, :55). NONE_IDENTIFIED_AFTER_BOUNDED_CHECK.",
    ["A2-primary-source-reread-at-pinned-commit"],
    "The threading absence is a grep result, not proof. The snapshot holds only at 3da30373cc and HEAD "
    "93cb0d8678, so re-grep at the plan's pin.",
    "Bounds fs-gas to a single-thread, globally CFL-stepped, ideal-gas network engine, so it is an event-tier "
    "and cross-check oracle (C055, C062). High-pressure gas events in it carry ideal-gas error.")

# ------------------------------------------------------------------ C055
add("C055", "PARTIALLY_SUPPORTED",
    "Explicit HLLC/MUSCL (L-c, fs-gas) cannot be the company or operations episode engine at any scale "
    "under RULE 1.1. S1 at Δx 1 km and 0.5 µs per cell-stage gives about 18 simulated days per hour on the "
    "2,272-km mainline (13-16 at 2,600-3,200 km). Reaching 3,650 per hour needs c_cell ≈ 1.7-2.4 ns, or "
    "Δx ≈ 14-17 km. The fast corner (Δx 5 km, 0.1 µs) gives about 1,600-2,400 per hour. That is short of "
    "3,650 only by 1.5-2.3×: c_cell ≲ 40-60 ns would reach one 10-year episode per hour at Δx 5 km. The "
    "2×-headroom target (7,300) and the campaign targets (13,000-91,000 per run-hour) remain out of reach, "
    "and 5-km cells cannot resolve the events L-c exists for. S3 exceeds the 4,096-branch cap at every assumed "
    "node count. It also exceeds MAX_EULER_CELLS for Δx below 0.33-0.46 km. S2 exceeds the branch cap only "
    "at the upper end of its assumed 10^3-10^4 segments. fs-gas has no threading, so one episode cannot use 8 "
    "cores. fs-gas networks are ideal-gas only, so the 3-µs Peng–Robinson upper bound applies only to "
    "single-branch RealGasEuler1d. Event-scoped use is feasible: a 2-h window at Δx 1 km costs about 17-24 s "
    "at 0.5 µs.",
    ["E093 (re-read; see C054)", "E016: R1 §C.2", "E022", SCRIPT, FOUT + " §0, §2", "E098 (diagnosis only): " + P02DIAG],
    RUNCMD,
    "The cost model was re-derived independently: cells × (86,400/Δt_CFL) × 2 stages × c_cell, so cost scales "
    "with L·Δx⁻² (§2). Claimant figures reproduce within 10-15%; the differences come from the length and wave "
    "speed used (the P02 central uses 2,600 km). Two corrections. (a) P02's own script flags the 4,096-branch "
    "cap at S2 only at its slow corner (10,000 segments), not at its central 3,000, so 'S2 exceeds the cap' "
    "is overstated. (b) The uncertainty field says 'robust across a 30× range in c_cell'. That holds at "
    "Δx 1 km (a 40× margin), but at Δx 5 km the margin to 3,650 per hour is only 1.5-2.3×. The core "
    "conclusion, 'not the episode engine', survives because of the headroom and campaign targets and because "
    "5-km cells defeat L-c's purpose.",
    "Defeaters checked. (1) Coarse cells: they reach the target only at Δx ≥ 14 km, where Godunov dissipation "
    "at Mach 0.02-0.04 is high. There is no low-Mach fix (A2 grep). (2) An optimised kernel at about 20-50 ns "
    "per cell-stage would make Δx 5 km single-episode feasible but not campaign-feasible. fs-gas is not "
    "optimised for throughput, and its contract disclaims benchmarks. (3) Episode-level parallelism (8 "
    "independent episodes) scales campaigns, not single-episode wall time. (4) An upstream implicit solver is "
    "absent (E025 D11).",
    ["A2-independent-fermi-script", "A2-primary-source-reread-at-pinned-commit"],
    "c_cell is unmeasured; no fs-gas build or run was done. A measured value below about 60 ns would reopen "
    "coarse single-episode use.",
    "Keep fs-gas as the F3 event tier and cross-check oracle, labelled Estimated. Measure c_cell early, since "
    "it is cheap: fs-gas exists behind experimental-euler, and a 2,600-cell network is within its caps.")

# ------------------------------------------------------------------ C056
add("C056", "PARTIALLY_SUPPORTED",
    "Normal-operation gas transmission transients are friction-dominated and diffusive. For a Northern "
    "Border-like line (578 kg/s, D ≈ 1.03 m ASSUMED, ρ 40-80 kg/m³, c ≈ 400 m/s): Mach is 0.022-0.043, far "
    "below the 0.3 ceiling. Re ≈ 6.0×10⁷, which reaches 10⁸ at about 4.0 Bcf/d. Acoustic transit is about "
    "5.3 min per 126-km section and 1.6 h for the line. Inventory is about 1.5-3.0 days of throughput (2.3 at "
    "ρ 60). The explicit acoustic step is about 1 s at Δx 1 km, so a 5-15-min implicit step takes about "
    "300-900× fewer steps. The friction-diffusion relaxation time of a section depends on its definition. "
    "With the secant diffusivity K = 2Dc²/(λ|u|) at the stated operating point (u 8.7-17.3 m/s), "
    "τ = L²/K ≈ 1.1-2.2 h. With the linearised (tangent) K = Dc²/(λ|u|), τ ≈ 2.2-4.4 h. The fundamental-mode "
    "decay L²/(π²K) is ≈ 0.2-0.45 h. An implicit Δt of about 5 min resolves the section dynamics under all "
    "three definitions. Δt = 15 min is adequate for hour-scale linepack swings and marginal for the fastest "
    "section mode. Δt = 1 h captures only linepack trends. An ideal-gas network understates linepack mass by "
    "about 8-18% at 40-100 bar (Z ≈ 0.92-0.82).",
    ["E093/E016 (Mach ≤ 0.3 ceiling re-read)", "E095: TC Energy page (fetched; length only; no diameter or capacity stated)",
     "E053: R6 §3.5 (not re-read beyond MOR_CASE row)", SCRIPT, FOUT + " §1",
     "E098 (diagnosis only): fermi.py L170-190 and fermi_out.txt L97-100"],
    RUNCMD,
    "A2 recomputed every timescale independently (§1). Mach, Re, the Re=10⁸ flow (4.03 Bcf/d), acoustic "
    "transit, inventory and the explicit-step ratios (309-926) all match. The stated K range "
    "(2.3-6.9×10⁶ m²/s) and τ range (0.6-1.9 h) do not follow from the stated operating point. Diagnosis: "
    "P02's script evaluates K at u = 5, 9 and 15 m/s, and u = 5 m/s lies outside the 8.7-17.3 m/s implied by "
    "2.4 Bcf/d. K also uses the secant form; perturbation linearisation of λρu|u|/2D halves it. The "
    "τ-definition spread (0.2-4.4 h) is larger than the claimed ±30%. The qualitative conclusion (diffusive "
    "regime, minute-scale implicit steps, explicit CFL wasteful by hundreds) survives, and Colebrook λ at "
    "Re 6×10⁷ is 0.0082-0.0104 for ε of 10-46 µm, bracketing the assumed 0.0095.",
    "Defeaters checked. The Re ceiling is confirmed as a HYPOTHESIS refusal risk above about 4 Bcf/d per "
    "42-inch line. Ideal-gas linepack bias is confirmed (it uses Z; A2's density check: 59 kg/m³ at 70 bar and "
    "Z 0.86). Flow reversal in looped systems can trigger Colebrook transition refusals (R1 §F.10), which is "
    "relevant to transients but not to timescale separation. NONE_IDENTIFIED_AFTER_BOUNDED_CHECK beyond these.",
    ["A2-independent-fermi-script", "A2-primary-source-reread-at-pinned-commit"],
    "The Northern Border diameter, the 2.4 Bcf/d flow and the station spacing remain unverified [S]: "
    "northernborder.com did not resolve, and the TC page gives no diameter or capacity. The τ definition "
    "relevant to agent decisions has not been chosen.",
    "Supports L-b (implicit MoL) as the transient rung. Set the default Δt nearer 5 min than 15 min when "
    "intra-section dynamics matter, and use a real-gas EOS for linepack.")

# ------------------------------------------------------------------ C057
add("C057", "PARTIALLY_SUPPORTED",
    "Estimated, unmeasured feasibility of implicit MoL (L-b) for multi-year episodes under RULE 1.1. Cost per "
    "simulated day is (L/Δx)·n_vars·(86,400/Δt)·N_newton·c_u, so S3/S1 ≈ 150-180× at equal settings. "
    "S1 (Δx 5 km, Δt 15 min, 3 vars, 2,272-3,200 km): about 3,300-4,600 simulated days per hour on one core "
    "at the claimant's central N·c_u = 6 µs, and about 13,000-18,000 at N·c_u = 1.5 µs. One 10-year episode "
    "per hour on one core needs N·c_u ≲ 5-7.5 µs; 7,300 per hour needs ≲ 2.7-3.8 µs. The '≈16,000 on 8 cores' "
    "S1 figure rests on a 4× intra-solve speedup for a single 1-D line of about 1,400 unknowns, which is "
    "doubtful. Campaign throughput is better obtained by running about 8 single-core episodes per 8-core run. "
    "S2 (40,000 km) at central settings gives about 260 per hour; coarse settings (Δx 10 km, Δt 1 h, "
    "isothermal) give about 3,100 at central cost and up to about 19,000 at the fast cost. S3 at operational "
    "resolution needs N·c_u ≲ 0.04 µs on one core, which is infeasible: the central figure is 26 per hour, "
    "and the fast corner reaches about 2,200 on one core, or about 13,000 only with an assumed 6× 8-core "
    "speedup. S3 L-b is therefore for scoped subnetworks.",
    ["E020, E025 (D11 absent; R1 §D.2 row 11 re-read)", "E032: R2 L384-406 (fsci numerics)", "E022", SCRIPT,
     FOUT + " §3", "E098 (diagnosis only): fermi.py Lb triples, fermi2.py"],
    RUNCMD,
    "Forecast contract. The estimand is simulated days per run-hour. It resolves on measured c_u and Newton "
    "counts on the S1 topology; no scoring rule is registered. A2 reproduced S1 4,585 (2,272 km), S2 260, "
    "S3 26 (geometric-mean length) and the S3 fast corner 2,168 on one core. Back-solving gives a claimant "
    "N·c_u of 4.9-6.9 µs. A2's own bottom-up prior is c_u ≈ 0.1-2 µs (block-tridiagonal 3×3 LU plus EOS per "
    "cell), central about 0.5 µs. That makes S1 about 4× more comfortable and leaves S3 infeasible, so the "
    "S1/S3 contrast is robust and S1 feasibility is likely but unmeasured. The '168 runs' campaign fit "
    "depends on the 8-core S1 rate, which in turn depends on an implausible intra-line speedup. "
    "Episode-level parallelism gives about 8 × 4,000 ≈ 32,000 per 8-core run-hour at the claimant's central, "
    "which fits better.",
    "Defeaters checked. (1) Faster linear algebra (c_u 0.1-0.3 µs) is plausible; it flips S2 central to "
    "feasible and leaves S3 central at about 200-500 per hour, which agrees with the claimant. (2) GERG-2008 "
    "per cell per iteration would push cost up. (3) fsci's CASP thread-local portfolio and rayon "
    "determinism caveats (R2 L404-406) may reduce parallel gains further.",
    ["A2-independent-fermi-script"],
    "c_u and N_newton are unmeasured, and no implicit network solver exists to time. The corners span about "
    "two orders of magnitude.",
    "Keep L-b at S1 as a TARGET, coarse S2 as a HYPOTHESIS and S3 as scoped only. Drop or relabel the S1 "
    "8-core figure and plan campaign throughput on episode-level parallelism.")

# ------------------------------------------------------------------ C058
add("C058", "VERIFIED",
    "Conditional on the stated, unmeasured assumptions (10 Newton iterations, c_u = 2 µs, geometric-mean "
    "node counts of 150, 3,000 and 60,000), steady nodal L-a solved once per gas day gives about 1.2×10⁶ "
    "(S1), 6×10⁴ (S2) and 3,000 (S3) simulated days per hour. A2 re-derived 1.16×10⁶, 5.7×10⁴ and 2,846. "
    "Hourly quasi-steady S3 is about 120-125 per hour. S1 and S2 daily are feasible with wide margin at "
    "central values. S3 daily is marginal at the claimant's central and feasible under A2's prior (5 "
    "iterations, 1 µs: about 11,000 per hour). The stated S3 range of 200-24,000 holds node count at 60,000; "
    "including the assumed 2×10⁴-2×10⁵ node spread widens it to about 60-72,000. L-a imposes zero storage "
    "change per steady solve, so it needs lumped per-segment linepack bookkeeping (quasi-steady storage "
    "terms) before the E008 balance identity can carry a nonzero Δlinepack.",
    ["E020 (A2 grep: no Weymouth/Panhandle/Hardy-Cross; see C014)", "E032: R2 L384-406", "E008 (MOR_CASE row)",
     "E051/E053 (MOR_CASE rows; node-count sources not exercised)", SCRIPT, FOUT + " §4",
     "E098 (diagnosis only): fermi2.py L-a block"],
    RUNCMD,
    "The deduction holds given its premises. The arithmetic reproduces to 2-5% (§4). A2's alternative prior "
    "falls inside the claimed S3 range. The linepack inference is a correct structural deduction: a pure "
    "steady solve forces receipts = deliveries + fuel per day.",
    "Compressor and regulator control-mode switching can raise iteration counts (the claimant's slow corner "
    "is 30); A2 included this. Dispatch optimisation is correctly assigned to the agent or baseline. The "
    "absence of a nodal solver was confirmed by grep. NONE_IDENTIFIED_AFTER_BOUNDED_CHECK beyond the "
    "node-spread widening.",
    ["A2-independent-fermi-script", "A2-git-grep-at-pinned-commit"],
    "c_u, Newton counts and S3 node counts are unmeasured, so this is VERIFIED as a conditional derivation, "
    "not as a performance fact.",
    "Supports F1 (daily L-a plus lumped linepack) as the company-episode rung at S1-S2, with S3 daily "
    "contingent on the benchmark and a node count from EBB location masters.")

# ------------------------------------------------------------------ C059
add("C059", "VERIFIED",
    "Under RULE 1.1, wall time, not memory or cores, is the binding constraint for gym simulation. The "
    "estimated solver memory for L-b at S3 is about 0.6-0.8 GiB even at about 1-1.4×10⁶ unknowns, and L-c at "
    "MAX_EULER_CELLS is about 0.3 GiB, both against a 16 GiB cap. One caveat: naive dense-snapshot POD "
    "training of an S3 surrogate (about 2.4×10⁵ states × 10⁴ snapshots ≈ 18 GiB) would exceed the cap, so "
    "L-e training must be streamed or randomised. The throughput targets are 3,650 simulated days per "
    "run-hour for one 10-year episode per 1-hour run (7,300 for 20 years), and 13,036-91,250 per run-hour "
    "for the central campaign of 2.19×10⁶ simulated days over 168 or 24 runs. RL at 10⁷ hourly steps is "
    "4.17×10⁵ simulated days. The illustrative campaign range spans 3.65×10⁵ to 2.9×10⁷ simulated days. "
    "The anti-gaming finalist re-run at a halved time step (E072 §6.6) costs about 2× the original episode "
    "(somewhat less for implicit solvers, whose Newton counts drop at smaller Δt), plus the other listed "
    "detectors. A rung whose finalists must re-run inside one capped run therefore needs about 2× headroom.",
    ["E022", f"{FS}:AGENTS.md L127-146", "E031: R2 §9 (null-arm baselines)",
     "E072: /Users/jemanuel/projects/franken_oil_refining/planning/research/R4_runtime_suite_and_siblings.md L670-694 (anti-gaming row)",
     SCRIPT, FOUT + " §5, §5b", "E098 (diagnosis only): fermi.py memory block"],
    RUNCMD,
    "The arithmetic reproduces exactly (§5). The memory estimate was made independently with a different "
    "sparsity model, 39 nnz per unknown at 12 bytes plus work vectors: 0.56 GiB at 9.6×10⁵ unknowns, against "
    "the claimant's 0.7. The 'halved time step' detector is in the refinery adaptation column of E072; "
    "applying it to pipelines is an inference.",
    "Multi-host parallelism scales campaigns, subject to C061. Episode-level parallelism within one 8-core "
    "run also raises campaign throughput without intra-solve speedup. Neither changes which constraint "
    "binds. NONE_IDENTIFIED_AFTER_BOUNDED_CHECK otherwise.",
    ["A2-independent-fermi-script", "A2-RULE1.1-primary-read", "A2-refining-R4-reread"],
    "Campaign sizes are owner choices. Memory figures are estimates, not measurements.",
    "State a TARGET throughput and audit headroom for each gym tier. Budget L-e training memory separately.")

# ------------------------------------------------------------------ C060
add("C060", "PARTIALLY_SUPPORTED",
    "For LLM agents at 5-60 s per decision, a 10-year episode needs 5.1-61 h of agent wall time with daily "
    "decisions, 25-304 h with decisions at all five NAESB cycles, 0.7-8.7 h weekly and 0.17-2.0 h monthly. "
    "S1 L-b physics takes about 0.9 h on one core at about 4,000 simulated days per hour. Decision latency "
    "therefore dominates at daily or finer cadence. At monthly cadence, agent time (0.17-2 h) and S1 physics "
    "time (about 0.9 h) are comparable, so faster physics still helps. The agent-only throughput ceiling is "
    "about 60-720 simulated days per hour for daily decisions and about 1,800-22,000 for monthly. Physics "
    "faster than that ceiling adds little: roughly 10³ for daily cadence and 10⁴-2×10⁴ for monthly. If "
    "per-episode wall time must stay within about 1-2 h, which is the RULE 1.1 reading in C061, multi-year "
    "company episodes must be multi-rate. The agent then decides at weekly, monthly or event cadence while "
    "scripted controllers and baselines act at hourly or NAESB-cycle cadence, and operations episodes (days "
    "to weeks with per-cycle decisions) are separate. If episodes may be chunked and resumed, daily cadence "
    "is slow but admissible.",
    ["E072: refining R4 §6.6 L670-694 (hourly ops step, daily scheduling step)", "E031: R2 §9", SCRIPT, FOUT + " §6",
     "E098 (diagnosis only): fermi.py LLM block"],
    RUNCMD,
    "The arithmetic reproduces exactly (§6). Two corrections. (1) 'Physics speed beyond about 10³-10⁴ "
    "simulated days per hour does not help' is cadence-dependent. At monthly cadence with 5-s decisions the "
    "agent ceiling is about 22,000 per hour, and 10³ per hour of physics (3.65 h) would dominate. (2) 'Must "
    "be multi-rate' is a design inference conditional on a per-episode wall-time cap. It is not entailed by "
    "the arithmetic alone. The five-cycle count (Timely, Evening, Intraday 1-3) is cited by the claimant as "
    "verified elsewhere (C072); A2 did not re-fetch NAESB.",
    "Concurrency hides latency for campaigns but not per episode, as the claimant states. Batching (one LLM "
    "call issuing a standing policy for many periods) is itself the multi-rate remedy. Sub-second small models "
    "make daily cadence about 1 h per 10 years. NONE_IDENTIFIED_AFTER_BOUNDED_CHECK beyond these.",
    ["A2-independent-fermi-script", "A2-refining-R4-reread"],
    "The latency range is assumed and unmeasured. The NAESB cycle table was not independently fetched in this "
    "audit.",
    "Decouple agent cadence from physics cadence, and have each episode declare its decision cadence. Keep "
    "physics-speed targets cadence-specific rather than capping them at 10³-10⁴.")

# ------------------------------------------------------------------ C061
add("C061", "VERIFIED",
    "Owner-only question, pivotal and unanswered by the sources. Does RULE 1.1 apply to franken_pipelines "
    "runs at all? It is stated in frankensim's AGENTS.md as 'No run on any host … may use more than 16 GiB of "
    "RAM, 8 cores, or 1 hour of wall time. Builds and test runs count.' Refining R4 L301 treats suite-wide "
    "application as conditional on the owner. If it applies, does it bound a gym episode, a process run, or "
    "wall time spent waiting on remote agents? Must multi-hour episodes be chunked into checkpoint-resumable "
    "runs of at most 1 hour each? May several 8-core runs execute concurrently on one host? Chunking is "
    "technically cheap. A full S3 state is about 1.8 MiB at central resolution (Δx 5 km, 3 vars) and about "
    "7 MiB at the slow-corner resolution (Δx 2 km, 4 vars). RULE 1.1 also requires that an agent's running "
    "jobs stop when the agent stops, which bears on long episodes waiting on agents.",
    [f"{FS}:AGENTS.md L127-146", "E094", "E125: refining R4 L301 and L910 (re-read)", "E072", "E022",
     SCRIPT, FOUT + " §5b"],
    RUNCMD + " (checkpoint sizes only)",
    "Question contract. It is pivotal: C060's latency figures (5-304 h per episode) and C059's campaign "
    "targets change by an order of magnitude depending on the answer. The cheapest step is to put the "
    "question to the owner. The RULE 1.1 text was re-read: it mentions runs, builds and tests, never "
    "episodes, and bigger runs need written owner approval that no agent can give. Refining R4 L910 raises "
    "the same question for refining episodes. The '7 MiB' checkpoint is the claimant's slow-corner state, so "
    "A2 corrects the attribution and gives the central figure.",
    "NONE_IDENTIFIED_AFTER_BOUNDED_CHECK: no franken_pipelines AGENTS.md exists, and no other repo text "
    "answering the episode question was found in the sources examined.",
    ["A2-RULE1.1-primary-read", "A2-refining-R4-reread"],
    "Not applicable: it is the owner's decision.",
    "Record as OPEN (owner). Design episodes to be checkpoint-resumable either way.")

# ------------------------------------------------------------------ C062
add("C062", "PARTIALLY_SUPPORTED",
    "Design option, well-formed, with need, mechanism, dependencies, cheapest prototype, promotion and "
    "retirement thresholds. It is a fidelity ladder in which the rung follows decision cadence and phenomenon "
    "timescale, and scale limits each rung. F0 is capacity/transport flow (cost least grounded). F1 is daily "
    "steady nodal plus lumped linepack. F2 is implicit MoL: S1 full, S2 coarse, S3 on scoped subnetworks. F3 "
    "is the event tier: lifted fs-gas explicit, plus MoC on one liquid line, scoped to the surge reach. A2's "
    "recomputation reproduces the supporting estimates: MoC 2-h window over 1,000 km about 26 s at "
    "Δx 250-500 m and 0.2-0.8 µs per node-step; slow corner about 1.6 h; continuous S3 MoC about 0.04-0.7 "
    "simulated days per hour; surge transit about 14.5 min per 1,000 km and 2.2 min per 150 km. Four "
    "amendments. (a) fs-gas networks are ideal-gas only, so F3 high-pressure natural-gas rupture or blowdown "
    "on a network has about 8-18% density error and no Joule–Thomson cooling; real-gas F3 needs single-branch "
    "RealGasEuler1d (PR) or a new real-gas network. (b) The S1 F2 promotion threshold of ≥7,300 simulated "
    "days per run-hour corresponds to N·c_u ≲ 3.8 µs on one core for 2,272 km, or 2.7 µs for 3,200 km (c_u ≲ 1.3 µs at 3 Newton iterations). "
    "The claimant's own central passes it only through an assumed 4× intra-line 8-core speedup, so the "
    "threshold should say whether it is single-core. (c) F0 at S3 depends on capabilities the suite lacks: "
    "large sparse LP and generalized flow with gains (fsci linprog is dense). Its arcs·log(arcs) "
    "network-simplex cost model does not cover gains. (d) Campaign throughput should come from episode-level "
    "parallelism.",
    ["E093/E016 (fs-gas network EOS re-read; see C054)", "E020, E025, E032 (R2 L384-406)", "E087: R1 §C.5, §E.5",
     "E005, E022, E048, E053 (MOR_CASE rows)", SCRIPT, FOUT + " §3, §7, §8",
     "E098 (diagnosis only): fermi.py Ld_moc/Ld_batch triples, fermi2.py L-0 block"],
    RUNCMD,
    "Design-option contract. Need: C055-C058, re-audited here. Mechanism: a shared topology and state spine "
    "with receipted projections. Dependencies are listed and A2 confirmed them absent (D10, D11, D15; E032 "
    "gaps). A prototype, promotion and retirement are given. A2 left the batch-tracking and L-e cost "
    "structures unrecomputed beyond plausibility, so the range of 14-40,000 stands as the claimant's.",
    "Alternatives checked: a single-fidelity transient twin (refuted by C057 at S3) and a steady-only twin "
    "(cannot represent intra-day linepack). No other credible ladder structure was found. The main breakpoint "
    "is measured c_u.",
    ["A2-independent-fermi-script", "A2-primary-source-reread-at-pinned-commit"],
    "F0, batch-tracking and surrogate costs are least grounded. F3 gas fidelity depends on whether a "
    "real-gas network is built or lifted.",
    "Adopt the ladder as a candidate. Amend F3 with the real-gas caveat and the promotion threshold with "
    "core-count wording, and list sparse LP and generalized flow as an F0 dependency.")

# ------------------------------------------------------------------ C063
add("C063", "PARTIALLY_SUPPORTED",
    "At S3, surrogates (L-e) are viable only if escalation is rare and local. With surrogate evaluation at "
    "about 9.6 ms per simulated day (100 µs per 15-min step, assumed), escalating to a full-S3 F2 re-solve "
    "gives the claimed maximum escalated fractions (2.8% for 3,650 per run-hour; 0.09% for the central "
    "campaign over 24 runs; 0.77% over 168 runs) only if the escalation runs at the 8-core S3 F2 rate (about "
    "104 per hour, an assumed 4× speedup). That assumption is not stated in the claim. At the 1-core "
    "central rate (26 per hour) the limits are 0.71%, 0.02% and 0.19%. Escalating to a 1% subnetwork raises "
    "them to about 70%, 2.2% and 19% at 1 core, or 282%, 8.6% and 77% at 8 cores. Faster linear algebra "
    "(c_u about 0.2 µs) multiplies all limits by about 10.",
    ["E087: R1 §C.5 (fs-surrogate certify_or_escalate)", "E025 (D36)", "E005", SCRIPT, FOUT + " §7",
     "E098 (diagnosis only): fermi2.py L33-46 (lb_s3_central_8 = 138/4)"],
    RUNCMD,
    "The budget identity f_max = (3,600/R − s)/E was re-derived independently. The claimant's figures "
    "reproduce exactly only with E = 34.6 s per simulated day. Diagnosis: P02's fermi2.py sets the "
    "escalation cost to the S3 central 1-core cost divided by 4. The qualitative conclusion holds across both "
    "the 1-core and 8-core rates and the faster-linear-algebra variant: global escalation must stay below "
    "about 0.02-2% for campaigns.",
    "Escalation to F1 instead of F2 is cheaper but certifies something different, as the claimant notes. "
    "Escalation at step rather than day granularity leaves the time fraction unchanged but adds F2 restart "
    "or spin-up cost, which is unmodelled. NONE_IDENTIFIED_AFTER_BOUNDED_CHECK beyond these.",
    ["A2-independent-fermi-script"],
    "Surrogate evaluation and escalation costs are assumed. Escalation rates are unknown until S1/S2 "
    "hindcasts exist.",
    "Make escalation local by design and gate the escalation rate with a ceiling. Whenever an "
    "escalation-fraction limit is stated, also state the core count behind it.")

# ------------------------------------------------------------------ C064
add("C064", "PARTIALLY_SUPPORTED",
    "Make a measured physics-cost gate an early milestone, before committing the S2/S3 ladder or the gym "
    "throughput targets, and label every throughput figure HYPOTHESIS until it passes. The gate has two "
    "parts with different costs. (a) Measuring c_cell for lifted fs-gas on a network of about 2,600 cells is "
    "cheap and can be done now: the code exists behind the experimental-euler feature and is within its "
    "caps, but it is unbenchmarked. (b) Measuring c_u, Newton counts and simulated days per run-hour for F1 "
    "and F2 on the S1 topology first requires minimal F1 and F2 prototypes. Neither exists in frankensim or "
    "the suite (R1 D10, difficulty M; D11, difficulty L), so this part is not 'small'. A cheaper proxy "
    "would do as a first step: an implicit 1-D isothermal or non-isothermal single-line solver with banded "
    "or sparse LU, run under timeout 3600. The pass criterion (S1 F2 ≥ 7,300 simulated days per run-hour) "
    "should state its core count; on one core it means N·c_u ≲ 3.8 µs. Record results as Claims with seeds "
    "and versions.",
    ["E022", "E093 (fs-gas re-read: no [[bench]], experimental-euler gating in Cargo.toml)",
     "E098 (diagnosis only)", "R1 §D.2 rows 10-11 (difficulty M, L)", SCRIPT, FOUT + " §2, §3"],
    RUNCMD + " (threshold back-solve)",
    "Recommendation contract. Supporting claims: C054 is VERIFIED; C055, C057, C062 and C063 are PARTIALLY "
    "SUPPORTED; C058 is VERIFIED (conditional). Every audited throughput conclusion turns on unmeasured "
    "c_u and c_cell, so the value of information is high. Reversibility is full. The loss asymmetry favours "
    "measuring first: a wrong 20× c_u prior flips the S2 verdict and the S1 promotion. The claimant "
    "understates cost by treating F1 and F2 as runnable. The acceptance test is concrete and compatible with "
    "RULE 1.1.",
    "Alternative: commit the ladder on estimates. It is rejected because the corners span about 100×. A "
    "second alternative is to measure only the proxy and the fs-gas c_cell first, deferring full F1 and F2; "
    "it is cheaper and is folded into the corrected statement.",
    ["A2-independent-fermi-script", "A2-primary-source-reread-at-pinned-commit"],
    "The effort to build minimal F1 and F2 is unestimated. The proxy-to-production c_u ratio is unknown.",
    "Schedule the fs-gas c_cell measurement and a c_u proxy benchmark in the first milestone. Make full F1/F2 "
    "S1 timings the promotion gate for the ladder.")

# ------------------------------------------------------------------ C065
add("C065", "PARTIALLY_SUPPORTED",
    "Storing gym state histories is impractical at S3 and at S2 campaign scale. Full hourly S3 state over "
    "10 years is about 0.15 TiB per episode at central resolution (1.8 MiB snapshots, Δx 5 km, 3 vars). "
    "The claimed 0.6 TiB uses the slow-corner state of 7 MiB. A 600-episode campaign then needs about "
    "92-350 TiB. At S2 it is about 16 GiB per episode, which is storable singly, but about 9 TiB per "
    "campaign. Hourly logs of 2×10⁴ observation points at 8 bytes come to 13.05 GiB per episode and about "
    "7.65 TiB (8.4 TB) per 600-episode campaign. Replay bundles (E031) should therefore hold seeds, actions "
    "and periodic checkpoints and rely on deterministic re-simulation, with observation logs decimated or "
    "aggregated. Bit-level solver determinism under parallelism is the clean precondition for seed-and-action "
    "replay. The alternative is dense checkpoints (daily 7 MiB is about 25 GiB per episode) with "
    "tolerance-based replay verification.",
    ["E031: R2 §9 (replay)", "E072: refining R4 §6.6 (replay and evidence row; determinism class)",
     "E032: R2 L404-406 (CASP caution)", "E014 (MOR_CASE row; lz4)", SCRIPT, FOUT + " §5b",
     "E098 (diagnosis only): fermi.py memory block (unk = 298,851 mi/2 km × 4)"],
    RUNCMD,
    "The arithmetic reproduces: 0.585 TiB for 7-MiB hourly snapshots and 13.05 GiB per episode of logs. "
    "Corrections: 600 × 13.05 GiB is 7.65 TiB, not 7.8. The 7-MiB state is the slow corner, not the "
    "central. 'Cannot store at S2' holds for campaigns, not single episodes. 'Precondition' is softened to "
    "'clean precondition, or dense checkpoints'.",
    "Compression: smooth hourly series may compress more than 2-5×, but even 10× leaves S3 campaigns at "
    "about 9-35 TiB. Float32 storage halves it. Neither changes the design conclusion. "
    "NONE_IDENTIFIED_AFTER_BOUNDED_CHECK otherwise.",
    ["A2-independent-fermi-script"],
    "Observation-point counts and resolution are assumptions, as is the owner's storage budget.",
    "Specify replay as seeds plus actions plus periodic checkpoints. Make the determinism class an explicit "
    "gym-contract field and give observation logs a decimation policy.")

with open(OUT, "w", encoding="utf-8") as fh:
    for r in recs:
        fh.write(json.dumps(r, ensure_ascii=False) + "\n")
print(f"wrote {len(recs)} records to {OUT}")
