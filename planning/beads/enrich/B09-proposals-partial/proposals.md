## M3 epics

### A-01 · SPLIT · BD-205 (fpl-bd-205-auk8)
**Proposal.** Decompose at the M3 planning round into seven children: (1) task `fpline-thermo` adapter at the pinned
fs-thermochem rev with SI boundary, FPLINE-REF-503 wrapping and KA-FLU goldens (weekly drift report); (2) task
`fpline-evidence` adapter over fs-evidence, fs-eproc, fs-voi and fs-robust with the no-laundering colour map (E022);
(3) task `fpline-numerics` adapter over fs-sparse, fs-surrogate and fs-ladder plus the std-only unsymmetric sparse LU
with fixed elimination order, and filing FD-FSIM-P06; (4) test [KA] GATE-FSIM-LEAF-01..03 admission run at the M3 rev,
INT-TOOLCHAIN-01 M3 stage (OPEN-SUB-7) and the KILL-LEAF ladder runner with stack-lock records; (5) test [unit]/[meta]
GATE-DET-01 solver stage (PO-NUM-2, PO-NUM-3, first OPEN-SUB-11 tolerance rows); (6) test [KA] KA-HOOP-05 Paris lift
with `lifts.toml` row, provenance header and guard test (INV-SUB-22); (7) test [KA] KA-BLOW-01 inventory fixture,
class `record`, estimate off on failure. Children 1–3 depend on BD-204 and BD-170; 4–7 on the relevant task child and
on BD-042 (rule 9). Each child's `gates.toml` producer field names it (GATE-GATE-01).
**Grounding.** §57.5 BD-205 row; §55.6 acceptance rows for BD-205; §41.2–§41.4, §41.10; §43.2, §43.6; §22.3; §24.3.

### A-02 · INCONSISTENCY · BD-205 (fpl-bd-205-auk8)
**Proposal.** KA-BLOW-01 is a §24 Blowdown known answer (owner §24; the §24 Blowdown crate is `fpline-blowdown`,
WP-26), but §55.6 and the §57.5 note place its M3 producer in BD-205 (WP-24, leaf admission). Either keep it as a
BD-205 child (A-01 item 7, the default here) or move the producer to a WP-26 child of an M3 bead, and record the
choice in `gates.toml`. Also: the §57.5 note says "§24.3 unpurged inventory verification" while the register row's
case includes the ideal-gas (Z₁ = 1) and pulldown rows; the child must run all four values.
**Grounding.** §52.3 KA-BLOW-01 (owner §24); §55.6 "BD-205 (Blowdown fixture)"; §56.3 WP-26 owns `-blowdown`.

### A-03 · DESIGN · BD-205 (fpl-bd-205-auk8)
**Proposal.** [DESIGN, proposed at enrichment] Compute the unsymmetric LU's fixed elimination order once per compiled
graph and record it alongside the compiled-graph digest so the order is replayable and the same for every step of an
episode. The plan requires a fixed order (§43.2) but does not say where it is fixed.
**Grounding.** §43.2 ("fixed elimination order"; "Same-ISA bitwise determinism needs a fixed ordering").

### A-04 · SPLIT · BD-206 (fpl-bd-206-mrcx)
**Proposal.** Seven children: (1) task oracle manifest and pre-run numerical-convention record (every published
`Test Data.xls` point pinned with locator, mixture, component-order mapping, unit, independent variables,
density-root/phase convention and model; unmappable or failed points listed before the candidate runs); (2) test [KA]
GATE-EOS-NIST GERG-2008 leg; (3) test [KA] GATE-EOS-NIST AGA-8 DETAIL leg; (4) test [KA] KA-FLU-08 admission matrix
together with GATE-MEAS-05's static and runtime check; (5) test [KA] KA-FLU-05 heating value, class
`cond:OPEN-FLU-3`; (6) test [KA] KA-BLOW-03 physics vs inventory; (7) task `fs-gerg` donation PR with the NIST notice
and the KILL-DONATE 90-day clock record. Tests depend on BD-042.
**Grounding.** §57.5 BD-206 row; §55.6 rows BD-206 and "BD-206, BD-207"; §12.4, §12.5, §12.9; §24.3; §56.5.

