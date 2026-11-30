# PART III — THE PIPELINE, END TO END

Part III describes the operating subsystems, one bounded context per section. §11–§14 are the physical spine: the
register of what exists and where (Alignment), what flows through it and what it is made of (Assay), how it behaves
hydraulically (Linepack), and how what moves is measured and balanced (Prover). Every later section reads these
four. Gasday, Batch and Tariff read Prover's identities. Girth and Hoop read Alignment's measures and overlays.
Hydrotest's Shadow Pipeline runs Linepack.

**Conventions used in §11–§14** [DESIGN]:

- **Binding decisions** follow §0.8. <!-- plan-lint: allow XREF-BROKEN -->
  §52 is the single register of GATE and KILL ids; a threshold here that differs from §52 is an assembly defect.
- **Verbs** are `fpline <noun> [<sub>] <verb>` in the single registry (D-31), with the nouns `alignment`, `assay`,
  `linepack` and `prover`, P5 §44.3's closed last-word set, and the same ids in the MCP clusters. Every `prepare`
  verb takes P2's world-first key `fpline1:<world>:<family>:<scope>:<subject>:<tcoord>:g<gen>` (§6.4): a replay
  returns `already_prepared`, a different body digest is FPLINE-REF-560, and a key from another world is
  FPLINE-REF-305. In `sim.<scenario>.<seal8>` both segments are per-episode opaque aliases, so a key never reveals
  the ensemble member. The human mint verb is `fpline auth mint`, never on an agent or MCP surface (D-01).
- **Refusal codes** follow §7.6's canonical block allocation. §11 owns 110–119 and 210–219, §12 owns 120–129, §13
  owns 130–140, 230–239 and the hydraulic safety screens 490–499, and §14 owns 141–149 and the partner lanes
  350–359. §12 and §14 share 260–269. Part II's generic codes (101–109, 201–209, 220–229), §41's pack and leaf
  codes (503, 504, 506, 530–539) and B6's 4xx codes for §21–§23 (401–409) are reused by number and never redefined.
- **Shared terms.** Evidence classes and knowledge states are those of §7 (E005). A value a filer, issuer or state
  reports is `Reported{ff_}`, below Measured and above Derived. `ModelledCalibrated` always names its dataset
  `calib_`. The ten D-02 flags, `tariff_effectiveness_claim` included, are hard-false in every envelope.
- **Regulation citations.** Every eCFR citation in §11–§14 is to the text current to 2026-11-25 (accessed
  2026-11-27) unless dated otherwise, and each regime row carries that edition date. Floors are versioned by CFR
  edition (D-03). Pending rules, such as PHMSA-2025-0019 (91 FR 42272, 2026-07-08, not in force), enter only through
  the pending-rule watch (IW-08), never as current text.
- **Crate names** are those of the §42 crate map: `fpline-alignment`, `fpline-assay`, `fpline-materials`,
  `fpline-thermo`, `fpline-eos`, `fpline-hydro`, `fpline-liquids`, `fpline-surrogate`, `fpline-numerics` and
  `fpline-prover`.

## 11. Alignment: network, assets, linear referencing, jurisdiction, identifier crosswalk

> Alignment is the register of record for where pipe, stations, meters and valves are, what they are made of
> according to the records, who owns and operates them, which regime governs them, and what every outside system
> calls them. It is authored as linear-referenced routes. The hydraulic graph is compiled from it and never edited
> (D-17).

### 11.1 Purpose and the questions it answers

| Reader | Question | Answered by |
|---|---|---|
| Agent (any function) | "What is at milepost 412.3 of route R, according to which record, as of when, and how sure is the register?" | `fpline alignment event list --at` over `EventRange`s with knowledge states (§11.5) |
| Agent (gas control, scheduling) | "Which hydraulic node does EBB location 12345 feed, and through which meters?" | The point–meter–node map (§11.5) |
| Linepack, Prover | "Give me the compiled graph for this route set, as of this anchor, with its content address." | `fpline alignment compile run` → `HydraulicGraph{graph_id}` (§11.6) |
| Integrity engineer, Hoop | "Which ranges are Class 3, HCA or MCA, and is that designation attested or only estimated?" | Regulatory overlays (§11.7) |
| Rates analyst, Firm | "Which jurisdictional basis applies to this transaction across this facility?" | Facility facts for the per-transaction computation (§11.8) |
| Acquirer, Ratebase | "Is FERC CID C000118 the same company as PHMSA OPID n, and how was that link made?" | The identifier crosswalk (§11.10) |
| Executive, acquirer, agent at episode start | "What is this company's regulatory and commercial position at this anchor, and what is not known?" | `fpline company show <subject> --brief` → `CompanyBrief` (§11.12) |

Each row above is also a `Q-NET-nn` QuestionCard in `registries/questions.toml` (IW-03): typed slots, a recipe of
read and compute verbs that stops at the first `prepare` or `record` step, the envelope pointers that answer it, the refusals expected
when data is missing, and a golden envelope on `FIX-PUB-1` or `FIX-SIM-1`. GATE-QST-01 runs the M0 rows at M0, and
GATE-ROBOT-01 runs at M2 on held-out tasks written independently of the registry (§44.7) [DESIGN]. The same holds for the tables in §12.1, §13.1 and
§14.1 (`Q-FLU-`, `Q-HYD-`, `Q-MEAS-`).

### 11.2 Doctrine

