# B1 — Network and physics representation (PQ-2, with PQ-5)

- Session `RS-20261127-franken-pipelines-design` · Pass **B1** · Date 2026-11-27 · Mode `fresh-question`, tier T3.
- Inputs read: `planning/brenner/BRENNER_BRIEF_COMMON.md`; `planning/mor/MOR_CASE.md` (Evidence Index E001–E075 only);
  R1 §TL;DR, §A, §B, §C, §D (D1–D42), §E, §F; R6 §19.1 and the §18/§19 calibration rows; DR lines 20, 166, 174, 361,
  386, 396; mining Brenner B1 and B5 (structure) and B7 §0–§1 (verdict format). Primary code read-only at frankensim
  `f2cc89fb85` (2026-11-27; 4 commits after R1's snapshot `fa79f7eb05`): `crates/fs-gas`, `fs-thermochem`, `fs-matdb`,
  `fs-sparse`, `fs-surrogate`, `fs-ladder`, `fs-qty`, `fs-cli`, `capability-maturity.json`, `data/matdb/seed-v1`.
- Public data read as untrusted bytes with `python3 -I`: CER Foothills throughput CSV (`dl_cer/foothills.csv`, 15,156
  rows), NIST Webbook methane 288.15 K isotherm (`dl_nist/methane_288K.tsv`), test vectors from the `aga8` Rust crate
  (`dl_aga8/*.txt`, read as text, not run). Web checks listed in §1.
- Scratch and every script cited below:
  `/Volumes/SANDISK_SSD/tmp/claude-501/-Users-jemanuel-projects-franken-pipelines/5c9fdd00-2fd9-405c-b900-e7fcdbe94fbf/scratchpad/brenner/B1/`
  (`scripts/{fermi_scale,pr_quickie,pr_peneloux,cer_monchy,gasline,gasline_sweep,gasline_trip,gasline_cap,
  gasline_scale3,explicit_cost,surrogate_goodhart,closure}.py`).
- **Nothing outside this file was modified.** No cargo build was run. No other B-pass file, `.mor/` output or
  `idea_wizard/` file was read.

**Labels.** [FACT] sourced (E id, file:line or URL). [DESIGN] a choice this pass recommends. [HYP] a testable belief.
[TARGET] a number to hit. [OPEN] undecided or unknown. Web items carry V-P (primary read), V-S (secondary) or UNV,
with access date 2026-11-27. Every hydraulic number in this file comes from a toy Python model in the scratch
directory. It is a budget, a target or a public figure, never a franken_pipelines result.

---

## 0. Verdict in brief

- **Commit the gas twin to one implicit isothermal network discretisation (H-B1-2, restated). Steady nodal is that
  discretisation's dt→∞ limit, not a separate milestone.** In the toy NBPL-scale line, the implicit rung costs 4–11×
  the steady rung per gas day. It runs about 5.5×10⁴ simulated gas days per wall-hour at dt = 30 min, in Python on
  one core. [FACT, quickie Q6]
- **Steady-first as a milestone rule (H-B1-1) is refuted.** At a ±10–20 % hourly delivery swing, steady at the
  daily mean overstates minimum delivery pressure by 0.31–0.65 MPa (45–94 psi). It understates daily compressor energy
  by 1.1–4.5 %. Near capacity, hourly quasi-steady declares the line infeasible: one station needs a 14:1 ratio. The
  transient rung serves the same load at a ratio of 1.86. [FACT, Q6/Q6b]
- **The world step must be at most 30 min, not 1 h.** With dt = 3,600 s the linepack swing moves 2.2 % against the
  dt = 300 s reference, which breaks the 1 % falsifier set in §4. At 1,800 s it moves 0.7 %. Minimum delivery
  pressure is insensitive to dt down to 0.02 MPa, and to dx between 2 and 33 km. [FACT, Q6]
- **fs-gas explicit Euler is refuted as the world engine (H-B1-3); it survives as an acoustic oracle for short event
  windows.**
  - `GasNetwork1d` is frozen-gas only. `RealGasEuler1d` is one branch (`network.rs:199-207`, `nonideal/evolve.rs:81`).
  - The time step is explicit SSP-RK2 with CFL ≤ 0.45 (`evolve.rs:70,467`).
  - The dependency closure is 80 crates, including asupersync via `fs-la → fs-exec`.
  - There is no maturity entry and no CLI verb.
  - Even a first-order explicit scheme needs 1.85 h on one core for a 10-year NBPL episode.
- **Surrogate-first (H-B1-4) is refuted.** It is not needed for throughput. When an optimiser chooses the points, the
  90 % conformal band covers only 0.68 of them (40 contexts), and 18 of 40 choices sit on the edge of the validity
  domain. [FACT, Q8] Surrogates stay as a planning-sweep accelerator whose chosen endpoints are re-solved.
- **Forced third alternative H-B1-5 survives: fidelity is chosen per QoI by a claim contract, not fixed per
  milestone.** The cheapest adequate rung differs by QoI:
  - certificated design-day capacity: steady (18 CFR 157.14 Exhibit G is a daily-design artefact);
  - hourly flexibility and minimum delivery pressure: implicit;
  - custody energy and LAUF: the GERG/AGA-8 EOS axis;
  - surge and rupture: event lanes.

  The substrate already exists. `fs-ladder::FidelityGraph::cheapest_adequate` (`graph.rs:1099`), with fs-surrogate
  `graph-escalation`, is a 7-crate closure with no asupersync.
- **"Public observables define the state" (H-B1-6) is downgraded.** It cannot recompile envelopes under agent actions,
  and posted OAC is the operator's own model output. It survives as the agent observation contract (EBB-shaped
  observables over sealed physics) and as a per-rung calibration-target registry.
- **EOS split (H-B1-9) survives.** For methane at 288 K and 1–9 MPa, PR overstates density by 0.5–2.75 % and PR with
  Peneloux by 0.29–0.94 %, against NIST. A differential Z bias between meters at 9 and 3 MPa creates spurious LAUF of
  1.3 % (PR) and 0.34 % (PR + Peneloux). The LAUF signal is 0.2 % (E069). GERG-2008/AGA-8 DETAIL is therefore
  mandatory for any measurement or energy claim. PR is enough for hydraulics, where an efficiency factor absorbs the
  bias. [FACT, Q1/Q1b]
- **Liquids (H-B1-7) survive.**
  - The operating rung is incompressible steady hydraulics plus Lagrangian batch parcels (a 33-day transit, hundreds
    of parcels).
  - Method of characteristics (MoC) runs only in event windows: a 10-minute window on 100 km costs under 1 s, while
    continuous MoC on a Keystone-scale line manages only 5–18 sim-days per hour.
  - The Joukowsky surge of 259 psi exceeds the 144 psi that 49 CFR 195.406(b) allows on a 1,440 psi MOP. Surge
    screening is therefore a refusal-guarded claim, never a gym-loop rung.
- **Data model (H-B1-8) survives.** Linear-referenced routes with event ranges carrying knowledge states are the
  authored spine. The hydraulic graph is a compiled, content-addressed view, never hand-authored. PODS 7 itself ships
  both an LRS model and a Connected Network model. [V-S]
- **Scale is bounded by data, not compute (H-B1-10 refuted).** The implicit rung at dt = 1 h costs 0.02 s per sim-day
  per NBPL-scale system. About 213 such systems stand in for US interstate mileage, roughly 4.3 s per sim-day in
  Python: a 10-year all-US episode is about 33 min on 8 cores. [HYP linear scaling] Geometry and attributes (E046,
  E050) are the binding limit.
- **Public calibration reaches daily and annual resolution only.**
  - 18 CFR 284.13(d)(1) requires point and segment postings at daily granularity, and nothing hourly. [V-S]
  - The CER GJ column is a fixed 37.80 GJ/10³ m³ conversion: no quality information. [FACT]
  - So every intraday claim is capped at ModelledUncalibrated, and every rung must beat a null model (fuel ∝
    throughput) before its fuel claims count.
- **ΔE: Monchy is no longer NBPL's "one large entry".** Its throughput fell from 1.3–2.0 Bcf/d (2006–2013) to
  0.40–0.45 Bcf/d (2023–2026, about 20 % of its 2.24 Bcf/d capacity). R6's anchor for NBPL's upstream boundary
  (E048) is weaker than stated. Most NBPL supply now enters downstream, visible only through EBB postings. [FACT, Q7]
- **Consumption.**
  - Consume by pinned rev: fs-matdb (7), fs-thermochem (8), fs-sparse (1), fs-surrogate (1, or 7 with
    graph-escalation), fs-ladder, fs-evidence, fs-eproc. This requires a GATE-FSIM-LEAF check under the suite nightly,
    because fs-qty needs `generic_const_exprs`.
  - Lift or pattern: fs-gas (80) and fs-airflow (116).
  - Contribute upstream: the GERG/AGA-8 law and 21 component cards, the kij card form, customary units, the MoC lane,
    the implicit 1-D network lane, and unsymmetric sparse direct solves. fs-sparse has symmetric LDLᵀ only
    (`direct.rs:1`).
- **The three most consequential implications.**
  1. One implicit discretisation, plus a QoI claim contract over `FidelityGraph`, replaces the per-milestone fidelity
     ladder.
  2. GERG-2008/AGA-8 lands in the same milestone as any measurement or energy reconciliation, not "later".
  3. Intraday claims carry an evidence-class ceiling, because no free hourly data exists.

---

## 1. Web and source checks that sharpen or contradict MOR_CASE