### A-05 · INCONSISTENCY · BD-206 / BD-207 (fpl-bd-206-mrcx, fpl-bd-207-9iv8)
**Proposal.** §55.6 lists KA-FLU-05, KA-FLU-06, KA-FLU-08 and KA-BLOW-03 jointly against "BD-206, BD-207", while the
§57.5 rows put KA-FLU-05, KA-FLU-08 and KA-BLOW-03 in BD-206's acceptance and KA-FLU-06 in BD-207's; KA-FLU-06's
register row says it runs "with KA-FLU-01 (the schema refusals run from the first card build, BD-207)". Name one
`gates.toml` producer per stage at decomposition: KA-FLU-05, -08 and KA-BLOW-03 → a BD-206 child; KA-FLU-06 → a
BD-207 child that consumes BD-206's GERG port fixtures. GATE-GATE-01 requires exactly one producing bead per stage.
**Grounding.** §55.6 acceptance table; §57.5 BD-206 and BD-207 rows; §52.3 KA-FLU-06; §52.3 GATE-GATE-01.

### A-06 · SPLIT · BD-207 (fpl-bd-207-9iv8)
**Proposal.** Eight children: (1) task `fpline-materials` adapter over fs-matdb; (2) task INT-FSIM-PACK-00 xtask
install into a private root and FD-FSIM-01 pin, with the `fpline-matdb-pack` lift only on failure; (3) task tranche T1
authoring (≥ 8 API 5L grade minima, ≥ 9 PR component cards, coatings, soils; licence rows); (4) task tranche T2
authoring (≥ 40 total incl. anodes, ≥ 5 soils, ≥ 10 crude/product cards, the PR and GERG parameter families);
(5) test [KA] INT-FSIM-PACK-01 BLAKE3 parity; (6) test [KA] GATE-FLU-CARDS-01 first-consumer fixtures (X52 Barlow,
coating/soil heat transfer, crude viscosity/vapour pressure); (7) test [KA] KA-FLU-06 schemas (consumes BD-206's NIST
manifest); (8) task GATE-UPSTREAM-01 probe and donation PR, class `cond:OPEN-SUB-6`. Test children depend on BD-042;
child 7 also needs a BD-206 child (the GERG oracle manifest) — an edge to add at decomposition.
**Grounding.** §57.5 BD-207; §55.6; §12.4, §12.8; §41.5–§41.7; §52.3 KA-FLU-06, GATE-UPSTREAM-01; §52.4 INT-FSIM-PACK-01.

### A-07 · EDGE · BD-207 (fpl-bd-207-9iv8)
**Proposal.** KA-FLU-06 compares GERG parameter cards against "the pinned NIST oracle" under "§12.9's relative 10⁻⁸
convention", which BD-206 pins, but BD-207 depends only on BD-205. At decomposition, add an edge from the KA-FLU-06
child to BD-206's oracle-manifest child (or to BD-169, which ships the port), so the schema test cannot run against an
unpinned oracle.
**Grounding.** §52.3 KA-FLU-06 oracle and pass rule; §12.9; graph: BD-207 ← BD-205 only.

### A-08 · UNGROUNDED · BD-207 (fpl-bd-207-9iv8)
**Proposal.** §12.15 lists "Soil cards for R2T" at M4 but no M4 bead names them. Proposed: carry them as a child of
BD-242 (R2T energy transient, M4) or of BD-207's T2 if authored early; record the producer in `gates.toml`.
**Grounding.** §12.15 M4 line; §57.5 BD-242 row (R2T).

### A-09 · SPLIT · BD-208 (fpl-bd-208-d7zw)
**Proposal.** Seven children: (1) task `fpline-crs`; (2) task `fpline-alignment` M3 objects, the five location
objects (P-20) and receipted measure transforms; (3) task `alignment compile run` (the eight §11.6 steps), `graph
diff` and `ProvenanceMap`; (4) test [meta] GATE-LRS-META and KA-NET-03; (5) task reconstruction fit and the OPEN-NET-5
error model (emits events and control points only, INV-DATA-13); (6) test [KA] GATE-NET-RECON-01 on Alliance US and
Viking; (7) task SYS-GAS-1, SYS-GAS-2 and SYS-LIQ-1 public registers and SYS-HYD-1 authored as routes. Child 5 also
needs the Survey harvest outputs (EIA 2020, HIFLD, TX RRC, NPMS county miles, 3DEP) — name those producer beads as
upstream at decomposition. Tests depend on BD-042.
**Grounding.** §57.5 BD-208; §55.6; §11.3–§11.6, §11.15–§11.16; §38.7; §48.6.