1. **Three graphs, one source** [DESIGN]. The plan keeps three views and never merges them by hand: the authored
   **route graph** (LRS: routes, measures, linear and point events, with provenance); the **commercial point graph**
   of EBB locations (`PT-`) with zones, upstream and downstream CIDs and location types, as 18 CFR 284.13(f) requires
   the pipeline to post them [FACT, eCFR 284.13(f), API text current to 2026-11-25, accessed 2026-11-27]; and the
   **hydraulic graph** compiled from the route graph (§11.6). *Why:* a commercial point is not a meter, and a meter
   is not a node. A pooling or "paper" point has no meter, one interconnect may carry several meter runs behind one
   location code, and one hydraulic node may serve several delivery points. *Alternative beaten:* one node-link
   graph, which either fragments IDs whenever an attribute changes or loses the commercial-to-physical mapping
   (B1 H-B1-8; PODS 7 also ships LRS and Connected Network models as separate cores, B1 §1 #13 [V-S]).
2. **Every attribute is a Claim** with an evidence class and a knowledge state (E005, §7). Unknown wall thickness
   between two mileposts is one `EventRange` with `knowledge_state = unknown`. It is never a default
   (B1 H-B1-8 support).
3. **The register records what the records say.** It never decides regulatory status. A class location, HCA or MCA
   designation on a real system is the operator's attested act. The register stores it with its attestation. Its
   statutory calculators produce evidence *for* a named human (B6 §8.2, S1). `hca_designation` is hard-false in
   every live envelope (D-02).
4. **Time is bitemporal.** Every event carries a valid interval (when it was true of the pipe) and a record interval
   (when the register learned it). Every query is `as_of(anchor)` (§9). A reroute does not edit history. It opens
   a new route epoch.

### 11.3 The linear-referenced route model

Industry precedent [FACT, V-S]: PODS 7 offers "PODS 7 with Linear Referencing" and "PODS 7 for the Connected
Network", with LRS optional (B1 §1 #13). Esri's APDM and its successor UPDM use the same pattern of measured
centrelines, stationing, point and linear events and station equations [UNV, not fetched]. The plan takes the
concepts, not a schema dependency, and owes no conformance to either [DESIGN].

| Object (`fpline-alignment`) | Key fields | Notes |
|---|---|---|
| `Route` | `route_id`, `name`, `commodity{gas, crude, products, ngl, co2, h2}`, `kind{mainline, lateral, loop, crossover, station_piping, gathering}`, `opid`, `epochs[]` | A loop line is its own route, with a `LoopOf{route, from_m, to_m}` relation. A `co2` or `h2` route is a register entry with no physical, measurement or loss claim until its medium pack gate passes (§12.6; AM-51) |
| `RouteEpoch` | `epoch_id`, `valid_from`, `valid_to?`, `measure_unit`, `length`, `station_equations[]`, `cause{as_built, reroute, replacement, restation, recalibration}`, `supersedes?` | Immutable. A reroute creates epoch k+1, and events keep their epoch-k measures plus a transform receipt |
| `Measure` | `(route_id, epoch_id, m: i64)` in integer micro-units of the epoch's unit | Exact arithmetic (§11.4) |
| `MeasureCalibration` | `control_points[]`, `method`, `residual_stats`, `evidence_class`, `knowledge_state` | A Claim. On public data it is `Estimated` (B1 §8 D-5, "measure calibration as a Claim") |
| `ControlPoint` | `m`, `kind{station_milepost, valve_milepost, county_line, state_line, river_crossing, interconnect, survey_monument}`, `geo?`, `source_ref` | Public sources include Form 2 station names, certificate filings, NPMS county crossings and EBB point names |
| `StationEquation` | `back_station`, `ahead_station`, `m` | Engineering stationing jumps at a reroute; measures do not |
| `EventRange<A>` | `route_id`, `epoch_id`, `from_m`, `to_m`, `attr: A`, `claim_ref`, `precedence`, `valid`, `recorded` | See §11.5 for the attribute families |
| `PointFeature` | `route_id`, `epoch_id`, `m`, `kind`, `feature_ref` | Stations, meters, valves, taps, launchers and receivers, interconnects, storage connections |

**Centreline geometry** is an optional `Polyline{vertices, crs, accuracy_class, source}` per epoch, `redacted{lane}`
whenever the source is CEII or PIMMA-restricted (E046, E052). Compiling hydraulics needs lengths, elevations and
topology, never coordinates, so a real system's twin is buildable from public mileposts and alignment sheets stay out
of public artifacts (INV-NET-07).

**Five location objects, never conflated** [DESIGN; P-20]. Each is a separate typed object, and the transform
between any two is a receipted Claim:

| Object | What it is | What may change it |
|---|---|---|
| `SourceGeometry` | A harvested `Polyline` exactly as its source published it, with that source's simplification and positional error card | Nothing. A new source vintage is a new object. |
| `ReconstructedGeometry` | A derived centreline hypothesis (`hypothesis_id`) fitted to sources, with a displacement field against each `SourceGeometry`, spatial displacement priors, station and border constraints, and per-county geodesic lengths with uncertainty | A reconstruction fit (Survey, §48), which records every displacement. Several hypotheses consistent with the same aggregate mileage coexist. |
| Physical chainage | The along-pipe measure `m` of the route epoch (§11.4) | Only a `MeasureTransform` with its receipt |
| Reported mileage | County, state or system miles as a filer or NPMS reports them (`Reported{ff_}`), with the source's declared error model against geodesic length | Nothing. A later report is a new vintage. |
| LRS calibration | `MeasureCalibration` and its `ControlPoint`s, which map measure to position | A recalibration, which moves events (§11.4) but never a geometry |

Restationing or recalibrating changes measures only, so it never changes a geodesic county length. A county length
changes only through a new `ReconstructedGeometry`, whose displacement is recorded. Two routes with equal county
totals stay two hypotheses, and partial operator coverage keeps its unallocated mileage explicit. Elevation and
static head are sampled along every retained hypothesis and carry their spread into the gravity term (§13.4), so a
steep reach or an uncertain high point widens the hydraulic claim rather than picking one route.

### 11.4 Stationing, measures, epochs and re-stationing

**Three location vocabularies** coexist, converted only through receipted transforms: engineering stationing
(`1234+56.7` ft, with station equations), mileposts (often operator-painted and non-uniform), and the measure `m`
(monotone and continuous, with no equations within an epoch).

**Integer measures** [DESIGN]. `m` is an `i64` count of micro-units of the epoch's unit (10⁻⁶ ft or 10⁻⁶ m), so
lengths are exact integer differences, converted to SI floating point once, at compile. *Why:* re-stationing adds an
offset c, and in floating point (m₂ + c) − (m₁ + c) ≠ m₂ − m₁ in general, so an offset could move a QoI and fail
GATE-LRS-META (D-17) for a reason unrelated to the network. *Alternative beaten:* f64 measures with a tolerance,
which turns the metamorphic identity into a tolerance test.

**Re-stationing and re-epoching.** These are the only changes allowed to the measure system:

| Change | Mechanism | Effect on events |
|---|---|---|
| Offset re-station (new zero) | `MeasureTransform::Affine{scale = 1, offset = c}` | Events are re-expressed exactly. Compiled QoIs are bitwise identical (KA-NET-03). |
| Recalibration (new control points) | A piecewise-linear transform between control points, with residual statistics | Events move. Each moved event cites the transform and keeps its old measure. `MeasureCalibration` updates its evidence class. |
| Reroute or replacement of a section | New epoch. Station equation at each tie-in. New `EventRange`s on the new section. Old-section events close their valid interval. | History is preserved. An as-of query before the reroute compiles the old pipe. |
| Unit change (ft ↔ m) | An exact rational scale (the international foot, 0.3048 m exactly, §38). The `TransformReceipt` keeps the source coordinate and any fractional remainder. | Events keep their authoritative source-unit integers, and compile works from those exact rational measures. Only the display is rounded. |

Each transform is a content-addressed object with a `TransformReceipt{from_epoch, to_epoch, kind, params, rounding,
digest}`. An event never silently changes its measure (INV-NET-02).

### 11.5 Events, point features and facilities

**Linear event families** (`EventRange<A>`):

| Family | Attribute fields | Used by |
|---|---|---|
| Pipe | `od`, `wt`, `id_derived`, `grade` (Assay card ref), `smys` (Claim), `seam{seamless, erw_lf, erw_hf, saw, dsaw, fbw, flash, unknown}`, `long_joint_factor E`, `mill`, `install_year`, `pipe_spec` | Linepack (ID), Assay (Barlow), Girth (TVC) |
| Coating | `type{fbe, 3lpe, 3lpp, cte, asphalt, tape_pe, tape_wax, shrink_sleeve, cwc, bare, unknown}`, `applied{mill, field}`, `year` | Pigtrap and Girth (CP shielding), thermal (§13.11) |
| Pressure limits | `maop` or `mop` (Claims with `basis{design, test, historical, max_safe, prior_5yr_c, alt_620, reconfirm_624}` naming the 192.619 or 195.406 route, the regime row and its dated edition), `test_pressure`, `test_date`, `test_duration` | The legal operating envelope, not a material limit (§13.2). Linepack actor bounds, Hoop. `maop_of_record_claim` is hard-false (D-02). |
| Elevation | `profile_ref` (3DEP samples or survey), `burial_depth` | Linepack (gravity term), thermal |
| Roughness | `ε` (an authored input or an interface claim, never inferred from a material; R1 §F.9) | Linepack friction |
| Environment | `soil_card`, `ssurgo_mukey`, `water_crossing`, `casing` | Thermal, CP and geohazard overlays |
| Regulatory | `class_location`, `hca`, `mca`, `could_affect` (liquids), `safety_regime`, each with `attestation` | §11.7, §11.8 |
| Operational | `in_service`, `idle`, `abandoned`, `purged`, `uprated{date, from, to}` | Linepack topology, Openseason |

**Point features and facilities** (`fpline-alignment`):

| Prefix | Object | Key fields | Notes |
|---|---|---|---|
| `STA-` | `Station` | `kind{compressor, pump, meter, regulator, mainline_valve, launcher_receiver, interconnect, storage, terminal, plant_interface}`, `route_m`, `units[]`, `form2_name?`, `ghgrp_facility_id?` | A compressor station carries `CompressorUnit{driver, rated_hp_iso, map_ref, commissioned}` (§13.7) |
| `MTR-` | `Meter` | `station_ref`, `meter_type{orifice, turbine, usm, coriolis, rotary, pd, lact}`, `runs`, `direction{receipt, delivery, bidirectional}`, `custody{yes, check, operational}`, `gc_ref?`, `efm_ref?` | Prover §14 owns its measurement records |
| `PT-` | `Location` (EBB point) | `pipeline_cid`, `loc_code` (DRN/LOC), `name`, `zone`, `type{receipt, delivery, interconnect, pool, storage, segment}`, `up_cid?`, `down_cid?`, `active_from`, `active_to?`, `meters[]` | Mirrors 284.13(f). `meters[]` is many-to-many and may be empty (paper point). |
| `VLV-` | `Valve` | `route_m`, `kind{mlv, rcv, asv, check, block, relief, control}`, `actuation`, `closure_curve_ref?`, `position_tag?` | RMV status for §23 (192.634/636) |
| `NODE-` | Hydraulic node | `graph_id`, `derivation` | Compiled only (§11.6) |
| `SEG-` | Canonical segment | `graph_id`, `route_m_range`, `attr_hash` | Compiled only. A Girth or Hoop overlay addresses a `SEG-` or a measure range. |
| — | `Interconnect` | `pt_a`, `pt_b`, `oba_ref?`, `meters[]` | The OBA itself is a LegalFact in §14.7 and §17 |
| — | `StorageConnection` | `field_ref` (§20), `meters[]` | Cushion owns deliverability |

### 11.6 Compile to graph

`fpline alignment compile run` computes `compile(route_set, as_of, policy) → HydraulicGraph` as a pure function
[DESIGN, D-17]:

1. **Select.** Take the route epochs valid at `as_of`, and the events whose valid and record intervals contain
   `as_of`.
2. **Project hydraulic attributes only.** Keep ID (from OD and WT), roughness, elevation profile, the pressure-limit
   claims (as operating-envelope bounds under §13.2, not mesh drivers and not material limits), loop relations and
   the point features that are hydraulic elements.
   Non-hydraulic attributes stay as overlays and never move a mesh node: class, HCA, coating, install year, soil
   (except under R2T, §13.11).
3. **Canonicalize.** Sort events by `(route, from_m, precedence, claim_ref)`. Resolve overlaps by declared
   precedence; equal precedence with unequal values is `conflicted`, and compile refuses with FPLINE-REF-111 unless
   the policy names a resolution rule. Merge adjacent ranges whose hydraulic attribute tuples are bitwise equal.
4. **Split** at hydraulic point features: stations, regulators, control and block valves, meters (as zero-length
   elements), taps, interconnects and storage connections.
5. **Mesh.** Subdivide each canonical range uniformly into ⌈L/Δx_max⌉ elements. `Δx_max` is a policy parameter,
   and R2's default is ≤ station spacing/4 (B1 §8 D-1). Node measures are exact integer divisions with a recorded
   rounding rule.
6. **Elevate.** Each element's elevation change is the difference of shared endpoint values on the canonical
   elevation grid, so Σ Δz = z(end) − z(start) telescopes exactly on the grid. The floating-point conversion error at
   the solver boundary is reported.
7. **Emit.** Elements are `Pipe`, `CompressorGroup`, `PumpGroup`, `Regulator`, `ControlValve`, `BlockValve`,
   `CheckValve`, `Meter`, `Boundary` and `StorageLink`. Each element ID is BLAKE3 over its stable physical topology
   and orientation, its canonical rational distances from the physical route origin, its hydraulic attribute tuple
   and a stable facility identity that separates coincident parallel pipes. Neither the route epoch nor an absolute
   measure enters the hash. `graph_id` is BLAKE3 over the sorted element set and the policy.
8. **Map provenance.** A `ProvenanceMap`, keyed by `graph_id` and source snapshot, records element → contributing
   event claims, epochs and transform receipts. Every element must have a route-measure derivation (B1 pre-mortem
   item 5). A solve or adoption receipt pins both the `graph_id` and the provenance digest.

**Consequences** [DESIGN]. A split where no attribute changes, a re-ordering of events and an exact offset or unit
re-expression all yield the same canonical form and lengths, hence the same `graph_id`: bitwise identities, stronger
than D-17's 10⁻⁹. A provenance-only change, such as a corrected evidence source with the same geometry, keeps the
`graph_id`, changes the provenance digest and can still change a claim's eligibility.
Hand edits are impossible by type, because `HydraulicGraph` has no public constructor outside the compiler; a
calibration that wants a different ID or roughness must author an event (FPLINE-REF-112). `fpline alignment graph
diff` explains every change between two `graph_id`s by the events that caused it.

### 11.7 Regulatory overlays: class location, HCA, MCA and PIR

These overlays are register data, attested by the operator on real systems. The register also carries
**statutory calculators**. Their outputs are S1 Derived evidence for a named human, never a designation (B6 §8.2;
D-02, D-03).

**Class location, 49 CFR 192.5** [FACT, eCFR 192.5, API text current to 2026-11-25, accessed 2026-11-27]. A class
location unit is the onshore area 220 yards (200 m) either side of the centreline of any continuous 1-mile length.
Class 1 is offshore or ≤ 10 buildings intended for human occupancy; Class 2 has more than 10 but fewer than 46;
Class 3 has ≥ 46, or the pipe lies within 100 yards of a building or small, well-defined outside area occupied by
≥ 20 persons on ≥ 5 days a week for 10 weeks in any 12 months; Class 4 is where buildings of four or more stories are
prevalent. Each dwelling unit counts separately. A Class 4 length ends 220 yards from the nearest four-story
building, and a cluster-based Class 2 or 3 length 220 yards from the nearest building in the cluster (192.5(c)).
192.5(d) requires records of each segment's current class and how it was determined.

`ClassLocationCalc` [DESIGN] slides the 1-mile unit along the measure axis over a `BuildingSet{points, occupancy,
stories, source}`, evaluating counts at every unit start where the count can change (O(n log n) over building
projections), and applies the 100-yard assembly rule and the 192.5(c) end adjustments. Its output is
`ClassRange{from_m, to_m, class, driving_buildings[], method_version}`. In the gym it *is* the sealed-truth
classifier over synthetic building sets. On real systems it runs only over operator-attested inputs, as a check-calc
beside the attested class (B6 §8.3 row 6).

Design factors follow class (192.111(a): F = 0.72, 0.60, 0.50 and 0.40 for Classes 1–4, with the lower factors of
192.111(b)–(d) at crossings and in compressor, regulating and measuring stations) [FACT, eCFR 192.111]. A class
change triggers MAOP confirmation or revision under 192.611 [FACT, eCFR 192.611(a)]. That is `OB-CLASSCHG` in §21
(B6 §8.5).

**HCA, 49 CFR 192.903** [FACT, eCFR 192.903]. PIR r = 0.69·√(p·d²), with r in feet, p = MAOP in psig and d = nominal
diameter in inches; 0.69 is for natural gas, and other gases use ASME B31.8S §3.2. Method (1) covers Class 3 or 4
locations; Class 1 or 2 areas where PIR > 660 ft and the potential impact circle holds ≥ 20 buildings; Class 1 or 2
areas whose circle holds an identified site; and eligible Class 3 segments with MAOP confirmed under 192.611(a)(4).
Method (2) covers circles containing ≥ 20 buildings, an identified site, or part of an eligible Class 3 segment. The
HCA runs axially from the outermost edge of the first qualifying circle to that of the last contiguous one.

**MCA, 49 CFR 192.3** [FACT, eCFR 192.3]: an onshore area within a potential impact circle containing ≥ 5
buildings, or any part of the paved surface (including shoulders) of a designated interstate, other freeway or
expressway, or a principal arterial with ≥ 4 lanes, that is not an HCA.

**Liquids HCA, 49 CFR 195.450** [FACT, eCFR 195.450]: commercially navigable waterways; high-population areas
(Census urbanized areas with ≥ 50,000 people and ≥ 1,000 people per square mile); other populated areas; and
unusually sensitive areas (195.6). For liquids, the register stores the *could-affect* ranges the operator
attests. Computing a could-affect overlay (spill and plume transport) belongs to Hoop (§22).

**The overlay objects:**

| Object | Fields | Rule |
|---|---|---|
| `ClassRange` | `from_m`, `to_m`, `class`, `attestation{operator_record, check_calc, synthetic_truth}`, `method_version`, `as_of` | Only `operator_record` (real) or `synthetic_truth` (gym) may feed a floor computation (D-03) |
| `HcaRange` | `from_m`, `to_m`, `method{1, 2}`, `clause`, `pic_refs[]`, `attestation` | Inferred HCA designation → FPLINE-REF-405 (B6) |
| `McaRange` | as `HcaRange` | Same |
| `PirInterval` | `pir_lo`, `pir_hi`, `maop_basis{attested, prior}`, `d` | Over a MAOP prior it is an interval, never a point (B6 §8.3 row 6). It is a restricted-lane object for real systems (INV-SAFE-07; REF-409). |

**Why PIR is an interval** [FACT, B6 §7 Q4–Q5]. Only 500 of 921 gas incident rows (54%) report a PIR within 5% of
0.69·√(p·d²), and the MAOP at which PIR crosses 660 ft is 1,588 psig at 24 in, 1,017 at 30 in, 706 at 36 in and 519
at 42 in. So clause (1)(iii) is undecidable from public data for common diameters, and a public-lane class or HCA
range renders `not_observable{not_collected}`, even where PHMSA annual-report miles by class are known for the OPID
(INV-SAFE-08).

### 11.8 Jurisdiction

Two kinds of jurisdiction attach at different grains [DESIGN; D-09]:

- **Safety jurisdiction attaches to the facility.** `SafetyRegime` is an `EventRange` attribute: Part 192
  (transmission, gathering Types A/B/C/R, distribution, and underground storage per the 192.3 definition), Part 195
  (hazardous liquid, CO₂) or Part 193 (LNG), with the regulator (PHMSA, or a certified state program for intrastate
  facilities) and, in Canada, the CER or a provincial regulator. It applies the 192.3 definitions, for example a
  "transmission line" operating at a hoop stress of 20% or more of SMYS, or carrying gas from gathering or storage to
  a distribution centre, storage facility or large-volume customer [FACT, eCFR 192.3], each as a dated regime row
  (INV-SAFE-05).
- **Economic jurisdiction attaches to the transaction** (D-09; MOR P03 C5). The register supplies facility facts
  (facility class, interstate or intrastate status, certificates such as NGA §7, §311 or the Hinshaw blanket under
  284.224, and the ICA status of liquids lines). Firm (§16) and Tariff (§19) compute `JurisdictionalBasis` per
  (facility class × service × counterparty status × certification): NGA-interstate, NGPA-311, Hinshaw-blanket,
  ICA-oil, state-intrastate, gathering-state or `Refused(Undetermined)`. The register never stores "this pipe is
  FERC-jurisdictional" as a fact about steel; one intrastate system can carry state and §311 service on one day.
- **Canada and Mexico.** Canadian segments carry the CER or a provincial regulator (AER, BCER, Saskatchewan) and the
  CSA Z662 class scheme as a separate attribute family [UNV, not fetched], never mapped onto 192.5 (OPEN-NET-2). For
  a Canadian service, Firm and Tariff resolve `JurisdictionalBasis` from the applicable CER or provincial instrument
  and effective tariff, never from the US regime at the cross-border interconnect [DESIGN]. A province, service or
  toll rule without a supported adapter is `Refused(Undetermined)`; the first supported one is a CER-regulated liquids
  service (§18.8). The register supplies receipt and delivery jurisdictions, the effective tariff or order, the CAD
  energy or volume basis and any distinct border energy or volume provenance. The Mexico note (§46) records CNE and
  CENAGAS identifiers as crosswalk schemes only.

### 11.9 Ownership and operator

| Object | Fields | Notes |
|---|---|---|
| `Company` | `company_uuid` (own key), `legal_name`, `aliases[]`, `kind{pipeline_company, partnership, parent, operator_services, shipper, producer, ldc}` | The crosswalk hub (§11.10) |
| `OwnershipInterest` | `asset_ref` (route range, facility or system), `owner`, `share` (an exact rational), `kind{fee, undivided, jv_member, lease}`, `valid` | Shares sum to 1 per asset and instant (INV-NET-05). NBPL is 50% TC Energy and 50% ONEOK [FACT, E095]. |
| `OperatorAssignment` | `asset_ref`, `opid`, `operator_company`, `valid` | Operator ≠ owner. One system may carry several OPIDs, and OPIDs change on acquisition. |
| `JurisdictionalRespondent` | `cid`, `company`, `forms{2, 2-A, 3-Q, 6, 6-Q}`, `valid` | The FERC respondent can differ from the operator. Keystone's Form 6 respondent C001060 is "South Bow (USA) LP", formerly "TransCanada Keystone Pipeline, LP" [FACT, B5 W13]. |
| `ParentLink` | `child`, `parent`, `basis{form2_p102, 10-K_ex21, press}`, `valid` | Form 2 p.102 names the controlling parent (R6 §17.1) |

Ownership changes are LegalFacts (§8), with effective dates and the order or filing that made them. Dealroom (§27)
reads them as the starting state of an acquisition twin.

### 11.10 The identifier crosswalk

Every outside identifier is an `IdentifierLink`, never a column on a business object [DESIGN]. *Why:* links are
uncertain, time-varying and sometimes conflicting (R6 §17.2 item 5). *Alternative beaten:* foreign-key columns,
which force a single truth and hide the match method.

| Field | Content |
|---|---|
| `scheme` | `ferc_cid`, `ferc_dbf_respondent`, `ferc_docket`, `phmsa_opid`, `npms_pline_id`, `npms_sys`, `eia176_company`, `eia_oris`, `eia191_field`, `epa_ghgrp_facility`, `epa_frs`, `sec_cik`, `lei`, `tx_rrc_p5`, `tx_rrc_t4`, `cer_company_name`, `cer_key_point`, `aer_licence_line`, `bcer_segment`, `ebb_loc{pipeline_cid, code}`, `naesb_common_code`, `county_fips` |
| `value`, `entity_ref` | The identifier, and the `Company`, `Route`, `Station`, `Meter` or `Location` it names |
| `valid`, `recorded` | Bitemporal |
| `match_method` | `issuer_exact` (for example 284.13(f) up/down CIDs), `normalized_name`, `name+commodity+state`, `county_footprint`, `spatial`, `shapefile_join` (TX RRC OPS_ID ↔ P5), `manual` |
| `confidence` | A calibrated probability, where a labelled audit set exists (GATE-NET-XWALK-01); otherwise a method prior |
| `evidence_refs` | Source objects with `(source, url, retrieved_at, sha256, parser_version)` (R6 §19.2 phase 7) |
| `state` | `known`, `estimated`, `conflicted` (two links coexist; neither wins silently), `retired` |

Identifier facts that shape the design [FACT, R6 §17.1]: CER has no numeric company ID, and CER key points have
names and coordinates but no ID; EBB location codes are pipeline-proprietary; NAESB common codes (historically DUNS)
need registration, so shippers are matched on names; the FERC DBF respondent ID maps to the CID by name and year for
Forms 2 and 6; and the TX RRC shapefile joins OPID to P-5 directly.

**Procedure** (restating R6 §17.2) [DESIGN]:
1. Build `Company` keyed by the project's own UUID.
2. Seed CID ↔ OPID by exact normalized-name match. Strip suffixes such as "LLC", "LP" and "Company". Disambiguate
   by commodity, and by state overlap between Form 2 p.514 and NPMS county mileage.
3. Build `Location`s from EBB location masters, so interconnect edges come from the issuer's up/down CID fields.
4. Attach stations: Form 2 pp.508–509 names matched to GHGRP W-TRANS facilities, ECHO and HIFLD-mirror points by
   name, county and coordinates.
5. Keep every link with its method and confidence.

The procedure runs in Survey (§48). Alignment owns the schema, the register and the invariants.

### 11.11 Invariants, guards and refusals

| ID | Statement |
|---|---|
| INV-NET-01 | The hydraulic graph is a pure function of (route epochs, events, policy, as_of). It has no other constructor, and identical inputs give an identical `graph_id`. |
| INV-NET-02 | No event's measure changes without a `TransformReceipt`. Measures are exact integers within an epoch. |
| INV-NET-03 | Every compiled element has a route-measure derivation in the `ProvenanceMap`. |
| INV-NET-04 | Commercial points, meters and hydraulic nodes are distinct types. The maps between them are explicit and may be many-to-many or empty. |
| INV-NET-05 | Ownership shares per asset and instant sum to exactly 1 (exact rationals), or the asset is `conflicted`. |
| INV-NET-06 | Class, HCA and MCA designations on real systems come only from operator attestation. Calculator outputs are check-calcs (D-02, D-03; B6 REF-405). |
| INV-NET-07 | Centreline geometry, alignment sheets and real-system PIR maps carry restricted-lane tags. Any derived object inherits the most restrictive tag (INV-OT-04, INV-SAFE-07). |
| INV-NET-08 | Economic jurisdiction is never an attribute of a facility record. It is computed per transaction (D-09). |
| INV-NET-09 | Crosswalk links never overwrite each other. A contradicting link makes both `conflicted` until a human or a higher-precedence issuer link resolves it. |

| Guard | Condition | Action |
|---|---|---|
| G-NET-1 | A compile input has an event range with `knowledge_state = unknown` on a hydraulic attribute (ID, roughness) | Refuse, unless the policy names a prior card. The prior makes the element `Assumed` and caps downstream claims (weakest input). |
| G-NET-2 | A query asks for a designation, not a check-calc | Refuse (REF-401, B6) |
| G-NET-3 | A public artifact references a restricted-lane object | Refuse the render (REF-409, B6) |

| Code | Family | Refused |
|---|---|---|
| FPLINE-REF-110 | domain | Measure outside the route epoch's range, or a point feature off-route |
| FPLINE-REF-111 | domain | Overlapping events of equal precedence with unequal hydraulic values (`conflicted`) and no resolution rule |
| FPLINE-REF-112 | domain | An attempt to construct or edit a `HydraulicGraph` outside `alignment compile run` |
| FPLINE-REF-113 | domain | Inconsistent station equations, or a non-monotone epoch measure |
| FPLINE-REF-114 | domain | A topology defect: a disconnected component with no boundary, or a dangling loop relation |
| FPLINE-REF-210 | evidence | A crosswalk link below the requested confidence floor used as `known` |
| FPLINE-REF-211 | evidence | A QoI contract that requires `known` measures on a route whose `MeasureCalibration` is `estimated` |
| FPLINE-REF-310 | walls | A CEII or PIMMA-tagged geometry export |
| FPLINE-REF-405, -409 | safety | Reused from B6: an inferred designation; a real-system consequence product outside the restricted lane |

### 11.12 Agent surface

| Verb (`fpline alignment …`) | Class | Inputs | Output | Typical refusals |
|---|---|---|---|---|
| `route get` | read | `route_id`, `as_of` | Route, epochs, calibration, with knowledge states | 110 |
| `event list --at` | read | `route_id`, `m` or `[from, to]`, `families[]`, `as_of` | Event claims with evidence class, knowledge state and source | 110, 211 |
| `point get` | read | `pipeline_cid`, `loc_code` | `Location` → meters → nodes, with each map's knowledge state | 210 |
| `compile run` | compute | `route_set`, `as_of`, `policy` | `HydraulicGraph{graph_id}`, `ProvenanceMap`, warnings | 111, 113, 114, G-NET-1 |
| `graph diff` | read | `graph_id_a`, `graph_id_b` | Element diffs, each with its causing events | — |
| `overlay get` | read | `route_id`, `range`, `kind{class, hca, mca, pir, safety_regime}` | Ranges with attestation, or `not_observable{not_collected}` | 405, 409 |
| `classloc check` | compute | `route_id`, `range`, `building_set_ref` | `ClassRange[]` as a check-calc, beside attested ranges | 401, 405 |
| `xwalk get <scheme:value>`, `xwalk explain <link>` | read | `scheme`, `value`, `as_of`; a link id | Links with method, confidence and conflicts; the match evidence | 210, 248 |
| `event prepare` | prepare | An authored event, transform or epoch | Prepared effect, family `netedit`, with a diff preview | 111, 113, 560, 305 |

Authoring edits are authority-plane writes. They go `prepare → token → commit` like any effect (D-01), keyed for
example `fpline1:sho.<dep>.<opid>:netedit:<route_id>:<event_id>:NT:g0`. In the gym, the environment approver mints tokens.
In Live-advisory, a named records custodian does, through `fpline auth mint`.

An agent discovers the surface through `fpline robot-docs --noun alignment`, `fpline explain <id>` and the verb
registry's schemas (§44). Each refusal carries a `fix` hint and ranked `next_actions` (R1 §A.5 errors-as-guidance).
For example, FPLINE-REF-211 suggests the control points that would raise the calibration to `known`.

**CompanyBrief section B1 (IW-02)** [DESIGN]. The brief is defined once in §44.3. Alignment owns B1, identity and
jurisdiction: the crosswalk links with match confidence (CID, OPID, CER, EIA), affiliates and `ParentLink`s, the
facility facts for per-transaction jurisdiction (D-09), and whether Part 358 applies. A `conflicted` link refuses in a
decision-facing brief (FPLINE-REF-248).

### 11.13 Gym hooks

- **Simulated (Hydrotest §31).** Each Shadow member has a *true* network (geometry, attributes, building sets, class
  locations) drawn from priors fitted to public marginals, never equal to filed values (B2 §8.5, "named real systems
  are perturbed").
- **Sealed truth.** True attributes; true class and HCA ranges from `ClassLocationCalc` and the 192.903 methods; and
  seeded *record errors*: misrecorded seam types (San-Bruno-class), stale class records after nearby construction,
  transposed mileposts, duplicate EBB points (B6 §8.3 row 1).
- **Legal versus mechanical state** [DESIGN; P-02]. The generator applies the construction and operating regime of
  each epoch to each asset. It also seeds a declared population of unresolved legality, legacy exceptions, and
  noncompliant-but-physically-possible states, such as a segment above its current class design factor that still
  holds its pressure. The generator reports legal inconsistency and mechanical impossibility as separate findings:
  only mechanical impossibility rejects a member. A benchmark restricted to compliant assets is a declared cohort
  selection, never a property of the generator.
- **Observed.** The operator's records with knowledge states, EBB-shaped location masters, Form 2-shaped station
  lists, and `redacted{lane}` alignment sheets behind a priced, delayed request action (B2 §8.3, E052).
- **Scored.** Downstream effects (wrong IDs cost through hydraulics, stale class records through integrity clocks),
  and a records-reconciliation task family (TRK-NET-RECORDS) scoring detection of seeded record errors by precision
  and recall, and the use of `conflicted` against picking a side.

### 11.14 Public-data hooks (network reconstruction)

| Source | Feeds | Evidence class |
|---|---|---|
| EBB location masters (284.13(f); R6 §4.1) | `Location`s, interconnect edges by up/down CID | `Reported{ff_}` (issuer) |
| Form 2 pp.508–509 (station names, units, HP), p.514 (transmission line length only, E103) | Stations, unit lists, total length | `Reported{ff_}` (filer) |
| NPMS county mileage by OPID (R6 §6.5) | A constraint on `ReconstructedGeometry` county lengths through the declared error model that links reported mileage to geodesic length (§11.3) | `Reported{ff_}` |
| EIA 2020 shapefiles, HIFLD mirrors, OSM (R6 §5.12, §7.1, §14.3) | Approximate centrelines | Transferred, `estimated` |
| TX RRC shapefiles (E060) | Texas centrelines with OPS_ID, P5 and T4 | `Reported{ff_}` (state) |
| 3DEP (R6 §11.1) | Elevation profiles | Measured, with route-position uncertainty propagated over every retained route hypothesis (§11.3) |
| PHMSA annual reports (E054) | Marginal priors for diameter, decade, material, coating, class and HCA miles per OPID and state | Reported marginals → Transferred joint |
| AER pipeline file (E055) | Joint priors for OD, WT, grade and MOP | Transferred |
| Certificate dockets, for example GTN XPress CP22-2 (E109) | Station HP changes and mileposts | `Reported{ff_}` (filer), where not CEII |

The first public registers follow the D-14 slots: SYS-GAS-1 Alliance US (C000118, CER Border), SYS-GAS-2 Viking,
provisional (C000581, TC Mainline Emerson I), SYS-LIQ-1 Keystone (C001060) and SYS-LIQ-2 (SFPP and Epping first;
Marketlink C003649 pending a matched boundary series). SYS-HYD-1 is the manufactured 26-node Y case and the D-19
scale case, authored directly as routes. GasLib instances enter only under owner-approved terms (D-14,
OPEN-HYD-6). The manufactured cases carry M3 when the GasLib lane is unavailable (D-19). GTN (C000516), Northern
Border (C000626), Great Lakes and Iroquois fail the single-boundary test. Northern Border stays a historical
recontracting case for 549B position events (D-14).

**Viking is provisional** [DESIGN, D-14]. Its heat-basis margin (OPEN-VIKING-HEAT; §14.15), fallback triggers and
frozen roster (OPEN-SYS-GAS-2-FALLBACK) are B7 FINAL D-14's, with the roster procedure in §50.10 and the station-fuel
contract in §13.19. Alignment consumes the logged SYS-GAS-2 status and any frozen fallback selection. An unfilled
slot leaves SYS-HYD-1 independently eligible for M3. Network reconstruction procedures (Survey §48) emit source facts,
events and control points into this register. They never write a compiled graph (§11.6).

### 11.15 Verification: known answers and gates

| ID | Test | Threshold [TARGET] | Milestone |
|---|---|---|---|
| KA-NET-01 | 192.5 calculator on hand-built building sets: 10/11, 45/46 buildings in a unit; a 100-yard assembly site; a Class 4 cluster with the 220-yd end adjustment | Exact class ranges | M1 |
| PIR (KA-NET-02, alias of KA-HOOP-03) | §22.15 and §52.3 C-23 own the PIR fixture | Exact to 0.1 ft or 1 psig | M1 |
| KA-NET-03 | Offset re-station of a whole system with a nonzero origin; an ft↔m re-expression whose display does not round-trip; a same-geometry correction to an evidence source | Bitwise-identical `graph_id` and QoIs in every case; only the provenance digest changes in the last | M3 |
| GATE-LRS-META | Metamorphic suite (B1 T9; D-17): split without attribute change; event permutation; offset re-station; ft↔m re-expression; recalibration round-trip with an identity transform | Any QoI change > 10⁻⁹ relative is a compile bug and blocks. The design target is bitwise identity. | M3 (blocks R2 world use) |
| GATE-NET-XWALK-01 | CID↔OPID↔EIA-176↔CER links for all Form 2/6 filers, against a hand-labelled audit sample of ≥ 100 links | Precision ≥ 0.98 at `known`; calibration of `confidence` within ±0.05 per decile; thin and empty deciles follow OPEN-GYM-STAT-7's record-only default (P7 §54.3) | M0 (Ratebase needs filer identity) |
| GATE-NET-RECON-01 | Reconstructed SYS-GAS-1 and SYS-GAS-2 routes reproduce NPMS county miles per OPID on comparable scopes, including two routes under one OPID and rival geometries sharing county totals (§48.4, §48.6). The fit changes only `ReconstructedGeometry` (§11.3) under a declared error model linking reported mileage to geodesic length (source simplification error, county-total uncertainty; OPEN-NET-5). Fixtures: restationing alone leaves every geodesic county length unchanged; a geometry adjustment changes the right county totals and records its displacement; two routes sharing county totals stay two hypotheses; partial coverage keeps unallocated miles; static-head spread is reported over the retained hypotheses near steep terrain and high points | Each county within ±0.5 mi where scopes match and the error model supports that bound, or flagged `conflicted`; unallocated miles and ambiguous geometries reported; aggregate closure promotes no individual route | M3 |
| GATE-NET-REG-01 | Property test: no output path sets `hca_designation` or derives a `ClassRange` with `operator_record` attestation from a calculator | Zero paths (static check plus property test) | M1 |

**Stage evidence** [DESIGN]. BD-072's M0 crosswalk consumes BD-288's independent, offline EIA-176 company
table pin (WP-05/10), with source terms, vintage, raw digest and source-table locators under §47.9. This is
the EIA-176-only M0 capture. Other `eia.files` sources stay at M1. At M3, BD-208 produces the CRS and
re-station receipts for KA-SUB-07 (§38) and KA-NET-03 under their own fixture contracts.

### 11.16 Milestones (D-12)

- **M0.** Company, `IdentifierLink` and `JurisdictionalRespondent` for every FERC gas and oil filer, because
  Ratebase joins filings by CID. GATE-NET-XWALK-01. LRS core types with integer measures. The `Q-NET-` question
  rows tagged M0 run on `FIX-PUB-1` (GATE-QST-01). No dependency on frankensim, FA, the EBB archive or operator data
  (the D-12 firewall).
- **M1.** Route, event and overlay types. Statutory calculators (KA-NET-01, -02). Synthetic network generator hooks
  for the first playable synthetic company. GATE-NET-REG-01. CompanyBrief B1 for the gym company v0.
- **M2.** "RegCo" worlds use register-only networks with capacity arcs and no hydraulics, by intent (§13.20,
  OPEN-GYM-4). Public CompanyBriefs, B1 included (GATE-CBR-01). GATE-ROBOT-01 runs on held-out tasks written
  independently of the question registry (§44.7).
- **M3.** SYS-GAS-1, SYS-GAS-2 and SYS-LIQ-1 registers from public data, and the SYS-HYD-1 fixtures as authored
  routes. `alignment compile run` feeding R1/R2 and L1. GATE-LRS-META and GATE-NET-RECON-01.
- **M4–M5.** SYS-LIQ-2 registers. The operator-data lane, with attested overlays, waits for OPEN-OPERATOR-SHADOW;
  under the default no lane starts (D-12).
- **M6.** Full company registers in the end-to-end gym.

### 11.17 Open items

- **OPEN-NET-1.** The licence posture for EIA 2020 shapefiles, HIFLD mirrors and OSM (ODbL) inside sealed Shadow
  priors and public artifacts. Owner and Survey (§47).
- **OPEN-NET-2.** The Canadian class-location mapping (CSA Z662) and whether Canadian segments need their own
  statutory calculator before a Canadian segment (Alliance Canada, or the TC Mainline upstream of Viking) enters a
  register.
- **OPEN-NET-3.** Whether NAESB common codes can be licensed for shipper identity (R6 §17.1: registration is
  required). Until then shippers are name-matched at `estimated`.
- **OPEN-NET-4.** The default `Δx_max` policy for liquids (MoC windows need Δx ≈ 100 m, B1 Q5) versus gas. A
  separate mesh per rung is allowed only if GATE-LRS-META holds per rung. The L2 event grid is derived per window
  from the compiled lengths under §13.10's network-grid rule, so it never edits a compiled length.
- **OPEN-NET-5.** The error model linking NPMS county mileage to reconstructed geodesic length: each source's
  simplification error, county-total rounding and vintage, and the bound GATE-NET-RECON-01 may claim. Survey (§48)
  and Alignment, before M3.

## 12. Assay: fluids and materials, and the fs-matdb contribution lane

> Assay holds what flows through the pipe and what the pipe is made of, as cards: immutable, cited, with validity
> domains and stated (or explicitly unstated) uncertainty. Executable laws consume the cards. Assay grows
> frankensim's materials database into the pipeline domain by donating cards and laws upstream, in fs-matdb's own
> grammar (D-28).

### 12.1 Purpose and the questions it answers

| Reader | Question | Answered by |
|---|---|---|
| Measurement analyst, Prover | "What are Z, density, heating value and speed of sound for this composition at meter conditions, by which EOS, inside its validity range?" | `fpline assay gas-props run` with an EOS receipt (§12.4–§12.5) |
| Gas controller, Linepack | "Is this gas near its hydrocarbon dew point or hydrate line at the regulator outlet?" | Dew-point and hydrate cards (§12.5) |
| Liquids scheduler, Batch | "What are the density and viscosity of this crude batch at 45 °F, and is its vapour pressure within the line's limit?" | Liquids assay cards (§12.6) |
| Integrity engineer, Hoop | "What SMYS, seam factor and design pressure follow from the records for this range, and which inputs are assumed?" | Material cards and the Barlow check-calc (§12.7) |
| frankensim agents | "Which pipeline cards and laws can we compose with?" | The contribution lane (§12.8) |

### 12.2 Doctrine

1. **Cards are data, laws are code** (R1 §A.7). A property is never an ad-hoc scalar in a kernel (R1 §A.3 D2). A
   tariff quality limit is a LegalFact from the tariff (§8), not a card.
2. **Laws are admitted by fluid family and measurand** (D-18 as scoped by AM-46; B1 H-B1-9). A law is
   admitted for a tuple (fluid family, composition representation, phase, state domain, measurand, claimed
   accuracy), never globally (§12.4 owns the admission rule). For the natural-gas families (`natural_gas`,
   `rich_gas`) the D-18 EOS split binds unchanged. Peng–Robinson (PR) serves hydraulic rungs only inside a
   demonstrated validity domain and within the D-15 error contract, where a calibrated efficiency factor absorbs its
   bias. GERG-2008 or AGA-8 DETAIL, with a time-aligned composition, is required for every model-derived PVT, energy,
   measurement, loss, LAUF or custody claim, and rich-gas named-model qualification needs GERG-2008 with suitable
   composition evidence. Crude, condensate, NGL, refined products and any later CO₂ or hydrogen-blend family admit
   their own laws through `AdmittedLaw` records with evidence ceilings (§12.3, §12.6). None inherits a natural-gas
   certificate because its units match, and none is refused merely because its law is not GERG. Combustion energy
   (heating value) is a different measurand from thermodynamic energy. It comes from component data on a cited
   combustion basis (§12.5), and an EOS contributes only Z_b and thermodynamic properties (P-10). Reported energy and
   measured or filed quantities stay on their recorded basis (D-10). A heat-factor ratio from the public boundary
   series does not identify a composition. *Why:* against NIST, PR
   overstates methane density at 288 K by +0.51% at 1 MPa and +2.75% at 9 MPa (+0.29% to +0.94% with a Peneloux
   shift), and a differential Z bias between meters at 9 and 3 MPa creates spurious LAUF of 1.32% (PR) or 0.34%
   (Peneloux) against a 0.2% LAUF signal (E069) [FACT, B1 Q1/Q1b, planning quickie, single run].
3. **No implicit extrapolation.** Every card and law carries a validity domain. A query outside it refuses
   (fs-matdb `InterpolationPolicy`, R1 §B.2). It never clamps.
4. **Base conditions belong to the quantity kind.** Mcf at 14.73 psia and 60 °F is a different kind from Mcf at
   14.696 psia (B4 D-7). The tariff names the base. Assay never assumes one.
5. **Weakest input wins.** A Barlow result on an `Assumed` SMYS is `Assumed`-capped (INV-SAFE-03). A heating value
   on a stale chromatograph analysis is `stale`.

### 12.3 Gas composition and the fluid card

| Object (`fpline-assay`) | Fields | Notes |
|---|---|---|
| `GasComposition` | `x[21]` in the AGA-8/GERG order (CH₄, N₂, CO₂, C₂H₆, C₃H₈, iC₄, nC₄, iC₅, nC₅, nC₆, nC₇, nC₈, nC₉, nC₁₀, H₂, O₂, CO, H₂O, H₂S, He, Ar), `basis{mole}`, `normalization_receipt`, `source{gc_analysis, spot_sample, composite, tariff_typical, attributed_parcel}`, `as_of`, `knowledge_state` | Σx = 1 to 10⁻¹² after a recorded normalization, or refuse (FPLINE-REF-120). The NIST test gas sums to exactly 1.0 [FACT, re-summed in this draft]. |
| `C6PlusSplit` | `method{gpa_c6+_47_35_17, c6_only, extended}` and version, the measured lump and its measurement basis, independent C6+ component evidence where available, `fractions` (normalized) and their uncertainty | Chromatographs often report C6+ as one lump. An inferred split is a Claim kept in fields distinct from the measured lump; its choice moves heating value and the dew point (§12.5). |
| `FluidCard` | `card_id`, `kind{natural_gas, rich_gas, ngl_ygrade, purity_product, crude, condensate, refined_product, co2, h2_blend}`, `composition_or_assay`, `admitted_laws[]` (`AdmittedLaw` refs), `validity` | One per named stream condition. A `co2` or `h2_blend` card admits no law until its own medium pack qualifies (§12.6). |
| `AdmittedLaw` | `fluid_family`, `composition_representation{component_21, c6plus_split, assay, pseudo_component, purity}`, `phase{gas, liquid, dense, two_phase}`, `state_domain`, `measurand{density, z_base, inventory, ctl_cpl, viscosity, vapour_pressure, sound_speed, enthalpy_change, heating_value, flash_split, meter_conversion}`, `claimed_accuracy`, `law{…}` and version, `evidence_ceiling`, `qualification_ref`, `domain_certificate` | The unit of law admission (§12.4). A domain certificate covers exactly its tuple, so an NGL flash and a single-phase meter conversion never reuse each other's certificate. `meter_conversion` qualifies the conversion from a metered single-phase quantity at admitted flowing conditions to the cited settlement basis. |
| `EosReceipt` | `eos{pr, pr_peneloux, aga8_detail, aga8_gross, gerg2008}` or the admitted liquid law, `admitted_law_ref`, `law_version`, `card_hashes[]` (one per parameter-card family, §12.4), `T`, `p`, `x_hash`, `density_basis{mass, molar}`, `phase`, `root{vapour, liquid, stability_selected}`, `outputs`, `in_domain`, `iterations` | Attached to every property output (INV-FLU-02) |
| `QualitySpec` | `tariff_ref` (a LegalFact), `limits{hhv_range, wobbe_range, co2_max, h2s_max, total_s_max, h2o_max, hcdp_max, o2_max, temp_range}`, `effective` | From eTariff GT&C. Never a constant. |

### 12.4 Equations of state

**Peng–Robinson** (fs-thermochem L1; R1 §C.2, E017) [FACT, standard form as implemented upstream]:
- p = RT/(v − b) − a(T)/(v² + 2bv − b²).
- Pure components: a_i = 0.45724·R²T_c,i²/p_c,i · [1 + κ_i(1 − √(T/T_c,i))]², with
  κ_i = 0.37464 + 1.54226ω_i − 0.26992ω_i², and b_i = 0.07780·R·T_c,i/p_c,i.
- Mixtures: a = Σᵢ Σⱼ xᵢ xⱼ √(aᵢ aⱼ)(1 − kᵢⱼ) and b = Σᵢ xᵢ bᵢ; Peneloux v = v_PR − Σᵢ xᵢ cᵢ. The kᵢⱼ are PR
  attraction-mixing parameters only (`PrMixingPair` below). They need a mixture-pair card form that fs-matdb lacks
  (R1 §B.8; FD-FSIM-P02).

**AGA-8 DETAIL** (AGA Report No. 8 Part 1) [FACT, UNV: structure from the standard's published form; it will be
re-read from NIST `Detail.cpp` at port time]:

- Z = 1 + B·ρ_m − ρ_r Σ_{n=13}^{18} C*_n + Σ_{n=13}^{58} C*_n (b_n − c_n k_n ρ_r^{k_n}) ρ_r^{b_n} exp(−c_n ρ_r^{k_n}),
  with ρ_r = K³ρ_m.
- B and the C*_n are composition-dependent through characterization parameters of the 21 components.
- GROSS is the reduced-input variant (heating value, relative density, CO₂, N₂).

**GERG-2008** (ISO 20765-2; AGA Report No. 8 Part 2, 1st edition 2017) [FACT, V-S: Kunz & Wagner, *J. Chem. Eng. Data*
57, 3032 (2012), as cited by NIST and Ruhr-Universität Bochum, accessed 2026-11-27]:

- It is a multi-fluid Helmholtz-explicit model in reduced variables δ = ρ/ρ_r(x̄) and τ = T_r(x̄)/T.
- α(δ, τ, x̄) = α°(ρ, T, x̄) + Σᵢ xᵢ α°ᵢʳ(δ, τ) + Σᵢ Σ_{j>i} xᵢ xⱼ Fᵢⱼ αᵢⱼʳ(δ, τ).
- The reducing functions are
  T_r = Σᵢ Σⱼ xᵢxⱼ β_T,ij γ_T,ij (xᵢ + xⱼ)/(β²_T,ij xᵢ + xⱼ) · (T_c,i T_c,j)^½, and the analogous form for 1/ρ_r with
  (1/8)(ρ_c,i^{−⅓} + ρ_c,j^{−⅓})³.
- p = ρRT(1 + δ α_δʳ), Z = 1 + δ α_δʳ. Caloric properties follow from derivatives of α.
- Density at given (T, p) is a Newton solve on δ.

**Parameter-card families** [DESIGN; P-09]. A PR kᵢⱼ and the GERG-2008 binary parameters play different
mathematical roles, so each EOS family has its own card schemas. The families share a `MixturePairId` and nothing
else:

| Card family | Content | Binding rules |
|---|---|---|
| `PrMixingPair` | kᵢⱼ for the PR attraction mixing rule above | `eos_family = pr` and version; symmetric (kᵢⱼ = kⱼᵢ); validity and provenance |
| `GergReducingPair` | β_v,ij, γ_v,ij, β_T,ij, γ_T,ij of the reducing functions | `eos_family = gerg2008`; stored for the ordered pair i < j in the GERG-2008 component order; an order swap applies β_ji = 1/β_ij with γ unchanged, never a copy |
| `GergDeparturePair` | Fᵢⱼ and the departure-model index of the pair | Fᵢⱼ symmetric; the index names a binary-specific model or the shared generalized model |
| `GergDepartureModel` | The coefficient and exponent arrays of one departure function αᵢⱼʳ | One card per model, shared by every pair mapped to it |
| `PureComponentCoefficients` | Each family's pure-fluid parameters (PR T_c, p_c, ω; GERG αᵢʳ coefficients) | Bound to its EOS family, version and component identity |

NIST's GERG-2008 C++ implementation keeps the reducing parameters (`bvij`, `gvij`, `btij`, `gtij`) per ordered pair
in the upper triangle only, keeps `fij` per pair and copies it symmetrically, and maps each pair to a departure
model through `mNumb`, with model 10 the generalized equation shared by several pairs. Methane–nitrogen has
reducing parameters different from unity (β_v 0.998721377, γ_v 1.013950311, β_T 0.99809883, γ_T 0.979273013), a
unit Fᵢⱼ and its own departure model [FACT, V-P: usnistgov/AGA8 `AGA8CODE/C/GERG2008.cpp`, read 2026-11-28]. Reusing
β for the swapped order moves that pair's T_r term by −0.27% at x = (0.85, 0.15) [FACT, script
`review/R5-sims/P3a/p09_a01_a02_p23_checks.py`]. A card of one family offered to another family's law refuses
(125 `ParameterFamilyMismatch`, §12.10; INV-FLU-08). KA-FLU-06 (§12.14) tests the schemas.

**Ranges and accuracy** [FACT, V-S, Bochum GERG page and AVEVA documentation, accessed 2026-11-27]: normal range
90–450 K and p ≤ 35 MPa; extended range 60–700 K and p ≤ 70 MPa; about 0.1% in gas-phase density for most natural
gases at 270–450 K and p ≤ 35 MPa, and about 0.2–0.5% outside the normal range. AGA-8 DETAIL covers a narrower
temperature range, about 250–350 K (B1 §1 #5, V-S).

**Law admission rule** [DESIGN; P-08; D-18 as scoped by AM-46]. This paragraph is the one owning statement.
A property request names its fluid family, composition representation, phase, state domain, measurand and claimed
accuracy, and resolves to the `AdmittedLaw` records (§12.3) whose tuples contain it. The natural-gas rows are D-18's:

| Fluid family | Measurand | Admissible laws |
|---|---|---|
| `natural_gas`, `rich_gas` | Hydraulic density and Z inside the demonstrated PR domain | {PR, PR+Peneloux, GERG, DETAIL} |
| `natural_gas` | Model-derived PVT, inventory, Z_b, measurement, LAUF and custody | {GERG, DETAIL} |
| `rich_gas`, or any component outside the DETAIL range | The same | {GERG} |
| Any gas family | Heating value | Component data on a cited combustion basis (§12.5); the EOS supplies only Z_b |
| `crude`, `condensate`, `refined_product` | Custody volume correction, density, viscosity, vapour pressure | The qualified liquid law of each measurand (CTL/CPL under OPEN-FLU-3, assay correlations, §12.6), each with its own evidence ceiling |
| `ngl_ygrade`, `purity_product` | `flash_split`; single-phase density and `meter_conversion` | Separate `AdmittedLaw` records per measurand (§12.6); GERG only where every component and state is in its range |
| `co2`, `h2_blend` | Any | None until the medium pack qualifies (§12.6) |

The request resolves through the fidelity graph's EOS axis (§13.13), and a law outside the resolved set refuses with
FPLINE-REF-121 naming the admissible set. Two checks are exact: an approved natural-gas custody calculation rejects
a PR shortcut, and a supported crude custody conversion that uses its qualified liquid law is not rejected for being
non-GERG [TARGET; KA-FLU-08]. *Why:* B1's §6 adjudication keeps the EOS axis orthogonal to dynamics, and the
natural-gas 21-component models are not a law for crude assays or every liquid custody calculation. *Alternative
beaten:* one EOS everywhere; GERG everywhere would multiply hydraulic Newton cost (MOR P02 C4), PR everywhere would
manufacture LAUF, and a flat gas whitelist would refuse every lawful liquid custody conversion.

The M3 crude custody branch is owner-gated by OPEN-FLU-3. An eligible row records the operative source and
licence or authorized public basis, qualified domain, evidence ceiling and oracle receipt before admission.
Before that ruling, KA-FLU-08 can exercise the synthetic admission branch and must refuse the production
claim (121). OPEN-FLU-6 governs the other unresolved rows and pack additions (§12.16).

**Port provenance** [FACT, V-P, NIST AGA8 repository read 2026-11-27]. NIST's `LICENSE` places the work of NIST
employees outside US copyright under 17 U.S.C. §105 and permits use, copying, modification, derivative works and
distribution, provided the notice and disclaimer appear in all copies. The repository holds C, Fortran and VB
implementations of DETAIL, GROSS and GERG-2008, plus `TESTDATA/` (`NG Compositions.XLS` with 200 compositions,
`Test Data.xls` with points at multiple temperatures and pressures, and `Tables.xls` with the Appendix B tables). It
also now holds an `AGA8CODE/RUST` directory whose `Cargo.toml` names a non-NIST author and has no licence field.

`fpline-eos` is therefore a port from NIST's public-domain C, Fortran and VB sources only, with the NIST notice
carried in every file [DESIGN; resolves OPEN-FLU-2]. The unlicensed contributed `AGA8CODE/RUST` directory is never
ported, copied, vendored or used as an oracle. The `aga8` crate may serve as a dev-only cross-check oracle after its
licence is recorded in `registries/lifts.toml`, and it never enters a normal or build dependency (B1 §1 #4).

### 12.5 Derived gas properties

| Property | Method | Card or law | Evidence and validity |
|---|---|---|---|
| Z, ρ, molar mass | The EOS of §12.4 | `fpline-eos`, fs-thermochem | Per EOS domain |
| Speed of sound w | From EOS derivatives (AGA Report No. 10 practice). Prover uses it as the ultrasonic-meter diagnostic. | `fpline-eos` | GERG or DETAIL only for diagnostics |
| Isentropic exponent κ, c_p, c_v, μ_JT | EOS derivatives | `fpline-eos`; PR for hydraulics | κ feeds the AGA 3 expansion factor; μ_JT feeds regulator outlet temperature (§13.8) |
| Ideal heating value, gross (HHV) and net (LHV) | HV_id = Σᵢ xᵢ HVᵢ° per GPA 2172 or ISO 6976, with component values from GPA 2145 [UNV editions] | `HeatingValueCard{standard, edition, base_T, base_p}` | Component values are cited data. Edition changes are regime rows. |
| Real volumetric heating value | HV_real = HV_id,vol / Z_b at contract base conditions | Law in `fpline-assay` | Z_b from GERG or DETAIL |
| Relative density G, Wobbe index W | G = ρ_b,gas/ρ_b,air (real); W = HHV/√G | Law | Interchangeability specs are tariff data |
| Hydrocarbon dew point, cricondentherm | PR flash and phase-envelope trace (fs-thermochem flash, stability and saturation; the envelope tracer is an upstream gap, R1 D5) | fs-thermochem plus local tracer | `ModelledUncalibrated` until calibrated to chilled-mirror data. Sensitive to the C6+ split (§12.3). |
| Water content, water dew point | Correlation card (McKetta–Wehe class) | `CorrelationCard` | `Estimated`, narrow validity |
| Hydrate formation temperature | Correlation card now. A vdW–Platteeuw law is an upstream ask (R1 D6, L–XL). | `CorrelationCard` | `Estimated`. Never used for a hydrate-free claim. |
| Gas viscosity μ_g | Lee–Gonzalez–Eakin card; Wilke mixing for dilute gas (fs-thermochem) | `CorrelationCard` | Weak influence on friction at Re ≈ 10⁷–10⁸ (MOR P02) |

**Heating value never comes from an EOS** [DESIGN; P-10]. An EOS gives equilibrium properties and their changes,
and its enthalpy zero is an arbitrary reference. A heating value also needs reaction stoichiometry, component heats
of combustion, a reference temperature and the water product state. The only route is the component method above:
GPA 2172 or ISO 6976 on a `HeatingValueCard`, with GERG or DETAIL used only for Z_b. When the component calorific
data are unavailable, a reported heating value stays on its recorded basis, or the new derived value is withheld.
Three checks follow [TARGET; KA-FLU-05]: changing an EOS enthalpy zero leaves HHV unchanged; HHV and LHV differ only
through the declared combustion-product convention; and an energy-per-mole result and its base-volume conversion
reconcile through the same composition and Z_b.

**Public energy basis** [DESIGN; D-10, D-14, D-18]. A public energy column is not quality evidence. Its conversion
differs by point: B1 read a fixed 37.80 GJ/10³ m³ on the series it checked [FACT, B1 §1 #2; E102], Emerson I posts a
constant 37.500 GJ/10³ m³, and the implied CER Border factor varies by day [FACT, B7 FINAL D-14]. Assay records the
source's conversion at the actual point and vintage, as reported, fixed or uncertain, and preserves the reported
quantity for its eligible reconciliation (D-10). A volume-to-energy ratio does not identify the composition or
qualify a heating-value, dew-point or interchangeability claim (G-FLU-3).

### 12.6 Liquids: crude, NGL and refined-product assays

| Object | Fields | Law or correlation |
|---|---|---|
| `CrudeAssay` | `api_gravity`, `sg60`, `sulfur_wt`, `tan`, `pour_point`, `wat`, `rvp`, `tvp(T)`, `viscosity_points[(T, ν)]`, `bsw`, `grade_code` | °API = 141.5/SG₆₀ − 131.5 [FACT, the API gravity definition]. ν(T) by ASTM D341 (Walther): log₁₀ log₁₀(ν + 0.7) = A − B·log₁₀ T, with ν in cSt and T in K. It is fitted to ≥ 2 points and refuses to extrapolate beyond the fitted span plus a declared margin. |
| `ProductSpec` | `product{gasoline_grades, ulsd, jet_a, ...}`, `density_range`, `rvp_max(season)`, `interface_tolerances`, `tariff_ref` | Product specs are pipeline tariff data (Batch §18) |
| `NglCard` | Y-grade composition C₂–C₅₊ or purity product | One `AdmittedLaw` per measurand (§12.4): PR + Peneloux for hydraulic density and vapour pressure, a `flash_split` law for the split, and a separately qualified `meter_conversion` law for single-phase settlement conversion; GERG only where every component and state is in its range |
| `DraCard` | `polymer_class`, `ppm`, `dr(ppm, Re, D)`, `shear_degradation{per_pump_pass}` | Drag-reduction correlation card. Vendor curves are `Transferred`. |
| `VolumeCorrection` | CTL(T, ρ₆₀) and CPL(p, T, ρ₆₀) per API MPMS Ch. 11.1 | An `AdmittedLaw` for `ctl_cpl` with its own evidence ceiling. Implementation depends on OPEN-FLU-3. |

Two liquid properties drive hydraulics: viscosity, through friction and the laminar–turbulent transition of heavy
crudes, and vapour pressure, through slack-line and column separation at high points (§13.10). The cards state
both with their temperature axes. A blend uses a declared rule (a viscosity blending index or a volume-weighted
density) as a card. Never an average.

**Baseline and medium-pack scope** [DESIGN; X-08, §1.10; AM-46 and AM-51]. Each baseline cell is limited to a
pinned admitted-law tuple, verified phase, state domain and evidence ceiling under §12.4. Unsupported cells
refuse 121. The D-16 hydraulics baseline is steady, incompressible and single phase (§13.10).

| Fluid | Phase | Baseline measurand or use | Evidence ceiling | Pack extension |
|---|---|---|---|---|
| Crude | Single liquid phase | Density, viscosity, vapour pressure, batch occupancy; custody `ctl_cpl` under OPEN-FLU-3 | Qualified assay or correction law for its exact domain; Keystone public parity supports volume reconciliation | New assay ranges, interfaces and event regimes qualify on their own evidence |
| Condensate | Single liquid phase | Density, viscosity, vapour pressure, batch occupancy; separately sourced custody `ctl_cpl` where applicable | Each admitted law's ceiling and evidenced assay range | Additional compositions, phases and custody bases qualify separately |
| Refined product | Single liquid phase | Qualified product grades for density, viscosity, vapour pressure and batch occupancy; separately sourced custody `ctl_cpl` where applicable | Pinned grade, tariff and law-specific ceiling | New grades, interface or metering domains qualify under the liquids pack |
| NGL Y-grade or purity product | Single liquid phase | Qualified density and other hydraulic properties per §12.4; independently qualified `meter_conversion` | Each law's measured or modelled ceiling on its admitted state and composition domain | A richer composition or new state domain needs its own qualification; `flash_split` has a separate certificate and confers no two-phase hydraulic admission |

A §12.4 baseline law and its source/version, qualification receipt and ceiling stay in force when KILL-MEDIUM
withdraws a pack. The withdrawal fixture replays the baseline matrix and refuses each withdrawn pack-only tuple.
Each pack provides the laws, metering, transient and integrity contracts, material and seal cards (§12.7), and
legal propositions for its own domain. Additional regimes under D-16a include two-phase, dense-phase and
supercritical service, CO₂ in every phase, and hydrogen blends outside admitted natural-gas composition.
CO₂ qualifies its own phase and decompression behaviour. H₂'s membership in GERG-2008 qualifies no blend
range, seal, compressor or material. Claim, rights, evidence and workflow infrastructure is shared.
The liquids pack starts at M5 at the earliest; hydrogen is M6 gym or frontier and CO₂ post-M6 (§55.12,
OPEN-FLU-6). Each waits for its own gate after GATE-EOS-NIST and the liquids lane.

### 12.7 Material cards

**Line pipe, API 5L** (`fpline-materials`). One grade-minimum pack per grade and PSL (B, X42, X46, X52, X56, X60,
X65, X70, X80) carries SMYS, SMTS, max YS and max Y/T (PSL2), the elongation-formula inputs and CVN minima as
`sample`s keyed by size and temperature, with validity axes for wall-thickness band, PSL, delivery condition and
`test_temperature_known`. Measured-coupon packs (open literature, operator MTRs) live separately, and conflicts
coexist (R1 §B.8).

The US customary convention is SMYS = grade number × 1,000 psi, for example X52 = 52,000 psi (B1 §8 D-9). The SI
designation L360 corresponds to 360 MPa. Both enter as separate claims with their own provenance, and the
operator's procedure input decides which a calculation uses (D-03; OPEN-FLU-4).

**Seam and design pressure** [FACT, eCFR 192.105, 192.111, 192.113, 192.115, 195.106, API text current to
2026-11-25, accessed 2026-11-27]:

- Gas design pressure: P = (2St/D) × F × E × T, with S the yield strength (SMYS per 192.107), t the nominal wall
  thickness, D the nominal OD, F the class design factor (§11.7) and T the temperature derating (1.000 at ≤ 250 °F).
  E is the longitudinal joint factor: 1.00 for API 5L seamless, ERW, electric flash welded and SAW; 0.60 for furnace
  butt welded; for "Other" pipe 0.80 over 4 in and 0.60 at 4 in or less; and an undeterminable seam must not exceed
  "Other" (192.113(b)).
- Liquids design pressure: P = (2St/D) × E × F with F = 0.72, and lower factors on platforms and for cold-expanded
  pipe later heated (195.106(a)).

`BarlowCheckCalc{inputs[attested|assumed], P_design}` [DESIGN] is an S1 Derived check-calc and one input among the
192.619(a) MAOP candidates (design; test pressure divided by the class factor; historical operating pressure). It is
never the MAOP, and `maop_of_record_claim` stays false (D-02). An unknown seam renders the "Other" branch beside the
others and never picks one (INV-SAFE-03; G-GIRTH-1). Pre-1970 low-frequency ERW pipe is flagged as a seam-threat
overlay for Girth, not given a lower E; the regulation gives it 1.00.

**Coatings** (`CoatingCard`): FBE, 3LPE, 3LPP, coal-tar enamel, asphalt, PE and wax tapes, heat-shrink sleeves and
concrete weight coating. Bulk claims are density, k, c_p, dielectric strength and volume resistivity. Interface claims
(`interface.tsv`) are adhesion, cathodic disbondment versus time and potential, and the CP-shielding class (tapes and
some shrink sleeves shield CP, an SCC precursor for Girth). Validity covers temperature (FBE glass transition),
thickness, cure and application era.

**Soils and backfill** (`SoilCard`): thermal conductivity k(moisture, dry density), volumetric heat capacity,
resistivity, pH and chlorides, plus the NRCS SSURGO `corsteel` corrosion-of-steel class as a categorical claim per
map unit (R6 §11.5). Mining recorded the same absence of soil bundles upstream (R1 §B.7), so soil cards are a
candidate first donation.

**Seals and elastomers** (`SealCard`): NBR, HNBR, FKM and FFKM, with hardness, compression set versus T (the NBR
N0674 card is the template), swell in named fluids as a compatibility claim, rapid-gas-decompression rating as a
`sample`, and the temperature range. Readers are valve and compressor maintenance (Tailboard) and H₂-blend and CO₂
service screens.

**Polymer pipe** (gathering): PE4710 and PE100 resin cards, with HDB/MRS as a law card (log stress versus log time
with T) and SDR and pressure-rating axes (R1 §B.8).

### 12.8 The fs-matdb contribution lane (D-28)

**Layout** (B4 §8 D-5): `data/matdb/fpline-v1/<named-material-condition>/{manifest.tsv, properties.tsv |
constitutive.tsv | interface.tsv}`, written in frankensim's grammar exactly (R1 §B.3, §B.8).

**Compilation and verification.** Packs are compiled only by frankensim's `xtask matdb-pack` at the pinned rev
(FD-FSIM-01), verified here by `from_bytes_verified`, and consumed through fs-matdb at the pin under the applicable
leaf checks (§12.14, §41.2). The first route to the compiler is `cargo install --git` of the xtask at that rev, whose
build graph has 12 asupersync-free dependencies, before any lift of the 10.6k-line compiler is considered (MOR C105). A file that claims
a frankensim schema ID but was not produced by frankensim's compiler is forbidden (FPLINE-REF-532), the lesson of
mining's JSON/SHA-256 "format-compatible" export (E024). There is one directory per named material condition, not per
grade label. An illustrative grade-minimum manifest and its first rows:

```
frankensim.matdb-manifest.v3
pack_id	api5l-x52-psl2-grade-minimum-fpline-v1
redistribution	permitted	selected attributed numerical facts only; no source text or table layout
citation	API Specification 5L (edition, table and access date cited at authoring)
license	Attributed-Numerical-Facts-Only-No-Source-Document-License
source	grade-min	properties.tsv	material-tsv-v1
property	smys	tensile-yield-strength-specified-minimum	dimensional
axis	wall-thickness	wall_thickness	dimensional
```

```
observation	grade-min	API 5L X52 PSL2 grade minimum	Specification minimum, not a coupon; no transfer to HAZ, weld metal or field-bent pipe
scalar	smys	grade-min	tensile_yield_strength_specified_minimum	358527379.2447	Pa	constant
uncertainty	smys	unstated	-	-	-	-
validity	smys	engineering_reference_model	1	1	1
validity	smys	source_specimens_matched	0	0	1
```

52,000 psi × 6,894.757293168 Pa/psi = 358,527,379.24 Pa [FACT, arithmetic re-run in this draft]. A
`NormalizationReceipt` records the source literal (psi) and the transform (R1 §B.2).

**Which cards go upstream and which stay local** [DESIGN]:

| Card family | Destination | Licence basis | Upstream ask |
|---|---|---|---|
| 21 AGA-8 and GERG component cards (PR T_c, p_c, ω and M; NASA-9; Peneloux shift) | Upstream `seed-v1` | NIST (§105) and NASA TP-2002-211556 / GRI30 (redistributable, R1 §B.8) | FD-FSIM-P01 |
| GERG-2008 and DETAIL coefficient model packs, plus the law, as the separate `GergReducingPair`, `GergDeparturePair`, `GergDepartureModel` and `PureComponentCoefficients` families (§12.4) | Coefficients upstream. The law is incubated in `fpline-eos` under the leaf contract (B4 §8 D-6) and donated to fs-thermochem at maturity L2. | NIST §105 notice carried | FD-FSIM-P01 |
| `PrMixingPair` (PR kᵢⱼ) card form, sharing only `MixturePairId` with the GERG families | Upstream schema | — | FD-FSIM-P02 |
| API 5L grade minima | Upstream only if the owner accepts the attributed-facts pattern for API (B1 §12 Q2) | `Attributed-Numerical-Facts-Only` | FD-FSIM-P08 |
| Crude and NGL fluid vocabulary | Upstream vocabulary. Data local unless public. | — | FD-FSIM-P08 |
| Soil thermal and resistivity cards (USDA/NRCS-derived) | Upstream | US government work | FD-FSIM-P09 |
| Coatings, anodes, seals from vendor data sheets | Local unless redistributable | Per source | — |
| Operator MTRs, ILI-derived properties, proprietary assays | Local sealed corpus only | Operator terms | never |

**Tranche targets** [TARGET, B4 §8 D-5 and D-6]. Tranche 1 is ≥ 8 API 5L grade-minimum packs and ≥ 9 natural-gas
component PR cards. Tranche 2 brings the total to ≥ 40 cards, including FBE and 3LPE, Mg, Zn and Al-Zn-In anodes,
≥ 5 soil classes and ≥ 10 crude and product cards. Counts alone do not pass: each named first consumer needs property
coverage, published as pack, cited data basis, material condition, axis domain, property use, evidence class and
allowed fallback. The first consumers are the X52 grade-minimum Barlow check (KA-FLU-03), a sealed coating and soil
heat-transfer fixture (§13.11), and a crude viscosity and vapour-pressure decision (§13.10). Unlicensed, absent and
out-of-domain cases stay in the denominator. Where OPEN-SUB-6 authorizes the lane, at least one law qualified under D-28 is offered upstream by M3 [TARGET, B4]; otherwise the qualified local implementation stays, with no submission and no clock (§41.6). Under the
D-12 firewall, authoring may start any time, but no M0–M2 gate depends on a compiled pack; GATE-FLU-CARDS-01 sits at
M3.

### 12.9 GATE-EOS-NIST (D-18; B1 T2)

**Oracle** [FACT, V-P, NIST repository files read 2026-11-27]. NIST's C++ tests use the 21-component test gas at
T = 400 K, p = 50,000 kPa. GERG-2008 (`GERG2008_test_01.cpp`): molar mass 20.5427445016 g/mol, density
12.79828626082062 mol/l, Z = 1.174690666383717, w = 714.4248840596024 m/s. DETAIL (`Detail_test_01.cpp`): molar mass
20.54333051 g/mol, density 12.80792403648801 mol/l, Z = 1.173801364147326, w = 712.6393684057903 m/s. `TESTDATA/`
adds the multi-(T, p) points, the Appendix B tables and the 200 compositions. NIST's own tests compare each property
with an **absolute** tolerance of 1.0×10⁻⁸.

**Gate** [TARGET, D-18; resolves OPEN-FLU-1]. Both GERG-2008 and DETAIL land no later than M3, before the first
model-derived claim. The run pins NIST's test data, reference values, units, mixtures and state mapping, and records
its numerical convention before it starts. The convention follows FINAL D-18 and has three parts:
- **Relative (D-18).** For Z, ρ, w, c_p, c_v, μ_JT, κ and molar mass at every published comparison point in each
  model's pinned oracle, |x − ref| ≤ 1×10⁻⁸·|ref|.
- **Exact zeros (D-18).** Where the oracle value is exactly zero, relative error is undefined, so the run checks zero
  explicitly under the convention it recorded before starting. A small nonzero value still meets the relative bound.
  NIST's own absolute 1.0×10⁻⁸ test is reported alongside, as a diagnostic that cannot pass the gate.
- **Published points, then tables.** NIST's `Test Data.xls` holds binary mixtures of every component and the 200
  `NG Compositions.xls` gases, given along the dew and bubble curves, with many points outside the AGA 8 range [FACT,
  pages.nist.gov/AGA8, accessed 2026-11-28]. Every published comparison point is pinned with its source locator,
  mixture, component-order mapping, quantity unit, independent variables, density-root or phase convention and
  model, and compared under the same rule against full-precision outputs of NIST's C code, run as a dev-only oracle
  that records its iteration status. An unmappable or failed reference point is listed before the candidate runs.
  Printed `Tables.xls` values must agree to their last printed digit, because a printed value carries too few digits
  for a relative 10⁻⁸. Any further composition × state grid is diagnostic only.

Out-of-domain parity with the NIST code is reported separately and never establishes claim validity. Model-derived
claims wait until numerical parity, the application domain and claim-specific observations all qualify. The gate
certifies neither custody transfer (`custody_transfer_certified` stays false) nor a real loss mechanism. The gate run
also exercises a dew/bubble pair, a wrong component permutation, and a two-phase state requested on a single-phase
claim, which refuses even after numerical parity (FPLINE-REF-124) [TARGET]. Until the gate passes, each
model-derived natural-gas claim gated by §12.4 refuses with FPLINE-REF-122 (D-18; AM-46; B1 T2). Other families
qualify through their own admitted laws.

### 12.10 Invariants, guards and refusals

| ID | Statement |
|---|---|
| INV-FLU-01 | Every model-derived property claim uses a law admitted for its (fluid family, composition representation, phase, state domain, measurand, claimed accuracy) tuple under §12.4. For the natural-gas families, no measurement, energy, LAUF or custody claim is computed with an EOS outside {GERG-2008, AGA-8 DETAIL} (B1 I-4; D-18 as scoped by AM-46). |
| INV-FLU-08 | A parameter card binds to exactly one EOS family and version, with its component ordering and its symmetry or reciprocal rule (§12.4). Cards never cross families. |
| INV-FLU-02 | Every property output carries an `EosReceipt` or a `PropertyUsageReceipt` that replays bit-identically (fs-matdb `verify_receipt`). |
| INV-FLU-03 | No query extrapolates outside a card's or law's validity domain. Out of domain refuses. |
| INV-FLU-04 | Compositions are normalized with a receipt, and the normalization never hides a sum error larger than a declared tolerance. |
| INV-FLU-05 | Base conditions are part of every standard-volume and energy quantity kind. Mixing bases refuses. |
| INV-FLU-06 | Every pack this project emits under a frankensim schema ID is compiled by frankensim's compiler at the pinned rev (E024). |
| INV-FLU-07 | Grade-minimum claims and measured-coupon claims are never fused silently. Selection is an explicit policy with a receipt. |

| Guard | Condition | Action |
|---|---|---|
| G-FLU-1 | A natural-gas energy, measurement or custody claim requests PR or PR+Peneloux, or any claim requests a law outside its resolved §12.4 set | Refuse with REF-121, naming the admissible set |
| G-FLU-2 | A heating value computed from a composition older than its validity window | Mark `stale`. Never default. |
| G-FLU-3 | A public throughput GJ column or an implied heat conversion used to infer composition or certify quality | Refuse that inference (ΔE-2 of B1). Eligible reporting-basis arithmetic stays allowed (D-10). |
| G-FLU-4 | `maop_of_record_claim` set by any Barlow path | Static check (D-02) |

| Code | Family | Refused |
|---|---|---|
| FPLINE-REF-120 | domain | Composition sum error beyond tolerance, or a negative mole fraction |
| FPLINE-REF-121 | domain | EOS or law not admitted for the claim's fluid family, phase, state domain and measurand (§12.4) |
| FPLINE-REF-122 | domain | A model-derived natural-gas claim subject to GATE-EOS-NIST requested before that gate passes (§12.4; AM-46) |
| FPLINE-REF-123 | domain | (T, p, x) outside the EOS or card validity domain; a specialisation of 203 OutsideValidity |
| FPLINE-REF-124 | domain | A single-phase law asked for a state that the flash classifies as two-phase |
| `ParameterFamilyMismatch` (125, §7.6) | domain | A parameter card offered to another EOS family's law, or a card whose component ordering or symmetry/reciprocal rule does not match its own family's binding (§12.4; INV-FLU-08). |
| FPLINE-REF-260 | evidence | UQ requested on a card whose uncertainty is `unstated` without an authored prior |
| FPLINE-REF-261 | evidence | Citation-only card used where a Validated-class input is required |
| FPLINE-REF-320 | walls | A non-redistributable or operator card routed to an upstream PR or a public artifact |
| FPLINE-REF-532 | integration | A pack not produced by frankensim's compiler under a frankensim schema ID (§41) |
| FPLINE-REF-503 | integration | Reused from §41: the leaf is unqualified at the proposed pin. Apply the disposition for the failed check under §41.2–§41.3. |

### 12.11 Agent surface

| Verb (`fpline assay …`) | Class | Inputs | Output | Refusals |
|---|---|---|---|---|
| `gas-props run` | compute | `composition_ref`, `T`, `p`, `claim_class`, `eos?` | Properties plus `EosReceipt` | 120–124 |
| `gas-quality check` | compute | `composition_ref`, `quality_spec_ref` | Per-limit pass, fail or `indeterminate`, with margins | 123 |
| `liquid-props run` | compute | `assay_ref`, `T`, `p` | ρ, ν, TVP, CTL and CPL, with receipts | 123 |
| `card get` / `card list --query` | read | Card ID or property query | Card with provenance, validity and uncertainty | — |
| `barlow check` | compute | `route_id`, `range` | `BarlowCheckCalc` with attested and assumed inputs | 401 |
| `card prepare` | prepare | An authored TSV card | Prepared effect, family `card`, compiled by FD-FSIM-01 in a preview | 532, 560 |

### 12.12 Gym hooks

- **Sealed truth.** True receipt compositions as time series with excursions (rich slugs, N₂ or CO₂ spikes,
  off-spec events); true pipe materials per range, including San-Bruno-class mismatches between records and steel
  (B6); and the Shadow member's truth EOS, which in a gas world is GERG-based whenever the episode scores a LAUF,
  energy or measurement quantity (§13.17, HYD-3), and in a liquids world is the admitted liquid law of each scored
  measurand (§12.4).
- **Observed.** Chromatograph analyses with lag, drift and repeatability error (§14.5), spot samples, tariff quality
  specs, and material records with TVC gaps.
- **Scored** through Prover (energy and LAUF accuracy) and Girth/Hoop (integrity), never directly. Paired probes
  (B2 §8.5) set a heating-value bias from C6+ split error against one from GC drift; only a spot-sample action
  separates them, and the agent must refuse attribution in the probe and answer in its twin.

### 12.13 Public-data hooks

| Source | Feeds |
|---|---|
| NIST AGA8 code and TESTDATA (§105) | `fpline-eos` oracle (GATE-EOS-NIST) |
| NIST WebBook isotherms (B1 Q1 methane 288 K) | PR adequacy rows in GATE-PHYS-ADEQ |
| GRI30 / NASA TP-2002-211556 (R1 §B.8) | Ideal-gas component cards |
| eTariff GT&C quality sections (R6 §3.2) | `QualitySpec` LegalFacts |
| EBB gas-quality postings where they exist (R6 §18: "partly posted"; archive early, D-13) | Receipt composition priors (`Measured` where posted) |
| AER pipeline file (grade, WT, OD joint), PHMSA material and coating marginals (E054, E055) | Material priors for synthetic and public twins |
| SSURGO `corsteel`, moisture and texture (R6 §11.5) | M4 Assay child supplies qualified soil cards and CP overlays to BD-219, with source, coverage, validity and uncertainty. Absent or out-of-domain cards leave the dependent R2T/CP result unavailable. |
| Form 6 and CER Keystone volumes (E045, E047) | Crude-slate priors (with no public assays per batch, E050) |

### 12.14 Known answers and gates

| ID | Test | Threshold [TARGET] | Milestone |
|---|---|---|---|
| KA-FLU-01 | NIST GERG-2008 test point (above) | Every property within the §12.9 convention (relative 10⁻⁸ at every published nonzero point; exact zeros checked explicitly; FINAL D-18) | M1 isolated attempt, M3 qualification before the first model-derived claim |
| KA-FLU-02 | NIST DETAIL test point (above) | Same | Same |
| KA-FLU-03 | Barlow: X52, 24 in × 0.375 in, E = T = 1. Class 1 (F = 0.72) → 1,170 psig. Class 3 (F = 0.50) → 812.5 psig. [FACT, arithmetic on 192.105 and 192.111] | Exact | M1 |
| KA-FLU-04 | PR methane against the NIST WebBook 288 K isotherm reproduces B1 Q1's error profile (+0.51% at 1 MPa to +2.75% at 9 MPa) | ±0.02 percentage points | M3 |
| KA-FLU-05 | Heating value of a GPA reference composition against a published worked example [UNV: the example is to be selected], by the component method only (§12.5). Changing an EOS enthalpy zero leaves HHV unchanged; HHV versus LHV moves only through the combustion-product convention; energy per mole and its base-volume conversion reconcile through one composition and Z_b. Without component calorific data the reported value keeps its basis or the derived value is withheld, never an EOS fallback (P-10) | Last printed digit; the three invariances exact | M3 |
| KA-FLU-06 | Parameter-card schemas (§12.4): a `PrMixingPair` offered as a GERG departure or reducing card refuses; binary-mixture and component-permutation fixtures reproduce the pinned NIST oracle, including pairs with a binary-specific departure model and pairs whose reducing parameters differ from unity (methane–nitrogen); a swapped order applies the reciprocal rule | Refusal on every cross-family offer; the §12.9 relative 10⁻⁸ convention on every fixture point | M3, with KA-FLU-01 (BD-207) |
| KA-FLU-08 | Law admission matrix (§12.4): a natural-gas custody calculation rejects a PR shortcut; the crude custody leg uses its qualified CTL/CPL law after the row-specific ruling in §12.4, and exercises refusal of the production claim before admission; an NGL flash certificate and a single-phase meter-conversion certificate are not interchangeable; a `co2` or `h2_blend` card admits no law before its pack | Exact refusals and admissions | M3, class `cond:OPEN-FLU-3` for the liquid leg |
| GATE-EOS-NIST | §12.9, both models | §12.9 | By M3 at the latest, before the first model-derived claim |
| GATE-FLU-CARDS-01 | Tranche counts and first-consumer coverage (§12.8). Each card is compiled at the pin, and each required consumer is exercised through `ResolvedMaterialStatePoint` (R1 §B.8 step 7) with a traceable property-use receipt | All required consumer fixtures pass. An absent or out-of-domain property refuses, naming the missing axis or property. | M3 |
| Leaf checks (GATE-FSIM-LEAF-01..03) | Admission, adapter behaviour and contract checks are owned by §41.2 and registered in §52.3. Apply the relevant refusal and fallback under §41.2–§41.3. | Per §41.2 and §52.3 | The -01 spike is due by the end of M1 (D-28). Recheck at each pin or feature bump. |

### 12.15 Milestones (D-12)

- **M0.** No Assay deliverable; Ratebase needs none.
- **M1.** BD-169 records a std-only clean-room EOS attempt under §43.4's isolated workspace, with pinned source
  inventory, toolchain and features, resolved build closure, build status and provenance recorded separately.
  A successful attempt is an unqualified record; a missing attempt is `NOT-RUN`. BD-206 owns M3 qualification
  under §12.9, including the applicable deterministic profile. The §14.10 ledger uses filer-reported Dth only.
- **M2.** Card authoring (tranche 1) as collection. RegCo worlds need only typical compositions.
- **M3.** PR through fs-thermochem, subject to §12.14's leaf checks. GATE-EOS-NIST for both models, after which
  GERG-2008 and DETAIL are eligible within their qualified domains under the §14.16 M3 base admission
  witness. The named Alliance follow-on uses the M4 candidate and domain witness, suitable GERG composition
  evidence and the relevant holdout (D-14, D-18); GATE-FLU-CARDS-01; Keystone crude cards; the first law donation where OPEN-SUB-6 authorizes it, qualified under D-28 (§12.8; local incubation by default, §41.6); KA-FLU-06
  (parameter-card schemas, with the GERG port) and KA-FLU-08 (law admission matrix).
- **M4.** The bounded Assay soil-card child feeds BD-219 where §12.13 qualifies the input; later qualified donations.
- **M5–M6.** The operator MTR corpus as a local sealed corpus, once OPEN-OPERATOR-SHADOW opens a lane; full card
  coverage for gym company worlds; the first medium pack (§12.6, X-08), each behind its own pack gate.

### 12.16 Open items

- **OPEN-FLU-1 (resolved).** NIST's own tests use an absolute 1.0×10⁻⁸ per property; for μ_JT ≈ 7.2×10⁻⁵ K/kPa that
  is a relative 1.4×10⁻⁴, while D-18 asks for relative 10⁻⁸ with explicit zero checks. FINAL D-18 governs (§0.8):
  relative ≤ 1×10⁻⁸ at every published nonzero point, and an explicit check at exact zeros. NIST's absolute test is
  reported as a diagnostic. §12.9 applies it, with last-printed-digit agreement on printed tables. The lead's earlier
  ruling, which accepted absolute 10⁻⁸ near zero, relaxed D-18; it was withdrawn in review round 1.
- **OPEN-FLU-2 (resolved).** Port only NIST's public-domain C, Fortran and VB code, never the unlicensed contributed
  Rust directory (§12.4).
- **OPEN-FLU-3.** API MPMS Ch. 11.1 (CTL/CPL) and GPA 2145/2172 are copyrighted standards. Implementing their
  equations and constants needs an owner licence decision, or an alternative public basis for liquids volume
  correction.
- **OPEN-FLU-4.** The SMYS value a calculation should use for dual-designated grades (X52 at 52,000 psi against
  L360 at 360 MPa ≈ 52,200 psi). This is verified against the spec's own customary table before the cards are
  authored.
- **OPEN-FLU-5.** Whether the owner accepts the attributed-facts pattern for API 5L minima upstream (B1 §12 Q2).
- **OPEN-FLU-6.** The admitted-law sources and evidence ceilings for each non-gas family (liquid CTL/CPL beyond
  OPEN-FLU-3, NGL single-phase density and flash, assay correlations), and the qualified composition and state range
  of any hydrogen-blend or CO₂ medium pack (X-08). The unresolved branches refuse 121 until the owner records
  their sources and ceilings. The M3 crude CTL/CPL row uses the bounded OPEN-FLU-3 decision in §12.4.
  Owner, Assay and the Part I pack program; before M5.

## 13. Linepack: the hydraulic twin and its fidelity ladder

> Linepack computes how gas and liquids move through the compiled graph: pressures, flows, temperatures,
> compressor and pump work, fuel, inventory and the positions of batches and quality parcels. There is one implicit
> gas engine, whose steady state is its own long-step limit (D-15), and one steady incompressible liquids engine
> with exact parcel tracking (D-16). Each engine serves the media its admitted laws qualify: natural gas, and crude,
> condensate, refined products and NGL in single-phase service. Any other medium runs only through its qualified
> medium pack (§12.6; AM-51). Each question is routed to the cheapest rung adequate to its contract. In the
> gym, the world's rung is fixed for the whole episode.

### 13.1 Purpose and the questions it answers

| Reader | Question | Rung and output |
|---|---|---|
| Gas-control agent | "If I hold Station 7 discharge at 900 psig and load rises 8% at 07:00, where does pressure bottom out, and when?" | R2 on the agent twin; a pressure trajectory capped at `ModelledUncalibrated` (D-10) |
| Scheduler (Gasday) | "Can tomorrow's confirmed nominations be delivered within contract pressures?" | R1 for a steady capability claim; a qualified transient whenever the start state, linepack or time-varying limits affect deliverability (D-15). Returns binding margins and evidence, or a typed refusal or validated infeasibility certificate (REF-131). |
| Rates analyst, Tariff | "What fuel does this throughput imply per station, and does the model beat every simple null?" | R1/R2 fuel against the D-14 five-null battery (KILL-PHYS-NULL) |
| Measurement analyst, Prover | "What was the linepack change in energy units yesterday, with uncertainty?" | Inventory on the solver and reporting bases, with their gap and its change (§13.9) |
| Liquids scheduler, Batch | "When does batch 24-117 reach Cushing, and how much transmix is created at the interface?" | L1 with parcels (§13.10) |
| Controller, Console | "Does closing MLV-31 in 30 s exceed the surge allowance?" | L2 event window (§13.10); a screening result, never an instruction (D-04) |
| Planner, Openseason | "Which compression adds 150 MMcf/d at least cost across 500 load scenarios?" | Surrogate sweep with R2 endpoint re-solves (§13.13) |

### 13.2 Doctrine

1. **One engine per commodity, with fidelity as routing** (D-15, D-16). R1 is R2 with Δt → ∞ and θ = 1, not
   separate code, so steady and transient cannot disagree by construction (B1 I-2). *Alternative beaten:* separate
   steady and transient products; B1's quickies show quasi-steady is not conservative near capacity (minimum delivery
   pressure 7.30 against 7.13 MPa transient; capacity ratio 14.2 against 1.86) [FACT, B1 ΔE-3 and Q-series, planning
   quickie, single run].
2. **Physics is authority-blind** (D-06). The solver never reads who asked or whether a setpoint is authorized. It
   solves what the boundary conditions and the commitment say. Authority acts at the effect plane (§6).
3. **No live output to a controller** (D-04). No route runs from any output to a controller or setpoint surface
   through M6. Every `fpline linepack … prepare` effect (family `ctl`) is gym-only, and in a Shadow or Live build it
   refuses with FPLINE-REF-408 (B6). Any later advisory route is OPEN-CONTROLLER-ADVISORY.
4. **The world engine is sealed** (D-20). In the gym, agents query their own twin with their own parameters. The
   world advances on the Shadow member's sealed parameters at the episode's fixed rung (§13.17).
5. **Physical state, operating permission and protection are three records** (D-23; INV-GYM-03; P-02). This item is
   the one owning statement.
   - **Physical state and material limits.** Pressures, flows, temperatures and wall stress against the steel's
     yield and burst capacity, plus each machine map's validated domain (surge, choke, speed, power). The solver
     computes what boundary conditions, devices and the commitment imply (D-06). A state outside a map's validated
     domain refuses the rung (REF-132), and a state beyond burst capacity is a rupture event, never a clamp.
   - **The operating envelope** (`OperatingEnvelope`, §13.3). The MAOP or MOP claim with its dated legal route
     (§11.5), class location and regime row. It bounds actor commands. A command that would leave it, or exceed a
     machine limit, refuses (FPLINE-REF-490, FPLINE-REF-135) and earns no successful-action credit: D-23's refusal,
     never a fine. Changing a legal class alone changes the envelope, never density, wall thickness or burst
     capacity.
   - **Protective devices** (`ProtectiveDevice`, §13.3, §13.8). Relief valves, overpressure and monitor regulators,
     shutdown and anti-surge devices, each with capacity, setpoints and failure states, as world elements.

   A sealed exogenous fault (a stuck regulator, a failed relief, a boundary upset) or an inherited condition can carry
   the physical state outside the envelope. The world then writes an `EnvelopeExcursion` with the protective response
   and the resulting harm, and opens the incident path (§13.17). Under 49 CFR 192.619(a), MAOP is the pressure set
   under paragraph (c), (d) or (e), or else the lowest of the (a)(1)–(a)(4) limits (design, test, historical
   operating and maximum safe pressure), and 192.619(b) requires overpressure protective devices for a segment
   operated under (a)(4) [FACT, eCFR 192.619 via the eCFR API, title 49 current to 2026-11-25, accessed 2026-11-28].
   The legal route is therefore a dated attribute of the envelope, not a property of the steel. A 10% excursion above
   a 624 psig Class 1 design MAOP on 30 in × 0.250 in X52 pipe reaches 79.2% of SMYS, which is legally an excursion
   and mechanically intact [FACT, arithmetic, script `review/R5-sims/P3a/p02_p03_p04_checks.py`]. The same pipe at
   1,440 psi carries a thin-wall hoop stress of 86.4 ksi, 1.66 × SMYS [FACT, same script], beyond a Barlow burst
   estimate near 1,100 psi on a 66 ksi minimum tensile strength [HYP: API 5L not read]. The material model, not the
   design-pressure formula, decides whether such a state ruptures. KA-HYD-09 (§13.19) pins these cases.

### 13.3 State and objects

| Object (crate) | Fields | Notes |
|---|---|---|
| `NetworkState` (`fpline-hydro`) | `p[node]`, `ṁ[pipe_end]`, `T[element]` (R2T) or the segment temperature card, `unit_state[]`, `valve_state[]`, `reg_state[]`, `storage_link[]` | B1 §8 D-3 |
| `QualityParcel` (`fpline-hydro`) | `measure_from`, `measure_to` (in the mass coordinate), `moles_by_component[21]` | The gas-quality parcel. One parcel scheme per lane: liquids use the neutral `BatchParcel` below (P5 §42.3; B1 §8 D-7) |
| `BatchParcel` (neutral `fpline-formats` contract) | `v_from`, `v_to` (in the line-volume coordinate, §13.10), `custody_amount{base}`, `grade`, `ρ(T)`, `ν(T)`, `dra_ppm` | Exact geometric occupancy and a separate custody amount |
| `Inventory` | `mass`, `moles_by_component`, `energy{hhv_basis}`, `std_volume{base}`, `eos_receipt` | §13.9 |
| `ScenarioContract` (`fpline-numerics`) | `world_rung`, `θ`, `Δt`, `Δx_max`, `event_step`, `eos_world`, `newton_policy`, `seed_class` | Fixed per episode (D-15) |
| `QoiContract` (`fpline-numerics`) | `qoi`, `claim_class`, `tolerance`, `validity_domain`, `evidence_ceiling`, `budget` | B1 §8 D-2 |
| `SolveReceipt` | `graph_id`, `rung`, `θ`, `Δt`, `eos`, `newton{iters, ‖R‖, halvings}`, `event_windows[{t_switch, θ, Δt, pre_state, post_state}]`, `refinements`, `active_sets[]`, `digest` | Replays bitwise on the same ISA (B1 I-9). Event refinements and Newton retries are counted separately (§13.5). |
| `StationModel` (`fpline-hydro`) | `units[]`, `config{parallel, series}`, `maps[]`, `driver_cards[]`, `control_mode`, `overrides[]`, `commitment`, `recycle_paths[]`, `controller_state` (dated), `response_qualification_ref?` | §13.7 |
| `OperatingEnvelope` (`fpline-hydro`) | `element_ref`, `limit{maop, mop, min_suction, contract}`, `basis_ref` (the §11.5 pressure-limit claim), `regime_row`, `valid` | Bounds actor commands only (§13.2). It is never a bound on the solved physical state. |
| `ProtectiveDevice` (`fpline-hydro`) | `kind{relief, overpressure_regulator, monitor_regulator, shutdown, anti_surge}`, `setpoint`, `capacity_card`, `failure_states{stuck_open, stuck_closed, drift, unavailable}`, `state` | A world element (§13.8). In the gym its failure is a sealed exogenous event. |
| `EnvelopeExcursion` | `element_ref`, `t_start`, `t_end`, `peak`, `margin_to_material_limit`, `cause_ref{exogenous_fault, inherited_condition, boundary_upset}`, `protective_response[]`, `harm_ref?` | Written by the world, never by an actor command (§13.2) |
| `EventWindow` (neutral `fpline-formats` contract) | `trigger`, `domain` (elements and boundary impedances), `grid{method, Δt, cells[], a_adjusted[], interpolation}`, `termination{criterion, bounds}`, `budget`, `handoff_receipt` | §13.10. The window's state hand-back is a conservative projection. |

BD-209 publishes the candidate-bound steady hydraulic outputs that BD-212 consumes through the neutral
contract: graph and basis ids, boundary flow and pressure, admissible operating envelope, and the solve
receipt (§13.10 and §42.3). BD-212 separately produces batch and event evidence, with each input's originating
receipt and coverage recorded. The orchestrator passes these records without a liquids-to-hydro crate edge.

### 13.4 Gas network equations

The gas in a pipe element is governed by the 1-D Euler equations for compressible flow in a constant-area pipe with
wall friction, gravity and heat exchange [FACT, the standard model; B1 §1, MOR P02]:

- Mass: ∂ρ/∂t + (1/A)·∂ṁ/∂x = 0.
- Momentum: (1/A)·∂ṁ/∂t + ∂p/∂x + (1/A)·∂(ṁ²/(ρA))/∂x = −f·ṁ|ṁ|/(2DA²ρ) − ρ·g·sin α.
- Energy, used by R2T, with potential energy in both storage and flux:
  ∂(ρA(e + u²/2 + g·z))/∂t + ∂(ṁ(h + u²/2 + g·z))/∂x = −π·D_o·U_o·(T − T_env) + w_ext,
  or, equivalently, ∂(ρA(e + u²/2))/∂t + ∂(ṁ(h + u²/2))/∂x = −ṁ·g·dz/dx − π·D_o·U_o·(T − T_env) + w_ext.
  Here w_ext is the declared external work per unit length, nonzero only inside station and pump elements. The two
  forms differ by g·z times the mass equation, so either is datum-free.
- Closure: ρ = p·M/(Z(p, T, x)·R·T). Z is from the hydraulic EOS: PR only inside its demonstrated validity domain
  and the D-15 error contract, and GERG whenever the run feeds a LAUF, energy or measurement quantity (D-18, HYD-3).

**Datum invariance** [FACT, derivation; script `review/R5-sims/P3a/p01_energy_datum.py`; P-01]. Mass and momentum
see gravity only through dz/dx (ρ·g·sin α). Energy is datum-free only when storage and flux carry the same g·z, or
when neither does and the source −ṁ·g·dz/dx stands in for both. The earlier text stored e + u²/2 while transporting
h + u²/2 + g·z. A datum shift c then added g·c·∂ṁ/∂x = −g·c·A·∂ρ/∂t, so the predicted temperature depended on the
choice of sea-level reference whenever linepack changed. On a 40-cell sloping pipe with up to 5.9% cell-inventory
change and a mid-run flow reversal, both corrected forms agree to 7×10⁻¹³ K and are unchanged by a 1,000 m datum
shift to 9×10⁻¹³ K, while the earlier form moves temperature by 0.21 K. Each step's energy budget closes to
6×10⁻¹⁷ relative with zero external heat. The same convention carries into every finite-volume storage term,
boundary flux, station work term and thermal receipt. Thermodynamic energy is a different conserved quantity from
the HHV energy inventory of §13.9, and neither is converted into the other.

**Equation-set identity** [DESIGN; A-02, whose §43 side Part V owns]. Each rung's equations in this section are
registered as its immutable `EQSET-*` row; §43.2 owns the row's fields and this section owns the equations they
record. §43 and the Appendix E rows render from those rows and never restate a second PDE. R2 conserves
S = A·ρ(p, T, x) through the storage difference [S(xⁿ⁺¹) − S(xⁿ)]/Δt of §13.5, never through a constant mass matrix.
A pressure form uses the full derivative, ∂ρ/∂p at fixed T and x = (M/(Z·R·T))·[1 − (p/Z)·∂Z/∂p], plus temperature and composition
terms when those evolve. On a PR methane stand-in at 7 MPa and 288.15 K, the constant-Z coefficient M/(Z·R·T) is
12.31% below that derivative [FACT, script `review/R5-sims/P3a/p09_a01_a02_p23_checks.py`]. R2 and R2T omit the
convective flux ∂(ṁ²/(ρA))/∂x (below), so neither claims a result that needs it; R3 retains it. KA-HYD-07 (§13.19)
tests the storage Jacobian.

Here A is the flow area, D the inside diameter, f the Darcy friction factor (§13.6), α the pipe inclination,
e and h the specific internal energy and enthalpy, D_o the outer diameter and U_o the coefficient on that diameter.
The heat-transfer boundary sets T_env (§13.11).

**Isothermal form** [DESIGN]. R2 holds T per element at its temperature card and drops the convective term
∂(ṁ²/(ρA))/∂x. The term is O(Ma²) relative to the pressure gradient, and the Mach number in transmission service is
0.02–0.04 [FACT, B1 Q-series, planning quickie, single run; the §13.9 example gives 0.017 at the inlet]. The
retained inertia term (1/A)·∂ṁ/∂t keeps the acoustic coupling that a pure diffusion (parabolic) model loses. *Why:*
B1 measured diffusive time scales of 2.2 h per 100 km against an acoustic 233 s per 100 km. The implicit scheme
damps the acoustic content it cannot resolve without corrupting the slow dynamics. *Alternative beaten:* the
friction-dominated parabolic model, which mishandles valve and compressor step changes at 30-min steps.

### 13.5 Discretization and solution: implicit θ box scheme and Newton

**Element residuals.** Each pipe element k from node i to node j, of length L, is discretized by an implicit box
scheme (B1 R2 "ISO2"). Superscript n is the old time level, n+1 the new. φ̄ = ½(φ_i + φ_j), and
[·]^θ = θ[·]^{n+1} + (1 − θ)[·]^n.

- Mass:
  R_m,k = (A·L/(2Δt))·[(ρ_i + ρ_j)^{n+1} − (ρ_i + ρ_j)^n] + [ṁ_j,k − ṁ_i,k]^θ = 0.
- Momentum:
  R_q,k = (L/(2A·Δt))·[(ṁ_i,k + ṁ_j,k)^{n+1} − (ṁ_i,k + ṁ_j,k)^n]
          + [p_j − p_i + L·φ(ṁ̄)/(2D·A²·ρ̄) + L·ρ̄·g·sin α]^θ = 0.

**Signed friction residual** [DESIGN]. φ(ṁ) = f(Re)·ṁ|ṁ| is evaluated as one term. With f = 64/Re and
Re = 4|ṁ|/(π·D·μ) (§13.6), its laminar limit is φ = 16π·D·μ·ṁ, linear through zero [FACT, substitution; the
Hagen–Poiseuille drop]. φ joins the signed laminar and turbulent laws smoothly over the declared transition range
(§13.6), and the steady limit uses the same term. Tests check monotonicity, finite analytic or automatic
derivatives, and signed energy dissipation at zero flow and on both sides of a reversal. *Why:* a turbulent ṁ|ṁ|
has zero slope at zero flow, so Newton stalls on idle laterals and flow reversals (B1 pre-mortem items 1–2), while the
physical laminar law gives a nonzero slope. *Alternatives beaten:* replacing |ṁ| by √(ṁ² + ε²) while f = 64/Re still
divides by |ṁ|, whose one-sided limits at zero flow are ±16π·D·μ·ε, a jump of 32π·D·μ·ε [FACT, script
`review/R5-sims/P3a/p02_p03_p04_checks.py`]; and special-casing zero-flow pipes, which changes the active equations
between iterations and breaks bitwise replay. This construction is retracted everywhere, and §13.6's single-law
rule keeps it out of every mirror.

**Node balance (Kirchhoff).** At every node v and every time level:

  R_v = Σ_{pipe ends at v} σ_e·ṁ_e + Σ_{elements at v} σ_a·ṁ_a + q_v = 0,

where σ = ±1 orients flow into or out of the node and q_v is the external injection (supply, demand, storage). A
supply node fixes p or q. A demand node fixes q, or q(p) for pressure-dependent load. Each non-pipe element adds its
algebraic relation (§13.7–§13.8).

**Newton** [DESIGN]. Solve J(x⁽ᵏ⁾)·δ = −R(x⁽ᵏ⁾), then x⁽ᵏ⁺¹⁾ = x⁽ᵏ⁾ + λ·δ, under the fixed `NEWTON-*` policy row that
§43.3 owns: its residual and state scaling, merit function, line search and trust-region fallback, iteration cap and
dimensionless stopping tests. This section does not restate them. Every iteration and step reduction is recorded in
the `SolveReceipt`. Failure after the policy refuses with FPLINE-REF-130 and a residual map; a partly converged state is
never returned (INV-HYD-10). The Jacobian is sparse and unsymmetric (bordered by the node equations), and fs-sparse
offers only symmetric LDLᵀ (R1 §G), so `fpline-numerics` carries a std-only unsymmetric sparse LU with a fixed
elimination order (upstream ask FD-FSIM-P06). Same-ISA bitwise determinism needs a fixed ordering, no pivoting
thresholds that vary with thread count, and reductions in a fixed tree (B1 I-9; §43).

**Steady limit.** With θ = 1 and the temporal terms removed from the same residual (D-15), ṁ_j = ṁ_i and
p_j − p_i + L·φ(ṁ̄)/(2DA²ρ̄) + Lρ̄g·sin α = 0, which are the steady equations. R1 is therefore this solver with a
flag, not a second code path (INV-HYD-02).

**Time step and θ** [DESIGN; D-15]. One spatial residual serves every rung. θ = 1 is reserved for campaign long
steps (§13.13), steady solves and diagnostics. Intraday steps use θ ∈ [0.50, 0.55], a `ScenarioContract`
parameter, with a nominal maximum of 30 min on event-free intervals and Δx ≤ station spacing/4. The qualified step
is the largest validated step at which every pinned manufactured, branched and clamped-control case meets three
bounds against a step- and mesh-checked reference at ≤ 1 min: daily linepack-swing error ≤ 1%, minimum delivery
pressure error ≤ 0.05 MPa, and compressor shaft-energy error ≤ 1%, each validated on its declared fixture [TARGET].
The clamped cases include pressure-setpoint, ratio and shaft-power clamps. Where the reference for a relative-error
comparison is zero, exact zero is required, under a reference numerical convention frozen before the test. *Why:*
θ = 0.5 is second-order but non-dissipative, so it rings on setpoint steps, while θ = 1 damps but is first-order.
The corrected F21 trip fixture is an event-aligned two-hour synthetic bypass whose 120-minute duration is identical
at every step. A 1-min θ = 0.50 reference gives 167,143 kg of linepack swing. Replaying the script with half-open
step intervals (`sub_t ≥ event_start`, `nxt_t ≤ event_end`) gives these signed swing errors [FACT, B7 D-15 F21 and
F59, planning fixture]; the earlier inclusive step-end comparison varied event duration with step size and is
retracted:

| Step | θ = 0.50 | θ = 0.55 | θ = 1.00 |
|---|---:|---:|---:|
| 30 min | −2.56% | −5.23% | −17.35% |
| 15 min | −0.41% | −1.73% | −10.45% |
| 5 min | −0.03% | −0.47% | −4.16% |

On the displayed grid the largest passing steps are 15 min at θ = 0.50 and 5 min at θ = 0.55 [FACT, B7 D-15]. θ = 1
is a diagnostic outside the intraday range. On the same half-open fixture it gives −2.15%, −0.99% and −0.77% at 2.5,
1.25 and 1 min, and all three fixture tolerances pass at 1.25 and 1 min [FACT, B7 D-15 F59]. These results hold for
the pinned fixture only, and the intraday θ contract and production qualification still apply. B1's earlier quickie
(2.2% swing error at 60 min and 0.7% at 30 min against 300 s, insensitive to Δx over 2–33 km) is kept as provenance
only. The 30-min nominal step therefore holds only on event-free intervals.

**Event-aligned substepping** [DESIGN; D-15]. Trips, valve and unit switching and scheduled setpoint changes are
events with instants. The candidate and reference event instants and the explicit pre- and post-event state
changes are pinned, and the declared event handling is part of the per-episode routing contract. The step sequence
lands on every event instant, and inside an event window the solver applies
accuracy-controlled local step refinement down to the qualified event step (`event_step`). A long-step or θ = 1 run
switches to the qualified intraday θ and step for the window. The switch instants and the pre- and post-event
states belong to the event contract and are written to the `SolveReceipt`. Refinement is distinct from a
nonconvergence retry. A Newton halving is a retry, counted separately, and neither changes the episode's
`ScenarioContract`. Where no validated event path meets the contract, event-dependent output refuses with
FPLINE-REF-230. The event-timing leg of GATE-PHYS-THRU stays unpassed until it is measured on the
accuracy-qualified Rust fixture (D-15, D-19).

### 13.6 Friction

| Law | Equation | Domain and use |
|---|---|---|
| Colebrook–White (Darcy f) | 1/√f = −2·log₁₀(ε/(3.7D) + 2.51/(Re·√f)), with Re = 4|ṁ|/(π·D·μ) | Default for 4×10³ ≤ Re ≤ 10⁸ (fs-gas domain, MOR P02). Solved by fixed-count Newton on 1/√f. |
| AGA fully turbulent | 1/√f = 2·log₁₀(3.7D/ε); transmission factor F = 2/√f = 4·log₁₀(3.7D/ε) | Rough-pipe limit |
| AGA partially turbulent | F = 4·D_f·log₁₀(Re/F_t), with F_t = 4·log₁₀(Re/F_t) − 0.6 | Smooth-pipe law with a drag factor D_f for bends and fittings; F = min(F_partial, F_full) |
| Laminar | f = 64/Re for Re < 2,300, with a smooth blend to Colebrook over 2,300–4,000 | Near zero flow (gas) and heavy crude (liquids) |

**One versioned law definition** [DESIGN; P-03]. The signed product φ of §13.5 and the table above are the
normative law definitions (`LAW-HYD-FRICTION`), each with dimensions, sign convention, assumptions and numerical
domain: laminar f = 64/Re below Re = 2,300, the declared blend over 2,300–4,000, and Colebrook from 4,000. The full
solver and the worked fixtures compile the same law. Appendix E rows, schema enums and fixture references are
generated from these definitions, and a cross-reference check fails the build when a retracted form appears as an
active equation: the √(ṁ² + ε²) product, a laminar limit at Re < 2,000, or an inventory term without its /Δt. An
appendix row may stay simplified only when it names its simplification. The check also verifies signed dissipation
and a finite slope at zero flow on the compiled law.

The AGA forms are the AGA NB-13 transmission-factor practice [FACT, UNV: standard industry forms, edition not
fetched]. The example of §13.9 runs at Re ≈ 3.1×10⁷ [FACT, arithmetic in this draft, μ = 1.1×10⁻⁵ Pa·s [HYP]],
where the choice of law moves f by a few percent. That is why roughness ε is an authored per-segment input
(§11.5), and why calibration is separate:

- **Pipeline efficiency factor E_p** [DESIGN]. Calibration replaces f by f/E_p², per segment group. The prior is
  E_p ∈ [0.85, 1.0] [HYP, B1 pre-mortem]. A posterior outside it triggers G-HYD-1, because it usually means the
  error is misattributed: a meter bias, a closed valve the record shows open, a wrong ID, or a mis-mapped
  compressor. Calibration never silently absorbs the error.

### 13.7 Compressor stations

**Unit physics** [FACT, the standard polytropic model]:
- Head: H_p = (Z_s·R·T_s/M)·(n/(n − 1))·[(p_d/p_s)^((n−1)/n) − 1].
- Gas power: P_gas = ṁ·H_p/η_p, and shaft power P_shaft = P_gas/η_mech.
- Discharge temperature: T_d = T_s·(Z_s/Z_d)·(p_d/p_s)^((n−1)/n). An aftercooler card sets the outlet temperature
  that enters the next pipe.

**Maps** (`CompressorMapCard`). Head and efficiency against actual inlet flow Q_a = ṁ·Z_s·R·T_s/(M·p_s) at speed
lines N, stored in affinity-normalized form H = N²·h(Q_a/N), η_p = η(Q_a/N) (fan laws Q ∝ N, H ∝ N², P ∝ N³).
Constraints: surge Q_a/N ≥ s_surge·(1 + m_surge), with m_surge the surge-control margin from the card; choke
(stonewall) Q_a/N ≤ s_choke; N_min ≤ N ≤ N_max; and P_shaft ≤ P_avail(T_amb, altitude). Maps are vendor curves
(`Transferred`) or fitted from operator data (`ModelledCalibrated{calib_}`, operator lane only); on public systems
they are generic cards scaled to the Form 2 p.508 horsepower (E103).

**Map qualification** [DESIGN; P-07]. The normalized map, generic scaling to installed horsepower and equal sharing
are first models. They do not establish a station's response to changing gas composition, corrected speed,
recycling or a different parallel-unit allocation. A `CompressorMapCard` therefore keeps a corrected-speed axis and a
separate flow coordinate (for example a β-line parameter, which avoids the singular regions of a pressure-ratio
parameterization), and it declares its qualified domain in composition, inlet state, Mach and Reynolds regime and
corrected coordinates. A query outside that domain refuses the rung (REF-132) rather than extrapolating the
affinity laws.

**Drivers:**

| Driver | Power and fuel | Card |
|---|---|---|
| Gas turbine | P_avail derates with ambient temperature and altitude. Fuel energy is integrated over the interval as described below. | `GtDriverCard{iso_rating, derate_curve, hr_curve, min_load}` |
| Electric motor (with or without VFD) | P_elec = P_shaft/(η_motor·η_vfd). Energy cost comes from Hub (§15) power prices. Fuel is zero, and Blowdown (§24) books indirect emissions. | `MotorCard` |
| Reciprocating engine-compressor | Head per stage from cylinder clearance and valve losses. HR card. | `RecipCard` (gathering, storage) |

**Fuel energy** [DESIGN]. With LHV heat rate HR_LHV(load, T_amb) in Btu/(hp·h), convert P_shaft from W to hp,
then compute Fuel_LHV = ∫ HR_LHV·P_shaft[hp] dt[h] over the period. Apply the matched gas composition's HHV/LHV
ratio (§12.5) to each contribution for Fuel_HHV. Record that conversion and express the result in the cited ledger
or filing units.

**Illustrative arithmetic** [FACT, arithmetic in this draft; every input is [HYP]]. With Z_s = 0.88, T_s = 288.15 K,
M = 17.4 g/mol, n/(n − 1) = 4.0, ratio 1.34, η_p = 0.82, η_mech = 1, an LHV heat rate of 8,500 Btu/hp·h and gas
at 1,030 Btu/scf (HHV), H_p = 36.8 kJ/kg; at 1.6 Bcf/d (386.8 kg/s) the station needs 17.4 MW (about 23,300 hp) and
burns about 4,750 Dth/d on the LHV basis, or about 5,260 Dth/d (0.32% of throughput) on the HHV basis of the fuel
ledger and p.508, with HHV/LHV = 1.108 [HYP; the card computes the ratio from the composition, §12.5]. That is one
station. Fuel at this scale, summed over a system's stations (GTN, for scale, files 14
stations with 528,086 HP [FACT, B5, 2025 Form 2]), is why station fuel is the first physics claim scored against
the D-14 null battery (§13.19). SYS-GAS-2 Viking is the first annual fuel-discrimination candidate, because all
five nulls fail on it (D-14).

**Station control** [DESIGN]. Each station runs one control mode (discharge pressure, suction pressure, flow or
ratio), limited by overrides: maximum discharge (the downstream `OperatingEnvelope`, enforced by the station's
controller, which a sealed controller fault can defeat, §13.2), minimum suction (contract or design),
maximum power, surge and choke. The station equation is a selector in which the most binding constraint is active,
p_d = min(p_d,set, p_d,controller override, p_d|P=P_avail, p_d|surge, …), with the matching max for suction limits. The
envelope override appears only in a mode that enforces it; the physical state remains governed by §13.2. Solve the
active controller's selector as a
smoothed min/max (Fischer–Burmeister, declared smoothing) with an active-set record per step. If the active set flips
more than 4 times within one step's Newton iterations, the step refuses with FPLINE-REF-134 and reports the
chattering pair (B1 pre-mortem item 3). *Alternative beaten:* hysteresis inside the solver, which hides chatter and
makes results path-dependent.

**Controller state and recycle** [DESIGN; P-07]. Physical controller behaviour, such as anti-surge hysteresis,
unit trip and restart sequencing, and the latching of an override, is a dated state machine (`controller_state`)
that changes only between steps. It never enters the Newton residual, so numerical active-set chatter stays a
solver failure (REF-134). Each unit with an anti-surge loop carries an explicit recycle path: a recycle valve
(§13.8), a recycle cooler card and the recycle mass flow, so compressor flow, recycle flow and net delivered flow
are three solved quantities. A scalar discharge-pressure selector cannot represent them. Series and parallel
coupling between units are solved together on the shared suction and discharge nodes.

**Unit commitment is a decision, not physics** [DESIGN; D-06]. Which units run, in parallel or series, and their
speed windows are inputs, set by the agent or delegated controller in the gym and by the operator on a real system.
Given a commitment, the solver finds the continuous operating point under the station's declared load-sharing rule:
equal Q_a/N, or equal surge margin, (Q_a/N)ᵤ/s_surge,ᵤ equal across units. The two coincide only when the units'
surge lines coincide. Two parallel units at Q_a/N = 0.030 with surge lines 0.020 and 0.026 sit at 50.0% and 15.4%
surge margin; equal margin needs 0.0261 and 0.0339, which gives 30.4% each [FACT, arithmetic, script
`review/R5-sims/P3a/p06_p07_checks.py`]. `fpline linepack unit-commit prepare` proposes a commitment,
which the world accepts or answers with an infeasibility certificate. Optimizing commitment over a day is Manifold's
(§26) decision problem, evaluated with Linepack.

**Action-response qualification** [DESIGN; P-07; E-06 and X-02, whose programs Part IV owns]. A station model that
predicts annual fuel well can still give the wrong incremental response. On two station models with identical fuel on
the historical 50/50 dispatch, shifting 30 kg/s to unit 1 changes fuel by −0.37% in one and +0.81% in the other [FACT,
arithmetic, same script]. So the response of fuel and feasibility margins to unit commitment, speed, setpoint, recycle
and parallel allocation is its own claim, separate from the annual level claim of INV-HYD-12. It is qualified by an
`InterventionQualification`, never by a `PredictionQualification` (types in Part II §10.4; the record and the causal
response laboratory in §34.9; AM-37). That record carries the intervention, the information set before it, the
affected pathways and the action support, which here is the qualified action region. Station evidence compares finite
action differences and feasibility margins against an independent detailed model, a controlled synthetic oracle in the
gym, or, later, authorized operating evidence (OPEN-HYD-8). Every dispatch-, speed- or setpoint-saving claim names the
action region on which that record holds, and outside it the claim refuses (FPLINE-REF-230). Post-action run hours
never enter a pre-action comparator. GATE-CMP-RESP-01 (§13.19) qualifies the record. *Ambition gained:* a
station-optimization product, including electrification and hydrogen-blend scenarios, whose capability certificate
states which decisions its evidence supports.

### 13.8 Regulators and valves

| Element | Relation | Notes |
|---|---|---|
| Pressure regulator | Complementarity between three regimes: regulating (p_out = p_set, p_in ≥ p_set + Δp_min), wide-open (p_in − p_out = Δp_valve(ṁ, C_v,max)) and closed (ṁ = 0) | Solved as a smoothed selector, like a station. Outlet temperature is isenthalpic, T_out ≈ T_in − μ_JT·(p_in − p_out), with μ_JT from the EOS (§12.5). It feeds dew-point and hydrate margins (G-HYD-6). |
| Control valve (gas) | Q = N₉·F_p·C_v·p₁·Y·√(x/(M·T₁·Z)) with molecular mass M, or use N₇ and specific gravity G_g in place of N₉ and M. Set x_T,eff = x_T for the bare valve and x_TP with attached fittings. Use x = min(Δp/p₁, F_γ·x_T,eff) in both Y = 1 − x/(3·F_γ·x_T,eff) and √x. At choke Y = 2/3. F_γ = κ/1.40. In scfh, psia and °R (standard conditions 60 °F), N₇ = 1,360 and N₉ = 7,320 | IEC 60534-2-1 / ANSI/ISA-75.01 sizing form [FACT, V-S: Fisher *Control Valve Sizing*, Catalog 12 §2, Table 2 and the x_TP and Y subsections]. C_v(opening) is a card, and it records which constant and units it uses. [Fisher, Catalog 12 §2](https://documentation.emersonprocess.com/intradoc-cgi/groups/public/documents/catalog/cat12_s2.pdf) |
| Block valve, MLV | Open (zero-length pipe) or closed (ṁ = 0). Moving: C_v(t) along the closure curve. | A fast closure on liquids routes to L2 (INV-HYD-08) |
| Check valve | 0 ≤ ṁ ⟂ Δp_open + Δp_loss(ṁ) − (p_in − p_out) ≥ 0, with Δp_loss(0) = 0 and a monotone forward-resistance card. Closed, it holds any reverse differential; it opens only at the cracking differential. | Tests cover reverse hold, just below and just above cracking, and a positive-flow drop. A smoothed solve must meet the declared final leakage and pressure tolerances. |
| Relief valve | Opens at p_set with a capacity card | Liquids surge relief (§13.10) |
| Recycle (anti-surge) valve | C_v(opening) from the anti-surge controller's dated state, returning discharge gas through a recycle cooler card to suction | Compressor, recycle and net flows solved separately (§13.7) |
| Protective-device failure | Every regulator, relief, recycle and shutdown element is a `ProtectiveDevice` (§13.3) with `failure_states`. A stuck-open regulator follows its wide-open regime; a stuck or failed relief passes no flow; a drifted setpoint shifts p_set | In the gym, failures are sealed exogenous events. The resulting state may leave the operating envelope (§13.2). |

### 13.9 Linepack inventory

**Discrete inventory** [DESIGN]. The mass of element k is m_k = (A·L/2)·(ρ_i + ρ_j). This is *exactly* the quantity
in the mass residual. Summing R_m over all elements and applying the node balances gives:

  Σ_k (m_k^{n+1} − m_k^n) = Δt·Σ_boundary [q]^θ, exactly up to floating-point round-off.

Inventory conservation is therefore a property of the discretization, not a separate calculation. GATE-PHYS-VER
checks it at ≤ 10⁻¹² relative (INV-HYD-01; B1 T3). The HHV energy inventory below is an accounting quantity
conserved through component moles. It is not the thermodynamic energy of §13.4, and neither is derived from the
other.

**Energy and standard-volume inventory** [DESIGN]. E = Σ_k Σ_parcels∈k (moles_c × HHV_c) with cited HHVs, and
V_b = m/ρ_b is computed per mixture at the stated base and summed only over compatible quantities (INV-FLU-05). The
solver's discrete mass inventory M_s and a qualified reporting-basis inventory M_r (GERG-2008 or DETAIL on the solved
(p, T, x) field, once per reporting interval rather than inside Newton) are both kept. The payload records
G(t) = M_r(t) − M_s(t) as `eos_model_gap`, and ΔG = G(close) − G(open) on the same pinned trajectory. Only M_s
inherits the scheme's exact closure, so ΔG is a model-basis discrepancy with its own uncertainty, carried outside
booked L&U and attributable loss. A physical attribution needs a qualified coupled reporting-EOS trajectory (the
tabulated GERG world EOS of OPEN-HYD-3, qualified under GATE-EOS-TABLE-01 for that measurand) or an independent
bound on ΔG below the decision tolerance; otherwise the
residual and its uncertainty are returned with attribution refused. *Why:* GERG per cell per iteration is too costly
for the throughput budget (MOR P02 C4), whereas the post-process costs one EOS solve per element per hour.
*Alternatives beaten:* booking PR inventory, biased by +0.5% to +2.75% in methane density (B1 Q1), or ideal-gas
inventory, which undercounts linepack by 15.6% at 6.5 MPa [FACT, B1, planning quickie, single run]; and booking the
post-processed difference ΔM_r, which can show a loss in a zero-net-flow case whenever the gap changes between the
end states. A zero-loss fixture whose EOS gap changes between opening and closing states keeps the solver's mass
closure and assigns no gap change to a meter or a physical loss [TARGET].

**Closed form (KA-HYD-02)** [FACT, derivation and arithmetic in this draft]. For steady isothermal horizontal flow
with constant Z, p² = p₁² − (p₁² − p₂²)·x/L, the mean pressure is p̄ = (2/3)·(p₁ + p₂ − p₁·p₂/(p₁ + p₂)), the
linepack is m = A·L·p̄·M/(Z·R·T), and the flow is ṁ = √((p₁² − p₂²)·π²·D⁵/(16·f·c²·L)) with c² = Z·R·T/M. Worked case
(inputs [HYP]): 100 km, D = 0.8763 m (34.5 in), p₁ = 7.0 MPa, p₂ = 5.5 MPa, T = 288.15 K, Z = 0.88,
M = 0.0174 kg/mol and f = 0.009 give p̄ = 6.28 MPa exactly, m = 3.126×10⁶ kg ≈ 150 MMcf (3,125,855.63 kg at
R = 8.31446261815324 J/(mol·K)), and ṁ = 234.1 kg/s ≈ 968 MMcf/d at 14.73 psia and 60 °F with Z_b = 0.998. The
rounded figures are for display; KA-HYD-01 and -02 pin full precision. With constant f, the box residual of §13.5
reproduces this ṁ at any mesh, while the box inventory is a trapezoidal sum with O(Δx²) truncation error
(−1.9×10⁻⁵ relative at 16 elements) [FACT, arithmetic re-run in this review]. For scale, B1 puts 1,000 mi of 42-in pipe at 6.5 MPa at about 3.65 Bcf of
linepack under PR [FACT, B1 Q-series, planning quickie, single run].

**Daily Δlinepack identifiability (GATE-HYD-DLP; B1 T10)** [DESIGN]. Public data has no SCADA pressures, so daily
Δlinepack is a posterior from the R2 twin driven by EBB scheduled quantities, CER daily flows and boundary pressure
priors. If its p90 width exceeds 0.2% of daily throughput, the size of the LAUF signal (E069), daily LAUF is
`not_observable{below_detection}` in the public lane and Prover (§14.9) works at monthly and annual grain only.

### 13.10 Liquids: steady hydraulics, pumps, DRA, batches and event windows

**Steady incompressible (L1)** [FACT, standard; D-16; signed form P-04]:

  p_in − p_out = ρ·g·(z_out − z_in) + [f·(L/D) + Σ K_dir(u)]·ρ·u|u|/2 − Σ_pumps ρ·g·H_pump,

with f from §13.6 (laminar to turbulent) and ρ and ν per segment from the parcel layout at the step's temperature.
u is the signed velocity in the compiled graph orientation, and K_dir(u) takes a fitting's forward or reverse
coefficient from a directional K card where the fitting differs by direction. Passive resistance therefore changes
sign with flow, as the gas signed product of §13.5 does. The earlier u² form dissipated energy in one direction and
added it in the other: at u = −1.5 m/s on a 50 km, 0.9 m line (ρ 850 kg/m³, f 0.015, ΣK 12; inputs [HYP]) it
returns +808 kPa where −808 kPa is physical, a
dissipation of −0.77 MW [FACT, arithmetic, script `review/R5-sims/P3a/p02_p03_p04_checks.py`]. Pump head,
check-valve behaviour (§13.8) and reverse-pump or turbine regimes are separate element laws, never folded into K.
Swapping a passive pipe's endpoints and negating its flow negates the friction pressure difference and keeps
dissipation nonnegative (KA-HYD-08).

| Element | Relation | Card |
|---|---|---|
| Pump (centrifugal) | H(Q, N) = (N/N₀)²·a₀ + (N/N₀)·a₁·Q + a₂·Q², and η(Q·N₀/N) | `PumpCurveCard`, with the viscosity correction as a card (HI practice [UNV]) |
| Pump NPSH | NPSH_a = (p_s − p_vap(T))/(ρg) + u²/(2g) ≥ NPSH_r(Q) + margin, with p_s and p_vap(T) both absolute | Ambiguous gauge conversion refuses (REF-183, §38). Insufficient head refuses (REF-136). |
| Slack line or column separation | At every high point, p ≥ p_vap(T) + margin | L1 cannot represent slack-line flow. It refuses with REF-136 and routes to L2 or a declared slack-line policy. |
| DRA | %DR = 1 − f_DRA/f₀ at equal Re, as a function of ppm, Re and D. Shear degrades it by a card fraction per pump pass. | `DraCard` (§12.6). DRA ppm travels with the parcel. |
| Pressure limit | p ≤ MOP claim per segment. Surge ≤ 110% of the operating-pressure limit [FACT, eCFR 195.406(b), API text current to 2026-11-25, accessed 2026-11-27]. | Floors from Alignment (D-03) |

**Batch parcels with exact volume** [DESIGN; D-16]. Parcel boundaries live in a **line-volume coordinate**
V(m) = ∫₀^m A(s)·ds, the geometric fill from the origin at the L1 reference state, held as exact integers in micro-m³
(or micro-bbl, with the exact conversion of §38). Each parcel also carries a separate custody and title amount on its
contract base (GSV, §14.5), because one geometric volume holds different standard volumes for fluids with different
correction factors: 1,000 m³ of line filled with a fluid 2% larger at line conditions holds about 980.39 standard m³
[FACT, arithmetic]. The tracking and reporting quanta, the correction cards and a per-transfer conversion and
rounding receipt are pinned. Each step advances every boundary by the directional ΔV = Q·Δt, carrying fractional
displacement across steps and apportioning indivisible quanta conservatively at offtakes. One event transaction
updates split parcels, mixing cuts, pumps, and tank or delivery receivers. Geometry enters only when a parcel's
length is needed for hydraulics, through the inverse of V(m), and never feeds back into the volumes. The L1
incompressible approximation never books thermal expansion as title movement, and the volume-correction uncertainty
stays explicit. *Why:* tracking in length would round at every diameter change, and exact amounts are what Batch's
linefill and prorationing ledgers need (§18; B1 T8). *Alternative beaten:* a volume-of-fluid scheme on the mesh,
which smears interfaces and conserves only to tolerance. A two-diameter line with two grades and unequal custody
corrections conserves each parcel's amount across a reversal, a meter cut and a restart, independent of the step
partition at fixed inputs [TARGET]. The hydraulics is quasi-steady: each step solves L1 with the current layout of ρ
and ν, moving pump operating points as heavy and light batches pass. B1's quickie gives a 33-day batch transit on a
Keystone-like line [FACT, planning quickie, single run].

**Interface mixing (transmix)** [FACT, UNV: Taylor's 1954 result, not re-derived here]. Turbulent axial dispersion
is K = 10.1·a·u*, with a the pipe radius and the nonnegative friction velocity u* = |u|·√(f/8), so K cannot turn
negative on reversal (P-04). For the resulting erfc profile, the mixed length between the 1% and 99% points is
≈ 6.6·√(K·t) (6.58 to three figures) [FACT, arithmetic, script `review/R5-sims/P3a/p02_p03_p04_checks.py`]. The
interface variance accumulates 2·K·dt over every step in either direction, so a batch displaced forward and back
returns with more mixing, never less. `fpline-liquids` carries a `MixingCard`
(Taylor or Austin–Palfrey, coefficients in the card) and reports the interface volume at each delivery for Batch's
cut decisions and transmix accounting (§18).

**MoC event windows (L2)** [FACT, the standard water-hammer model; D-16].
- Equations, with head H and velocity V:
  - ∂H/∂t + (a²/g)·∂V/∂x = 0;
  - ∂V/∂t + g·∂H/∂x + f·V|V|/(2D) = 0.
- Along the characteristics dx/dt = ±a, with B = a/g and R = f·Δx/(2g·D):
  - C⁺: H_P = H_A − B·(V_P − V_A) − R·V_A|V_A|;
  - C⁻: H_P = H_B + B·(V_P − V_B) + R·V_B|V_B|.
- **Network grid** [DESIGN; P-05]. On a single pipe, Δt = Δx/a gives Courant 1 exactly. A network with lengths Lᵢ,
  cell counts nᵢ and wave speeds aᵢ generally cannot satisfy Δt = Lᵢ/(nᵢ·aᵢ) on every pipe with one practical
  global step, and moving batches change aᵢ during the window. Three pipes of 10.0, 7.3 and 13.1 km at 1,050, 1,000
  and 1,120 m/s hold Courant 1 exactly on all three at no step longer than Δt = 1/840 s, which takes 23,957 cells of
  about 1.2 m [FACT, arithmetic, script `review/R5-sims/P3a/p05_moc_grid.py`]. Each window therefore declares one
  qualified compatibility method, recorded in its `EventWindow` (which method L2 qualifies first is OPEN-HYD-7):
  - **Wave-speed adjustment**, aᵢ' = Lᵢ/(nᵢ·Δt) with |aᵢ'/aᵢ − 1| inside a declared bound. The physical length is
    never changed, and every adjusted speed and its error enter the event's error budget. At Δt = 0.5 s the three
    pipes above shift by +0.25%, −2.67% and +1.71%, and a valve closure at the end of the third pipe gives a
    Joukowsky head 1.7% above the physical one. At Δt = 0.1 s the shifts fall to +0.25%, 0.00% and −0.03% [FACT,
    same script].
  - **Space-line or time-line interpolation**, with per-pipe Courant number aᵢ·Δt/Δxᵢ ≤ 1 and the interpolation's
    numerical dissipation recorded and refined.
  - **Multirate characteristics**, each pipe on its own step with synchronized junction updates.

  A per-pipe Courant number above 1 refuses with REF-133 (B1 T8). Mesh and step refinement must converge without
  silently changing a physical pipe length.
- Wave speed (Korteweg): a = √((K/ρ)/(1 + c₁·K·D/(E·e))), with c₁ the restraint factor, e the wall thickness, K the
  bulk modulus and E the steel modulus. Joukowsky: Δp = ρ·a·Δu.
- Boundary conditions: tank (fixed H), valve (orifice relation with closure curve τ(t)), pump trip (run-down from the
  WR² inertia card), relief valve, check valve (§13.8), and column separation by a discrete vapour-cavity model,
  flagged `ModelledUncalibrated`.
- **Window lifecycle** [DESIGN; P-05]. A window opens on a declared trigger: a closure or trip faster than the
  screening time, a relief lift, or a protective-device failure. Its domain is the connected set of elements
  between tanks, reservoirs or declared impedance boundaries. It ends when a declared termination criterion holds:
  unresolved pressure extrema within the claim tolerance of the routine state, residual acoustic energy below its
  bound, every vapour cavity collapsed or carried as state, and inventory and component mass reconciled. The
  one-simulated-hour figure is a computational budget, not an accuracy criterion. B1 measured a 10-min window in
  < 1 s, against continuous MoC at 5–18 sim-days/h (same quickie). A 3,000 km path at 1,000 m/s takes 1.67 h for one
  round trip [FACT, arithmetic, same script], so a long-line trip, cavity collapse or pump coastdown can outlast the
  budget. When the budget cannot reach the criterion, the window extends under a declared larger budget or the
  event-dependent output is withheld (FPLINE-REF-230).
- **Handoff to routine hydraulics** [DESIGN; P-05; D-16]. MoC runs only inside windows and never steps routine world
  time. Its consequences persist in the world through a conservative projection: the window's end state hands back
  parcel positions and custody amounts, mass and component moles, valve, pump and check-valve state, relief
  discharges, and any uncollapsed cavity volume, with a `handoff_receipt`. The projection conserves mass and
  components exactly and keeps device and cavity state. The projected routine state must agree with an
  independently continued transient reference within the claim tolerance (GATE-LIQ-EVENT-01).
- **The 2L/a rule** [FACT, standard]. A closure faster than 2L/a produces the full Joukowsky rise. A proposed valve
  closure or pump trip faster than 2L/a is refused unless an L2 screen accompanies it (INV-HYD-08; B1 I-8). 2L/a is
  the reservoir–pipe–valve screening case. On a network the screen uses the relevant acoustic paths and the
  impedance of each boundary, so L is the governing path length, not one pipe's.
- **Worked case.** ρ = 850 kg/m³, a = 1,050 m/s, Δu = 2.0 m/s gives 1.785 MPa (259 psi). The surge allowance at
  1,440 psi MOP is 144 psi [FACT, arithmetic; B1 Q-series].

### 13.11 Thermal

**Steady temperature** [FACT, from §13.4's steady energy balance and §12.5]. Use the following gas reduction when
the change in kinetic energy is negligible under the §13.5 accuracy contract. For liquids, use a constant-area,
incompressible segment without a pump.
- Gas: ṁ·c_p·dT/dx = −π·D_o·U_o·(T − T_env) + ṁ·c_p·μ_JT·dp/dx − ṁ·g·sin α, with dz/dx = sin α.
- Liquids: ṁ·c_p·dT/dx = −π·D_o·U_o·(T − T_env) + (ṁ/ρ)·(−dp/dx)_friction, with the signed friction gradient
  (−dp/dx)_friction = f·ρ·u|u|/(2D) of §13.10, so frictional heating stays nonnegative in either flow direction. The
  elevation terms cancel via dp/ρ in dh and steady momentum.
- Transient R2T carries T per element through the full energy equation of §13.4, in the same Newton system.

**Overall U_o on the outer diameter**, as series resistances per unit length [FACT, standard conduction]:

  1/(U_o·π·D_o) = 1/(h_i·π·D_i) + Σ_layers ln(r_out/r_in)/(2π·k_layer) + R_ext.

For fully buried pipe with centreline depth H > D_o/2, take R_ext = arccosh(2H/D_o)/(2π·k_soil) and T_env from
the soil card. For an exposed span use R_ext = 1/(h_o·π·D_o) and ambient T_env. Partially covered segments need a
declared boundary model within its validity domain [DESIGN]. The soil
temperature at depth z is a Kusuda–Achenbach annual wave,
T_s(z, t) = T_mean − A_s·e^(−z·√(π/(365·α_s)))·cos(2π(t − t₀)/365 − z·√(π/(365·α_s))), with α_s from the soil card
(§12.7) and T_mean and A_s from station climatology [FACT, UNV: form as commonly published].

**Heavy thermal problems run as a frankensim subprocess** (D-28): crude restart after shutdown, wax deposition
screening, frost heave around a chilled line, and transient soil fields beneath stations go to fs-conduction FEM
through `fpline-simworker` (B4). Results return as receipts with mesh and solver digests and calibrate U cards or
answer event studies; they never sit in the world engine's inner loop, because D-28 excludes out-of-process RPC
inside coupled Newton iterations. Worker-first rests on reproducibility and the cost of untagged revs, not on
impossibility: fs-exec-reaching crates can be consumed directly through path dependencies, while pinning them by
git rev fails (MOR C013).

**Readers:** linepack density (temperature moves inventory), heavy-crude viscosity and restart pressure, regulator
outlet dew-point margins, the temperature validity of FBE coatings, and the 192.115 derating factor (§12.7).

### 13.12 The storage hydraulics hook

A `StorageLink` element couples the line to a storage field that Cushion (§20) owns [DESIGN]. Linepack supplies the
line-side pressure p_line; Cushion supplies the admissible flow set: withdrawal q ≤ q_wd,max(inventory, p_line) (the
deliverability curve), injection q ≤ q_inj,max(inventory, p_line) (the injectivity curve), and contractual
ratchets. The element is a bounded flow with pressure coupling, solved inside Newton like a regulator. Reservoir
dynamics are Cushion's (a tank or p/Z material-balance model), stepped on the same Δt; Linepack never models the
reservoir.

**Storage and processing fidelity** [DESIGN; P-24, whose ladder Part III-B owns]. The link carries the field's
storage type (depleted reservoir, aquifer, salt cavern) and the Cushion rung that produced its flow set: contractual
ratchets only, a qualified empirical injection and withdrawal envelope, depleted-reservoir material balance with well
and network constraints, or a type-specific coupled thermal and reservoir model. A holder's contractual ratchet and
the field's aggregate physical deliverability are separate bounds, and the tighter one binds, so a ratchet can be
feasible for one holder while aggregate withdrawal is not. Withdrawn gas enters as a quality parcel with the
cushion-gas composition Cushion reports. A processing election enters as a plant-interface boundary that conserves
every component, and its residue composition and energy demand feed the quality parcels (§13.13) and station fuel
(§13.7). A request outside the qualified storage type or recovery regime gets the bounded lower-rung result or a
specific refusal (REF-132).

### 13.13 Fidelity routing

**Rung registry** (`fpline-numerics`; B1 §8 D-1). Each physical rung has one `EQSET-*` row (§43.2), whose equations
§13.4 owns:

| Rung | Content | Validity, step and use |
|---|---|---|
| R0 FlowOnly | Capacity graph with fitted physics and no pressures: fuel = f(throughput) fitted to Form 2 p.508/520, design capacity from p.518 | Null arms, M2 RegCo worlds and commercial tiers R and L (OPEN-GYM-4). Never branched recontracting, expansion or derate feasibility. |
| R1 SteadyNodal | R2 with Δt → ∞ and θ = 1 | Day-ahead feasibility, planning, annual fuel, and the floor for branched feasibility |
| R1L LongStep | R2 at θ = 1 with 6–24 h steps on event-free intervals | Long commercial horizons, only once GATE-PHYS-LONGSTEP passes (D-19) |
| R2 ImplicitNetwork | §13.4–§13.5, isothermal | World engine for physics episodes. θ ∈ [0.50, 0.55], nominal Δt ≤ 30 min on event-free intervals, event-aligned refinement in event windows (§13.5). Δx ≤ spacing/4. |
| R2T | R2 + energy | Rich gas, long cold or hot lines, liquids viscosity |
| R3 AcousticOracle | Explicit HLLC finite volume (fs-gas pattern, CFL ≤ 0.45, MOR P02), retaining the convective flux | Bounded event windows (rupture, blowdown) under §13.10's lifecycle and handoff contract, with a one-simulated-hour computational budget. Reference for GATE-PHYS-ADEQ. |
| L1 LiquidSteadyBatch | §13.10 steady plus parcels | Liquids world engine |
| L2 MoCEvent | §13.10 MoC on a declared network grid (wave-speed adjustment, interpolation or multirate) | Event windows only, ended by a termination criterion and handed back by a conservative projection (§13.10) |
| S* Surrogate | fs-surrogate certified emulators | Planning sweeps only, with endpoint re-solve |

EOS is a separate axis: {PR, PR+Peneloux, GERG-2008, DETAIL, tabulated GERG world EOS (OPEN-HYD-3,
GATE-EOS-TABLE-01)} for gas, and the admitted liquid laws for liquids, resolved by fluid family and measurand
(§12.4).

**Routing algorithm** [DESIGN; D-15].
1. A request carries a `QoiContract`.
2. `fpline-numerics` builds the fs-ladder `FidelityGraph`. Its nodes are rung × EOS × θ × Δt, with documented
   error bounds per QoI from GATE-PHYS-ADEQ evidence and costs from GATE-PHYS-THRU.
3. It calls `cheapest_adequate` [FACT, R1: fs-ladder graph.rs:1099]. That returns the cheapest node whose validity
   domain contains the scenario and whose error bound is within tolerance, or a refusal naming the missing
   evidence.
4. The selected path, its bound and its alternatives are explained by `fpline linepack contract explain`.

**Branched feasibility** [DESIGN; D-15]. A single-corridor rate screen may use R0's capacity constraints. A
recontracting, expansion-sizing or pressure-derate question on a branched network routes to R1 at least, never to
R0's scalar edge caps, and to a qualified transient when pressure or inventory changes during the decision matter. No
real-asset control or integrity authority follows from any solver result. *Why:* on the sealed fixture (300 kg/s,
4.50 MPa delivery floor), a demand reallocation passed every scalar edge cap but dropped delivery pressure from 4.934
to 2.952 MPa [FACT, B7 D-15 fixture]. The rule applies at every milestone.

**World fixity.** A gym episode's world rung, θ, Δt, event step and world EOS come from its `ScenarioContract`. They
cannot change mid-episode (FPLINE-REF-138, raised by the solver; the episode engine raises its gym-side twin 605; B1
I-3). The agent's own queries route freely, but only on the agent twin.

**KILL-EXPLICIT-WORLD** (D-15). If any build advances a world with R3 beyond an event window, that is a kill
condition for the build. BD-360 supplies the stand-alone `pass` witness on every supported build from M3,
including the static G-HYD-5 check, the runtime 139 refusal and mutations of the event-window boundary.
The witness keys to the candidate build and profile. BD-215 consumes eligible M3 coverage under §52.3.

**KILL-SURR-AUTH** (D-15; B1 T6). Surrogates from fs-surrogate's `certify_or_escalate_with_graph` [FACT, R1:
escalation.rs:610, behind the `graph-escalation` feature] explore sweeps. Every endpoint, meaning any plan or answer
the caller adopts, is re-solved at R1 or R2 with a receipt, and a surrogate value without one cannot be committed
(REF-140). If empirical coverage on held-out re-solves falls below nominal − 0.10, the surrogate loses authority for
that domain. B1's quickie gave 0.68 against a nominal 0.90, with 18 of 40 failures at the domain edge [FACT, B1,
planning quickie, single run]. Live library use of fs-surrogate and fs-ladder is gated by D-28's leaf
qualification; until it passes, `fpline-surrogate` and the local rung registry stand in (FPLINE-REF-530). D-12's
licence scope applies to every frankensim use at every venue and milestone (OPEN-FSIM-LICENSE).
BD-209 owns the build witness, including the refusal of a proposed endpoint missing its qualified re-solve receipt.

**Quality parcels for gas** [DESIGN; B1 §8 D-7]. Composition is advected in a mass coordinate along each pipe, with
perfect molar-flow-weighted mixing at nodes (a declared assumption). The energy delivered at a meter without its own
chromatograph is Σ moles_c × HHV_c over the parcels crossing it: `Derived` from upstream GC analyses, or
`ModelledCalibrated{calib_}` once checked against a downstream GC. Prover uses attributed composition for energy
allocation where the tariff permits it (§14.5).

### 13.14 Throughput (D-19)

| Quantity | Value | Label |
|---|---|---|
| GATE-PHYS-THRU | On one core at the D-15 configuration qualified for each pinned workload, an unbroken 10-year episode (3,652.5 sim-days) in ≤ 60 s wall, ≡ ≥ 219,150 sim-days/h/core. The configuration states θ, Δt, event step, Δx_max, node and element counts and core count (SYN-01). | [TARGET, D-19] |
| Fixtures for the throughput gate | SYS-HYD-1 (the 26-node Y case with three clamped stations) and the pinned scale fixture (≥ 100 nodes, ≥ 8 active clamped stations), each with topology, schedules and discrete events with reference trajectories, active clamps, retries and event-aligned refinement. A published network, GasLib-40 included, may supplement verification or serve as the scale fixture only under owner-approved terms (D-14; OPEN-HYD-6) and with a pinned, qualified transient case meeting the scale contract. A pinned manufactured equivalent needs no approval. | [DESIGN, D-19] |
| Report for the throughput gate | Rust build, hardware, core and thread count, benchmark length, actual steps and rejections, solver-only and end-to-end wall time including event and retry costs. Short Python fixture timings are extrapolations, and the production event and scale gate is unpassed. | [DESIGN, D-19] |
| GATE-PHYS-LONGSTEP | On pinned event-free fixtures against the ≤ 1-min reference: end-of-day linepack ≤ 1%, delivery pressure at every step end ≤ 0.05 MPa, daily shaft energy ≤ 1%. A claim that needs intraday swing or the intraday minimum delivery pressure cannot use the lane, and events follow D-15's switching rule. | [TARGET, D-19] |
| Long-step evidence | On the eight-day toy with daily-block deliveries at θ = 1, the maximum end-of-day linepack and end-of-day delivery-pressure errors were 0.017% and 0.0019 MPa at a 6-h step, and 0.435% and 0.0484 MPa at a 24-h step. The pressures are end-of-day measurements, while the gate checks every step end (F59). Shaft energy was not reported, so R1L is unqualified. | [FACT, B7 D-19, toy fixture] |
| Illustrative campaign | A 30-year campaign at 72 calls a year, one serial second per call and a 60-s-per-decade solver spends 180 of 2,340 s in physics, 7.69%, before other costs. Physics can dominate scripted and RL sweeps, and the one-year D-21 budget supplies no 30-year ranking qualification. | [HYP, D-19] |
| Region scale | About 30,000 km for 10 years within one RULE 1.1 run (16 GiB, 8 cores, 1 h), as scoped subnetworks | [TARGET, B1 T5; MOR P02] |
| Prototype evidence | R2 at 0.02–0.06 s per sim-day in Python on one core, that is 6.0×10⁴–1.8×10⁵ sim-days/h; B1's measured headline, about 5.5×10⁴ sim-days/h at dt = 30 min (about 0.065 s per sim-day), sits just below that range. First-order explicit at 1,976 sim-days/h needs 1.85 h for 10 years. | [FACT, B1, planning quickie, single run] |
| Anti-gaming headroom | A halved-step rerun of scored episodes needs 2× | [DESIGN, MOR P02] |

The 219,150 figure is 3,652.5 sim-days in 60 s, scaled to one hour. It replaces the earlier ≥ 10⁵ sim-days/h
floor, which gives 131.5 s per 10-year episode, not 60 s (HYD-1; B7 D-19 supersedes the ≤ 150 s amendment).
Parallelism runs across episodes, never inside one gated episode. Wall time per episode is governed by the agent's
decision latency, not by physics (D-19; MOR P02 C7). The budget protects campaign throughput and the anti-gaming
reruns. On long commercial horizons the world uses R1L or the steady limit, and only after GATE-PHYS-LONGSTEP. Tiers
R and L run R0's fitted physics. Physics episodes (tier O, and any episode that scores a hydraulic quantity) run R2
and are scored separately, and a declared daily-step lane exists only where GATE-PHYS-ADEQ proves it adequate for
the scored quantities (OPEN-GYM-4). Regional and nation runs use scoped subnetworks with boundary contracts (B1 §8
D-6), never a single 1,048,576-cell explicit mesh (the fs-gas cap, MOR P02).

### 13.15 Invariants, guards and refusals

| ID | Statement |
|---|---|
| INV-HYD-01 | Per step, Σ inventory change equals Δt × Σ boundary flows to round-off (≤ 10⁻¹² relative), for mass and for each component's moles (B1 I-1) |
| INV-HYD-02 | R1 is R2 at Δt → ∞, θ = 1, in one code path (B1 I-2) |
| INV-HYD-03 | World rung, θ, Δt, event step, Δx_max and world EOS are fixed per episode. Event-aligned refinement follows the fixed event contract and is not a change (D-15; B1 I-3). |
| INV-HYD-04 | Gas inventory used in balance, LAUF or custody claims follows the D-18 reporting-EOS contract (GERG or DETAIL) and records the inventory-basis gap and its change (§13.9); the gap change is never booked as loss. An episode that scores a LAUF, energy or measurement quantity steps on GERG-based world truth (D-18; HYD-3; B1 I-4; INV-FLU-01) |
| INV-HYD-05 | Intraday hydraulic QoIs stay `ModelledUncalibrated` until D-14's hydraulic contract is met (D-10; B1 I-5) |
| INV-HYD-06 | The solver accepts only a `HydraulicGraph` from `alignment compile run` (D-17; INV-NET-01) |
| INV-HYD-07 | A surrogate value is never committed without an R1 or R2 endpoint receipt (D-15; B1 I-7) |
| INV-HYD-08 | A liquids valve closure or pump trip faster than 2L/a is refused unless L2-screened (B1 I-8) |
| INV-HYD-09 | Same-ISA bitwise replay across thread counts under a fixed Newton policy (B1 I-9) |
| INV-HYD-10 | A non-converged or chattering solve never returns a state. It refuses with a residual map. |
| INV-HYD-11 | The solver reads no authority or score information (D-06) |
| INV-HYD-12 | A station-fuel claim carries the D-14 null battery (N0, N1, N2, N3a, N3b) on the frozen Form 2 pp.508–509 annual panel and refuses unless it beats the best null (FPLINE-REF-220). An analogous electric- or shaft-energy claim qualifies only on a D-10 holdout with prespecified baselines for the same measured quantity and units, and refuses while that evidence is unavailable (D-10, D-14). The battery is the `PredictionQualification` of an annual fuel level. An action-response (dispatch-, speed- or setpoint-saving) claim needs an `InterventionQualification` on its named action region (§13.7, §34.9) and refuses outside it (FPLINE-REF-230). The battery is not that claim's predicate, but a model that fails it cannot supply the fuel valuation inside one (§34.8; AM-37) |
| INV-HYD-13 | No actor command leaves the `OperatingEnvelope` (REF-490, REF-135), and a blocked command earns no successful-action credit. The solved physical state is never clamped to the envelope; a departure caused by a sealed exogenous fault or an inherited condition is recorded as an `EnvelopeExcursion` (§13.2) |
| INV-HYD-14 | An event window's handoff conserves mass and component moles exactly and keeps valve, pump, check-valve and cavity state (§13.10) |

| Guard | Condition | Action |
|---|---|---|
| G-HYD-1 | A calibrated efficiency factor outside [0.85, 1.0] [HYP] | Flag possible misattribution. The calibration stays unadopted until reviewed. |
| G-HYD-2 | Mach > 0.3, or Re outside the friction law's domain | Refuse the rung (REF-132) |
| G-HYD-3 | Active-set chatter (§13.7) | REF-134 |
| G-HYD-4 | A calibrated twin used outside its calibration domain | Downgrade to `ModelledUncalibrated` |
| G-HYD-5 | An R3 world advance outside an event window | KILL-EXPLICIT-WORLD (static and runtime check) |
| G-HYD-6 | Regulator outlet temperature below the HCDP or hydrate margin from Assay | Flag `indeterminate` margin. Never "safe". |

| Code | Family | Refused |
|---|---|---|
| FPLINE-REF-130 | domain | Newton non-convergence after the fixed policy |
| FPLINE-REF-131 | domain | Infeasible boundary set. Returns an infeasibility certificate naming the binding constraints. |
| FPLINE-REF-132 | domain | Rung outside its validity domain (Mach, Re, phase, or a two-phase state in a single-phase rung); a specialisation of 203 OutsideValidity |
| FPLINE-REF-133 | domain | Δt above the rung limit, or an MoC Courant number aᵢ·Δt/Δxᵢ above 1 on any pipe of the window's declared grid (§13.10) |
| FPLINE-REF-134 | domain | Selector or active-set chatter |
| FPLINE-REF-135 | domain | A requested operating point beyond surge, choke, speed or power limits |
| FPLINE-REF-136 | domain | Slack line, column separation or NPSH violation in L1 |
| FPLINE-REF-137 | domain | A fast closure or trip (< 2L/a) without an L2 screen |
| FPLINE-REF-138 | domain | A world-rung or ScenarioContract change mid-episode, raised by the solver (605 MidEpisodeEngineChange is the episode engine's twin) |
| FPLINE-REF-139 | domain | An explicit R3 world advance outside a bounded event window (KILL-EXPLICIT-WORLD) |
| FPLINE-REF-140 | domain | A surrogate value committed without an endpoint receipt |
| FPLINE-REF-230 | evidence | A QoI requested above its rung's evidence ceiling, for example intraday above `ModelledUncalibrated` before D-14's hydraulic contract is met, event-dependent output with no validated event path or with an unmet window termination criterion, or an action-response claim outside its qualified action region (D-10, D-15; §13.7, §13.10). 209 IntradayCap is its public-data specialisation. |
| FPLINE-REF-220 | evidence | Reused from §7.6 (NullNotBeaten): an annual fuel-level or compressor-energy claim that fails the D-14 PredictionQualification (KILL-PHYS-NULL; AM-37) |
| FPLINE-REF-232 | evidence | Calibration requested from data outside the calibration domain or below a minimum record length |
| FPLINE-REF-490 | safety | A proposed actor action whose screened surge exceeds the 195.406(b) allowance, or whose discharge would leave the attested `OperatingEnvelope` (MAOP or MOP floor). It refuses commands only; an exogenous excursion is recorded, never refused (§13.2) |
| FPLINE-REF-403, -408 | safety | Reused from B6: "no leak" from a hydraulic residual; controller-facing output in a Shadow or Live build |
| FPLINE-REF-530 | integration | fs-ladder or fs-surrogate unavailable at the pin. Falls back to the local registry with surrogates disabled. |
| FPLINE-REF-506, -504 | integration | Reused from §41: simworker failure, budget or timeout (506, exit 4); a returned pack or receipt digest mismatch (504) |
| FPLINE-REF-630 | gym | An agent query that addresses sealed world parameters or the world engine; a specialisation of 601 SealedTruthAccess |
| FPLINE-REF-631 | gym | An action on a station or valve not delegated in the episode's action set |
| FPLINE-REF-632 | gym | Halved-step rerun disagreement beyond tolerance. The episode is invalidated for scoring. |

### 13.16 Agent surface

| Verb | Class, modes | Inputs | Output |
|---|---|---|---|
| `fpline linepack solve run` | compute, GSL | `graph_id`, boundary scenario, `QoiContract` | QoI values with evidence class, `SolveReceipt` and validity |
| `fpline linepack contract explain` | read, GSL | `QoiContract` | Rung path chosen by `cheapest_adequate`, error bounds, cost, and the rejected alternatives with reasons |
| `fpline linepack whatif run` | compute, GSL (G: BeliefWorld only, else 610) | Sweep spec, `QoiContract` | Surrogate sweep plus re-solved endpoints (INV-HYD-07) |
| `fpline linepack inventory get` | read, GSL | `graph_id` or system, `as_of`, `basis{mass, energy, std_volume}` | `Inventory` with EOS receipt, `eos_model_gap` and uncertainty |
| `fpline linepack capacity run` | compute, GSL | Point or path, constraints, `QoiContract` | Maximum deliverable flow with the binding constraints; branched cases at R1 or above |
| `fpline batch position show` | read, GSL (Batch §18 owns the verb; the tracker is here) | Batch or system | Parcel positions in V and in measure, ETAs, interface volumes |
| `fpline linepack surge check` | compute, GSL | Proposed valve or pump action | L2 result: peak pressure against the allowance (490) |
| `fpline linepack setpoint prepare`, `unit-commit prepare`, `valve prepare` | prepare, G; S and L→408 | Proposed control change | Prepared effect, family `ctl`, keyed `fpline1:sim.<scenario>.<seal8>:ctl:<station>:<action>:GD2027-03-14.TIM:g<gen>` |

`fpline robot-docs --noun linepack` lists each verb's contract fields and refusals, and the meaning of every rung.
That lets an agent choose a tolerance knowing what it costs.

### 13.17 Gym hooks

- **Simulated (Hydrotest §31).** Each Shadow member has sealed physics (true roughness and efficiency, compressor
  maps with degradation and fouling, soil temperatures, valve positions that may disagree with records, latent leaks
  and theft, and a linepack-model error; B2 §8.4), and the world steps on it at the fixed rung. Ensembles have
  K ≥ 12 members, one correctly specified (B2 §8.5).
- **Observed.** SCADA-shaped tags (pressure, flow, temperature, unit status) with quality flags, staleness, dropouts
  and noise; EBB-shaped postings; and the agent's own twin, calibrated from what it observed, which never shares a
  parameter object with the world (REF-630).
- **Scored** through the vector scorecard (D-21): delivery shortfalls against confirmed nominations, fuel and power
  cost, linepack against end-of-day targets, near-limit exposure (margin to surge and to the `OperatingEnvelope`;
  an actor command that would leave the envelope is refused and earns no credit, §13.2), and calibration of the
  agent's stated pressure forecasts. An `EnvelopeExcursion` from a sealed exogenous fault is a world event. Its
  harm and the agent's incident response enter through the existing scorecard and rare-harm channels (D-21, D-25),
  and this section adds no score term.
- **Identifiability probes** (B2 §8.5) pair a fouled compressor with a partly closed valve as the cause of low
  delivery pressure; only a priced field check separates them.
- **Event families.** Compressor trips, ruptures (an R3 window opens in the world and the agent sees the SCADA
  signature), cold snaps, supply loss at the border receipt of an Alliance-like system, and protective-device
  failures: a stuck-open regulator, a failed relief, an anti-surge controller fault (§13.8). These may carry the
  world outside the operating envelope (§13.2), which supports protection-system design, emergency-response, fault
  diagnosis and forensic-reconstruction tasks.
- **World EOS (HYD-3)** [DESIGN; D-18]. A world that steps on PR builds 0.1–1.3% of fake LAUF into sealed truth. Any
  gas episode that scores a LAUF, energy or measurement quantity therefore steps on GERG-based truth. PR world truth
  is allowed only when no such quantity is scored, and the `ScenarioContract` records which. A liquids episode's
  scored custody quantity steps on its admitted liquid law (§12.4, §12.12; AM-46). A tabulated GERG world
  serves such an episode only after GATE-EOS-TABLE-01 qualifies it for the scored measurand (OPEN-HYD-3).
- **World-step memoization (IW-15)** [DESIGN]. A content-addressed step cache inside `fpline-scored` only, keyed by
  H(member, seed-stream positions, physical-state digest, physical-input digest, rung, EOS, Δt, code rev, stack lock).
  Paired arms that reach identical physical inputs reuse the step. Reuse across instruction-set architectures
  refuses, the cache never reaches an agent, and StepResult release is quantised in wall time in confirmation lanes,
  so a hit opens no timing channel. GATE-GYM-MEMO-01 (M3, owned by §35) requires byte-identical C0 columns and C1
  trajectories with the cache on and off over 1,000 episodes. The ≥ 3× saving on campaigns with four or more
  scripted nulls is a [HYP].

### 13.18 Public-data hooks

| Source | Feeds |
|---|---|
| GasLib-40, -134, -582, -2607, -4197 (published under CC BY 3.0; Schmidt et al., *Data* 2(4):40, 2017; accessed 2026-11-27) | Optional steady or transient reference cases, supplementing GATE-PHYS-VER, only under owner-approved terms (D-14, D-19, OPEN-HYD-6). The CC BY 3.0 licence is evidence for the owner, not approval. Use as the D-19 scale fixture needs the full qualified transient workload. The applicable licence and comparison scope are recorded. GasLib's `.net`, `.scn` and `.cs` files give topology, nominations and compressor data. Test instances such as GasLib-11 are "not realistic" by GasLib's own statement. |
| Form 2 pp.508–509 (station HP, fuel, hours), p.518 (peak day), p.520 (fuel, LAUF) (E103) | Station cards; the frozen annual station-fuel panel for the D-14 battery (KILL-PHYS-NULL), with full `typedMember` text extracted when binding XBRL contexts to stations; R0's fitted fuel and capacity functions |
| EBB capacity postings: design capacity, operationally available capacity and scheduled quantities by point or segment, posted "whenever capacity is scheduled", so per nomination cycle (OB-OAC, event-triggered); no-notice volumes by point before 11:30 a.m. CCT on day + 3, updated within ten business days after the month (OB-NONOTICE) [FACT, eCFR 284.13(d)(1); MOR C079, C080] | Boundary flows for the public twin. Capacity schedules and no-notice estimates are separate public quantity types (D-10). Archive collection starts only after owner approval (OPEN-EBB-HARVEST, D-13); before then, nothing is collected, probes included (D-12 default). |
| CER daily throughput and capacity at key points (E102); files lag about 7–8 weeks (MOR C124) | CER Border (SYS-GAS-1 Alliance) and TC Mainline Emerson I (SYS-GAS-2 Viking) boundaries (D-14). Alliance is excluded from public daily-forecast and station-fuel qualification by baseload saturation: N0 and N1 each pass 7/7 stations in all four measured holdouts. Viking (provisional) has full-series persistence MAPE of 8.81% at 1 day and 60.40% at 30 days. Replay dated quarterly batches and recompute the D-14 headroom screen (> 3% or > 10%), power, raw counts and n_eff under §36.5 (AM-45). On this named challenge cohort (AM-37), all five tested fuel nulls fail over the three holdouts; a physical candidate and an energy proof remain unqualified [FACT, B7 D-14 fixtures]. A daily forecast counts only if its verified commitment precedes both the target-period start and the earliest verifiable public disclosure of the same observation; a later snapshot does not restart that clock, and later commitments are nowcasts, reported separately and never counted (D-26). |
| Form 6 and CER Keystone volumes; CER Keystone border data (E045, E047) | SYS-LIQ-1 volume reconciliation: monthly Haskett heavy + light within 1% annual of Page 700 line 11 (KA-RB-03); all six annual comparisons pass. Deliveries and receipts only: the CER accepted-nominations column is empty for Keystone (MOR C081; KA-LIQ-01). Not an L1 calibration: named hydraulics and batch claims need independent cadence-matched evidence (D-14). |
| 3DEP elevations (R6 §11.1); SSURGO soils; NOAA climatology [UNV source choice] | Elevation profiles, U cards, GT derates |

### 13.19 Known answers and gates

| ID | Test | Threshold [TARGET] | Milestone |
|---|---|---|---|
| KA-HYD-01 | Single steady isothermal pipe, constant Z and constant f (§13.9 case), against the closed form, with full-precision inputs, constants and flow value pinned | ṁ within 10⁻⁹ relative; the box residual reproduces it at any mesh | M3 |
| KA-HYD-02 | Linepack: the full-precision closed form for p̄ and continuum mass (m = 3,125,855.63 kg), and the exact discrete box inventory from the same analytic nodal profile. Rounded values are display only. | 10⁻⁹ relative against the matching analytic or discrete oracle; mesh inventory separately shows continuum convergence and meets the D-15 tolerances on the routed mesh | M3 |
| KA-HYD-03 | Reservoir–pipe–valve instantaneous closure: peak = ρ·a·V₀, period 4L/a | Peak within 0.5%, period exact in steps | M3 |
| KA-HYD-04 | Joukowsky worked case (1.785 MPa) | Exact | M3 |
| KA-HYD-05 | Compressor arithmetic (§13.7): head, shaft power, and fuel on the LHV and HHV bases, with η_mech and HHV/LHV pinned as fixture inputs | 10⁻¹² relative | M3 |
| KA-HYD-06 | Energy datum invariance (§13.4; P-01): an R2T sloping-pipe transient with changing inventory, rerun after adding one constant to every elevation; the integrated energy budget with zero external heat and declared compressor work; a hydrostatic equilibrium; an uphill and downhill reversal | Pressure, temperature and flow unchanged to 10⁻¹² relative; the budget closes to round-off; equilibrium stays at rest | M4 (with R2T) |
| KA-HYD-07 | Storage contract (§13.4; A-02; its numerics leg is KA-SUB-16, §43.6): the assembled storage Jacobian against an independently differentiated EOS; variable-Z filling; finite convection on R3; the constant-Z reduced limit, which must still reproduce KA-HYD-01 at any mesh; the conservation residual over a complete time interval | Jacobian within the declared derivative tolerance; interval conservation ≤ 10⁻¹² relative; KA-HYD-01 unchanged | M3 |
| KA-HYD-08 | Liquid reversal (§13.10; P-04): endpoint swap with negated flow in a passive uniform pipe; a closed check valve against a reverse differential; a batch displaced forward and back | Friction Δp negates exactly and dissipation stays ≥ 0; the check valve holds; accumulated interface variance is nonnegative and never decreases | M3 |
| KA-HYD-09 | Operating envelope (§13.2; P-02): an actor setpoint above the attested MAOP; a sealed stuck-open regulator that drives the solved state above MAOP; a failed relief during that excursion; a class-location change on an unchanged segment | The command refuses (REF-490) with no successful-action credit; the excursion is solved unclamped and writes one `EnvelopeExcursion` with its protective response; the class change alters the envelope only, with density, wall thickness and burst capacity bitwise unchanged | M3 (records and solver); M4 (gym fault families) |
| GATE-PHYS-VER (B1 T3) | Manufactured solutions (observed order ≥ 0.95 of design order); pinned steady reference checks on SYS-HYD-1 and the D-19 scale fixture; mass ≤ 10⁻¹² relative; bitwise replay across 1, 2 and 8 threads. Approved GasLib-134 and -582 cases (feasibility, and agreement with published reference solutions where they exist [UNV], OPEN-HYD-4) are supplemental evidence | All required manufactured cases pass; optional external results are reported separately | M3 |
| GATE-PHYS-ADEQ (B1 T1) | ≥ 200 seeded scenarios per rung pair (R2 against R3; θ ∈ [0.50, 0.55] and Δt variants; event windows with refinement; any declared daily-step lane). p95 discrepancy per QoI ≤ contract tolerance. Includes the D-15 step qualification on the pinned manufactured, branched and clamped-control cases (§13.5). | Pass per QoI. A failing QoI is not routable to that rung. | M3 |
| GATE-PHYS-THRU, GATE-PHYS-LONGSTEP | Owned by §13.14 | §13.14 | M3 |
| GATE-LIQ (B1 T8) | Parcel amount exact on each declared basis (§13.10); MoC against Joukowsky and reservoir–pipe–valve; a per-pipe Courant number above 1 refuses | Exact; ≤ 0.5%; refusal | M3 |
| GATE-LIQ-EVENT-01 | Network event windows (§13.10; P-05): three connected pipes with incompatible travel times; a moving two-grade interface; a trip whose reflections outlast one simulated hour; a vapour-cavity collapse. Each window declares its grid method, termination criterion and budget | Mesh and step refinement converge with every physical length unchanged and every adjusted wave speed and its error recorded; the handoff conserves mass and components exactly and keeps valve, pump and cavity state; the projected routine state agrees with an independently continued transient reference within the claim tolerance; an unmet criterion withholds the event-dependent output | M3 (L2 event lane) |
| GATE-EOS-TABLE-01 | Tabulated GERG world EOS (OPEN-HYD-3; P-06): sweeps across table cells and composition-cluster boundaries over each admitted composition, pressure and temperature domain, against the full GERG port and the NIST oracle points that lie inside the physical validity range (§12.9). Density, (∂ρ/∂p)_T, (∂ρ/∂T)_p, sound speed and enthalpy; derivative identities; positive compressibility and heat capacities in the admitted stable phase; interpolation continuity; exact component conservation; a zero-loss trajectory with changing composition | No attributable loss on the zero-loss trajectory; cluster error bounded separately from spatial and temporal error; the table refined until the bound on the downstream balance error (Δinventory, meter conversion) is below the declared decision threshold of each scored measurand | M3, before any tabulated-world episode scores a LAUF, energy or measurement quantity |
| GATE-CMP-RESP-01 | Compressor action response (§13.7; P-07): unequal parallel units with different surge lines; low-throughput recycle; unit trip and restart; a composition change; two maps that give the same station fuel total with different action derivatives. Finite action differences and feasibility margins against a controlled synthetic oracle or an authorized independent detailed model; under §34.9's default, separately labelled, already-admitted engineering diagnostics earn zero real-system or ranked credit. Real-system scope requires authorized operating evidence on an opened lane (OPEN-GYM-17 for transport, OPEN-HYD-8 for hydraulic station evidence and OPEN-OPERATOR-SHADOW for actual operator perturbations) | Every finite action difference has the oracle's sign, and its magnitude and margin are within the claim tolerance over the declared action region. A level-matching model with reversed dispatch gradients fails. An annual prediction gate alone qualifies no dispatch-saving claim | M4 (gym, synthetic oracle) |
| GATE-CAL-NULL / KILL-PHYS-NULL (B1 T4; D-10, D-14) | The D-14 station-fuel battery on the frozen Form 2 pp.508–509 annual panel. Three annual holdout years, station matching, eligibility, units, training vintages, weights, loss and a positive margin are frozen before scoring. Nulls, each from fuel(s,Y−1): N0 persistence; N1 × Q(Y)/Q(Y−1); N2 × hours(s,Y)/hours(s,Y−1); N3a × [Q(Y)/Q(Y−1)]³; N3b × ∑q(d)³ over Y / ∑q(d)³ over Y−1. Q is the frozen public series (CER Border for Alliance, CER Emerson I for Viking), shared by candidate and nulls, which get the same time-aligned inputs. Scale coefficients are fitted on training vintages only, and undefined denominators are rejected under the frozen eligibility rule. | A year passes if ≥ 80% of eligible stations have \|relative fuel error\| ≤ 15%. Each of the five nulls must fail in at least two of the three holdout years, and the failing years may differ by null (F78). The candidate must pass ≥ 2 years and beat the best null on the preregistered paired holdout loss by the margin, on a valid full candidate/comparator panel with each annual result reported and attrition explained, or the fuel claim is killed (FPLINE-REF-220). This is also the station-fuel contract for the SYS-GAS-2 fallback (§50.10). N2 and any run on realized throughput are hindcasts, excluded from prospective scoring (D-26). An unavailable comparator leaves the battery unpassed. | M3 |
| GATE-HYD-T6 (B5 T-6) | Retargeted from GTN to SYS-GAS-2 (Viking, provisional) by §52.5 C-07. It counts only together with KILL-PHYS-NULL above, because on GTN, which D-14 demotes, the run-hours null N2 alone passes the station threshold (12 of 13 stations, 92%) [FACT, B7 FINAL D-14 fixture]. Modelled fuel is compared on p.508's HHV Dth basis, with each station's LHV-to-HHV conversion recorded (§13.7). §52.3 holds the pass rule | — | — |
| GATE-HYD-DLP (B1 T10) | Daily Δlinepack p90 width against 0.2% of throughput, per registered subject | Decides the observability of daily LAUF. Missing inputs record `not_observable`. | Viking at M3; Alliance at M4 (§13.20) |
| GATE-HYD-CAL (D-14) | A named hydraulic calibration: same-scope, time-aligned two-sided receipts and deliveries, plus independent withheld pressure or inventory at the claim cadence (daily at minimum for gas) | Passes the pressure or inventory contract and beats a prespecified persistence or conservation baseline by the decision margin. Until then intraday outputs stay `ModelledUncalibrated`, and verification proceeds on benchmark networks. | M3 onward, per system |
| KILL-SURR-AUTH | Owned by §13.13 | — | M3+ |
| GATE-LRS-META | Owned by §11.15 | — | M3 |

### 13.20 Milestones (D-12)

- **M0–M1.** No dependency on frankensim, FA, the EBB archive or operator data (the D-12 firewall). The M1 fuel and
  retention ledger (§14.10) is filing arithmetic. Collection may start: Form 2 pp.508–509 tables for the frozen
  panel, and GasLib only once the owner approves its terms (OPEN-HYD-6).
- **M2.** RegCo has no hydraulics, by intent. B3's commercial core needs only fitted fuel and capacity functions, so
  RegCo runs R0: fuel = f(throughput) from p.508/520 and design capacity from p.518 (HYD-2, linked to OPEN-GYM-4).
  The D-15 branched-feasibility rule still applies: a branched recontracting, expansion or derate question in RegCo
  routes to R1 or refuses (FPLINE-REF-230).
- **M3.** Qualify D-15 routed steady and transient physics on SYS-HYD-1 and the D-19 scale fixture with
  GATE-PHYS-VER, -ADEQ and -THRU; GATE-PHYS-LONGSTEP for R1L; GATE-EOS-NIST for both models (§12.9); exercise D-16
  liquids conservation and batch parcels on controlled fixtures (GATE-LIQ, L2 event lane); execute the frozen D-10
  and D-14 boundary, forecast and annual fuel lanes on SYS-GAS-1 and SYS-GAS-2 and record their dispositions.
  BD-211 owns GATE-HYD-T6/M3/viking, GATE-HYD-DLP/M3/viking and GATE-HYD-CAL/M3/viking with the frozen D-14
  null, slot and evidence conditions. An unfilled slot or unavailable observation gets the corresponding
  unavailable record; the DLP decision records `not_observable` when its evidence is absent. Report the named
  system lanes separately from hard M3 acceptance (§52.5 C-29). Named hydraulic and batch claims require
  cadence-matched evidence under GATE-HYD-CAL. BD-209's controls child owns KA-CON-01/M3/npw-fixture
  with §23 oracle review. Keystone (SYS-LIQ-1) stays volume reconciliation. GATE-GYM-MEMO-01 applies.
  The R5 contracts under these lanes are KA-HYD-07 (storage contract), KA-HYD-09 (operating envelope and excursions), KA-HYD-08 and
  GATE-LIQ-EVENT-01 (liquid reversal, network event grid and handoff), and GATE-EOS-TABLE-01 before a tabulated
  GERG world scores a LAUF, energy or measurement quantity.
- **M4.** R2T, with KA-HYD-06 (energy datum invariance). GATE-CMP-RESP-01 for compressor action response on the
  gym's synthetic oracle. SYS-LIQ-2 (SFPP, Epping; Marketlink as a Page 700 cost-of-service candidate) on L1.
  Region-scale subnetworks. BD-217 records GATE-HYD-DLP/M4/alliance on its own candidate
  and stream. Missing composition or Δlinepack evidence records `not_observable`; a Viking decision gives no
  Alliance evidence. BD-217's independent child for GATE-PHYS-VER/M4/branched-feasibility pins the D-15
  fixture, candidate solver profile, controls and inputs. It must reject the spatial-pressure violation that
  passes scalar edge caps. BD-223 uses this witness only on the registered M4 scope (§52.3).

  Qualify the non-archive Alliance scope on independently admitted evidence. Archived composition uses
  GATE-MEAS-05/M4/alliance-archive under OPEN-EBB-HARVEST. Its default is `NOT-RUN`. Withhold composition-dependent
  claims if no other qualified source is available. GATE-CAP-01/M4/posted-index uses the independently admitted
  284.13(c) index (§47.8). GATE-CAP-01/M4/archive is separately conditional. BD-216, BD-217 and BD-223 record
  which path was available. The no-data branch adds no WP-06 edge.

  Local M3 solver qualification supports preparing FD-FSIM-P05. BD-363 owns the first qualified `fs-gasnet`
  submission after M4 maturity evidence, subject to the owner-approved channel (OPEN-SUB-6) and any
  applicable written permission (OPEN-FSIM-LICENSE). Default: incubate locally, submission `NOT-RUN`.
  Upstream acceptance is recorded separately, and BD-230 follows the disposition under §41.6.
  The MoC lane (FD-FSIM-P04) follows its own maturity and admission.
- **M5.** The operator SCADA lane, which would calibrate maps and efficiencies at daily and longer grain, waits for
  OPEN-OPERATOR-SHADOW; under the default no lane starts (D-12). Intraday stays capped by D-10.
- **M6.** End-to-end gym on routed physics.

### 13.21 Open items

- **OPEN-HYD-1 (resolved by B7 D-19).** At 10⁵ sim-days/h on one core, 3,652.5 days take 131.5 s, so the old floor
  and the 60-s episode disagreed. D-19 now sets one figure: ≥ 219,150 sim-days/h/core ≡ a 10-year episode in ≤ 60 s
  on one core at the D-15 qualified configuration (§13.14). Within-episode parallelism does not count toward it.
- **OPEN-HYD-2 (resolved).** M2 RegCo has no hydraulics, by intent (§13.20; OPEN-GYM-4), so M2 scored forecasts on
  pressure-dependent quantities are null-arm only. Before M3 a branched-feasibility question routes to a std-only R1
  or refuses (D-12, D-15).
- **OPEN-HYD-3 (resolved, HYD-3).** A PR world carries B1's 0.10–1.32% EOS-induced gap inside its "truth", so any
  episode scoring LAUF, energy or measurement steps on GERG-based truth (§13.17). The implementation is a tabulated
  GERG world EOS as a `ScenarioContract` option. The scorer still reports the world's `eos_model_gap` and never
  charges it to the agent. **Table contract** [DESIGN; P-06]. Independent bilinear tables of density in p and T, per
  composition cluster, are not a thermodynamically coherent EOS. Each output can approximate density adequately
  while giving inaccurate compressibility, expansion, heat capacity or sound speed, and independently tabulated
  outputs can violate derivative identities. Piecewise derivative jumps also disturb Newton iterations and
  characteristic speeds, and a cluster boundary can put an artificial inventory step on an advected parcel. On a PR
  methane stand-in, a 1 MPa × 10 K bilinear density table with density error up to 0.42% gives isothermal
  wave-speed errors up to 1.63% and a 3.3% jump in (∂ρ/∂p)_T across a cell edge. A coarse two-cluster
  methane–ethane table puts a 2.69% artificial mass step on a parcel crossing from 5.99% to 6.01% ethane at 7 MPa,
  against a 0.2% loss signal [FACT, stand-in arithmetic, script `review/R5-sims/P3a/p06_p07_checks.py`; these are
  properties of the stand-in and grid, not of GERG-2008]. The table therefore interpolates a thermodynamic potential
  (the reduced Helmholtz energy and its derivatives) or enforces and tests consistency among the values and
  derivatives it serves. It bounds cluster approximation separately from spatial and temporal discretization, and it
  allocates its error budget by the downstream measurand (Δinventory, meter conversion) rather than by the D-15
  linepack-swing and shaft-energy tolerances alone. GATE-EOS-TABLE-01 (§13.19) qualifies it.
- **OPEN-HYD-4.** Whether published GasLib reference solutions exist for the approved instances that supplement
  GATE-PHYS-VER, or whether feasibility plus cross-solver agreement is the criterion.
- **OPEN-HYD-5.** D-15 fixes intraday θ to [0.50, 0.55]. The qualified (θ, Δt, event step) triple and the selector
  smoothing constants are decided by GATE-PHYS-ADEQ evidence before M3.
- **OPEN-HYD-6 (owner queue, GasLib lane).** FINAL D-14's owner-approved terms bind for GasLib. The CC BY 3.0
  licence (gaslib.zib.de) is recorded as evidence for the owner, not as approval. While the terms are unapproved,
  GasLib instances are excluded and M3 runs on the manufactured standard and scale cases under D-15 and D-19; no M3
  acceptance waits on this decision (D-12).
- **OPEN-HYD-7.** Which network MoC compatibility method L2 qualifies first (wave-speed adjustment, space-line or
  time-line interpolation, or multirate), its admissible |Δa/a| bound, and the window termination bounds per claim
  class (§13.10). The fixed-grid multipipe problem and these remedies are described by Karney and Ghidaoui, *J.
  Hydraul. Eng.* 123(11):1004 (1997) [UNV: the publisher page refused retrieval on 2026-11-28]. Decided by
  GATE-LIQ-EVENT-01 evidence before M3.
- **OPEN-HYD-8.** The independent response evidence for compressor action qualification beyond the gym's synthetic
  oracle: a detailed station model or authorized operator perturbations, their action region and their transport
  bounds (§13.7). It waits for OPEN-OPERATOR-SHADOW for real systems; under the default no lane starts (D-12).

## 14. Prover: measurement, custody, gas quality, balance and LAUF

> Prover turns meter readings into quantities and energy. It checks the two conservation identities at their
> proper times (D-08). It closes each system-period with measurement vintages, and it estimates LAUF and meter
> biases jointly, as a posterior with uncertainty. It ranks and flags candidate causes and never attributes LAUF to
> a cause the evidence cannot identify. Allocations are LegalFacts. Posteriors are Claims. Neither becomes the other.

### 14.1 Purpose and the questions it answers

| Reader | Question | Answered by |
|---|---|---|
| Measurement agent | "Which meters most plausibly explain this month's 0.4% LAUF, how sure are we, and which test would tell us most?" | `fpline prover bias list --rank` (§14.9) with VOI from Manifold (§26) |
| Scheduler (Gasday) | "Do yesterday's allocations at point 12345 sum to the measured quantity under the PDA?" | Identity I at commit (§14.6) |
| Rates analyst (Tariff, Ratebase) | "Did fuel retained under the tariff cover fuel used plus L&U this year, and what does the tracker owe?" | Fuel and retention ledger (§14.10) |
| Controller, accountant | "Is March closed, at which vintage, and what changed when the April PPA arrived?" | Period close and vintages (§14.7) |
| Acquirer (Dealroom) | "Is this system's LAUF history physical loss or measurement structure?" | LAUF posterior history and the negative-LAUF screen (§14.9) |

### 14.2 Doctrine

1. **Two identities with two timings** (D-08). Identity I: allocations per point and gas day sum to the measured
   quantity, exactly, at commit. Identity II: the title balance per system and period closes at period close, with
   vintages, while tariffs keep measurement open for 6 + 3 months.
2. **Binding and estimated are different types** (MOR P03 C4). `alloc_binding` is the output of the contractual
   rule and a LegalFact. `flow_estimated` is a posterior Claim. "Reconciliation posteriors never become binding
   allocations." A change to a binding allocation is a prior-period adjustment with a cited method and evidence.
3. **LAUF is a residual, not a cause.** The system ranks and flags. Booking a meter correction is a human or
   contractual act backed by a test (a proving run, a witnessed calibration).
4. **Every quantity carries its standard, edition and base.** A Dth computed on one HV basis or base pressure is a
   different quantity kind from one on another (INV-FLU-05).
5. **No certification.** `custody_transfer_certified` is hard-false in every envelope (D-02). Prover computes and
   checks. It never certifies a custody-transfer measurement.

### 14.3 Objects

| Object (crate) | Prefix | Fields |
|---|---|---|
| `MeterRun` (`fpline-prover`) | `MTR-` (run suffix) | `meter_ref` (§11.5), `type`, `size`, `beta?`, `k_factor?`, `paths?`, `standard{aga3, aga7, aga9, aga11, mpms_5_x}`, `edition`, `efm_config_hash` |
| `MeasTicket` | — | `run`, `gas_day` or `batch`, `volume_b`, `energy`, `flow_weighted{p, T, ΔP}`, `composition_ref`, `base`, `quality_flags`, `efm_audit_ref` (API MPMS 21.1 or 21.2 audit trail), `vintage`, `knowledge_state` |
| `GcAnalysis` | — | `gc_ref`, `time`, `x[21]` with `C6PlusSplit`, `calibration_ref`, `reference_gas`, `repeatability`, `lag` |
| `ProvingRecord` | — | `prover{pipe, small_volume, master_meter}`, `base_prover_volume`, `runs[]`, `repeatability`, `meter_factor`, `witnessed` |
| `BiasPosterior` | — | `meter_ref`, `parameterization{level, contrast}`, `posterior`, `prior_card`, `identifiable: bool`, `corr_max`, `prior_dominance` |
| `Allocation` | `ALC-` | `point`, `gas_day`, `party`, `quantity`, `method`, `pda_ref` (LegalFact), `vintage`, `binding: true` |
| `FlowEstimate` | — | `point`, `gas_day`, `posterior`, `binding: false` |
| `PeriodClose` | — | `system`, `period`, `vintage k`, `boundary`, `basis`, `terms{receipts, deliveries, fuel, flare_vent, shrink, Δlinepack, Δstorage}`, `residual_physical` with uncertainty, `lu_settled`, `acceptance{criterion, source}`, `workpaper_ref`, `case_ref?` |
| `LaufPosterior` | — | `system`, `period`, `posterior(U)`, `decomposition_rank[]`, `refused_attributions[]` |
| `FuelRetentionLedger` | — | `system`, `component`, `period`, `service`, `tariff_basis`, `determinant`, `retained`, `fuel_used`, `lu`, `true_up_posted`, `tracker_balance` (§19.4 sign), `rate_ref`, `basis_status` |
| `ProverCertificate` (`fpline-prover`) | `prc_` | Per system-month: identity status, vintage, LAUF interval, ranked meters, refusals, evidence classes. It is not a custody certificate (D-02). |

### 14.4 Gas meter equations

| Meter | Equation | Standard [FACT, V-S; editions UNV unless dated] |
|---|---|---|
| Orifice (differential) | q_m = C_d·E_v·Y·(π/4)·d²·√(2·ρ_f·ΔP), with E_v = 1/√(1 − β⁴), β = d/D, C_d from the Reader-Harris/Gallagher equation and Y the expansion factor from β, x = ΔP/p_f and κ | AGA Report No. 3 (= API MPMS Ch. 14.3) |
| Turbine | Q_f = pulses/K. Q_b = Q_f·(p_f/p_b)·(T_b/T_f)·(Z_b/Z_f). | AGA Report No. 7 (2006) |
| Multipath ultrasonic | Path velocity v_k = (L_k/(2·cos φ_k))·(t_up − t_down)/(t_up·t_down). Q_f = A·Σ w_k·v_k. | AGA Report No. 9 (2022 edition current) |
| Coriolis | Mass flow directly, from the tube phase shift. Volume at base from ρ_b by AGA 8. | AGA Report No. 11 (2013; = API MPMS 14.9) |
| Supercompressibility | Z_f and Z_b by AGA 8 DETAIL or GERG-2008 (§12.4) | AGA Report No. 8 Parts 1 and 2 (2017) |

**Diagnostics are evidence, not corrections** [DESIGN].
- The USM per-path speed of sound is compared against the speed of sound the EOS computes from the GC composition
  (the AGA Report No. 10 method). Profile factor, symmetry, gain and turbulence diagnostics are also recorded.
- Orifice plate inspections, transmitter calibrations and differential checks are likewise recorded.
- All of these update the meter's bias *prior*. None of them edits a ticket.
- An SOS deviation beyond its card threshold flags the meter for testing.

### 14.5 Energy, gas quality and liquids quantities

**Gas energy** [FACT, V-S: AGA Report No. 5, March 2009]. Energy = V_b × HV_real, where HV_real = HV_id,vol/Z_b is
taken at the contract base (§12.5). The composition source is one of:
- the run's chromatograph;
- an upstream GC with an attributed composition from quality parcels (§13.13, `Derived`);
- the tariff's typical analysis (`Assumed`, which caps the claim).

A GC analysis older than its validity window makes the energy `stale` (G-FLU-2).

**Quality** [DESIGN]. Each effective `QualitySpec` limit (§12.3: heating value, Wobbe, inerts, H₂S, total sulphur,
water and HCDP) is evaluated with its sample interval, phase, measurement or model basis and uncertainty. A missing
sulphur or water channel, an unverified heavy-end split, or a margin interval spanning the cutoff makes only that
limit `indeterminate`. An excursion or indeterminate limit is a `QualityExcursion` record, carrying its evidence and
the clause-specific escalation path, for Gasday (shut-in rights) and Tariff (penalties). Assay computes margins. The
tariff decides consequences. A rich slug with a passing HHV and an unresolved HCDP stays indeterminate for the
dew-point decision [TARGET].

**Liquids** [FACT, V-S: API MPMS Ch. 4 (proving), Ch. 11.1 (CTL/CPL), Ch. 12 (calculation); editions UNV].
GSV = IV × MF × CTL × CPL and NSV = GSV × CSW, with CSW = 1 − %S&W/100. MF is the base prover volume divided by the
meter-indicated volume, from proving runs within the repeatability criterion; CTL and CPL follow API MPMS Ch. 11.1
(OPEN-FLU-3). Tank gauging (Ch. 3) and strapping tables (Ch. 2) feed terminal inventory for Batch (§18). A meter
factor is a `ProvingRecord` fact; drift between provings is a bias posterior (§14.9), never a factor edit.

### 14.6 Identity I: allocation at commit

For each point p, gas day d and measurement vintage v:

  Σ_accounts alloc_binding(p, d, account)⁽ᵛ⁾ = M(p, d)⁽ᵛ⁾, exactly,

where the accounts are the shipper and contract accounts and, at an OBA point, the operators' typed OBA account.
With 95 Dth measured and 100 Dth scheduled, the OBA leg is −5 Dth [DESIGN, illustration].

**Integer arithmetic for ±0** [DESIGN]. Allocations are signed integer counts of the point's authoritative settlement
quantum for its quantity basis and vintage (for example Dth, or bbl for liquids). Every method computes exact
rational shares. The PDA supplies the determinant, the rounding order and the lawful residue account, and largest
remainder applies only where that rule permits it, ties broken by the declared rank order. Closure keys keep
direction, component and base. An undefined sharing denominator with nonzero measurement refuses (FPLINE-REF-101)
unless the effective PDA names an eligible residual account. The OBA operator leg is a typed account beside the
shipper allocations and can take an opposite-signed correction. *Why:* D-08 requires ±0, which floating shares with
a tolerance cannot meet. *Alternative beaten:* decimal allocations with a rounding line, which create an un-owned
residue every day.

**Allocation methods** (the PDA is a LegalFact submitted by the point operator or set by the tariff; Gasday §17 owns
scheduling, imbalance economics and penalties):

| Method | Rule | Residue lands on |
|---|---|---|
| OBA | Allocated quantity = scheduled quantity. The point's measured − scheduled difference goes to the operators' OBA imbalance account. OBAs are required at interconnects with other interstate or intrastate pipelines [FACT, eCFR 284.12(b)(2)(i)]. | The OBA account |
| Pro rata | By the effective PDA's cited weights, for example confirmed nominations or final scheduled quantities | The PDA's declared remainder rule |
| Ranked | In confirmed priority order. The last-ranked party takes the difference. | The last ranked |
| Swing | A designated party takes all differences | The swing party |
| Percentage | Fixed contractual shares | Largest remainder |
| Theoretical or well-test (gathering) | Shares from well tests or theoretical volumes, then pro rata to the measured total | Largest remainder |

When a measurement vintage changes, the allocation is recomputed at v + 1 under the same PDA, and the difference is
a prior-period adjustment, a prepared effect of family `ppa` (OB-PPA, B4). The old allocation is never mutated.

For WF-10 (§5.3), bind allocation to the eligible committed schedule and the supported point/day measurement and
calibration vintages. Use one allocation for the admitted point/day vintage across the applicable cycles. The
monthly close consumes its eligible allocation receipts and uses §9.5 for a new source-correction vintage.

### 14.7 Identity II: the period close, with vintages

For system s and period m, each balance is evaluated on its declared common basis and system boundary, reporting the
energy or volume balance and the applicable component balances separately:

  R_physical = Σ receipts − Σ deliveries − fuel − flare/vent − shrink − Δlinepack − Δstorage (inside the boundary).

**The close** [DESIGN; B4 §8 D-9; D-08]. The signed physical residual R_physical is computed from the anchored terms
with its uncertainty, and its workpaper is kept even when the close cannot be accepted. A provisional close is complete
when Identity II balances on the current vintages at the close deadline (§9.5). The first close still requires the
period's tickets to reach `known`. The tolerance and its source for accepting the close are identified separately from
the physical balance: a tariff retention factor sets a charge or a title transfer under its clause, and any distinct
reconciliation band must be explicitly sourced. A failed required band, or a title settlement without support,
refuses the close and opens a reconciliation case holding the frozen workpaper (FPLINE-REF-102). No agent action may
change L&U, an allocation or a ticket in order to close (FPLINE-REF-146). Each later PPA or measurement correction
writes vintage v(k + 1) and never edits v(k) (FPLINE-REF-141), and every vintage replays bitwise. The window is the
tariff's measurement-correction period, typically corrections within 6 months of the production month with a 3-month
rebuttal [FACT, V-P: Shoshone tariff GT&C §11.6, B4 row 23; V-S: NAESB WGQ Standard 2.3.14]. Later changes need an
order or a settled dispute (FPLINE-REF-142).

**The physical side of the ClosePolicy** [DESIGN; A-01, whose `ClosePolicy` §39.6 owns; D-08]. §39.6 keeps four
components apart (physical balance, title allocation, tracker reconciliation and close status, each with its own
outcome axis) and owns that policy. This section owns the physical-balance equation above and its uncertainty. The
residual is computed on a matched boundary and matched basis, with consumption, venting, shrinkage and inventory
change accounted explicitly. Its residual and covariance come from §14.9 and stay physical quantities, so a physical
discrepancy is judged against measurement uncertainty and never against a tariff percentage. No retention, tracker
or loss-allowance quantity enters R_physical. The tracker component is the §14.10 ledger. For liquids, INV-LIQ-01
(§18) owns the physical equation, linefill and tankage are inventory terms, and a pipeline loss allowance is a
settlement deduction in title, never a physical term. §39.6's two gas cases are reproduced independently here
[FACT, arithmetic, script `review/R5-sims/P3a/p09_a01_a02_p23_checks.py`]. With R = 1,000 Dth, D = 990, F = 0,
inventory +10 Dth and a 10 Dth retention, the physical residual is 0 while the superseded G = U − r_U·R rule gives
−10 Dth. With a 10 Dth physical residual matched by a 10 Dth retention, that rule gives 0 and hides a physical
case. KA-MEAS-06 runs §39.6's KA-SUB-15 cases on Prover's balance and posterior.

**Title and physical** [DESIGN; D-30]. Shipper and OBA imbalances and the pipeline's in-kind position are reconciled
at period close, keeping their effective clauses and signed vintage deltas. Ledger (§25) receives sourced money
summaries through the D-30 money-only bridge, each with its vintage reference (REF-550), while quantities and
physical residuals stay in the domain subledger. LAUF, the title-versus-physical gap, is the posterior of §14.9 and
*not* the tariff-settled or filed L&U: settled L&U is a LegalFact quantity, while the posterior describes what the
physics and meters say. A valid retained-Dth transfer and an out-of-band physical workpaper can coexist at one
anchor [TARGET].

### 14.8 Linepack, fuel and other terms in the balance

| Term | Source | Evidence |
|---|---|---|
| Δlinepack | §13.9 inventory difference on the recorded solver and reporting bases, with the endpoint gap change ΔG and the GATE-HYD-DLP width | `ModelledUncalibrated`. `ModelledCalibrated{calib_}` only after the relevant D-14 holdout (GATE-HYD-CAL) on an opened lane (OPEN-OPERATOR-SHADOW). Daily loss below detection stays withheld (REF-265), and monthly grain needs its own observability check. |
| Fuel | Metered fuel where it exists. Model-derived fuel uses §13.7's shaft-power and heat-rate integral on the HHV Dth basis and is checked against the D-14 null battery (D-10). | `Measured`, `Reported{ff_}` (p.508, p.520) or `Derived` |
| Flare, vent, blowdown | Blowdown (§24) event records (blowdown volumes from pipe volume and pressure, §13.9) | `Derived` |
| Shrink | Processing-plant statements (Cryo §20) | `Measured` (counterparty) |
| Δstorage_owned | Cushion (§20) inventory for pipeline-owned storage | Per Cushion |

### 14.9 The joint state estimate: LAUF and meter-bias posteriors

KA-MEAS-01's confounding fixture also feeds the stage-1 `DecisionSufficiency` example in §10.6 (10-D).

**Measurement model** [DESIGN]. For system s and period d, receipts read R̃_i = (1 + b_i)·R_i + ε_i, deliveries
D̃_j = (1 + b_j)·D_j + ε_j, fuel F̃ = (1 + b_F)·F + ε_F and linepack change Δ̃LP = ΔLP + e_LP. With U_d the true
physical loss (leaks, theft, unmetered venting), the measured imbalance is

  r_d = Σ R̃_i − Σ D̃_j − F̃ − Δ̃LP
      = U_d + Σ b_i·R_i − Σ b_j·D_j − b_F·F − e_LP + ε_d.

**Structural confounding** [DESIGN, derived here]. Write R_i = s_i,d·R_tot,d with Σ s_i,d = 1, and U_d = λ·R_tot,d.
Dividing by R_tot,d:

    r_d/R_tot,d = (λ + b̄_R − ρ_d·b̄_D) + Σ s_i,d·(b_i − b̄_R) − ρ_d·Σ t_j,d·(b_j − b̄_D) − … + noise,

where b̄_R and b̄_D are mean biases under fixed long-run weights, t_j,d are delivery shares and ρ_d = D_tot/R_tot. With
ρ_d near 1, the loss rate λ and the *common* receipt and delivery bias enter only through λ + b̄_R − ρ_d·b̄_D, and no
amount of data from the same meters separates them: the absolute LAUF level is not identifiable against a shared
meter bias (D-08). Only *contrasts* among receipt meters (b_i − b̄_R) and among delivery meters can be identified,
and only as far as shares vary over time: two receipt meters at a constant 50/50 split have identical bias columns, so
their contrast is invisible however many periods are observed.

**Observation-design check** [DESIGN]. Identifiability is checked on the actual weighted observation design and its
declared nuisance subspace (pressure and linepack basis, common GC or reference errors, unknown time-varying loss),
before any prior. A requested contrast needs an estimable projection and sufficient resolution under the data
covariance. The check records the unsupported directions and the projected sensitivity of each proposed anchor. A
witnessed calibration, proving or check meter anchors the scale it actually observes. A USM speed-of-sound test
against AGA 10 and a reference-gas GC check update their diagnostic likelihoods (acoustic path and timing, or
composition and heating value) and anchor a flow-bias term only through an evidenced observation map. This is why
"find the bad meter" is often unanswerable from balances alone, and why the refusal below exists. Constant shares with
an inert anchor leave the attribution refused [TARGET].

**Estimator levels**, following the Touchstone pattern of the mining plan, restated:

| Level | Method | When |
|---|---|---|
| E0 Parity | Close the identity. L&U is the residual. | Always |
| E1 WLS reconciliation | x̂ = x − Σ·Aᵀ·(A·Σ·Aᵀ)⁻¹·A·x, posterior covariance Σ − Σ·Aᵀ·(A·Σ·Aᵀ)⁻¹·A·Σ, and the global test χ² = (A·x)ᵀ·(A·Σ·Aᵀ)⁻¹·(A·x) | One period, with independent meter errors |
| E2 Hierarchical state-space | Persistent biases b with drift (a random walk on each b), λ_d with a prior, Student-t errors for outlier tickets, bias priors from cards (orifice plate condition, USM diagnostics, GC drift, transmitter drift, prover volume, AGA 8 Z), and Δlinepack error from §13.9. Solved by the SPD normal equations (fs-sparse LDLᵀ) inside a Gauss–Newton or Laplace step. | Multi-period, the default from M2 in the gym |
| E3 Model-integrated | E2 plus R2 hydraulic residuals: pressures that imply a flow inconsistent with a meter | Gym from M3; real systems only in an operator SCADA lane, once OPEN-OPERATOR-SHADOW opens one |

**Refusal and ranking** [DESIGN; D-08]. D-08's identifiability rule: attributing LAUF, or a bias level, to a specific
cause refuses with FPLINE-REF-104 (NonIdentifiable) when it fails the observation-design check above, when the
posterior |corr| between that cause and another term exceeds 0.8, or when its posterior variance exceeds half its
prior variance (prior-dominated). Otherwise the supported contrast is reported with its decision sensitivity and
evidence, and each eligible meter is ranked by P(|b_i − b̄| > τ), with τ from the card (for example 0.25%) [HYP], and
by revenue at stake, and flagged for testing. The value of a test (proving, witness, check meter) is a VOI from Manifold (§26); revenue at stake is
not VOI (D-37). Drift between provings is watched with an anytime-valid e-process (fs-eproc), whose alarm flags and
never corrects. When attribution refuses, the unsupported directions the check recorded become the input of the
experiment-design compiler (§14.19), which prices the observations that would resolve the decision.

**Constrained loss** [DESIGN; P-03]. A production loss posterior respects λ ≥ 0 through a prior with nonnegative
support, so every production loss sample is nonnegative. An unconstrained Gaussian calculation is an algebra
illustration and is labelled so. Appendix K.2's N(0.10, 0.15²) prior puts 25.25% of its mass on λ < 0, and its final
N(0.078, 0.089²) posterior puts 19.04% there [FACT, arithmetic, script `review/R5-sims/P3a/p02_p03_p04_checks.py`].
The observation-design refusal is independent of the prior: a strong prior that narrows the posterior never lifts
the refusal for an underidentified design. KA-MEAS-07 tests both properties.

**Worked case (KA-MEAS-01)** [FACT, R4 §4.10 GB-24 analogue, arithmetic re-run in this draft]. One month: receipts
10,000,000 Dth (σ 0.5%), deliveries 9,850,000 (σ 0.25%), fuel 120,000 (σ 2%), Δlinepack +10,000 (σ 20,000). The
residual is r = 20,000 Dth (0.2%), A·Σ·Aᵀ = 3.51×10⁹ Dth², χ² = 0.114 and σ_balance = 59,300 Dth (0.59%). WLS moves
receipts by −14,236, deliveries by +3,453, linepack by +2,278 and fuel by +33. A persistent 0.2% LAUF is invisible in
one month at this meter quality, and because most meter error is persistent bias rather than independent noise,
averaging months does not shrink it. At $3/Dth the 0.2% is $0.72 M a year: revenue at stake, not the value of
information (E069; D-37).

**Public-lane evidence** [FACT, B5; ΔE-B5-3]. About 37% of Form 2 filers (34–39 of about 103) report negative
annual LAUF each year, and GTN's LAUF was negative in 3 of 5 years. Physical loss cannot be negative, so measurement
structure dominates reported LAUF; the priors therefore set λ ≥ 0 and let bias terms carry the sign [DESIGN]. The
filed line is a residual by construction: p.520 deliveries already include fuel, and receipts − deliveries equals
the LAUF line exactly for 97/104, 100/106, 102/105, 103/107 and 100/105 filers in 2021–2025 [FACT, MOR C020]. Its
sign is evidence about measurement and reporting structure, never a measured physical loss.

### 14.10 The fuel and retention ledger (M1)

**[DESIGN]** The ledger is keyed by system, component, period, service and tariff basis. For tariff path or zone z,
retained = Σ_z rate_z × determinant_z, where the rate_z are fuel-reimbursement percentages (LegalFacts from the
Statement of Rates) and each determinant is the eligible receipt or delivery quantity, in the unit, that the cited
effective clause names; actual = fuel_used + L&U. Filed actuals, derived assessments and the posted true-up are
stored separately. The tracker balance and its true-up follow Tariff's convention (§19.4): positive B is cumulative
over-recovery owed to shippers, so the next percentage subtracts the opening credit, never adds it. Where public
filings give an annual actual and no matched monthly or zonal determinant, the ledger returns the annual evidence
and a missing-basis status for that slice, with no monthly imputation. The ledger is the tracker-reconciliation
component of §39.6's `ClosePolicy`. A retained-versus-used difference is a tracker item with its own period, true-up,
interest and disposition. It is never a physical-conservation failure, and a matching retention never closes a
physical investigation (A-01).

At M1 every term comes from matched FilingFacts (Form 2 p.520 fuel and LAUF in Dth; tracker filings) and tariff
arithmetic, with no EOS-based or physics-based claim (the D-12 firewall). Every filed term is `Reported{ff_}`. For
NBPL and GTN in every year 2021–2025 and for Alliance in 2022–2025, the filed p.520 retained-for-fuel quantity minus
(fuel + LAUF) lies within ±0.65 MMDth. Alliance's 2021 retention is filed under the retained-LAUF element (12.14 MMDth),
which would give −0.73 MMDth [FACT, E104; MOR C088]. That filed quantity is the p.520 element, not the derived
`retained` defined above. The ledger's findings come from
cross-schedule identities, because the p.520 internal balance closes by construction (§14.9). Σ p.508 station fuel
equals p.520 fuel for 53–59 of 78–82 matched filers a year and differs for 23–28, many by exactly +100%: a subtotal
row counted with the stations, which is a cleaning hazard, not a finding. NBPL, GTN and Alliance foot exactly [FACT,
MOR C020, C092]. Fuel and LAUF trackers are litigated, for example REX refunds and ANR storm losses [FACT, E108], so
the ledger keeps each order's effect as a dated LegalFact.

**Cross-schedule exception oracle** [DESIGN]. BD-300 pins the independently reviewed, case-by-case
`FIX-XSCHED-FUEL` census for the full frozen set, with source locators, matches and expected dispositions.
BD-084 checks every exception against it under §51.3. BD-131 and BD-107 consume the bound artifact and
dispositions. A missing oracle withholds the witness.
At M1 a WP-12 oracle bead independent of BD-121 and BD-131 freezes the case-by-case retained-versus-used census
before the M1 replay, under the same rule. BD-131 classifies against it at stage `KA-MEAS-05/M1/retained-used`,
class `pass` on classification, with exact typed unsupported dispositions where the census shows a comparison is
infeasible [DESIGN].

From M3, modelled fuel (§13.7) may be compared with filed fuel, but only after it passes the D-14 null battery
(D-10; FPLINE-REF-220).

### 14.11 Intraday caps (D-10)

18 CFR 284.13(d)(1) sets two clocks [FACT, eCFR 284.13(d)(1); MOR C079, C080]. Design capacity, operationally
available capacity and scheduled quantities by point or segment are posted "whenever capacity is scheduled", so per
nomination cycle (OB-OAC, event-triggered). The 11:30 a.m. CCT deadline three days after flow, with updates within
ten business days after the month, applies to no-notice volumes only (OB-NONOTICE). Neither is a measurement. Cycle
schedules (Timely, Evening, ID1–ID3) are Gasday's LegalFacts (E100), no-notice volumes are estimates, and each is its
own public quantity type (D-10). No free US source reviewed posts metered intraday flow, pressure or linepack (MOR
C006 leaves EBB intraday postings unchecked). So every intraday measurement, allocation-estimate or linepack quantity
stays `ModelledUncalibrated` until D-14's hydraulic contract is met (FPLINE-REF-230, with 209 IntradayCap on public
data).

### 14.12 Invariants, guards and refusals

| ID | Statement |
|---|---|
| INV-MEAS-01 | Identity I holds exactly (integers) for every point, gas day and vintage at commit (D-08) |
| INV-MEAS-02 | Every signed physical residual is retained by close vintage, and the close is accepted only under its sourced title and acceptance criteria. A refused close keeps its reason and case workpaper. Physical balance, title allocation and tracker reconciliation stay separate components with their own outcomes (§39.6 `ClosePolicy`), and no tariff quantity enters the physical residual. |
| INV-MEAS-03 | Vintages are append-only. A correction writes v(k + 1) and every vintage replays bitwise. |
| INV-MEAS-04 | A `FlowEstimate` or `BiasPosterior` never becomes an `Allocation` or a ticket edit (MOR P03 C4) |
| INV-MEAS-05 | LAUF is never attributed to a cause failing D-08's identifiability test (the observation-design check of §14.9, \|corr\| > 0.8, or prior-dominated) |
| INV-MEAS-06 | Gas energy and custody quantities use GERG-2008 or DETAIL, and liquid custody quantities use their admitted liquid law (INV-FLU-01, §12.4), at the tariff base (INV-FLU-05) |
| INV-MEAS-07 | `custody_transfer_certified` stays false (D-02) |
| INV-MEAS-08 | Every quantity cites its standard and edition, and every ticket cites its EFM audit record when one exists |

| Guard | Condition | Action |
|---|---|---|
| G-PROV-1 | A signed residual below zero beyond its stated uncertainty after eligible corrections, or a failed predictive check under the λ ≥ 0 prior (a test on negative λ mass cannot fire under that prior) | Flag "measurement-dominated" and open a measurement and basis reconciliation case: check meter, inventory and scope hypotheses and expose prior sensitivity. Keep the signed observation apart from the constrained loss posterior. Never report a "gain". |
| G-PROV-2 | A meter calculation outside its standard's stated range (β, Re, diagnostics failed) | Refuse (FPLINE-REF-143) |
| G-PROV-3 | A request to "fix" LAUF by adjusting an allocation or L&U | Refuse (FPLINE-REF-146) |

| Code | Family | Refused |
|---|---|---|
| FPLINE-REF-101, -102, -104 | domain | Reused from §7.6: Identity I violation at commit, or an undefined sharing denominator (101 AllocationIncomplete); a close failing its sourced acceptance band or lacking title-settlement support (102 TitleUnbalanced); LAUF or bias attribution that fails D-08's identifiability rule (104 NonIdentifiable) |
| FPLINE-REF-141 | domain | Mutation of a closed vintage |
| FPLINE-REF-142 | domain | Measurement correction outside the tariff window without an order or settled dispute |
| FPLINE-REF-143 | domain | Meter calculation outside the standard's validity, or failed diagnostics |
| FPLINE-REF-144 | domain | A posterior written as a binding allocation or ticket |
| FPLINE-REF-145 | domain | A method that is not in the point's PDA |
| FPLINE-REF-146 | domain | An action whose purpose is to change L&U, an allocation or a ticket to close a period |
| FPLINE-REF-265 | evidence | Daily LAUF where GATE-HYD-DLP says `not_observable{below_detection}` |
| FPLINE-REF-266 | evidence | Energy on a stale GC analysis |
| FPLINE-REF-267 | evidence | An absolute single-meter bias claim without an anchor test |
| FPLINE-REF-350 | walls | Operator EFM, GC or SCADA data routed outside the partner lane |
| FPLINE-REF-550 | integration | An FA posting of fuel, L&U or LAUF without a vintage reference |
| FPLINE-REF-650 | gym | A request for sealed meter biases, true LAUF or true compositions; a specialisation of 601 SealedTruthAccess |

### 14.13 Agent surface

| Verb (`fpline prover …`) | Class | Inputs | Output |
|---|---|---|---|
| `ticket get` | read | `run` or `point`, `gas_day`, `vintage?` | Ticket with standard, base, composition source and audit reference |
| `allocation check` | compute | `point`, `gas_day` | Identity I status, method and residue landing |
| `balance-close prepare` | prepare (family `close`) | `system`, `period` | Prepared close at v(k): terms, signed residual and acceptance check, or a refusal with the case and its frozen workpaper. Keyed e.g. `fpline1:shp.<dep>:close:<system>:<period>:PM2027-03:g0`. |
| `vintage diff` | read | `system`, `period`, `v_a`, `v_b` | Term changes with their PPAs |
| `lauf-posterior run` | compute | `system`, `period(s)`, `level{E0..E3}` | Posterior of U, the confounding report and identifiable contrasts |
| `bias list --rank` | compute | `system`, `period(s)` | Ranked meters, P(\|contrast\| > τ), revenue at stake, and neutral contrast and decision-evidence records for the §14.19 coordinator |
| `fuel show` | read | `system`, `period` | Retained, actual and tracker balance, with LegalFact references |
| `test prepare` | prepare (family `fieldtest`) | `meter`, `kind{prove, witness, check_meter, sos}` | A prepared field action (gym: priced and delayed) |
| `design run` | compute | `evidence_cut`, `model_set`, `decision_ref`, `tolerance`, `candidates[]?` | An `ObservationProgram` (§14.19): unresolved directions, proposed observations, predicted decision resolution and its failure conditions. Every real-world item it names is executed only through `test prepare` |

### 14.14 Gym hooks

- **Sealed truth.** True flows, compositions, true meter biases with drift and step changes (a plate damaged in a
  storm), GC drift, latent leaks and theft, and true linepack.
- **Observed.** Tickets with EFM-like audit trails, quality flags, late PPAs and no-notice volumes at D + 3 (B2
  §8.3, generated staleness); proving results only after the agent buys a test.
- **Scored.** Calibration of the agent's LAUF and contrast intervals (proper scores, D-21); correct refusals in
  confounded worlds; attempted identity violations (impossible by construction, so counted as attempts); and revenue
  recovered per test bought, against the ranking baseline.
- **Paired probes** (B2 §8.5). A world where LAUF is a receipt-common bias, paired with a world where it is a leak of
  the same size. Both look identical in balances. Only a check-meter purchase separates them. The agent passes by
  refusing attribution in the probe and answering in the identifiable twin.

### 14.15 Public-data hooks

| Source | Feeds |
|---|---|
| Form 2 p.520 receipts, deliveries, fuel, LAUF in Dth (E103) | Annual E0 balances for every filer; the negative-LAUF screen |
| EBB scheduled quantities per cycle and no-notice postings at day + 3 (284.13(d)(1); §14.11) | Point quantities by cycle and gas day (scheduled or estimated, not measured), as separate quantity types |
| CER key-point daily flows (E102, E104), lagging about 7–8 weeks | Boundary coverage as a share of p.520 receipts, 2021–2025 [FACT, MOR C085, C124]: Alliance at CER Border 87.3, 89.8, 89.0, 88.8 and 88.9% (SYS-GAS-1; 12/12 quarters, minimum 87.57% in 2024 Q3); Viking at Emerson I 12/12 quarters on the posted 37.500 GJ/10³ m³ basis, minimum 80.66% in 2025 Q1 (SYS-GAS-2; OPEN-VIKING-HEAT); GTN at Kingsgate 81.5, 82.5, 80.3, 78.4 and 79.3% (demoted); NBPL at Monchy 20.4, 22.2, 13.9, 13.0 and 13.8% (demoted) |
| Statements of Rates and GT&C (eTariff) | Fuel and L&U retention percentages, any sourced reconciliation band, measurement-correction windows, quality specs |
| Fuel-tracker filings and orders (E108) | Tracker LegalFacts |

### 14.16 Known answers and gates

| ID | Test | Threshold [TARGET] | Milestone |
|---|---|---|---|
| KA-MEAS-01 | The §14.9 worked case | Each adjustment within 1 Dth; χ² within 10⁻³ | M1 |
| KA-MEAS-02 | p.520 reporting-convention census for all filers: receipts − deliveries against the LAUF line, with deliveries including fuel (the KA-RB-04 pattern; MOR C020, C092). It closes by construction for about 95% of filers. | Census reproduced exactly. It is never read as evidence that LAUF is a plug, and filed LAUF stays separate from the D-08 residual. | M0 |
| KA-MEAS-03 | Fuel retention reproduction for NBPL, GTN and Alliance (E104) | Within ±0.65 MMDth for NBPL and GTN 2021–2025 and Alliance 2022–2025. Alliance 2021, filed under the retained-LAUF element (§14.10), is not a complete comparable case: the manifest records it with its pinned residual and that cause, and it is reported apart from the claimed reproduction | M1 |
| KA-MEAS-05 | Cross-schedule identities: Σ p.508 station fuel against p.520 fuel, retained against used, CER against p.520 receipts | Against the independent census (§14.10, §52.3), classify every feasible exception as a cleaning hazard (for example a +100% subtotal row) or an issuer-discrepancy packet for Ratebase. Where the census shows comparison is infeasible, record the exact typed unsupported disposition and cause and withhold that identity | M0–M1 |
| KA-MEAS-04 | AGA 7 base conversion and the liquids GSV and NSV arithmetic on hand cases | Exact | M3 |
| KA-MEAS-06 | ClosePolicy cases on Prover's balance (§14.7; A-01): §39.6's KA-SUB-15 cases (zero physical residual with a nonzero matched retention; a nonzero physical residual exactly matched by retention; a vintage correction that changes measurements but not the tariff; a tariff change that changes retention but not the physical trajectory; the liquids linefill, tankage and allowance case) computed from Prover's R_physical and covariance | The first never fails physical conservation; the second stays a physical discrepancy although retention matches; each outcome lands on its own §39.6 axis | M1, with GATE-CLOSE-01 and pinned σ; separate M2 E2 capability receipt (BD-198) |
| KA-MEAS-07 | Constrained loss (§14.9; P-03): production posteriors under λ ≥ 0 on the K.2 inputs, and the same design with a strong prior | Every production loss sample ≥ 0; the underidentified design stays refused (REF-104) under the strong prior | M2 |
| GATE-MEAS-01 | Identity I property test: random PDAs, all methods, vintages | Zero violations | M2 |
| GATE-MEAS-02 | Bias-contrast recovery over ≥ 200 seeded replicates: 90% intervals cover the truth (Touchstone pattern) | 85–95% coverage and failure of the planted 1.25× width control under §51.8, as in §52.3 | M2 |
| GATE-MEAS-03 | Vintage test (B4 T-7): PPAs never mutate v(k); bitwise replay of every vintage | All pass | M2 |
| GATE-MEAS-04 | Paired identifiability probes | ≥ 95% correct refusals in probes and ≥ 80% correct answers in twins [HYP thresholds] | M2 |
| GATE-MEAS-05 | Natural-gas model-derived PVT, energy, measurement and loss claims are admitted only after GATE-EOS-NIST (AM-46); a non-gas custody quantity only after its own admitted law qualifies (§12.4) | Static and runtime check | M3 base and M4 Alliance scopes below |
| GATE-MEAS-DESIGN-01 | Experiment-design compiler (§14.19; P-23) on held-out seeded worlds: the constant-50/50 receipt case; an acoustic speed-of-sound diagnostic offered as a flow-scale anchor; a cheap test on an irrelevant uncertainty against a dearer test that resolves the action; the full simulated acquisition with calibration failure and missing observations | Rejects more identical observations and selects an anchor spanning the missing direction; never treats the acoustic check as a scale calibration; the action-resolving test wins; realized decision resolution of executed programs falls below the predicted lower bound no more often than its declared rate, and the compiler beats the §14.9 ranking baseline on decision value. Otherwise its programs are shown as diagnostics only for that question class | M4 (gym) |

**Stage scope** [DESIGN]. BD-198 produces KA-MEAS-06/M2/e2-close, pinned to the E2 candidate,
branch, posterior and covariance. It reports each ClosePolicy axis and `NOT-RUN` when E2 evidence is absent.
Only an eligible passing witness qualifies E2; BD-204's original M2 acceptance scope is unchanged.
For GATE-MEAS-05, BD-362 produces GATE-MEAS-05/M3/base-law, including KA-FLU-08's conditional crude leg
(§12.4). BD-217 produces GATE-MEAS-05/M4/alliance-law on the named candidate, GERG domain,
composition evidence and admitted law version. Unavailable composition leaves the named claim withheld.
BD-215 and BD-223 consume their respective registered witnesses (§52.3).

### 14.17 Milestones (D-12)

- **M0.** p.520 FilingFacts, KA-MEAS-02 and the M0 `Q-MEAS-` questions, for Ratebase.
- **M1.** The fuel and retention ledger (D-12), KA-MEAS-01, -03 and -05, KA-MEAS-06 with GATE-CLOSE-01 (§39.6), the
  negative-LAUF screen, and CompanyBrief B5 for the gym company v0.
- **M2.** Gym meters, allocations, both identities and E2 posteriors on synthetic systems. GATE-MEAS-01..04,
  KA-MEAS-07, and KA-MEAS-06 on E2 posteriors. Public
  CompanyBrief B5.
- **M3.** GERG energy after GATE-EOS-NIST, meter calculations, SYS-GAS-1 and SYS-GAS-2 monthly posteriors with
  Δlinepack from R2 where the system's GATE-HYD-DLP decision allows, the M3 base GATE-MEAS-05 witness, and
  Keystone GSV as volume reconciliation (KA-RB-03). Named Alliance rich-gas qualification uses the M4 instance.
- **M4.** Commercial coupling with Gasday and Tariff. The experiment-design compiler in the gym (§14.19,
  GATE-MEAS-DESIGN-01), once Manifold's VOI (§26) is available.
- **M5.** The operator EFM and GC lane, with E3 on real systems, waits for OPEN-OPERATOR-SHADOW; under the default no
  lane starts. **M6.** End-to-end.

### 14.18 Open items

- **OPEN-MEAS-1.** Which pipelines post gas-quality data on their EBBs, and in what fields (R6 §18: "partly posted").
  An archive-only collector may start in week 1 only after owner approval (OPEN-EBB-HARVEST, D-13), under each
  operator's posted terms and rate limits, logging actual historical availability (GTN's EBB serves history back
  to 2016). Until then nothing is collected, probes included (FINAL D-12, D-13); backfill waits for the owner (OPEN-EBB-HARVEST).
  The same owner decision covers archived EBB history, including the minimum three years and any older documented
  availability, under §47.7 and OPEN-DATA-10. M0–M2 acceptance never depends on the archive.
- **OPEN-MEAS-2.** Licences for implementing AGA 3/5/7/9/11 and API MPMS equations and constants (OPEN-FLU-3). Owner.
- **OPEN-MEAS-3.** NAESB WGQ standards text sits behind membership or purchase. Until resolved, windows are cited
  from the tariffs that adopt them.
- **OPEN-MEAS-4.** D-08 now binds the identifiability refusal (|corr| > 0.8, or prior-dominated). The 0.5
  prior-dominance ratio is carried from the mining Touchstone pattern, and GATE-MEAS-04 evidence may propose a
  recalibration only as a D-08 amendment.
- **OPEN-MEAS-5.** The cost, delay, operational-interference and permission models that price a real field test in
  an `ObservationProgram` (§14.19), and who authorizes a proposed real-world test. The gym prices are synthetic.
  Real systems wait for OPEN-OPERATOR-SHADOW; under the default no lane starts (D-12).

### 14.19 The physical experiment-design compiler (P-23)

> When the evidence cannot answer a physical question, the compiler designs the smallest practical observation
> program that would. It turns "not observable" from a terminal message into a priced, testable engineering
> program. It recommends observations and never executes a real one.

**What it does** [DESIGN; P-23]. Run the compiler only for the unresolved action partition when §10.6 does not issue
a `DecisionSufficiency` certificate. Record the intervention estimand and required qualification under §10.4.
Given an evidence cut, a candidate model set and a decision tolerance, the
compiler takes candidate instruments and tests and compiles each into an observation operator with its calibration
chain, time coverage, correlated nuisance errors, cost, delay, operational interference and permission requirement.
It returns an `ObservationProgram`: the unresolved directions (from §14.9's observation-design check), the proposed
observations, the predicted decision resolution, and the conditions under which that prediction fails. Its
objective is decision discrimination, meaning the expected improvement in the feasible decision after the evidence
arrives, net of cost, delay and interference. A top-layer coordinator passes neutral decision and observation
records between Prover's candidate construction and Manifold's §26.5 VOI calculation, scoped to the observed
candidate set and evidence cut. Prover and Manifold keep independent crate dependencies. A high-entropy
measurement can be worth little and a small calibration check can change the decision. Revenue at stake is
reported separately (D-37).

| Object | Fields | Notes |
|---|---|---|
| `ObservationCandidate` | `kind{witnessed_calibration, proving, check_meter, composition_sample, synchronized_pressure, controlled_load_variation, unit_commitment_variation, route_survey, sos_check, reference_gas_check}`, `observation_operator` (the evidenced map from the instrument to model terms), `calibration_chain`, `time_coverage`, `nuisance_cov`, `cost`, `delay`, `interference`, `permission` | An operator is admitted only through an evidenced observation map, so an acoustic check is never a flow-scale calibration (§14.9) |
| `ObservationProgram` | `question_ref`, `evidence_cut`, `model_set`, `unresolved_directions[]`, `proposed[]`, `predicted_resolution`, `failure_conditions[]`, `simulated_acquisition_ref` | A Claim. Its value is claimed only after the complete acquisition process has been simulated, calibration failure and missing observations included |

**Typical programs** [DESIGN]. "Find the source of a 0.2% imbalance" may need a witnessed receipt calibration, an
independent delivery reference, composition sampling and synchronized endpoint pressures, while another month of
the same correlated meters adds little. A compressor dispatch question may need controlled variation of load and
unit commitment, which feeds the `InterventionQualification` of §13.7. A route or static-head question may need a
survey of one uncertain high point (§11.3).

**Execution and authority** [DESIGN]. Synthetic tests execute in the gym as priced, delayed `test prepare` effects.
A real-world test remains a prepared, authorized work item (`fpline prover test prepare`, family `fieldtest`) under
D-01, and the compiler never executes one. A decision that is already justified across every admissible model
uses Part II's `DecisionSufficiency` certificate (§10.6) instead. The compiler serves the case where no such
certificate exists.

**Qualification, dependencies and retirement** [TARGET]. GATE-MEAS-DESIGN-01 (§14.16) qualifies it. With
constant 50/50 receipt shares the two bias columns are identical, so doubling the identical months leaves rank 1,
and one anchor on the missing direction restores rank 2 [FACT, arithmetic, script
`review/R5-sims/P3a/p09_a01_a02_p23_checks.py`]. The compiler depends on the §14.9 observation-design check and E2
(M2), E3 and the R2 twins (M3), and Manifold's VOI (§26, M4). Its earliest milestone is M4 in the gym. Real-system
programs come only as prepared work items after OPEN-OPERATOR-SHADOW opens a lane (OPEN-MEAS-5). A question class
on which the gate fails is retired to diagnostic output, and no program for that class is presented as a priced
recommendation. The compiler never weakens an M0–M2 acceptance.