| # | Finding | Label | Effect on the case |
|---|---|---|---|
| 1 | **Monchy (Foothills→NBPL) daily throughput, 2006-01-01 to 2026-09-30, 7,578 days.** Mean 1.91 (2006), 2.00 (2012), 1.41 (2014), 0.94 (2019), 0.44 (2023), 0.42 (2024), 0.45 (2025), 0.40 Bcf/d (2026). Capacity is 2.239 Bcf/d (2.143 in 2026), so utilisation is 0.85–0.89 → 0.19–0.20. The mean absolute day-to-day change is 0.04–0.10 Bcf/d. Source: CER CSV `https://www.cer-rec.gc.ca/open/energy/throughput-capacity/foothills-throughput-and-capacity.csv` via open.canada.ca. | FACT, V-P (bytes read) | Contradicts R6 §19.1 "one large entry" (E048). The upstream boundary is now a minor input. The free daily anchor covers about 20 % of NBPL's flow. The rest enters downstream (in ND) and is visible only through EBB scheduled quantities (E051). |
| 2 | **The CER `Throughput (GJ/d)` column is Throughput × 37.80 GJ/10³ m³ in every year** (the 2020 mean is 37.27). | FACT, V-P | CER energy carries no gas-quality information, so composition and heating value cannot be calibrated from it. Quality must come from tariff quality specifications, EBB gas-quality postings or priors [OPEN which EBB fields exist for NBPL]. |
| 3 | **NBPL: "1,412-mile (2,272-km)", owned 50 % by TC Energy and 50 % by ONEOK.** No diameter, capacity or station count on the page. Secondary sources give 42-in, 2.3–2.5 Bcf/d and 17–19 stations. `tcenergy.com/operations/natural-gas/northern-border-pipeline`; gem.wiki; hartenergy.com. | FACT V-P (length, ownership); V-S (rest) | Confirms R6 [S] items. The station count must still come from Form 2 pp. 508–509 (E044). |
| 4 | **NIST AGA8 code (DETAIL and GERG-2008; GROSS only in the xls) is a 17 U.S.C. §105 work, with permission to use, copy, modify and distribute provided the notice stays attached.** It ships 200 natural-gas compositions and test tables. Sources: `raw.githubusercontent.com/usnistgov/AGA8/master/LICENSE`, `pages.nist.gov/AGA8`. | FACT, V-P | A clean-room port into fs-thermochem with NIST vectors as the verification oracle is license-feasible. The Rust `aga8` crate (royvegard, 0.6.1; docs.rs states no license; its GERG API is `unsafe` C-ABI per `dl_aga8/gerg-tests.rs.txt`) cannot be a dependency (P1 Franken-only deps). At most it is a dev-only oracle. |
| 5 | **GERG-2008 is ISO 20765-2 / AGA 8 Part 2. Its claimed gas-phase density uncertainty is about 0.1 %. AGA8-DC92 covers a narrower 250–350 K range.** (uvadoc.uva.es repository paper; NIST AGA-8 vs GERG report.) | V-S | Sets the EOS target an energy or LAUF claim needs (§5 H-B1-9). |
| 6 | **18 CFR 284.13(d)(1): postings by receipt point, delivery point, mainline segment and storage, with design capacity, scheduled quantities and outages. Initial information at each receipt and delivery point is due "before 11:30 a.m. central clock time three days after the day of gas flow" (stated with the no-notice-volume requirement). No hourly flow posting is required.** `law.cornell.edu/cfr/text/18/284.13` (eCFR redirected to a bot wall). | V-S | No free public observable exists for the intraday transient rung. Intraday claims are ModelledUncalibrated by construction (§8 invariant I-5). Sharpens E050/E051. |
| 7 | **Order 809 (2015, effective 2016-04-01): the gas day starts at 9:00 a.m. CCT. Cycles are Timely (1:00 p.m.), Evening (6:00 p.m.) and Intraday 1/2/3.** Sources: ferc.gov RM14-2; govinfo FR 2015-09275. | V-S | The master clock is the gas day with five nomination cycles. Hourly flow shapes matter commercially (intraday cycles, no-notice service) even though they cannot be observed publicly. |
| 8 | **18 CFR 157.14 Exhibit G / G-I / G-II: flow diagrams at "daily design capacity", with station suction and discharge pressures, HP, fuel and ratio. G-II covers methods, pipe specifications, MAOP and the peak-day diversity factor.** `law.cornell.edu/cfr/text/18/157.14`. | V-S | Certificated capacity is by convention a steady design-day computation, so the steady rung is the adequate, conventional rung for that QoI. Evidence for H-B1-5 over a single engine. Exhibits are often CEII (E052). |
| 9 | **49 CFR 195.406(b): surge pressure must not exceed 110 % of the operating-pressure limit.** (LII; eCFR.io updated 2026-09-09.) | V-S | With Joukowsky ≈ 1.78 MPa for Δu = 2 m/s in crude (Q5), surge screening is a regulatory-relevant safety claim, i.e. worst-loss territory (MOR loss 1). |
| 10 | **Guillard & Viozat (1999), *Comput. Fluids* 28:63–86: upwind schemes at low Mach carry O(M) pressure fluctuations where the continuum has O(M²).** doi 10.1016/S0045-7930(98)00017-6. | V-S | fs-gas HLLC at M ≈ 0.03 (Q2) is in the regime where upwind dissipation dominates. One more reason not to use it as the world engine. |
| 11 | **Kiuchi (1994), *Int. J. Heat Fluid Flow* 15(5): a fully implicit network scheme, unconditionally stable at large Δt with reduced accuracy. Gyrya & Zlotnik (arXiv 1803.00418): an explicit staggered, exactly mass-conserving network scheme.** | V-S | Implicit large-Δt network schemes are the standard choice. An explicit staggered scheme is a credible acoustic-oracle alternative to lifting fs-gas HLLC. |
| 12 | **GasLib (ZIB): real network instances (GasLib-134, -582, -2607, -4197) with nominations. Dataset CC BY 3.0.** `gaslib.zib.de`. | V-S (licence ambiguity noted) | A free G2 benchmark tier for the steady and implicit solver (German networks, not US). Licence acceptance is the owner's (§12). |
| 13 | **PODS 7 offers two core models: "PODS 7 with Linear Referencing (APR)" and "PODS 7 for the Connected Network". LRS is optional in PODS 7.** pods.org; pipeline-journal.net. | V-S | Industry precedent for H-B1-8's split: an LRS spine plus a derived connected graph. |
| 14 | **The fs-gas base closure is 80 crates, with asupersync, because `fs-la` depends on `fs-exec`** (`crates/fs-la/Cargo.toml`; `fs-exec/Cargo.toml:26` uses a sibling path to the local asupersync, now 0.7.0). With features it is 85–87. fs-airflow is 116, fs-solver 74. fs-thermochem is 8, fs-matdb 7, fs-sparse 1, fs-surrogate 1 core and 7 with `graph-escalation`. None of the leaves pulls asupersync. Measured with `scripts/closure.py`. | FACT | Sharpens E023 (R1 said 35–42). The leaf set is confirmed asupersync-free. fs-gas cannot be consumed without its 80-crate world. |
| 15 | **`fs-sparse` direct is "Sparse symmetric direct factorization: supernodal multifrontal LDLᵀ" (`src/direct.rs:1`). Preconditioners are ILU(0)/IC(0) (`precond.rs:202-209`). There is no unsymmetric direct solver or GMRES at L1.** | FACT | Implicit transient Jacobians are unsymmetric. The pipeline solver needs a local block-banded/bordered LU, or frankenscipy (E027 universe), or fs-solver FGMRES (asupersync). |
| 16 | **`fs-ladder::FidelityGraph` (L3, 3,735 LOC, deps fs-blake3, fs-evidence, fs-math) has "context- and QoI-specific evidence edges … Expensive does not mean authoritative" (`lib.rs:18-21`) and `cheapest_adequate(start, context, resolver)` (`graph.rs:1099`). `fs-surrogate::escalation::certify_or_escalate_with_graph` routes escalation over it (`escalation.rs:610`), behind the `graph-escalation` feature. It has no capability-maturity entry.** | FACT | Not in MOR_CASE. A ready substrate for H-B1-5's claim contract. |
| 17 | **`fs-qty` carries `#![feature(generic_const_exprs)]` (`src/lib.rs:20`). fs-matdb, fs-thermochem, fs-evidence and fs-ladder depend on it. frankensim pins `nightly-2026-07-06`; asupersync and mining pin `nightly-2026-08-31`.** | FACT | "Consume the leaves" is gated on a cargo check under the suite nightly [OPEN]. That is GATE-FSIM-LEAF (§8). |
| 18 | **fs-gas CONTRACT still carries "native compilation/execution was unavailable … not claimed passed" disclaimers (`CONTRACT.md:35-36`, `:72`). It has no entry among the 27 `capability-maturity.json` capabilities. `fs-cli` links fs-gas only with `features=["component"]` and has no gas verb.** | FACT | Even subprocess use of fs-gas needs an upstream CLI verb (an upstream ask). |

**Checked nulls.**
- `rg` for GERG, AGA-8, SRK and Soave in fs-thermochem, fs-gas and fs-material: 0 hits. E017 still holds at HEAD.
- `rg` for "Joukowsky" in frankensim: 25 hits, all aerofoil (Kutta–Joukowsky in fs-wing, fs-flyer and fs-wakeref).
  The only "water hammer" hit is fs-duct's no-claim (`src/fluid.rs`). E020 holds.
- No API 5L, X-grade or line-pipe manifest in `data/matdb/seed-v1` (926 entries). A36, A500 and A572 exist (E018).
- I found no free public hourly US gas-pipeline flow or pressure series. "Not found" is not proof of absence [OPEN].
- The fs-gas MoC network scope is still open (`CONTRACT.md:2405`).

---

## 2. Decision frame

- **Goal.** Choose a physics and network representation that the M0–M3 milestones can build on without later
  rewrites. It must produce decision-relevant gas and liquids QoIs:
  - throughput and capacity;
  - fuel;
  - delivery-pressure security;
  - linepack and Δlinepack for the conservation identity (E008);
  - batch positions;
  - surge screening.

  Every QoI carries a claim class that public data can support or that is honestly capped.
- **Constraints.**
  - RULE 1.1: 16 GiB, 8 cores and 1 h per run (E022).
  - Multi-year LLM-agent episodes (E031).
  - No operator data (E050).
  - Do not replace the substrate.
  - Frankensim doctrine: no laundering (E022) and one unproven mechanism per proof lane (R1 §A.3, D12).
  - The asupersync universe split (E027).