### A-10 · INCONSISTENCY · BD-208 (fpl-bd-208-d7zw)
**Proposal.** GATE-NET-RECON-01's scope differs by source: the §57.5 title and §55.6 say "on Viking and Alliance";
the §52.3 register row says "Alliance US and Viking (C-18)"; §11.15's verification row says "Reconstructed SYS-GAS-1,
SYS-GAS-2 and SYS-LIQ-1 routes". Resolve whether Keystone (SYS-LIQ-1) is a required M3 stage or a diagnostic. Default
applied in the bead: required on Alliance US and Viking (register row governs, §0.8 item 4), with SYS-LIQ-1 run and
reported.
**Grounding.** §52.3 GATE-NET-RECON-01; §11.15; §55.6; §57.5.

### A-11 · SPLIT · BD-209 (fpl-bd-209-1hqm)
**Proposal.** Nine children: (1) task `EQSET-*` rows and `LAW-HYD-FRICTION` with the retracted-form cross-reference
check; (2) task `fpline-hydro` core (box residuals, node balances, steady limit, Newton receipts); (3) task station
elements (compressor maps and drivers, regulators, valves) with `OperatingEnvelope` and `EnvelopeExcursion`; (4) task
event-aligned substepping and the `SolveReceipt` event contract; (5) task SYS-HYD-1 fixtures (26-node Y with 3 clamped
stations; D-19 scale ≥ 100 nodes, ≥ 8 active clamped stations) with ≤ 1-min step- and mesh-checked references;
(6) test [KA] KA-HYD-01, -02, -05; (7) test [unit]/[meta] GATE-PHYS-VER incl. KA-HYD-07/KA-SUB-16, KA-SUB-17, PO-NUM-4
and P-03; (8) test [meta] GATE-PHYS-ADEQ (≥ 200 seeded scenarios per rung pair) with the D-15 step qualification;
(9) test [fault] KA-HYD-09 M3 records and solver leg. Tests depend on BD-042.
**Grounding.** §57.5 BD-209; §55.6 rows BD-209; §13.4–§13.9, §13.19; §43.2, §43.6; §52.3 rows.

### A-12 · INCONSISTENCY · BD-209 / BD-212 (fpl-bd-209-1hqm, fpl-bd-212-tma2)
**Proposal.** KA-HYD-03 (MoC water hammer, reservoir–pipe–valve, fallback "MoC windows disabled") and KA-HYD-04
(Joukowsky 1.785 MPa) fall in BD-209's "KA-HYD-01..05" range, but they test the liquids MoC event windows that BD-212
owns (GATE-LIQ's "MoC within 0.5% of Joukowsky"; D-16). Proposed: make a BD-212 child the `gates.toml` producer of
KA-HYD-03 and -04 (BD-212 runs them under GATE-LIQ), and keep KA-HYD-01, -02 and -05 in BD-209. If kept in BD-209, the
child needs an MoC kernel that BD-212 otherwise owns.
**Grounding.** §52.3 KA-HYD-03, -04 (fallback "MoC windows disabled"); §13.19 GATE-LIQ; §55.6 BD-209 and BD-212 rows.

### A-13 · UNGROUNDED · BD-209 (fpl-bd-209-1hqm)
**Proposal.** GATE-HYD-DLP (daily Δlinepack p90 width vs 0.2% of throughput; decides whether daily LAUF is
observable; §13.9, §13.19, milestone M3) and GATE-HYD-CAL (named hydraulic calibration, M3 onward per system) have no
§57 producer and no §55.6 acceptance row. Proposed: record them in `gates.toml` as standing rows outside the M3
closure (GATE-GATE-01 requires rows outside every closure to say so), or add a BD-211 child for GATE-HYD-DLP on Viking.
**Grounding.** §13.9 (GATE-HYD-DLP); §13.19 table; §55.6 (absent); §52.3 GATE-GATE-01.