- **Asymmetric failure costs.**
  - Worst: a simulator number reaches a MAOP, surge, custody or capital decision with false certainty (MOR loss 1).
    Examples are a surge screen from a rung that cannot resolve 2L/a, or an energy balance on PR.
  - Second: gym scores that reward exploiting the physics, for example an agent that games a surrogate edge or a
    rung switch (MOR loss 2).
  - Third: building an engine the free data cannot calibrate, leaving M0–M3 value unshown (MOR loss 3).
  - Fourth: binding to frankensim crates that drag in the 80-crate asupersync closure or churn (MOR loss 4).
- **Available observables (free).**
  - CER key-point daily throughput and capacity (2006–2026).
  - EBB daily point postings, OAC and scheduled quantities by cycle (E051).
  - Form 2 pp. 508–509 annual station HP, fuel and hours; p. 520 gas account (E044, E053).
  - The 284.13(d)(2) peak-day filing and Form 2 p. 518 peak deliveries (R6:1478).
  - Certificate exhibits where they are not CEII (#8).
  - Elevation from 3DEP (R6:1478).
  - PHMSA and AER attribute marginals and joint distributions (E054, E055).
  - Not available: hourly flows, pressures and SCADA (#6, E050).

---

## 3. Question of record and falsifier

**Question of record.** Through M0–M3, which representation should franken_pipelines commit to? The question covers
three parts:

1. the dynamics rungs and the rule that picks one for a given question;
2. the state variables and the network data model;
3. the EOS and materials axis, with its frankensim consumption posture.

The chosen representation must meet four conditions:

- every M0–M3 decision QoI comes from a rung whose discrepancy against the next finer rung is within the QoI's
  tolerance;
- a 10-year episode of one NBPL-scale system fits well inside one RULE 1.1 run;
- each rung's claims are calibrated against a named free public observable, or capped at ModelledUncalibrated;
- nothing in the build graph links an asupersync other than the suite pin.

**Falsifier of the framing.** The framing is wrong if the physics representation does not matter for M0–M3. That
would show as follows: a flow-only model, meaning min-cost flow on posted OAC with no hydraulics, reaches the same
decisions as every hydraulic rung on the M0–M3 decision set, within the decision tolerances. The test is whether any
M0–M3 decision depends on any of these:

- fuel (fuel-retention trackers; DR's #2 AI opportunity, E065);
- delivery pressure (contract obligations, peaking service);
- Δlinepack (conservation identity, E008);
- incremental capacity from compression or looping (Bison XPress, E048).

A flow-only model cannot compute any of the four. Capacity from added horsepower is by definition a hydraulic
computation (Exhibit G, #8). The framing therefore stands unless PQ-6 picks a wedge that uses none of these four QoIs.
In that case B1 only governs M2–M3, and §8 still holds for the data model and the EOS axis.

---

## 4. Hypothesis slate

Tolerances used in the falsifiers [HYP, set from domain units before the quickies were run]:

- delivery pressure 0.1 MPa (about 15 psi; contract delivery pressures are stated in psi);
- daily compressor energy 1 %;
- linepack swing 1 %;
- conformal coverage 0.10 below nominal;
- per-episode wall time 1 h on at most 8 cores (RULE 1.1).

### H-B1-1 — Fixed steady-first ladder (the conventional plan)
- **Claim.** The ladder fixes fidelity per milestone:
  - M0–M1: steady nodal real-gas network (Newton nodal, Weymouth/AGA/Colebrook cards) solved once per gas day, with
    linepack carried as a daily inventory.
  - M2: an implicit transient network.
  - M3: liquids batch tracking and MoC.
  - Later: surrogates.
- **Mechanism.** Steady is cheapest, easiest to calibrate to OAC (R6:1478, 1630) and enough for gas-day commercial
  work. Transients are added when operations need them.
- **✂ Falsifier.** Forbidden: an implicit transient rung at an operationally adequate step that costs ≤ 10× the
  steady rung per gas day, while steady-at-daily-mean misstates minimum delivery pressure by > 0.1 MPa or daily
  energy by > 1 % under a ±10–20 % hourly delivery profile.
- **⌂ Expected evidence.** The transient costs ≥ 100× steady, or steady-at-mean QoIs agree within tolerance.
- **Category.** Fidelity sequencing. **Origin.** R6 §19 hydraulics row; R1 D10–D11 ordering.

### H-B1-2 — One implicit network engine from M0 (transient-first)
- **Claim.** Gas dynamics through M3 use one implicit isothermal network discretisation (the "ISO2" model, box
  scheme, θ-method, dt 15–60 min, dx ≈ station spacing / 4). Steady is the same residual with the time terms removed
  (dt→∞). No separate steady code path exists.
- **Mechanism.** Linepack diffuses on hours (κ = c²D/(f|u|) ≈ 1.3×10⁶ m²/s, so about 2.2 h over 100 km; Q2). Large
  implicit steps resolve it. Acoustic waves cross 100 km in 233 s and are irrelevant to gas-day and hourly QoIs.
- **✂ Falsifier.** Forbidden: any of minimum delivery pressure (> 0.05 MPa), daily energy (> 1 %) or linepack swing
  (> 1 %) changing between dt = 3,600 s and dt = 300 s, or between dx = 33 km and dx = 2 km. Also forbidden: any M0–M3
  gas QoI that needs acoustic resolution and would be answered by this engine.
- **⌂ Expected evidence.** Step-size insensitivity, and cost within 10× of steady.
- **Category.** Fidelity and solver family. **Origin.** R1 D11 (BOTH); Kiuchi-type practice (#11).

### H-B1-3 — fs-gas explicit Euler as the core (maximal frankensim leverage)
- **Claim.** Lift or consume fs-gas `RealGasEuler1d` / `GasNetwork1d` / `MixtureNetwork1d` (HLLC/MUSCL, PR real gas)
  as the world engine. This honours the owner's "really leverage frankensim" (E001).
- **Mechanism.** It is the nearest existing transient engine (E016), with mass and energy audits per step.
- **✂ Falsifier.** Forbidden: a 10-year NBPL-scale episode that cannot finish in one RULE 1.1 run at dx ≤ 2 km.
  Also forbidden: a network type that lacks a real-gas EOS, or a closure that forces a second asupersync.
- **⌂ Expected evidence.** A 10-year episode in under 1 h on 8 cores, and real-gas networks present.
- **Category.** Solver family and substrate. **Origin.** E016, owner value (E001).

### H-B1-4 — Surrogate-first gym physics
- **Claim.** Train fs-surrogate POD/DMD/Koopman ROMs offline on high-fidelity runs. The gym advances the world on
  surrogates inside conformal bands, with certify-or-escalate (frankensim Bet 9; R1 §C.5 "High: fast hydraulic
  surrogates for the gym").
- **Mechanism.** Surrogates give orders-of-magnitude speed for many long episodes.
- **✂ Falsifier.** Forbidden: (a) a physics rung that already meets the throughput target (≥ 10⁴ sim-days per
  wall-hour per core on the M0 system) without surrogates; (b) conformal coverage at optimiser-selected points more
  than 0.10 below nominal.
- **⌂ Expected evidence.** The physics rung is too slow, and coverage holds where agents act.
- **Category.** Throughput. **Origin.** E023, R1 C.5.

### H-B1-5 — Fidelity chosen per QoI by a claim contract (forced third alternative)
- **Claim.** No fidelity is fixed per milestone. Every QoI request carries a `QoiContract`: ClaimClass (E022), decision
  tolerance, validity domain, budget and required evidence class. That includes agent queries, gates, reports and
  forecasts, and also "advance the world one gas day". A FidelityGraph over the rungs returns the cheapest rung with
  adequate discrepancy evidence for that contract, or refuses. A milestone is defined by which (QoI, contract) pairs
  have adequacy evidence, not by which solvers exist.
- **Mechanism.** Dynamics (steady / implicit / acoustic / MoC) and EOS (PR / PR + Peneloux / GERG / AGA-8) are
  separate axes with different adequacy per QoI. Fixing one rung per milestone either overspends or under-claims.
- **Not a blend.** It drops the per-milestone commitment that H-B1-1 and H-B1-2 share. The deliverable becomes the
  adequacy evidence.
- **✂ Falsifier.** Forbidden: the same cheapest adequate rung for every M0–M3 QoI (then "a simpler design reaches the
  same decision", E007). Also forbidden: adequacy evidence for the M0 QoIs that cannot be produced within RULE 1.1.
- **⌂ Expected evidence.** Different QoIs select different rungs on both axes, and paired-run evidence is cheap.
- **Category.** Epistemic architecture. **Origin.** `third_alternative`.

### H-B1-6 — Public observables define the state; hydraulics only compiles envelopes (forced third alternative)
- **Claim.** The twin's state is the public-observable layer:
  - point and segment scheduled quantities by cycle;
  - OAC;
  - fuel retention;
  - key-point daily flows.

  Hydraulics runs offline only, compiling per-gas-day capacity envelopes and fuel curves. Online, the gym is an LP
  over envelopes.
- **Mechanism.** Calibration targets are by construction the state variables. There is no uncalibratable intraday
  physics, and no PDE runs online.
- **✂ Falsifier.** Forbidden: an M0–M3 agent action (compressor dispatch, outage, expansion, peaking sale) whose
  feasible set an envelope compiled before the action cannot represent. Also forbidden: a daily envelope that
  overstates hourly deliverability beyond tolerance.
- **⌂ Expected evidence.** Envelopes stay valid across agent actions, and daily envelopes match hourly feasibility.
- **Category.** State definition. **Origin.** `third_alternative`.

### H-B1-7 — Liquids: incompressible steady plus Lagrangian batches; MoC only in event windows
- **Claim.** The crude, products and NGL operating rung has four parts:
  - steady incompressible hydraulics (Darcy–Weisbach/Colebrook, elevation, pump curves, DRA as a correlation card);
  - Lagrangian batch parcels carrying grade, density(T), viscosity(T), DRA concentration and interface mixing;
  - MoC water hammer only as an event-window screening lane;
  - no gym-loop MoC.
- **✂ Falsifier.** Forbidden: an M0–M3 liquids QoI whose answer changes by more than its tolerance when liquid
  compressibility (line pack) is included, outside surge and leak-detection QoIs. Also forbidden: an event-window MoC
  that costs > 1 min per event at dx = 100 m.
- **⌂ Expected evidence.** Packing volume small relative to scheduling tolerances, and event windows cheap.
- **Category.** Liquids fidelity. **Origin.** R1 D15–D17; DR:166.

### H-B1-8 — A linear-referencing spine with a compiled hydraulic graph
- **Claim.** The authored network model is routes with measures (stationing), event ranges (OD, WT, grade/SMYS, seam,
  coating, class, HCA, MAOP/MOP, elevation) and point features (stations, meters, valves, interconnects, taps,
  storage connections, launchers). Each attribute is a Claim with a knowledge state (E005). The hydraulic graph
  (nodes, pipe elements, stations, boundary contracts) is compiled deterministically by dynamic segmentation and is
  content-addressed. It is never edited by hand.
- **✂ Falsifier.** Forbidden: an M0–M3 QoI that changes when a segment is split at a point with no attribute change
  (a metamorphic invariance failure the compile cannot avoid). Also forbidden: a public-data seed (E044–E060) that
  cannot be expressed as events on measures.
- **⌂ Expected evidence.** Station mileposts, EBB location IDs and AER/RRC segment attributes all map to
  route + measure.
- **Category.** Data model. **Origin.** PODS APR (#13), E046, E057.

### H-B1-9 — EOS split: PR for hydraulics, GERG-2008/AGA-8 DETAIL for measurement and energy
- **Claim.** PR, or PR with Peneloux (fs-thermochem), is adequate for hydraulic rungs whose bias an efficiency factor
  absorbs. Any measurement, energy, LAUF or custody claim requires GERG-2008 or AGA-8 DETAIL. That EOS must land in
  the milestone that first ships such a claim.
- **✂ Falsifier.** Forbidden for the claim to hold: PR(+Peneloux) density error ≤ 0.1 % at 288 K and 3–10 MPa for
  methane (then GERG is unnecessary). The claim is also refuted if the differential Z bias between meters at different
  pressures is below the LAUF signal (0.2 %, E069) under PR.
- **⌂ Expected evidence.** PR 2–3 % high, Peneloux closes part of the gap.
- **Category.** EOS and materials. **Origin.** E017, E025 D1.

### H-B1-10 — Compute bounds the M0–M3 scale to one system
- **Claim.** RULE 1.1 confines M0–M3 to one NBPL-scale system. Region and all-US scales need surrogates.
- **✂ Falsifier.** Forbidden: an implicit rung that advances an all-US-equivalent network for 10 years within a few
  RULE 1.1 runs.
- **⌂ Expected evidence.** Region-scale implicit runs exceed 8 core-hours per simulated year.
- **Category.** Scale. **Origin.** R1 D36, MOR PQ-2.

---

## 5. Evidence and refutation (refuter first)

The quickie model (`scripts/gasline.py`, [HYP] toy) is:
- isothermal real-gas Euler without the convective term, with a box scheme and θ = 0.55;
- Newton with a sparse direct solve;
- an NBPL-like line: 2,272 km of 42-in (ID 1.036 m), f = 0.009, 17 segments of 133.6 km, 16 stations holding 9.6 MPa
  discharge, receipt held at 9.0 MPa;
- delivery flow prescribed at the far end with a two-harmonic diurnal shape;
- Z = 1 − 2×10⁻⁸ p;
- station power isentropic with η 0.82, and fuel at 33 % thermal efficiency, removed from the flow.

### H-B1-1 (fixed steady-first ladder)
- **Refuter evidence.**
  - Cost (`gasline_sweep.py`, `explicit_cost.py`): the steady rung takes 0.0031 s per solve. The implicit rung takes
    0.020–0.034 s per gas day at dt = 3,600 s and dx = 10 km, and 0.013 s at dt = 7,200 s and dx = 33 km, i.e. 4–11×
    steady. Falsifier clause (a) fires.
  - Accuracy (q = 1.6 Bcf/d, the realistic loading in the toy: ratio 1.34, fuel 2.9 %):
    - steady at the mean gives a delivery pressure of 8.04 MPa;
    - the transient minimum is 7.73 MPa at ±10 % and 7.39 MPa at ±20 %, an error of 0.31 / 0.65 MPa;
    - energy at the mean is 4.15 GWh/d against 4.19 / 4.32 for the transient, i.e. −1.1 % / −3.9 %;
    - at q = 1.2 the energy bias is −1.4 % / −4.5 %.

    Clause (b) fires on both pressure and energy. The Jensen estimate (`fermi_scale.py` Q4: power ∝ qⁿ, CV 0.14 gives
    +2 % for n = 2 and +6 % for n = 3) brackets the measured value.
  - Near capacity (q = 2.0, uncapped), hourly quasi-steady needs a 14.2 ratio at the peak hour, i.e. infeasible. The
    transient serves the load at 1.86. The feasibility answer flips.
- **Support.** Steady is the regulatory-convention rung for certificated design-day capacity (#8). It is also the only
  rung that R6's free data calibrates directly (OAC, R6:1478). A single mid-line station trip at moderate load does
  not move delivery pressure in either rung, because the neighbours absorb it (`gasline_trip.py`, q = 1.2–1.6). So
  steady is adequate for some QoIs.
- **Verdict: † refuted as a sequencing rule.** Its falsifier fired on cost and on accuracy. What survives, "steady
  is a rung", is carried by H-B1-2 (dt→∞ of the same residual) and H-B1-5 (adequate for design-day capacity and
  planning sweeps).

### H-B1-2 (one implicit engine from M0)
- **Refuter evidence.**
  - The step-size sweep at q = 2.0 Bcf/d, ±20 % (`gasline.py`):

    | dt | min delivery pressure | linepack swing |
    |---|---|---|
    | 3,600 s | 5.765 MPa | 0.132 Bcf |
    | 1,800 s | 5.756 MPa | 0.134 Bcf |
    | 900 s | 5.746 MPa | 0.135 Bcf |
    | 300 s | 5.745 MPa | 0.135 Bcf |

    Linepack moves 2.2 % between 3,600 and 300 s, so **the falsifier fires at dt = 1 h**. It holds at 1,800 s (0.7 %).
    Pressure moves 0.020 MPa (within 0.05), and energy is 10.9 GWh/d at every dt.
  - The second clause (QoIs that need acoustic resolution: rupture decompression, ESD slam, fast trip waves within
    2L/c) is not fired inside M0–M3 only if PQ-8 keeps those QoIs out of M0–M3 [OPEN, PQ-8].
  - Model-form limits the toy does not test: isothermal flow (the post-compressor cooling length is about 20–60 km
    [HYP]); a fixed controller policy; no flow reversal (loops) and no zero-flow segments, where |q| derivatives are
    singular; no gravity.
- **Support.**
  - dx insensitivity: dx = 2.0 / 10.3 / 33.4 km give minimum delivery pressure 7.39 / 7.39 / 7.39 MPa and swing
    0.062 / 0.062 / 0.061 Bcf (q = 1.6, ±20 %).
  - At dx = 33.4 km and dt = 7,200 s: 7.41 MPa and 0.060 Bcf.
  - Throughput: 0.02–0.06 s per sim-day, i.e. 5.5×10⁴–1.8×10⁵ sim-days per wall-hour in Python on one core.
  - Steady is literally `dt = 0` of the same `residual_jac` in the script. One code path is feasible.
- **Verdict: downgraded (survives in restated form).** "One implicit isothermal network discretisation is the gas
  world rung through M3, at dt ≤ 30 min (1 h only as a declared fast lane with a 2–3 % linepack-swing error), with
  steady as its dt→∞ limit. Acoustic-scale QoIs are out of its band."

### H-B1-3 (fs-gas explicit as the core)
- **Refuter evidence.**
  - (i) `GasNetwork1d` couples `Euler1d` branches of one "common frozen source" (`network.rs:199-233`). The real-gas
    `RealGasEuler1d` is a single passage (`nonideal/evolve.rs:60-91`). No real-gas network exists. The falsifier fires.
  - (ii) The time step is explicit SSP-RK2 with CFL ≤ 0.45 (`evolve.rs:70,467`). At dx = 1 km and c + u ≈ 442 m/s,
    dt ≈ 1.0 s, so about 85,000 steps per gas day.
  - The cheapest explicit scheme measured (first-order Rusanov, numpy, 11 ns per cell-step) gives 1,976 sim-days per
    wall-hour. A 10-year NBPL episode then takes 1.85 h on one core (`explicit_cost.py`).
  - An HLLC/MUSCL/PR SSP-RK2 scheme at 50–1,000 ns per cell-stage [HYP, not built] would take 17–349 h per episode.
  - (iii) The closure is 80 crates with asupersync via `fs-la → fs-exec` (#14). "Not claimed passed" disclaimers
    (#18). No maturity entry. No CLI verb.
  - (iv) The low-Mach regime (M ≈ 0.03; Q2) is where upwind dissipation pollutes pressure (#10).
  - (v) The 4,096-branch cap (`network.rs:39`) is below a region-scale branch count [HYP].
- **Support.**
  - fs-gas audits mass and energy per step.
  - It handles choking, JT throttling and orifices (E016).
  - Its explicit acoustic resolution is exactly what rupture, ESD and fast-trip windows need.
  - Gyrya–Zlotnik-type explicit staggered schemes are credible for large networks (#11).
- **Verdict: † refuted as the world engine.** It survives as **R3 Acoustic oracle**: lift or pattern for event windows
  of at most about 1 simulated hour, and as a G3 cross-check of R2 on short manufactured transients.

### H-B1-4 (surrogate-first)
- **Refuter evidence.**
  - (a) The physics rung already exceeds the 10⁴ sim-days per wall-hour target by 5–18× (H-B1-2 support). Clause (a)
    fires.
  - (b) `surrogate_goodhart.py`: a quadratic surrogate of minimum delivery pressure in (q̄, amp, p_dis), trained on 60
    transient runs, has rmse 0.015 MPa. Its split-conformal 90 % half-width (40 calibration runs) is 0.019 MPa, with
    random-test coverage 0.90.
  - An optimiser that maximises q̄ subject to banded p_del ≥ 7.0 MPa over 40 contexts gets **coverage 0.68 at its
    chosen points** (4.6 binomial SE below 0.90). 18 of 40 choices are pinned at the training-domain edge. Clause (b)
    fires.
  - (c) Training data from the intraday rung inherits ModelledUncalibrated (#6), so the surrogate cannot outrank it
    (E022 no-laundering).
- **Support.**
  - Zero constraint breaks in 40 contexts: the toy is smooth.
  - For Monte Carlo planning sweeps (expansion and open-season scenarios, 10³ scenarios × 20 years), a surrogate is
    100–1,000× cheaper than R2 [HYP].
  - fs-surrogate is a 1-crate closure.
- **Verdict: † refuted as the world-advance rung.** It survives as **S-rung: a planning-sweep accelerator whose chosen
  endpoints are re-solved at R2**. That is frankensim's Goodhart Guard step (i), "re-solve at rung k+1" (R1 §A.4,
  `fs-ladder/src/lib.rs:14`).

### H-B1-5 (claim-contract fidelity)
- **Refuter evidence.**
  - (i) Rung switching inside an episode creates state discontinuities an agent could exploit. Steady → transient is
    fine, because steady supplies the initial condition. Transient → steady drops the linepack state. That is an
    exploit if the agent can trigger the switch. So the world rung cannot be switched per query.
  - (ii) Adequacy evidence needs paired runs per (QoI, context class). That is cheap here (R2 at 0.02 s per day), but
    it is a standing cost and a maintenance burden.
  - (iii) `FidelityGraph` has no maturity entry, and its edge-evidence semantics are frankensim's design, unproven
    downstream.
- **Support: the cheapest adequate rung differs by QoI on both axes.**

  | QoI | Adequate rung | Evidence |
  |---|---|---|
  | Certificated design-day capacity | Steady (convention) | #8 |
  | Hourly flexibility / minimum delivery pressure | R2; steady is off by 0.31–0.65 MPa | §5 H-B1-1 |
  | Linepack swing at 1 % | R2 at dt ≤ 1,800 s | §5 H-B1-2 |
  | Energy, LAUF, custody | GERG / AGA-8 EOS axis; PR is off by 0.1–1.3 % differential | §5 H-B1-9 |
  | Surge | MoC event lane | §5 H-B1-7 |
  | Rupture / ESD | R3 acoustic | §5 H-B1-3 |
  | 10³-scenario planning | S-rung, with endpoint re-solve | §5 H-B1-4 |

  The substrate exists, asupersync-free (#16).
- **Verdict: survives**, with one restriction added in §6: the world-advance rung is fixed per episode by the scenario
  contract. Query rungs are routed per QoI.

### H-B1-6 (observables define the state)
- **Refuter evidence.**
  - (i) The quickie shows a daily envelope (steady at the mean) overstates the hourly delivery-pressure margin by
    0.31–0.65 MPa. The second clause fires.
  - (ii) Compression dispatch, outages and expansions change the feasible set. In the toy, bypassing station 9 at
    q = 1.6 forces station 10 to a 1.65 ratio (`gasline_sweep.py`), so the envelope must be recompiled. The physics
    must therefore be online. The first clause fires.
  - (iii) Posted OAC is the operator's own model output. Treating it as state launders the operator's model into
    Measured.
  - (iv) Monchy now carries about 20 % of capacity (#1). The observable layer under-determines NBPL's supply
    boundary.
- **Support.**
  - Agents in the real world see EBB-shaped data (E051), so an observation contract shaped like that is realistic.
  - Calibration targets are naturally per observable.
- **Verdict: downgraded.** It survives as the **observation contract** (agents receive EBB/CER/Form-2-shaped
  observables with knowledge states over sealed physics) and as the **calibration-target registry** (each rung names
  the public observable it is scored against).

### H-B1-7 (liquids)
- **Refuter evidence.**
  - Liquid line pack: ΔV/V = Δp/K ≈ 5 MPa / 1.5 GPa ≈ 0.33 % [HYP K]. On a 4,300 km 30-in line (ID 0.74 m [HYP];
    1.85×10⁶ m³ ≈ 11.6 MMbbl) that is about 38,000 bbl. This matters for custody tickets and leak detection (RTTM).
    So the falsifier's exception (leak detection) is real, and RTTM needs a compressible rung if it enters M0–M3
    (PQ-8).
  - Joukowsky: Δp = ρaΔu = 850 × 1,050 × 2.0 = 1.78 MPa (259 psi) [HYP ρ, a]. 49 CFR 195.406(b) allows 144 psi above
    a 1,440 psi MOP (#9). Any agent action that closes a valve faster than 2L/a breaches it, so valve-closure actions
    must be refused or routed to the MoC lane.
  - Batch schedules are not public (E050), so parcels will be synthetic.
- **Support.**
  - Batch transit on a 4,300 km line at 1.5 m/s is 33 days (`fermi_scale.py` Q5), i.e. hundreds of parcels: trivial.
  - An MoC event window (10 min, 100 km, dx = 100 m, dt = 0.095 s) is 6.3×10⁶ cell-updates, under 1 s.
  - Continuous MoC on 4,300 km is 3.9×10¹⁰ cell-updates per day. At 5–20 ns that is 195–780 s per day, i.e. 5–18
    sim-days per wall-hour, so continuous MoC is excluded.
  - DR:166 names viscosity, gravity, temperature, pump curves, MAOP, DRA, batch sequence and tanks as the throughput
    determinants, all steady-hydraulic or batch quantities.
- **Verdict: survives.** RTTM and leak detection are explicitly outside this rung.

### H-B1-8 (LRS spine plus compiled graph)
- **Refuter evidence.**
  - No public centrelines (E046), so measures for NBPL come from station mileposts in Form 2 and certificate filings,
    plus EBB location names. Measure calibration is itself Estimated.
  - PODS 7 made LRS optional (#13). The industry does not insist on it.
  - A metamorphic test is still to be run (T9).
- **Support.**
  - Every free attribute source is range- or point-shaped: AER segments (E055), RRC shapefiles (E060), PHMSA mileage
    marginals (E054), station mileposts, EBB points with CIDs (E057).
  - Unknown wall thickness between two mileposts is one event range with `knowledge_state = unknown`. A node-link
    graph would have to fragment and re-ID.
  - Liquids batch parcels and gas quality parcels are both positions on route measures, so one Lagrangian parcel
    engine on the LRS serves both (§8 D-7).
- **Verdict: survives**, with the measure-calibration knowledge state made first-class.

### H-B1-9 (EOS split)
- **Refuter evidence.** PR + Peneloux reaches 0.08 % at 10 MPa (`pr_peneloux.py`), so some states are within 0.1 %.
- **Support.**
  - Methane density errors at 288.15 K against the NIST isotherm:

    | Pressure | PR | PR + Peneloux |
    |---|---|---|
    | 1 MPa | +0.51 % | +0.29 % |
    | 3 MPa | +1.43 % | +0.74 % |
    | 5 MPa | +2.15 % | +0.94 % |
    | 7 MPa | +2.60 % | +0.84 % |
    | 9 MPa | +2.75 % | +0.40 % |

    Peneloux shift −5.09×10⁻⁶ m³/mol [HYP correlation]. The falsifier condition (≤ 0.1 % across 3–10 MPa) is not met.
  - Differential bias, which becomes spurious LAUF between meters: at 9 vs 3 MPa it is 1.32 % (PR) and 0.34 %
    (PR + Peneloux); at 7 vs 5 MPa it is 0.45 % and 0.10 %. Against a 0.2 % LAUF signal (E069), PR is disqualified
    and PR + Peneloux is marginal at best.
  - At the GERG test point (400 K, 50 MPa, 21-component gas), PR gives Z = 1.1096 against GERG 1.1747, a 5.9 %
    density error (`pr_quickie.py`, vector from `dl_aga8/gerg-tests.rs.txt`).
  - Ideal gas under-counts linepack by 15.6 % at 6.5 MPa (`pr_quickie.py` c), so a Z = 1 rung is excluded everywhere.
  - For hydraulics, a 2.6 % Z bias shifts p₁² − p₂² by about 2.6 %, i.e. about 1.3 % in flow. That is within the
    usual efficiency-factor calibration range [HYP], so PR is absorbed there.
- **Verdict: survives.**

### H-B1-10 (compute bounds the scale)
- **Refuter evidence.**
  - Implicit R2 costs 0.02 s per sim-day per NBPL-scale system. US gas transmission is about 300,000 mi
    (484,000 km) [UNV; E054 for the source family], or about 213 NBPL-equivalents. That gives about 4.3 s per sim-day
    in Python on one core, i.e. about 33 min for a 10-year episode on 8 cores [HYP linear scaling across weakly coupled
    systems].
  - The series-chain test at 484,000 km failed to converge, needing 102 linear solves per step. This is because 3,600
    stations in series burn the throughput as fuel. It is physically meaningless, so it is quarantined (ΔE-6) rather
    than used.
  - Memory at 36,000 unknowns is negligible next to 16 GiB.
- **Support.** Data, not compute, limits scale: geometry, segment attributes, compressor maps (E046, E050) and the
  identifier crosswalk (E057). Loops, hubs and storage add Newton iterations [HYP], but not orders of magnitude.
- **Verdict: † refuted.** The M0–M3 scale decision is a data and PQ-6 decision. §8 sets a region-scale target for M3.

---

## 6. Cross-examination of the leading pair: H-B1-2 (one implicit engine) against H-B1-5 (claim contract)

**Discriminating prediction.**
- H-B1-2 predicts that, within the gas M0–M3 decision set, one rung is adequate and affordable for every QoI. Any
  extra routing machinery would then be "a simpler design reaches the same decision" waste (E007).
- H-B1-5 predicts that at least one M0–M3 QoI requires either a different rung or a different EOS, or is ≥ 10×
  cheaper on an adequate coarser rung in a way that matters to the budget.

**What the evidence says.**
1. Dynamics within the gas band: H-B1-2 wins. At dt ≤ 1,800 s, R2 is adequate for minimum delivery pressure, energy
   and linepack swing, at 5.5×10⁴ sim-days per hour. A separate steady code path buys nothing for world advance.
2. The EOS axis is orthogonal: H-B1-5 wins. The same R2 answer changes class with the EOS. Hydraulics on PR is
   adequate. Energy and LAUF on PR are disqualified (§5 H-B1-9). H-B1-2 says nothing about this. A milestone-fixed
   engine would either ship PR-based energy numbers (loss 1) or delay every claim until GERG exists.
3. Regulatory-convention QoIs: H-B1-5 wins. Certificated capacity is conventionally a daily design-day steady artefact
   (#8). Answering it on R2 is adequate but produces a number nobody can compare with Exhibit G. The comparable
   answer is R2 at dt→∞.
4. Budget-relevant sweeps: H-B1-5 wins. 10³ scenarios × 20 years (7.3×10⁶ gas days) costs, in Python:
   - on R2 at dt = 1 h (0.02 s per day): about 41 core-hours, i.e. 5 RULE 1.1 runs;
   - on R2 at the adequate dt = 30 min (0.06 s per day): about 122 core-hours, i.e. 15 runs;
   - on the steady rung (0.0031 s per day): about 6.3 core-hours, i.e. under 1 run.
5. The exploit attack on H-B1-5 lands. If the world rung could be chosen per query, an agent could provoke a
   transient → steady switch and erase a linepack deficit. H-B1-5 must therefore fix the world rung per episode.

**Adjudication [DESIGN].** Both survive, in complementary roles.
- **World advance:** fixed per episode by the scenario contract. For gas it is R2 (H-B1-2 restated). For liquids it
  is L1 (H-B1-7).
- **Every QoI answer** (agent query, forecast, gate, report) goes through H-B1-5's `QoiContract` over a
  `FidelityGraph` with two axes:
  - dynamics: R0 flow-only null, R1 = R2(dt→∞), R2, R3 acoustic oracle, L1, L2 MoC event, S surrogate;
  - EOS: PR, PR + Peneloux, GERG-2008, AGA-8 DETAIL.
- A rung or EOS without adequacy evidence for the requested contract refuses, with a typed refusal that names the
  missing evidence (R1 §A.5 error-as-guidance).
- The milestone ladder (§8 D-10) is expressed as (QoI, contract) adequacy rows, not as solver names.

This is not a blend of the hypotheses. H-B1-5's per-milestone rejection stands. H-B1-2 supplies the single world
discretisation H-B1-5 routes over. What remains of H-B1-1 is the dt→∞ node.

---

## 7. Decisive tests and quickies

### 7.1 Run in this pass (scripts in the scratch directory; numbers are toy results, not franken_pipelines results)

| # | Test | Result | Hypotheses fired / supported |
|---|---|---|---|
| Q1 | PR vs GERG test vector and NIST methane (`pr_quickie.py`) | GERG point: 5.87 % density error. Methane: +0.51 % to +2.75 %. Ideal gas under-counts linepack by 15.6 % at 6.5 MPa. Linepack for 1,000 mi of 42-in at 6.5 MPa: 3.65 Bcf (PR). | H-B1-9 supported |
| Q1b | PR + Peneloux vs NIST; differential-Z spurious LAUF (`pr_peneloux.py`) | 0.08–0.94 %; spurious LAUF 0.10–1.32 % | H-B1-9 supported; its refuter partly met (0.08 % at 10 MPa) |
| Q2 | Time scales (`fermi_scale.py`) | M = 0.029; τ_f = 17 s; κ = 1.26×10⁶ m²/s; diffusion 2.2 h / 100 km and 5.6 h / 160 km; acoustic 233 s / 100 km | Mechanism for H-B1-2 |
| Q3 | Pre-registered Fermi cost (written before measurement) | Explicit 10-year S1 = 1.55×10⁶ core-s (OVER). Implicit dt = 600 s = 1.32×10⁴. Steady = 44 core-s. | H-B1-3 |
| Q3c | Measured steady and explicit costs (`explicit_cost.py`) | Steady 0.0031 s per solve. Explicit first-order 11 ns per cell-step, 1,976 sim-days/h, 10-year 1.85 h. | H-B1-1 (a), H-B1-3 fired |
| Q4 | Jensen fuel bias (`fermi_scale.py`) | CV 0.14: +2 % (n = 2) to +6 % (n = 3) | Brackets Q6b |
| Q5 | Joukowsky, batch transit, MoC step | 1.78 MPa (259 psi) vs 144 psi allowance; 33 days; 0.095 s | H-B1-7 |
| Q6 | Implicit vs steady vs quasi-steady at q = 2.0, ±20 % (`gasline.py`) | Steady-mean 6.97 vs transient 5.75 MPa. Quasi-steady ratio 14.2 (infeasible) vs 1.86. dt sweep: linepack 0.132 → 0.135 Bcf. | H-B1-1 fired; H-B1-2 fired at 1 h, holds at ≤ 30 min |
| Q6b | Loading, swing and dx sweep (`gasline_sweep.py`) | Bias −1.1 % to −4.5 % energy; 0.31–0.65 MPa pressure; dx-insensitive | H-B1-1 fired; H-B1-2 supported |
| Q6c | Station trip at r_max = 1.5 (`gasline_trip.py`) | No delivery-pressure change at q = 1.2–1.6; neighbours absorb. Steady and transient agree. | Supports steady adequacy for single-outage QoIs at moderate load (input to H-B1-5) |
| Q6d | Scale (`gasline_trip.py`, `gasline_scale3.py`) | 2,272 km: 0.02 s/day. 30,000 km series: 0.055 s/day. 484,000 km series: non-physical (ΔE-6). | H-B1-10 fired (by extrapolation) |
| Q6e | Near-capacity feasibility with r_max = 1.5 (`gasline_cap.py`) | At q = 1.8, ±10 %, quasi-steady 7.30 vs transient 7.13 MPa: quasi-steady is not conservative | ΔE-3 |
| Q7 | CER Monchy (`cer_monchy.py`) | Utilisation 0.85 → 0.20; GJ factor fixed at 37.80 | §1 #1–#2, ΔE-1 |
| Q8 | Surrogate under optimiser selection (`surrogate_goodhart.py`) | Coverage 0.68 vs 0.90; 18 of 40 at the domain edge; 0 of 40 breaks | H-B1-4 fired |

### 7.2 To schedule in the plan (cost, kill threshold)

| ID | Test | Cost | Kill or decision threshold [TARGET] |
|---|---|---|---|
| T1 GATE-PHYS-ADEQ | Rung-adequacy matrix on the NBPL public twin. For each M0–M3 QoI × context class: discrepancy R1/R2/R3 and PR/GERG over ≥ 200 seeded scenarios with sealed truth. | about 1 RULE 1.1 run per QoI | A QoI may be answered by a rung only if p95 discrepancy ≤ its contract tolerance. No QoI ships without a row. |
| T2 GATE-EOS-NIST | GERG-2008 and AGA-8 DETAIL port, run against the NIST 200-composition test tables (#4) | M (2–4 weeks) | Relative error ≤ 1×10⁻⁸ against NIST values on every published point. Until it passes, any energy or LAUF claim refuses. |
| T3 GATE-PHYS-VER | R2 verification: manufactured solutions (2nd order in space, θ-order in time); GasLib-134/582 steady benchmarks; per-step mass conservation to ≤ 10⁻¹² relative; bitwise replay across thread counts (E022 P2) | M | A failure on any of these blocks M0 |
| T4 GATE-CAL-NULL | Fuel hindcast: calibrate per-station efficiency and heat rate on two Form 2 years (pp. 508–509) plus EBB daily flows; predict year 3 per station | S–M | Kill physics-based fuel claims (KILL-PHYS-NULL) if R2 annual station-fuel error ≥ the null model "fuel = k_station × throughput". Target ≤ 10 % annual per station [HYP]. |
| T5 GATE-PHYS-THRU | Throughput benchmark for the Rust R2 at dt = 30 min | S | ≥ 10⁵ sim-days per wall-hour per core on the M0 system. A 10-year episode ≤ 60 s. A region-scale (≈ 30,000 km, hubs and storage) 10-year episode ≤ 1 RULE 1.1 run. |
| T6 KILL-SURR-AUTH | Repeat Q8 on the real twin with non-smooth controls (unit commitment, ratio caps) | S | Any surrogate answer without endpoint re-solve is refused if coverage at selected points < nominal − 0.10 |
| T7 GATE-FSIM-LEAF | `cargo check` of fs-matdb, fs-thermochem, fs-sparse, fs-surrogate[graph-escalation], fs-ladder, fs-evidence and fs-eproc at a pinned rev under the suite nightly | S | Failure means lift instead of consume (E014 pattern). Record in the stack lock. |
| T8 GATE-LIQ | Batch parcel volume conservation (exact); MoC against analytic Joukowsky and the reservoir–pipe–valve benchmark | S–M | An MoC answer outside an event window, or with dt > dx/a, refuses |
| T9 GATE-LRS-META | Metamorphic test: split a segment at a point with no attribute change, reorder events, re-stationing offset | S | Any QoI change > 10⁻⁹ relative is a compile bug and blocks |
| T10 Δlinepack identifiability | With sealed truth and the public observation contract only: posterior width of daily Δlinepack | S | If the p90 width exceeds the LAUF signal (0.2 % of throughput), daily LAUF is `not_observable` in the public lane. It is reported monthly or annually only. |

---

## 8. Design consequences for the plan

**D-1 [DESIGN] Rung registry (two axes) over `fs-ladder::FidelityGraph`.** Reason: §6.

| Rung id | What | Band (admissible QoIs) | Source posture |
|---|---|---|---|
| `R0` FlowOnly | Min-cost flow on posted OAC | Null arm only; never answers a physical QoI | local (frankenscipy / franken_networkx flow per E032) |
| `R1` SteadyNodal | `R2` residual with dt→∞ | Design-day capacity (Exhibit G comparable), planning sweeps, initial conditions | local `fpipe-hydra-gas` |
| `R2` ImplicitNetwork | Isothermal ISO2, box scheme, θ ∈ [0.5, 1], dt ≤ 30 min (60 min declared fast lane), dx ≤ station spacing / 4 | World advance (gas); intraday pressure, linepack, energy | local; generic kernel offered upstream (FD-FSIM-P05) |
| `R2T` | R2 with a segment temperature model (post-station cooling, soil k card) | Capacity refinements once soil cards exist | local plus upstream soil cards |
| `R3` AcousticOracle | Explicit conservative scheme (lift or pattern fs-gas HLLC, or a staggered scheme), windows ≤ 1 simulated hour | Rupture, ESD, fast trip; G3 cross-checks | lift with drift gate |
| `L1` LiquidSteadyBatch | Incompressible steady plus Lagrangian parcels | World advance (liquids); batch arrival, DRA, pump power | local; pattern from fs-airflow |
| `L2` MoCEvent | Water hammer, column separation | Surge screening only, event windows | upstream §5.9 charter (FD-FSIM-P04) |
| `S*` Surrogate | fs-surrogate POD/DMD | Planning sweeps only, with endpoint re-solve at R2 | consume fs-surrogate |
| EOS axis | `PR`, `PR+Peneloux` (fs-thermochem), `GERG-2008`, `AGA8-DETAIL` (new law) | PR for hydraulics only; GERG / AGA-8 required for measurement, energy, LAUF and custody | consume fs-thermochem; new law upstream (FD-FSIM-P01) |

**D-2 [DESIGN] `QoiContract { qoi, claim_class, tolerance, validity_domain, evidence_ceiling, budget }`.** Every query
resolves through `cheapest_adequate`. The world rung is fixed in the `ScenarioContract` and cannot change inside an
episode (invariant I-3). Reason: §6, the exploit attack.

**D-3 [DESIGN] State variables.**
- Gas world state:
  - `p[node]` and `ṁ[pipe_end]`;
  - a per-segment temperature card;
  - `QualityParcel { measure_from, measure_to, moles_by_component[21] }` on the LRS;
  - unit states (on/off, speed or setpoint, ratio), valve states, regulator setpoints;
  - storage inventory with a deliverability card.

  Inventories (`Inventory { mass, moles_by_component, energy }`) are derived per segment and receipted. They are the
  ledger quantities for E008, with heating value derived after reconciliation.
- Liquids world state: `BatchParcel { measure_from, measure_to, grade, density(T), viscosity(T), dra_ppm }`, segment
  flow, pump states and tank levels.
- Reason: conservation identities reconcile moles and energy (E008). Gas quality transit is about 2.6 days on NBPL
  (2,272 km at about 10 m/s), so quality needs parcels. One parcel engine serves batches and quality (D-7).

**D-4 [DESIGN] Clock.** The master clock is the gas day (9:00 a.m. CCT) with five nomination cycles (#7). Intraday
world steps are ≤ 30 min. Liquids use the same clock with event windows. Reason: #7, Q6.

**D-5 [DESIGN] Network data model (crate candidates `fpipe-lrs`, `fpipe-graph`; the prefix is unchecked, E070).**
- Authored objects:
  - `Route`;
  - `Measure` with a `MeasureCalibration` claim;
  - `EventRange<A>` for OD, WT, grade/SMYS, seam, coating, class, HCA, MAOP/MOP, install year and elevation;
  - `PointFeature`: Station, Meter (CID / DRN / LOC, E057), Valve, Interconnect, Tap, Launcher/Receiver,
    StorageConnection;
  - `Facility`: CompressorStation{Units, Drivers}, PumpStation, Storage, Terminal/TankFarm, PlantInterface.
- `segmentize(routes, events, policy) → HydraulicGraph` is deterministic and content-addressed (`GraphId`). Element
  IDs derive from route + measure range + attribute hash.
- Reason: H-B1-8, PODS precedent (#13). Invariant I-6 and T9 guard it.

**D-6 [DESIGN] Boundary contracts.** Receipts, deliveries and interconnects are `BoundaryContract`s: a pressure
commitment, a flow nomination by cycle, or a quality specification. Each carries a knowledge state.
- Monchy is `Measured daily` (CER).
- Downstream receipts are `Measured daily` where EBB posts them, and `Estimated` otherwise.
- Reason: ΔE-1.

**D-7 [DESIGN] One Lagrangian parcel engine (`fpipe-parcel`) for gas quality and liquids batches.** It moves exact
volume or moles per parcel, with interface mixing as a model card. Reason: H-B1-7 and H-B1-8 share the mechanism.
Mining has no analogue (E011).

**D-8 [DESIGN] frankensim and fs-matdb consumption.**

| Piece | Posture | Condition / reason |
|---|---|---|
| fs-matdb (7), fs-thermochem (8), fs-evidence, fs-eproc (2), fs-voi, fs-robust | Consume by pinned rev | GATE-FSIM-LEAF (T7). fs-qty is nightly (#17). Fallback: lift (E014). |
| fs-sparse (1) | Consume for symmetric sub-problems: SPD reconciliation normal equations, pipes-only nodal Jacobians in p² form | No unsymmetric direct solver (#15). R1/R2 with stations are unsymmetric, so they use a local block-banded/bordered LU; ask upstream (FD-FSIM-P06) |
| fs-surrogate core (1) and `graph-escalation` (7, including fs-ladder) | Consume | Asupersync-free (#14, #16) |
| fs-gas (80) | Lift or pattern only, for R3 and the Colebrook/JT/orifice cards; drift gate | #14, #18 |
| fs-airflow (116) | Pattern (pump curve with affinity laws, liquid Colebrook) | Closure; reversal refusals (R1 §F.10) |
| fs-system / fs-ports | Pattern for element and port semantics | Component contract v0 (R1 §E.6) |
| frankensim binary | Subprocess for heavy FEM only (buried-pipe heat with soil cards, dent FE later) | ADPT-2026-07 |
| `xtask matdb-pack` | Offline compiler at the pin | Byte-compatible packs (E024) |

**D-9 [DESIGN] matdb extension order (local sealed corpus in the TSV grammar; upstream PR where redistributable).**
- **M0:**
  - 21 AGA-8 component cards: PR Tc / Pc / ω / M plus NASA-9 from GRI30 / McBride, plus Peneloux shift;
  - pipe roughness as an authored per-segment input, never inferred (R1 §F.9);
  - API 5L B and X42–X80 grade-minimum packs (SMYS and SMTS) under the `Attributed-Numerical-Facts-Only` pattern
    (R1 §B.4). SMYS is the grade number itself (X52 = 52,000 psi). These are needed for the MAOP ceiling (Barlow,
    49 CFR 192.105).
- **M1:**
  - GERG-2008 / AGA-8 model packs plus the law;
  - a kij mixture-pair card form;
  - crude, condensate and NGL fluid cards (API gravity, density(T), viscosity(T), RVP);
  - a DRA correlation card.
- **M2–M3:** soil thermal and resistivity cards (R2T). Coatings, anodes and CVN/K_IC are deferred to the PQ-8
  integrity milestone.
- Reason: only these feed M0–M3 QoIs.

**D-10 [DESIGN] B1's view of M0–M3, as adequacy rows.** Final sequencing is PQ-6's.
- **M0:**
  - LRS, graph compile and the D-3 state;
  - R1/R2 with T3 and T5 passed;
  - PR EOS;
  - NBPL public twin seeded (stations, EBB points, Monchy boundary);
  - R0 null arm.
  - Adequacy rows: design-day capacity, intraday delivery pressure (ModelledUncalibrated).
- **M1:**
  - GERG / AGA-8 (T2);
  - quality parcels;
  - fuel hindcast (T4);
  - Δlinepack identifiability (T10).
  - Rows: annual station fuel, energy at delivery points.
- **M2:**
  - L1 Keystone-class liquids, and L2 event lane (T8);
  - R2T;
  - full `QoiContract` routing.
- **M3:**
  - region scale (several systems coupled at hubs, storage);
  - S-rung planning sweeps with T6;
  - R3 acoustic oracle windows.

**Invariants.**
- I-1. Conservation per step to round-off for mass and moles. A step that would break it refuses, never plugs (E029).
- I-2. Steady is the dt→∞ limit of the R2 residual. One code path. A metamorphic test checks that long-time R2 under
  constant boundaries converges to R1.
- I-3. The world rung is fixed per episode.
- I-4. Measurement, energy, LAUF and custody QoIs require the GERG or AGA-8 EOS.
- I-5. Intraday claims are capped at ModelledUncalibrated, because no public hourly data exists (#6).
- I-6. The hydraulic graph is compiled, never authored.
- I-7. Surrogate answers carry an endpoint re-solve receipt.
- I-8. Valve-closure or pump-trip actions faster than 2L/a on liquids lines are refused unless an L2 window screened
  them (#9).
- I-9. The determinism class is same-ISA bitwise, with fixed Newton iteration and stopping policies recorded in
  receipts (E022 P2).

**IDs to reserve.**
- Gates: GATE-PHYS-ADEQ, GATE-PHYS-VER, GATE-PHYS-THRU, GATE-EOS-NIST, GATE-CAL-NULL, GATE-FSIM-LEAF, GATE-LIQ,
  GATE-LRS-META.
- Kills: KILL-PHYS-NULL (R2 fuel ≥ the null model), KILL-SURR-AUTH, KILL-EXPLICIT-WORLD (any proposal to advance
  the world on R3).
- Upstream asks:
  - FD-FSIM-P01: GERG / AGA-8 law plus 21 component packs;
  - P02: kij card;
  - P03: customary units with gauge/absolute pressure kinds in fs-qty (R1 D30);
  - P04: MoC lane (§5.9 charter);
  - P05: generic implicit isothermal 1-D network Component (§5.8 Tier 2);
  - P06: unsymmetric banded / bordered sparse LU in fs-sparse;
  - P07: capability-maturity entries for fs-gas dynamics, plus a `frankensim gas` CLI verb for oracle runs;
  - P08: API 5L grade minima and the crude / NGL fluid vocabulary;
  - P09: soil thermal cards.
- Crate candidates: `fpipe-lrs`, `fpipe-graph`, `fpipe-hydra-gas`, `fpipe-hydra-liq`, `fpipe-parcel`, `fpipe-eos`
  (a thin wrapper while P01 is upstream), `fpipe-fidelity`, `fpipe-units`.

---

## 9. Pre-mortem: "It is 2029 and the pipeline twin's physics failed. Why?"

1. **Intraday realism nobody can check.** Gym scores rewarded agents for intraday linepack games the toy physics
   allows and reality does not.
   - Early warning: intraday QoIs reported without the I-5 ceiling, or leaderboards that rank on intraday pressure
     margins.
2. **PR leaked into energy.** A Prover/LAUF number was computed on PR or PR + Peneloux and reached a report.
   - Early warning: any energy receipt whose EOS field is not GERG or AGA-8, or T2 slipping past M1.
3. **The fs-gas gravity well.** Agents told to "leverage frankensim" lifted 225 k LOC of explicit Euler and tuned it
   for months.
   - Early warning: lift-registry rows for fs-gas beyond R3 scope, or any R3 run longer than one simulated hour.
4. **Newton fragility.** The real network brought loops, flow reversal, zero-flow laterals, ratio and power caps and
   unit commitment. Refusal rates climbed and agents learned to provoke refusals.
   - Early warning: per-episode refusal or Newton-failure rate > 10⁻³ per step, or active-set chatter at station caps.
5. **Hand-authored segments.** Someone edited the hydraulic graph to fix a calibration. LRS provenance broke and
   attributes forked.
   - Early warning: an element without a route-measure derivation, or a T9 failure.
6. **The Monte Carlo budget.** Physics was fine per episode, but planning sweeps hit RULE 1.1 and agents started
   using surrogates without endpoint re-solves.
   - Early warning: S-rung answers missing the I-7 receipt.
7. **Leaf churn.** A pinned fs-matdb or fs-thermochem stopped compiling under the suite nightly. fs-qty's
   `generic_const_exprs` is the most likely trigger.
   - Early warning: T7 red, or a stack-lock bump blocked more than two weeks.
8. **Boundary misattribution.** The twin was calibrated with Monchy as the dominant receipt (R6's framing). That gave
   wrong efficiency factors downstream.
   - Early warning: calibrated efficiencies outside 0.85–1.0 [HYP], or a mass balance that closes only with large
     unexplained receipts.
9. **Synthetic liquids schedules dominated.** US batch schedules are not public (E050), so the Keystone twin's batch
   QoIs were artefacts of the synthetic generator.
   - Early warning: batch-arrival claims without an evidence class of `Assumed` or `Transferred`.
10. **Null arm skipped.** Fuel claims shipped without T4, and a throughput regression would have matched them.
    - Early warning: a fuel QoI with no null-model row in GATE-PHYS-ADEQ.

---

## 10. Anomaly register (ΔE, quarantined, not patched into a hypothesis)

| ID | Observation | Why it fits no hypothesis | Follow-up |
|---|---|---|---|
| ΔE-1 | Monchy throughput fell from 1.9–2.0 Bcf/d (2006–2013) to 0.40–0.45 Bcf/d (2023–2026) at an unchanged 2.24 Bcf/d capacity | A system fact about NBPL supply, not about representation. It undercuts E048's rationale. | PQ-6 / PQ-5 passes should re-rank NBPL against Alliance (CID C000118) or Northwest using current EBB receipts |
| ΔE-2 | The CER GJ column is a constant 37.80 GJ/10³ m³ (2020 mean 37.27) | Shows the energy column is a conversion, not a measurement. The 2020 deviation is unexplained. | Read the CER data dictionary; do not use the GJ column as quality evidence |
| ΔE-3 | At q = 1.8 Bcf/d, ±10 % with r_max = 1.5, quasi-steady minimum delivery pressure is 7.30 MPa against transient 7.13 | Hourly steady is not a conservative bound near capacity. The mechanism (cap active-set timing against linepack depletion) is not isolated. | T1 must not treat R1 as a certified bound on R2 for any QoI |
| ΔE-4 | fs-gas CONTRACT carries "not claimed passed" disclaimers (`:35-36,72`) on regressions | Unknown whether the R3 lift sources pass at HEAD | Run fs-gas tests at the pin before any lift (part of T7) |
| ΔE-5 | My closure count for fs-gas is 80; R1 reported 35–42 | Probably a counting difference (external crates included). Not a design fact. | Record the closure method in the stack lock |
| ΔE-6 | A 484,000 km series chain needs about 102 linear solves per step and fails | 3,600 stations in series burn the flow as fuel. A toy artefact. | Scale claims rest on the parallel-systems extrapolation [HYP] until T5 runs a real multi-system graph |
| ΔE-7 | Linepack swing at ±10 % is larger at q = 1.2 (0.042 Bcf) than at q = 1.6 (0.030 Bcf) | Counter-intuitive under fixed discharge control. The controller policy probably drives it. | Re-test with a realistic linepack-management controller in T1 |

---

## 11. Verdict register

| H | Short claim | State | Decisive evidence | Plan implication |
|---|---|---|---|---|
| H-B1-1 | Fixed steady-first ladder per milestone | **† refuted** | R2 costs 4–11× steady (Q3c, Q6b). Steady-mean misstates p_del by 0.31–0.65 MPa and energy by 1.1–4.5 %. Feasibility flips near capacity (Q6). | No "steady milestone". Steady is R1 = R2(dt→∞) (I-2). |
| H-B1-2 | One implicit network engine from M0 | **downgraded (restated)** | dt = 1 h breaks the 1 % linepack falsifier (2.2 %); dt ≤ 30 min holds (Q6); dx-insensitive | R2 is the gas world rung at dt ≤ 30 min; acoustic QoIs are out of band (D-1) |
| H-B1-3 | fs-gas explicit Euler as the core | **† refuted** | No real-gas network (`network.rs:199-233`). CFL cost: 1.85 h per 10-year episode at best. 80-crate asupersync closure. | Lift or pattern only, for the R3 oracle; KILL-EXPLICIT-WORLD |
| H-B1-4 | Surrogate-first gym physics | **† refuted** | Not needed (R2 beats target 5–18×). Coverage 0.68 at optimiser-selected points (Q8). | S-rung for planning sweeps with endpoint re-solve (I-7, T6) |
| H-B1-5 | Fidelity per QoI by claim contract (third alternative) | **survives** | Cheapest adequate rung differs by QoI on the dynamics and EOS axes (§6); asupersync-free `FidelityGraph` exists (#16) | `QoiContract` over FidelityGraph (D-1, D-2); world rung fixed per episode (I-3); milestones as adequacy rows (D-10) |
| H-B1-6 | Public observables define the state (third alternative) | **downgraded** | Envelopes change under agent actions; daily envelopes overstate hourly margin by 0.31–0.65 MPa; OAC is operator model output | Observation contract plus calibration-target registry; not the state |
| H-B1-7 | Liquids: incompressible steady + Lagrangian batches; MoC in event windows | **survives** | Event MoC < 1 s; continuous MoC 5–18 sim-days per hour; Joukowsky 259 psi vs 144 psi (Q5, #9) | L1 world rung, L2 event lane, I-8 refusal; RTTM excluded |
| H-B1-8 | LRS spine with a compiled hydraulic graph | **survives** | All free attribute sources are range- or point-shaped (E054, E055, E057, E060); PODS precedent (#13) | D-5, I-6, T9; measure calibration as a Claim |
| H-B1-9 | EOS split: PR for hydraulics, GERG / AGA-8 for measurement | **survives** | PR +0.5–2.75 %, Peneloux +0.29–0.94 %; spurious LAUF 0.10–1.32 % vs 0.2 % signal (Q1, Q1b) | I-4, T2, FD-FSIM-P01 in the milestone that ships the first energy claim |
| H-B1-10 | Compute bounds M0–M3 to one system | **† refuted** | 0.02 s per sim-day per system; all-US-equivalent 10-year in about 33 min on 8 cores [HYP linear] (Q6d) | Scale is a data and PQ-6 decision; region-scale target at M3 (T5) |

Tally: 4 refuted, 2 downgraded, 4 survive, 0 open.

---

## 12. Open questions for the owner

1. **Upstream priority in frankensim.** Should frankensim agents be asked to build FD-FSIM-P01 (GERG / AGA-8),
   P04 (MoC), P05 (implicit network) and P06 (unsymmetric sparse LU)? Or should franken_pipelines build them locally
   and offer them later? This sets frankensim's queue, which is the owner's call.
2. **Licence posture for standards-derived facts and CC BY data.** Should API 5L grade minima enter under the
   `Attributed-Numerical-Facts-Only` pattern? Should the GasLib CC BY 3.0 benchmarks be accepted? Should the NIST
   AGA8 §105 notice be carried? These sit alongside the suite rider (E034), which this pass does not decide.
3. **Toolchain coupling.** Is a direct dependency on nightly `generic_const_exprs` (through fs-qty, under fs-matdb,
   fs-thermochem and fs-evidence) acceptable? Or should franken_pipelines lift these leaves, as mining did? This is a
   substrate-pin decision.
4. **Operator data for intraday calibration.** Without hourly SCADA, intraday claims stay ModelledUncalibrated
   (I-5). Approaching an operator or a data vendor for hourly data is outreach, and only the owner can decide it.
5. **Realism target of the gym.** Should gas agents be scored on intraday gas control (hourly linepack and delivery
   pressure) or only on gas-day commercial operations? The engine supports both. The claim ceiling makes intraday
   scores an internal-consistency measure, not real-world evidence.
