## 21. Pigtrap and Girth: integrity evidence and the integrity belief ledger

**Citations carry CFR editions [FACT, eCFR versioner, read 2026-11-27].** `[FACT, eCFR 192.933(d)]` abbreviates
`RegulationText{49 CFR 192.933(d), ecfr_edition: T49@2026-11-12}`, the Title 49 issue the eCFR reports current to
2026-11-25; 40 CFR cites (§24) are T40@2026-11-20, and any other edition is named. Section amendment dates are the
versioner's (192.933, .714, .939: 2026-03-16; 192.624: 2026-08-03; 192.631: 2017-03-24; 195.452: 2023-08-01). Each
load-bearing cite is a `registries/reg_citations.toml` row with its quoted span and `text_sha256` (IW-08, §22.10);
MOR C118 re-verified the §21–§22 quotes at this edition. FR status is from the FR API, 2026-11-27. Paywalled
standards (ASME B31G, B31.8S, API 579, API 1163, API RP 1130/1175/1167) were *not* read: claims about them are `UNV`,
pinned by OPEN-SAFE-2. Worked numbers are "planning quickie, single run" on stated inputs.

**Pending rule [FACT, FR API, docket PHMSA-2025-0019].** The repair-criteria NPRM (RIN 2137-AF44; 91 FR 42272,
2026-07-08; comments closed 2026-09-08; not in force) would revise 192.711, .712 and .714, remove .713, and cut
192.933 to "An operator must comply with the requirements in §§ 192.712 and 192.714 in evaluating and responding to
anomalies discovered on covered segments." For liquids it adds 195.407, .415 and .453 and reserves 195.452(h). GPAC
and LPAC meet on it 2026-12-02/03 (91 FR 73637). Rows it touches carry `regime_pending`; the floor stays on the
edition in force (§22.10; OPEN-SAFE-7; Part VII RISK-02).

### 21.1 Purpose, readers and verdict

Pigtrap is the intake for integrity evidence. Girth is the belief ledger built over that evidence, on the linear
referencing that §11 Alignment owns. They answer what we know about this pipe, by what method, how fresh and how
good for each threat; which records are traceable, verifiable and complete (TVC) and which are weighted
alternatives; which threats interact or are unexamined; and what integrity-evidence debt an OPID carries on public
bytes. **Reader questions for §21–§24 [DESIGN, IW-03]** are `registries/questions.toml` rows. Each recipe uses the
section's read and compute verbs and stops at the first `prepare` or `record` step (§44.3).

| Q-id | § | Reader | Question (slots) | Recipe | Milestone |
|---|---|---|---|---|---|
| Q-SAFE-01 | 21 | integrity engineer, agent | What capable assessment last examined {threat} on {route range}, and how fresh is it? | `girth threat-matrix show` | M1 |
| Q-SAFE-02 | 21 | integrity engineer | Does {tool cell} meet its sizing spec against true depth, on how much independent unity evidence (runs, digs, reference calibrations, pairs)? | `girth unity run` | M4 |
| Q-SAFE-03 | 21 | integrity engineer | Which features matched across {run 1, run 2}, and what growth do the matches support? | `girth alignment run` | M4 |
| Q-SAFE-04 | 21 | engineer, counsel | Which records behind {segment}'s MAOP are TVC, and what 192.624 clock runs? | `girth reconfirmation show` | M1 |
| Q-SAFE-05 | 21 | acquirer, regulator | What integrity-evidence debt does {OPID} carry, and what is not observable? | `girth profile show`, `company show --brief --section B6` | M2 |
| Q-SAFE-06 | 22 | integrity engineer, agent | What is the PFP of {feature} by each admissible method and basis? | `hoop check-calc run` | M1 |
| Q-SAFE-07 | 22 | integrity engineer, agent | Which response class does {procedure} give {feature set}, and when does each clock expire? | `hoop classification run`, `reg show` | M2 |
| Q-SAFE-08 | 22 | IM programme owner | Which of my anomalies has a running 192.933 clock, on which CFR edition? | `hoop assessment-plan run`, `reg list --pending` | M2 |
| Q-SAFE-09 | 22 | agent, §26 | How much does a dig, re-run or restriction change expected harm and cost over {decision interval}, for the same first-passage event the gym scores? | `hoop risk list --sort` | M4 |
| Q-SAFE-10 | 23 | CRM owner | Which 192.631 or 195.446 obligations apply to {control room}, and when is each due? | `console crm-calendar show` | M1 |
| Q-SAFE-11 | 23 | gym operations agent | Is there a leak on {segment} in {window}, at what confidence? | `console lds run` | M4 |
| Q-SAFE-12 | 23 | gym operations agent | Has rupture identification started the 30-minute RMV clock on {segment}? | `console rupture check` | M3 |
| Q-SAFE-13 | 23 | OQ owner, agent | Does {work order} have a qualified crew on {date}? | `tailboard feasibility check` | M1 |
| Q-SAFE-14 | 23 | agent, counsel | Is {event} reportable, under which criterion, and by when? | `tailboard reportability check` | M1 |
| Q-EMIS-01 | 24 | agent, GHGRP lead | How much does blowing down {section} from {p₁} release, and how much would pulldown avoid? | `blowdown estimate run`, `blowdown pulldown run` | M3 |
| Q-EMIS-02 | 24 | GHGRP lead | What does Subpart W require for {facility} in {RY}, under which edition? | `blowdown subpart-w run`, `reg show` | M3 |
| Q-EMIS-03 | 24 | agent, analyst | Does {system}'s methane balance close for {period}, and is the residual identifiable? | `blowdown screen run` | M4 |

**Verdict that binds this section [FACT, B6 §0, §11].** H-B6-1 (integrity determinations as the wedge) is refuted.
There is no public ILI, dig, CP or unity data (E050). 192.712(b)(1) makes a less conservative remaining-strength
method a PHMSA advance-notification event. In 2025 probabilistic risk models covered 15% of HCA miles, at 43 of 489
operators (B6 Q8). H-B6-2 (an evidence-state ledger with capped claims) survives, amended. B7's D-33 restates it: a
thin public evidence profile keyed by OPID, reporting scope and vintage, with unasked fields `not_observable` and
never zero; feature, growth and leak-detection models only in capped synthetic studies with sealed feature truth; and
site engineering of record and live controller outputs out of scope through M6.

**Claim-strength ladder for §21–§24 [DESIGN, B6 §8.2].** Every output of these four sections carries one level.

| Level | Meaning | Allowed in |
|---|---|---|
| S0 Evidence state | E005 knowledge state (known, estimated, unknown, conflicted, stale, not_observable, redacted, indeterminate, not_applicable), plus freshness and byte locator | all worlds |
| S1 Derived statutory | A formula on attested inputs (PIR, Barlow, B31G check-calc, interval arithmetic). Its colour is the weakest input's. It always renders as "evidence for {role}" | all worlds; on real systems only over operator-attested or public inputs, as intervals when an input is a prior |
| S2 Modelled-uncalibrated | PoF, growth, crack life, leak probability, threat-interaction likelihood | `Sim` only, as capped synthetic studies on sealed feature truth (D-33); in `Shadow*` and `Live` an S2 request is FPLINE-REF-230 |
| S3 Modelled-calibrated | After a site calibration gate: unity pairs, scored registered forecasts, coverage in band | post-M6 only, on a separate owner decision with operator authority, partner data, independent site validation and D-04/D-35 (D-33; OPEN-SAFE-3) |
| Never | MAOP of record, fitness for service, HCA/MCA/class designation, compliance status, return to service, "no leak", "not reportable" | no world, no build |

**Why a ladder and not a confidence score [DESIGN].** A scalar confidence lets a well-calibrated model buy its way
past the human determiner that the rule names: 192.712(f) "reviewed and confirmed by a subject matter expert",
192.712(g)(18)–(19) approval by "responsible operator management", and 192.933(d)(1)(vi) "the person designated by the
operator" [FACT, eCFR]. A level is a type, so the render layer can refuse by construction. The alternative (a
numeric confidence with a release threshold) was rejected because a threshold is a policy someone eventually lowers.

### 21.2 Doctrine

- **Software never edits the record of MAOP, the pipe tally or an attested interpretation [DESIGN].** Girth's L1
  layer (§21.6) is a set of signed human acts. The system proposes alternatives and their weights; the integrity
  engineer attests. This transplants mining's Strata rule "software never edits L1" (MP §13.2) [FACT, MP L1690].
- **Method = measurand [DESIGN, R3 §3(10)].** MFL depth, UT wall-thickness depth and field laser-scan depth are
  different quantities with different error models. A change of tool generation or vendor is a covariate, never a
  silent continuation of a series. G-PIG-1 refuses arithmetic that mixes measurands without a declared bias term.
- **Censoring is modelled, not filled [DESIGN].** Four observation states stay distinct: a reported feature below the
  reporting threshold (left-censored, likelihood P(d < d_rep), never a substituted value such as d_rep/2; G-PIG-2); a
  reviewed run with no call; a span the run did not cover; and a degraded or missing channel. A no-call likelihood
  integrates the declared coverage, detection, reporting and identification process, and an uncovered span stays
  unobserved, never "no feature".
- **Silence is not completeness [FACT→DESIGN, B6 Q6].** The PHMSA annual report asks about incomplete MAOP records
  only for HCA, MCA and Class 3/4 miles: 54,093 miles in 2025, of which 9,077 (16.8%) were incomplete. It never asks
  about the other 244,580 Class 1/2 miles. Those render `not_observable{not_collected}` (INV-SAFE-08).
- **Detection capability is threat-specific [DESIGN, R4 §2.10].** A clean MFL run is strong evidence against deep
  general corrosion and nearly no evidence against tight axial cracks. Each "no call" carries a likelihood ratio per
  threat (§21.7), and an LR near 1 renders as "not examined by a capable method".

### 21.3 Pigtrap: evidence intake records

Every record is append-only and bitemporal (valid time and record time, §9). It carries a byte locator, a SHA-256 of
its source, a knowledge state and a confidentiality lane (CEII or SSI where applicable, INV-OT-04).

**ILI runs by tool type [DESIGN; detection roles are industry practice, UNV against API 1163 text].**

| Tool | Measurand | Detects well | Weak or blind for | Performance spec fields |
|---|---|---|---|---|
| MFL axial-field (high-resolution) | Magnetic flux leakage, metal-loss depth and length | Volumetric metal loss (general, pitting) | Axially narrow features and axial cracks (field parallel to the defect) | POD at depth threshold, POI per feature class, sizing tolerance (e.g. ±10% wt at 80% certainty), reporting threshold, speed window |
| MFL circumferential / transverse-field (TFI) | Flux leakage with circumferential field | Axially oriented narrow metal loss, selective seam weld corrosion, some seam anomalies | General shallow corrosion sizing; tight cracks | as above |
| UT wall measurement (UT-WM) | Ultrasonic time of flight, direct wall thickness | Wall loss with direct thickness, laminations | Needs liquid couplant (liquids lines, or gas in a slug); weak on crack-like features | thickness tolerance, coverage %, sensor-loss % |
| UT crack detection (UT-CD, shear wave) | Angled ultrasonic reflection | Axial cracks, SCC colonies, seam cracks | Couplant needed; depth sizing bins, not continuous | crack depth bins, length tolerance, POD by depth bin |
| EMAT | Electromagnetic acoustic transduction, no couplant | Cracks and SCC in gas lines; coating disbondment | Small pitting | as UT-CD |
| Geometry / caliper | Internal radius | Dents, ovality, wrinkles, buckles | Metal loss, cracks | dent depth tolerance, strain-estimate method |
| IMU / XYZ mapping | Inertial centreline and curvature | Bending strain, movement between runs (geohazards), location | Wall condition | curvature and position tolerance |

`IliRun{ili_id, route_id, launch_measure, receive_measure, tool_type, tool_generation, vendor, run_date,
report_date, perf_spec{pod_curve_ref, poi_by_class, sizing_tol{abs, certainty}, reporting_threshold},
speed_profile_ref, sensor_loss_pct, data_quality_report_ref, api1163_validation_level, lane}`. The edition of API 1163
incorporated by reference is the 2nd edition, April 2013 (reaffirmed August 2018 in 192.7) [FACT, eCFR 192.7, 195.3].
The record stores the edition the vendor claims; it never assumes the IBR edition.

`IliFeature{anom_id, ili_id, odometer_ft, clock_pos, depth_pct_wt | depth_bin, length_in, width_in, feature_class
(general, pitting, axial grooving, circumferential grooving, pinhole, slotting; crack-like; dent; manufacturing),
censored: bool, reported_interaction_group}`. The ANOM- prefix is the system id; the vendor's feature number is kept
as an attribute. `WeldAlignment{ili_id, matched_welds[(odometer, girth_weld_id)], agm_matches, residual_cov}` maps
odometer to station (§21.5).

**CP surveys and indirect inspection [FACT for cadences, eCFR 192.465; criteria, eCFR Part 192 Appendix D].**
- `CpReading{test_station_id, measure, date, potential_mv_cse, mode: on | instant_off | native, ir_drop_corrected}`.
  Appendix D criteria include −0.85 V CSE with current applied, a 300 mV shift, and a 100 mV polarization shift. The
  record names the criterion the operator's procedure uses; Pigtrap never picks one.
- `RectifierRead{rectifier_id, date, volts, amps, remote | onsite}`. 192.465(b)(1): six inspections each calendar year
  at intervals not exceeding 2½ months; (b)(2): a physical inspection of remotely read rectifiers each calendar year
  at intervals not exceeding 15 months. 192.465(a): an annual CP test at intervals not exceeding 15 months.
- `CloseIntervalSurvey{cis_id, start_measure, end_measure, spacing_ft, on_off_pairs_ref, interrupt_cycle}`, and
  `CoatingSurvey{method: DCVG | ACVG | PCM, indications[measure, %IR or dBµV, severity]}`. 192.917(b)(1)(xxiv)(B)
  and (F) name CIS and DCVG/ACVG among the data an operator must integrate [FACT, eCFR 192.917].

**Digs and NDE.** `Dig{dig_id, measure_range, reason: ili_call | ecda | opportunistic | repair | 192.607_test,
coating_condition, soil_ref, nde[method: laser_scan | ut_grid | pit_gauge | paut | mpi | iwex, measurand,
tolerance], field_features[], material_tests[], photos_ref}`. 192.933(e) requires in-situ crack examination with
technology "validated to detect tight cracks (equal to or less than 0.008 inches crack opening)", naming IWEX, PAUT
and UT [FACT, eCFR 192.933(e)].

`UnityPair{anom_id, dig_id, ili_measurand, field_measurand, d_ili, d_field, l_ili, l_field, match_quality}`. A
unity pair is the only evidence that calibrates a tool against the pipe. `RepeatRunPair{anom_id_1, anom_id_2,
match_cost, d_1, d_2, Δt}` is the only evidence that calibrates growth.

**Hydrotests.** `Hydrotest{test_id, measure_range, date, medium, test_pressure_psig_at_low_point,
test_pressure_at_high_point, duration_h, spike{pressure, duration_min}?, chart_present, deadweight_log_present,
failures[], records_tvc_state}`. The ratio of test pressure to MAOP is a Claim at each station, because elevation
changes the pressure along the test section (§13 hydrostatic head). **Material and records.**
`MaterialRecord{segment_ref, attribute ∈ {od, wt, seam_type, grade, ys, uts, cvn}, value, source: mtr |
purchase_order | as_built | 192.607_test | assumed, tvc: {traceable, verifiable, complete}, test_locations}`.
192.607(b) requires records of diameter, wall thickness, seam type and grade to be "maintained for the life of the
pipeline and be traceable, verifiable, and complete" [FACT, eCFR 192.607(b)].

**MAOP reconfirmation inputs.** `MaopBasis{segment_ref, method_of_record ∈ 192.619(a)(1)–(4) | (c) | (d) | 192.624
method 1–6, test_ref?, class_location_factor, records_state}` is attested by the operator and never derived by
Pigtrap. 192.624(a) defines the reconfirmation population: records not TVC in an HCA or Class 3/4 location; or MAOP
set under 192.619(c) at ≥30% SMYS in an HCA, a Class 3/4 location or a piggable MCA. 192.624(b) requires 50% of that
mileage by 2028-07-03 and 100% by 2035-07-02 [FACT, eCFR 192.624].

**Patrols and leak surveys.** `Patrol{route_range, date, method: walk | drive | fly | remote_sensing, findings[]}`
and `LeakSurvey{route_range, date, instrument, detection_limit, findings[]}`. 192.705(b) sets maximum patrol
intervals by class (for example Class 1/2 away from crossings: 15 months, at least once each calendar year).
192.706 sets transmission leakage surveys at intervals not exceeding 15 months, at least once each calendar year
[FACT, eCFR]. A survey that finds nothing is a detection-limited observation, never `no_leak_claim` (INV-EMIS-06).

### 21.4 Unity plots and tool-performance posteriors

For each (tool type, generation, vendor, Girth corrosion domain) cell, Pigtrap fits a measurement model from unity
pairs [DESIGN]:

  d_ILI = α + β·d_true + e,  e ~ N(0, σ_e²),  with d_field = d_true + u,  u ~ N(0, σ_u²) from the NDE method.

- Fit by errors-in-variables (Deming) regression, because field NDE is not error-free. Ordinary least squares of
  field on ILI would bias β toward zero by the reliability ratio σ_true²/(σ_true² + σ_e²).
- **The spec check is a coverage test on a declared population, not a pair count [DESIGN; P-15].** A spec "±10% wt
  at 80% certainty" claims that at least 80% of features in a declared population have ILI depth within 10% wt of
  *true* depth. The qualification population is bound to its error structure,
  `QualificationPopulation{cell, runs[], digs[], reference_methods[], reference_calibrations[]}`, and field NDE depth is
  a measurement of latent true depth with its own error u (above), never truth.
  - *Exact binomial check, where its model holds.* A cell is accepted when the one-sided 95% Clopper–Pearson lower
    bound on k/n (k = pairs with |d_ILI − d_field| ≤ 10% wt) is ≥ 0.80, *only* for an experiment whose pairs are
    independent trials with a common success probability: one pair per independent run and dig, and reference error
    independent of tool error. The limits invert the binomial distribution function in the number of trials [FACT,
    NIST/SEMATECH Dataplot, "Confidence Limits for a Proportion", read 2026-11-28], and that distribution is the law
    of independent trials. With n = 25 this needs k ≥ 24: the bound is 0.8239 at k = 24 and 0.7690 at k = 23 [FACT,
    planning quickie, script `review/R5-sims/P3c/p15_cluster_unity.py`].
  - *Cluster-aware check, otherwise.* Pairs sharing a run, dig, analyst or reference calibration are not independent.
    The check then propagates reference uncertainty to latent true depth through a hierarchical model with run, dig
    and reference-calibration effects. Its coverage procedure must have qualified frequentist behaviour: false
    acceptance ≤ 5% at the specification boundary on simulated clustered populations (KA-PIG-06). The evidence
    counted is effective independent information, never raw pairs. Extreme counterexample: 25 perfectly dependent
    pairs all pass, so the pair-level bound is 0.8871 and appears to pass. They hold one independent success, whose
    bound is 0.05. In the script, the true within-tolerance share is 0.70, below the 0.80 spec, and 90% of the error
    variance is a shared run effect. Twenty-five pairs from one run then pass the pair-level rule in 44% of
    experiments, against 0.14% when the 25 pairs come from 25 runs [FACT, planning quickie, script; inputs assumed].
  - *Agreement is not accuracy.* A bias shared by the tool and the reference, such as a common nominal-wall error in
    both % wt depths, cancels in d_ILI − d_field. In the script, 99% of pairs agree within 10% wt while only 75% lie
    within 10% wt of true depth [FACT, planning quickie, script; inputs assumed]. A spec claim against true depth
    therefore needs a reference with a declared calibration chain or an independent reference method.
  - A cell with too little independent evidence, or with an unqualified reference, renders
    `estimated{spec_unverified}`. A request to state it verified against true depth is FPLINE-REF-104
    `NonIdentifiable`.
- **Selection bias in unity data [DESIGN].** Digs are chosen on ILI calls, so unity pairs over-sample called, deep
  features. They identify sizing error for the evaluated population of called features, with uncertainty grouped by
  run or dig where observations share error. They do not identify the probability of detection (POD) for missed
  ones. POD needs a sampling frame that includes eligible no-call locations, reference detection coverage at them and
  a supported inclusion mechanism. A dig label (opportunistic, ECDA, repair-adjacent) supplies none of these by
  itself. Without them, or outside the supported population, POD is refused as non-identifiable (FPLINE-REF-104
  `NonIdentifiable`, §7.6).
- **Regression to the mean is expected, not a vendor defect [FACT, R3 §3(10), GB-11-P, illustrative].** With true
  depths N(25, 10²) %wt and σ_e = 7.8 %wt, the conditional slope is b = 100/(100 + 61) ≈ 0.62. A 60% wt call then has
  expected true depth 25 + 0.62·35 ≈ 47% wt. Digs on reported depth will "find the tool over-calls" even for an
  unbiased tool. The posterior is used to *add* digs (§22.6); it never lowers a floor class (INV-SAFE-02).
- 192.712(e)(1) requires operators to "explicitly analyze and account for uncertainties in reported assessment
  results (including tool tolerance, detection threshold, probability of detection, probability of identification,
  sizing accuracy … and unity chart plots or equivalent …)" [FACT, eCFR]. Pigtrap stores exactly these objects.

### 21.5 Run-to-run matching and growth

**Odometer to station.** Between matched anchors (girth welds, above-ground markers, valves), station is piecewise
linear in odometer. Positional variance grows with distance from the nearest anchor [DESIGN]:

  s(o) = s_k + (o − o_k)·(s_{k+1} − s_k)/(o_{k+1} − o_k),  σ_s²(o) = σ_anchor² + κ·min(|o − o_k|, |o_{k+1} − o|).

Welds are matched across runs by dynamic-programming alignment of the two runs' joint-length series, with a gap
penalty for cut-outs and replacements. Alignment is the "desurvey" analogue of mining's drill-hole survey (R3 §3(10)).

**Feature matching [DESIGN].** Within each matched joint, features of runs 1 and 2 are paired by minimum-cost
assignment (Hungarian algorithm). The cost is the Mahalanobis distance on (axial offset from the upstream weld, clock
position, length), with a gate at χ²₃(0.99). Depth is deliberately excluded from the cost, so growth is not assumed
in order to find growth. Unmatched run-2 features are "new or previously missed", weighted by run-1 POD at their size.
Unmatched run-1 features are "missed now, repaired, or spurious".

**Growth [DESIGN].** Matching binds the joint epoch and keeps plausible alternative matches and unmatched mass. A hard
assignment is admissible only for a qualified unique match; otherwise the ambiguity widens or withholds the growth
interval. The test set includes a replacement and two adjacent features with swapped match likelihoods. For a
supported pair, g = (d₂ − d₁)/Δt, with

  σ_g² = (σ₁² + σ₂² − 2ρ₁₂σ₁σ₂)/Δt².

ρ₁₂ is derived from the error sources the two depth measurements share [DESIGN; P-15]. These are the tool
generation and analysis, the reference that calibrated each cell (§21.4), the nominal wall thickness and geometry
that put both depths in % wt, and any shared analysis software. Across vendors or generations a bias term (α₂ − α₁)
is still added (method = measurand). ρ₁₂ = 0 only when no listed source is shared. Example: a 3 %wt shared
nominal-wall component inside 5 %wt per-run errors implies ρ₁₂ = 0.36. Over Δt = 5 years, setting ρ₁₂ = 0 gives a
growth s.d. of 1.41 %wt/yr instead of 1.13 [FACT, planning quickie, script `review/R5-sims/P3c/p15_cluster_unity.py`;
inputs assumed]. Held-out runs test the derived covariance (KA-PIG-06). Negative per-feature growth is kept, because truncating at zero biases
the mean upward; a hierarchical log-normal model per corrosion domain shrinks individual rates toward the domain
mean. A growth claim without RepeatRunPair support is `Assumed` with its source named, and FPLINE-REF-421 refuses an
interval or remaining life that cites matched-pair support where none exists.

### 21.6 Girth: the belief ledger

Girth's space is one-dimensional measure plus clock position on §11's routes. Supports are typed: `Point{measure,
clock}`, `Feature`, `Joint`, `Segment`, `DynamicSegment` (attribute-homogeneous), `CouldAffect{HCA | MCA}`, `Station`,
`System` [DESIGN, R3 §3(10)]. Mixing supports without a declared operator is FPLINE-REF-103 `SupportMismatch` (§7.6).

| Layer | Content | Mutability | Authority |
|---|---|---|---|
| L0 Evidence | Pigtrap records (§21.3) | Append-only, bitemporal | Data |
| L1 Attested specification | `SegmentSpec`: seam type ∈ {DSAW, HF-ERW, LF-ERW, DC-ERW, EFW, SMLS, lap-welded, unknown}, grade, wall, OD, coating, install year, MAOP of record and its basis, class location, HCA/MCA membership. Where records are not TVC, each attribute holds **alternatives with weights plus a catch-all**. Partitions over one alignment: corrosion domains (coating × soil × CP), cracking domains (SCC: coating type, temperature, distance downstream of compression; pre-1970 LF-ERW seams), geohazard domains, pressure-cycling domains | Versioned. Every version is a signed `AttestedInterpretation`. Software never edits L1 | Spec, human-attested |
| L2 Property fields | Random fields along the line: wall loss, growth rate (hierarchical by domain), crack density, coating condition, CP potential; per-tool, per-vendor measurement models from §21.4; hyperparameter particles | Versioned; reweighting is a logged event | Spec |
| L3 Cards | Hoop's burst, crack, dent and strain cards (§22), each with a `ValidityDomain` | Versioned | Spec |
| L4 Projections | Dig candidates, per-feature FPR distributions, per-joint exceedance probabilities, interval views, reconfirmation views | Immutable, content-addressed, regenerable | **No.** Each carries a `ProjectionReceipt` with the unity slope, ρ, n and the independent clusters (runs, digs, reference calibrations) per cell used |
| L5 Twin geometry | Repairs (Type A and B sleeves, composite wraps), cut-outs, replacements, reroutes | Epoch-indexed events | Data; replaced pipe leaves the belief |

- **The `GirthSpec`** is L1 + L2 + L3 + an evidence cut + a seed root. The integrity snapshot an engineer signs is
  the triple `(EvidenceCut, GirthSpecHash, ProjectionReceipts)` plus a human `IntegrityEngineerAct` record. An
  independent engineer must reproduce every projection from the triple alone (GATE-GIRTH-REPRO-01).
- **Regenerate, don't store [DESIGN].** Defect-population realisations are keyed by (segment, joint, realisation r)
  through counter-based RNG. Common random numbers make "did the new run change the dig list?" answerable as a paired
  difference, not as the difference of two noisy estimates.
- **Change of support [DESIGN; P-16].** The failure probability of a set of features is the probability that at
  least one physical loss-of-containment event occurs. It is computed from joint realisations, and §22.6 owns the
  formula. It is never an average, and never a product of marginals unless independence is qualified. Maximum depth
  does not add. Growth aggregates in mils/yr, not in a transformed space.
- **Surprise [DESIGN].** A contradiction of L1 raises a surprise e-value (fs-eproc, D-28) and turns the span
  `conflicted` until an engineer re-attests. The canonical case is a seam weld found where L1 records SMLS pipe, the
  records failure exposed at San Bruno in 2010 (R3 §3(10)).

### 21.7 Threats, interacting threats and detection capability

192.917(a) requires the operator to consider "the threats listed in ASME B31.8S … section 2", grouped as time
dependent (internal corrosion, external corrosion, SCC), stable (manufacturing, welding, fabrication or construction
defects), time independent (third-party damage, mechanical damage, incorrect operational procedure, weather and
outside force, including seismicity, geology and soil stability) and human error [FACT, eCFR 192.917(a)].
B31.8S §2.2 organises them as nine categories [UNV: standard text not held; the nine are the common industry reading]:

| # | Category (B31.8S) | 192.917(a) group | Capable assessment (high LR for a "no call") | Weak or blind (LR ≈ 1) |
|---|---|---|---|---|
| 1 | External corrosion | Time dependent | MFL, UT-WM, ECDA with digs, hydrotest (for large defects) | Caliper, IMU |
| 2 | Internal corrosion | Time dependent | MFL, UT-WM, ICDA | ECDA |
| 3 | Stress corrosion cracking | Time dependent | EMAT, UT-CD, spike hydrotest, SCCDA digs | MFL axial, caliper |
| 4 | Manufacturing (pipe seam, pipe body) | Stable | UT-CD, EMAT, TFI (seam corrosion), hydrotest with TVC record | MFL axial |
| 5 | Welding and fabrication (girth weld, fabrication weld, wrinkle bend, coupling) | Stable | Caliper and IMU (wrinkles), girth-weld-capable MFL-C | UT-WM |
| 6 | Equipment (gaskets, relief and control equipment, seals) | Stable | Station inspection and maintenance records (Tailboard, §23.7) | Any ILI |
| 7 | Third-party and mechanical damage | Time independent | Caliper with metal-loss overlay (delayed damage), patrol, one-call records | Hydrotest (not a predictor) |
| 8 | Incorrect operations | Time independent | Console and Tailboard evidence (§23) | Any ILI |
| 9 | Weather and outside force (earth movement, floods, lightning, cold) | Time independent | IMU strain between runs, depth-of-cover surveys, crossing inspections | MFL |

**Threat-evidence matrix [DESIGN].** For each `DynamicSegment` × threat, Girth renders: the last capable assessment
(method, date, tool spec), the detection LR of that method for this threat, freshness against the applicable
interval (§22.9), open anomalies and their response clocks, and the last engineering assessment with its review
date. A threat whose capable-method set is empty renders **"not examined"**, which is different from "examined, none
found". Example: 25,827 miles nationally (8.6%) had neither a pressure test ≥1.1×MAOP nor ILI capability in 2025 (B6
Q7). For seam and crack threats on such miles, "not examined" is the honest state.

**Interacting threats [FACT, eCFR 192.917(c)].** The operator must analyse likelihood "due to each individual threat
and each unique combination of threats that interact". Girth implements interaction as co-location rules over
partitions, each a registered rule row with its source [DESIGN]. The rows taken from the rule include metal loss,
cracking or a stress riser at a dent (192.933(d)(1)(ii) and (d)(2)(iii); §22.4 governs response), and metal loss
preferentially affecting a DC, LF-ERW or EFW seam or one with a joint factor
below 1.0 (192.933(d)(1)(iv); HF-ERW enters only at the one-year row, (d)(2)(vi)), and cracks plus metal loss
(192.933(d)(1)(v)(A)). The `Transferred` rows are
ground movement over girth welds of uncertain quality, SCC susceptibility downstream of compression under tape or
coal-tar coatings, and pressure cycling with seam defects.

On real systems with public data only, Girth emits *candidates* for co-located threats from public layers (S0).
Interaction likelihoods (S2) exist only in the gym (B6 §8.3 row 4).

### 21.8 Records confidence, TVC and MAOP-of-record support

**Two bases, never merged [DESIGN, MOR P06 C6].**
- `RegulatoryBasis{rule, edition}` takes only prescribed inputs: TVC records, or the 192.712(e)(2) conservative
  defaults until records exist. The defaults include Charpy toughness of 13.0 ft-lb for body cracks and 4.0 ft-lb
  for cold weld, lack of fusion and selective seam weld corrosion, or 5.0 and 1.0 ft-lb with a cracking incident
  history; strength of Grade A (30,000 psi) or the SMYS behind the current MAOP; and dimensions "upon which the
  current MAOP is based" [FACT, eCFR 192.712(e)(2)].
- `BestEstimate` takes posteriors: Girth alternatives, AER/PHMSA copula priors (E055), gym-trained models.
  Any use of the M3 AER tail or fit evidence follows §49.4 and `OPEN-DATA-6`. Without a compatible grant, those
  stages record NOT-RUN or refusal and the synthetic copula checks remain independent (BDF-147).

Only `RegulatoryBasis` outputs may classify a condition, set a pressure reduction or start a deadline (INV-SAFE-10).
`BestEstimate` outputs drive VOI, forecasts and DecisionCards, and may only add work. The tag's `edition` is the CFR
edition (T49@2026-11-12). The pending NPRM keeps records-or-defaults in a rewritten 192.712(e), tabulates the
toughness defaults, and replaces the (e)(2)(i)(E) and (b)(1) wording with "another technically accepted remaining
strength model … demonstrated to provide comparable results" (the amendatory text for 192.712, not the preamble's
192.714(b) cite; MOR C120), so a computation binds one edition and is re-derived, never edited, when it changes
(§22.10).

**192.607 sampling, as arithmetic the system can check [FACT, eCFR 192.607(e)].** For a population without TVC
records, defined by wall, grade, manufacturing process, manufacture and construction dates (vintages more than 2 years
apart are different populations), the operator tests at qualifying excavations until the lesser of one excavation per
mile (rounded up) or 150 excavations if the population exceeds 150 miles. Inconsistent results trigger an expanded
programme designed to achieve "at least a 95% confidence level". Pigtrap tracks a `MaterialPopulation{population_id,
defining_attributes, miles, required_tests = min(⌈miles⌉, 150 if miles > 150), tests_done, inconsistent_findings,
expanded: bool}` and renders progress as S0. The VOI of the next material test is a §26 DecisionCard input.

**What a reconfirmation view shows [DESIGN].** Per segment in the 192.624(a) population: the method of record
candidate (1–6), the records state of each required attribute, the remaining clock to 2028-07-03 and 2035-07-02, and
the method-specific arithmetic as S1 evidence. Method 1 gives MAOP = test pressure ÷ max(1.25, class location factor).
Method 2 takes the highest actual sustained pressure in the 5 years before 2019-10-01 (8 cumulative hours in a 30-day
window) ÷ max(1.25, class factor), or ÷ 1.39, 1.67 or 2.00 after a class change without TVC records [FACT, eCFR
192.624(c)]. It never states a reconfirmed MAOP (`maop_of_record_claim` false; the value is the operator's act).

**Regime note [FACT, B6 W6; FR 2026-08067].** A 2026 NPRM proposes removing the material-property verification step
during MAOP reconfirmation, so every reconfirmation view carries `regime_pending` (INV-SAFE-05) until it resolves.

### 21.9 Objects, fields and crate homes

Crate homes follow the §42 crate map; all are Cx-free (D-27) [DESIGN].
- `fpline-pigtrap` holds every §21.3 record (`IliRun`, `IliFeature`, `WeldAlignment`, `Dig`, `UnityPair`,
  `RepeatRunPair`, the CP and coating surveys, `Hydrotest`, `MaterialRecord`, `MaterialPopulation`, `MaopBasis`,
  `Patrol`, `LeakSurvey`).
- `fpline-girth` holds `ToolPerformanceCell{tool, gen, vendor, domain, α, β, σ_e, n, population: QualificationPopulation,
  clusters{runs, digs, ref_calibrations}, reference_model, spec_check{method: exact_binomial | cluster_aware, bound},
  pod_model?}`,
  `SegmentSpec{attr → [(alternative, weight)], catch_all, tvc_state}`, `AttestedInterpretation`, `GirthSpec`,
  `EvidenceCut`, `ProjectionReceipt{unity_stats, det_class, staleness}`, `ThreatEvidenceCell{dyn_seg, threat,
  last_capable, lr_no_call, freshness, open_anoms, last_eng_review}`, `InteractionRule{rule_id, predicate, source}`
  and `IntegrityEngineerAct{who, role, snapshot_triple, scope, signed_at}` (a record only; the human signs).
- `fpline-girth::public` holds `PublicIntegrityEvidenceProfile{opid | public_id, scope, vintage, report_year,
  cells[(part, source_field, value | not_observable{reason}, evidence: Reported{ff_}, denominator, period,
  reported_uncertainty?, locator, sha256, decision_ref)], disposition, incidents[], enforcement[]}`. `public_id` is
  the D-12 unnamed id (`OPID-A`); the profile is `CompanyBrief` section B6 (IW-02).

Obligations raised here: `OB-MAOP-RECONF` (192.624(b) dates), `OB-MATVERIFY` (192.607 progress), `OB-CP-ANNUAL` and
`OB-RECTIFIER` (192.465), `OB-PATROL` and `OB-LEAKSURVEY` (192.705/.706), and `OB-DISCOVERY180` (§22.9).

### 21.10 Invariants, guards, refusals and hard-false flags

**Invariants.**
- **INV-SAFE-01, hard-false flags [DESIGN, D-02 as amended to ten flags; B6 §8.4].** In every envelope of every
  world, these ten are false and have no setter: `execution_authorized`, `integrity_signoff`, `maop_of_record_claim`,
  `regulatory_compliance_claim`, `custody_transfer_certified`, `filing_claim`, `return_to_service`, `hca_designation`,
  `no_leak_claim` and `tariff_effectiveness_claim`. A static check enforces this; asserting a flag's content is
  FPLINE-REF-307. (B6 called three of them `return_to_service_authorized`, `hca_designation_of_record` and
  `leak_absence_claim`; only canonical names reach `flags.toml`, MOR C118.) Simulated acts use §6.5's
  `SimAct{world_id, role, effect_digest, actor}`, with only the episode's opaque world alias in actor-visible
  receipts (§6.4) and `approver_member` in scorer custody (§35.8). These records never populate flag fields. A sim
  bundle with `integrity_signoff: true` is forgery-shaped once exported. As in §6, `hca_designation` covers HCA, MCA,
  class-location and liquids could-affect designations.
- **INV-SAFE-08, unasked ≠ zero [DESIGN, B6; D-33].** A field the source form never asks renders
  `not_observable{not_collected}`, and one asked but left blank `not_observable{not_reported}`. Rendering either as
  zero is FPLINE-REF-250. Property test: Class 1/2 non-HCA record completeness is never a number.
- **INV-SAFE-09, vintage-stamped base rates [DESIGN, B6].** Incident-derived rates carry the form revision and
  reporting-threshold vintage. A threshold change splits the series. The pending property-damage NPRM (FR 2026-08079,
  B6 W6) is the live case.
- **INV-SAFE-10, two bases [DESIGN, MOR P06 C6].** Only `RegulatoryBasis` outputs classify, reduce pressure or start
  deadlines. A `BestEstimate` input reaching a classifier is FPLINE-REF-412.
- **INV-SAFE-11, L1 is human [DESIGN].** No code path writes `SegmentSpec` or `MaopBasis` except an
  `AttestedInterpretation` import carrying a human signature.
- **INV-SAFE-12, method = measurand [DESIGN].** A cross-measurand difference (growth across tools, ILI against
  field) without a declared bias term does not type-check (G-PIG-1).

**Guards.** G-PIG-1 (measurand mixing), G-PIG-2 (no censored substitution), G-GIRTH-1 (render alternatives, never a
pick; B6), G-GIRTH-2 (a "no call" by a method with LR < 2 for the threat renders "not examined") [DESIGN].

**Refusals (FPLINE-REF-4xx, safety-semantic).** 401–409 are B6 §8.5's set and 410–413 are Plumb's (§7.6). Inside
the 420–479 block that §7.6 allocates, §21–§22 use 420–429, §23 uses 430–449 and §24 uses 450–459.

| Code | Refused | Repair hint |
|---|---|---|
| 401 | A determination requested (fitness for service, MAOP of record, designation) | `fpline packet prepare --kind integrity` for the named role |
| 404 | A stale instrument, record or point value used or rendered as current; the safety-semantic specialisation of 206 `Stale` (§7.6). A superseded regulation edition is 206 itself (§22.10) | Re-survey, or render as stale |
| 405 | HCA, MCA or class designation inferred, or printed as made, rather than attested | Import the operator's attested designation |
| 407 | A safety card used outside validity, e.g. a corrosion card on a crack, PIR factor 0.69 on a non-natural-gas commodity; the specialisation of 203 `OutsideValidity` | Use a card valid for the feature class |
| 412 | `BasisSubstitution` (§7.6): a `BestEstimate` input used to classify a condition or set a deadline | Use the RegulatoryBasis input or its 192.712(e)(2) default |
| 420 | An MAOP or record attribute written by software | Import an `AttestedInterpretation` |
| 421 | A growth-based interval or life cites matched-pair support that does not exist | Run-to-run match first, or label the growth `Assumed` |

**Hard-false flags touched.** `integrity_signoff`, `maop_of_record_claim`, `regulatory_compliance_claim` (TVC or
192.607 "complete"), `filing_claim` (192.18 drafts) and `hca_designation` (consequence membership in `SegmentSpec`).

### 21.11 Agent surface

Verbs come from the one registry (D-31; §44.3), identical in every world; only release authority differs
(D-01, MOR P06 C3). MCP cluster: `integrity`. `register` verbs are class `record` (keyed, authenticated principal, no
token; ADR-LEAD-07). `prepare` verbs are effects keyed by P2's world-first grammar and, outside `Sim`, released
only by a human `fpline auth mint` token; e.g. `fpline1:sim.w7kq2ma.3e81c0d9:mtp:SEG-0412:POP-0412-03:NT:g0`.

| Verb | Class | Inputs | Output | Typical refusals |
|---|---|---|---|---|
| `fpline pigtrap ili register` | record → ingest | vendor report bundle (pipe tally, feature list, spec sheet) | `IliRun`, `IliFeature[]`, ingest receipt with knowledge states per field | 2xx provenance; vendor text is `UntrustedText` (INV-SUB-30, IW-06) |
| `fpline pigtrap dig\|cp\|hydrotest\|mtr register` | record → ingest | field and records bundles | records + receipts | 404, 2xx |
| `fpline girth alignment run` | compute | two `IliRun`s | `WeldAlignment`, `RepeatRunPair[]`, unmatched sets | 104 when anchors are too sparse to align |
| `fpline girth unity run` | compute | tool cell selector | `ToolPerformanceCell`, spec-check verdict with its method, clusters and reference model | 104 for POD without a supported sampling frame, or for a spec claim against true depth on an unqualified reference (§21.4) |
| `fpline girth threat-matrix show` | read | route range, as-of | `ThreatEvidenceCell[]` | 405 if a designation is requested |
| `fpline girth reconfirmation show` | read | segment set | 192.624 view (S0/S1), clocks | 401 (no reconfirmed MAOP), 420 |
| `fpline girth profile show` | read | OPID or public id, scope, vintage | `PublicIntegrityEvidenceProfile` | 250 never fires by construction; 346 on a named public export |
| `fpline girth alternative prepare` | prepare → interp | attribute, alternatives, weights, evidence | a *proposal* for an `AttestedInterpretation` | 420 if it tries to write L1 |
| `fpline girth material-test prepare` | prepare → mtp | population id | an effect: test locations ranked by VOI | 306 role not held |

Discovery: `fpline robot-docs --cluster integrity` (verbs, schemas, refusal codes, each verb's claim ceiling) and
`fpline explain FPLINE-REF-4nn`. Every response carries the hard-false flag block and its `claim_level` (S0–S3).

### 21.12 Gym hooks

**What Hydrotest simulates [DESIGN, B6 H-B6-4; D-25; D-33].** A sealed, per-defect truth for every synthetic system.
Per joint: true seam type, grade, wall, toughness and MAOP basis, with **seeded record errors** (a San-Bruno-class
seam misrecord, an unrecorded Grade-B joint in an X52 tally). Per feature: true depth, length, clock, class, growth
trajectory and model-error factor ε_f (true burst ÷ card burst), which §22.13 integrates. Per run: tool POD by depth
and class, sizing error per measurand, sensor loss, odometer slip and weld-match difficulty. Per span: coating, CP
and soil corrosivity domain (SSURGO-shaped priors, R6 §11.5).

**What the agent observes.** Only Pigtrap-shaped records with tool errors applied, report lag measured in months,
and knowledge states. No observation carries a seed, a world id, a class label or a truth-derived field (INV-GYM-02,
D-20). Digs reveal field NDE values with their own error. Material tests reveal truth with test error at a price.

**The defect generator [DESIGN, D-25].** A marked point process per joint and corrosion domain. The intensity
depends on coating × soil × CP × age. Depths follow a two-component mixture, because B6 Q11 shows that the tail
decides classes. Growth is hierarchical log-normal per domain. Crack populations are tied to seam type and vintage,
dent populations to construction and third-party exposure, and record-error rates to vintage. The generator ships as
≥3 structurally distinct families, each with its own growth, POD and tool-bias law (GATE-HOOP-GEN-02).

**Calibration targets for GEN-01 [TARGET, D-33 item 1; values FACT, B6 Q2, Q9, Q12; B2 W3].** In *each* generator
family, each Part F rate must match within ±30% relative and the accident-pressure median within ±0.05 absolute.

| Target | Preregistered value | Source, scope and vintage |
|---|---|---|
| Anomalies excavated per ILI tool-mile | 0.247 | PHMSA GT annual report Part F, 2025 (B6 Q9); a reporting ratio |
| ILI repairs per tool-mile | 0.138 | Part F, 2025 |
| Immediate-condition repairs per tool-mile (HCA + 192.710) | 0.0031 | Part F, 2025 |
| Accident pressure ÷ MOP, corrosion and material incidents | median 0.83 (B6 Q2 computes 0.833); p90 0.971 as a diagnostic | GT incidents 2010–2026-04 (B6 Q2) |
| Onshore line-pipe ruptures, corrosion and material (diagnostic) | 2.6×10⁻⁵ per mile-year | B6 Q12 |
| Significant onshore gas transmission incidents (diagnostic) | 61 per year on ≈300,000 mi (2.0×10⁻⁴ per mile-year) | GAO-24-106690 (B2 W3) |

- **Ratios [D-25, D-33].** Part F ratios allow several anomalies per excavation and actions from earlier
  inspections: reporting ratios, kept apart from crew capacity and failure probabilities. Simulated frequencies,
  relative policy results and reported counts are separate evidence types; each calibration report names its
  versioned PHMSA denominators.
- **Rounds.** At most two; a family that still misses withholds integrity scores and cannot serve GEN-02. A later
  versioned challenge panel freezes counts, denominators, incident criteria and comparisons before simulation,
  without discarding the original gate.
- **Policy dependence (OPEN-SAFE-1, accepted by the lead; P-18).** Every GEN-01 target is an output of a joint
  asset–policy–exposure–reporting model. None is a property of the pipe alone, and none is policy-invariant.
  - Excavations per tool-mile depend on dig criteria.
  - Accident pressure ÷ MOP depends on pressure management, and on which defects inspection and repair have already
    removed: conditioning on an accident selects the surviving population. MOP is itself a legal and policy variable
    with a history.
  - Rupture rate by cause depends on inspection, repair, replacement and pressure policy.

  GEN-01 therefore calibrates each family jointly with a scripted "national-practice" operator (floor rules plus
  typical criteria). That operator's policy is an uncertain axis with explicit constraints (dig criteria, pressure
  practice, MOP history, replacement rate), not a point. A toy makes the dependence concrete. On one fixed latent
  population, removing inspected features below 1.25×MOP cuts failures tenfold, from 17,191 to 1,725 per 10⁶
  features. Lowering operating pressure from 0.90 to 0.80 MOP moves the accident-pressure ÷ MOP median from 0.88 to
  0.80 [FACT, planning quickie, script `review/R5-sims/P3c/p18_policy_dependence_x06_is.py`; toy inputs assumed].
  - *The compatible set.* Before calibration, declare admissible axes, material-separation criteria and the evaluation coverage rule. Publish the GEN-01-compatible latent-model × policy-history set and, before opening decision-test results, freeze the evaluation domain and certificate procedure. Require at least two materially separated compatible fixtures spanning the constrained axes. Before publishing a feature-model policy rank, require the independent-family holdout and a simultaneous lower bound on gain over the entire compatible set to establish the minimum practical gain. Enumerate a finite set or use a certified lower envelope for a continuous set, including any regions between fixtures. If a compatible region reverses the result or its gain cannot be certified, withhold the rank and issue a discriminating-data request or a decision partition limited to the regions where each policy leads. The thin-profile rule in §21.13 governs requests for a discriminating Part F/Q/R field or PHMSA view.
  - This is the fitting procedure. The GEN-01 pass criterion is FINAL D-33's, unchanged (§21.15), and the
    independent-family challenge stays.

**What is scored here.** Proper scores (log, Brier) on the agent's registered probabilities that a record attribute
is wrong; detection of seeded record errors and time to detection; material-test cost against the VOI realised in
sealed truth; and match precision and recall against true feature identity. Harm is scored in Hoop (§22.13).

### 21.13 Public-data hooks and the PublicIntegrityEvidenceProfile

**Sources [FACT, R6 §6.1–6.7; B6 Q6–Q9; Part S header read 2026-11-27 from the 2025 CSV].**

| Source | Fields used | Feeds |
|---|---|---|
| PHMSA GT annual report, Parts A–D and H | miles by class, HCA, material, coating, diameter, decade | `SegmentSpec` priors per OPID × state; incident denominators |
| Part F | ILI tool-miles by tool type, excavations, repairs, immediate, one-year and monitored conditions (HCA and 192.710), pressure-test miles and failures | repair intensity per tool-mile; generator calibration |
| Part Q | MAOP determination method × HCA/MCA/class, with incomplete-record miles (`…INC` fields) | records-debt cells; `not_observable` for unasked Class 1/2 |
| Part R | test pressure ratio bands (≥1.5, 1.39–1.5, 1.25–1.39, 1.1–1.25, <1.1 or none) × ILI-able × class × HCA | "neither adequate test nor ILI-able" miles |
| Part S | miles and test locations by HCA/MCA/other × class (`PARTS…TESTLOC`) | 192.607 material-verification progress |
| Part T | HCA miles by risk-model type (SME, relative, quantitative, probabilistic, other) | method profile |
| Incidents (F 7100.2), HL accidents (F 7000-1) | cause, MOP vs pressure, PIR, class, ILI configuration, prior test | cause mix, accident/MOP, PIR parity |
| Enforcement raw data (CPF number, cited regulations, penalties, `Report_Number`) | case joins to incidents | enforcement exposure |
| NPMS county mileage (county FIPS × OPID × commodity × miles) | route-location constraint | §11 reconstruction; §22.7 consequence priors |
| Special permits (regulations.gov dockets) | conditions on named segments | attested public engineering detail |

**The thin profile [DESIGN, D-33; GATE-GIRTH-PUB-01].** Keyed by OPID, reporting scope and vintage. Each cell cites
its exact source field, denominator, period and any reported uncertainty, with locator and SHA-256. Annual-report
values are filed under 191.17, so their class is `Reported{ff_}`, not `Measured`; unavailable or unasked cells are
`not_observable{reason}`. Reconciliation to comparable published totals uses the five D-11 dispositions shared with
Ratebase packets: `consistent`, `explained`, `issuer discrepancy`, `undecidable`, `refused`. Derived rows:
incomplete-record share by asked group; "neither test nor ILI-able" miles; repairs per tool-mile against the national
distribution; risk-model mix; incident rate per 1,000 mile-years with its vintage split; enforcement case status.
- **Thin by rule.** A named evidence request or diligence decision justifies each retained field (B6 P1): a §27
  Dealroom diligence card, a §28 Stamp annual-report check or a §36 forecast family; other rows are dropped. Growth
  is checked first against PHMSA's own public views (Pipeline Data Mart); a field PHMSA already shows adds nothing.
- **Named inside, unnamed outside.** The gate runs on the named internal profile. Public release follows
  `OPEN-NAMING-PUBLIC` (D-12 default: stable unnamed ids such as `OPID-A`; no company names, OPIDs or locators;
  identifying exact values only aggregated). Naming a real pipeline before the owner decides is FPLINE-REF-346.
- **One brief.** The profile is `CompanyBrief` section B6 (IW-02; `fpline company show <opid> --brief --section B6`),
  in the gym brief at M1 and for public OPIDs at M2.

**Register before resolve [DESIGN, D-26; D-12 M2].** Before 1 January (UTC) of each calendar year, with the
information cutoff also before it, the profile commits forecasts of that year's annual-report values (Part F repair
intensity, Part Q incomplete-record share per OPID; filed the following year under 191.17) as free reality-lane
questions. Declare the forecast representation and scoring target. Use Winkler for central intervals and use CRPS
only for a supported predictive distribution with a finite first moment, under the exact or certified scoring
contract in AM-43 (D-21). Each canonical record is committed as a nonce-blinded digest
with an independent receipt from the pinned TSA or log; under the naming default only the digest and nonidentifying
proof metadata are public. An outcome counts for M2 or T8 only if the receipt time precedes both the year's start and
the earliest verifiable public disclosure of the same observation (PHMSA posting, mirror or resolving release). A
later commitment, such as a spring forecast of the year under way, is a nowcast: reported separately, never counted
(F67, F76). A family with fewer than 35 independent eligible resolutions a year stays descriptive.
- **Producers and calendars [DESIGN, D-26; BDF-120].** BD-199 supplies the Part F repair-intensity and Part Q
  incomplete-record-share target definitions. The WP-13 registration producer under BD-193 registers each family
  prospectively and keeps its target-start calendar (1 January UTC of the target year) and resolving PHMSA
  publication calendar separately. A missed commitment remains descriptive or a nowcast as applicable. Count
  only eventual resolutions that satisfy the timing and family rules above, and record any missed cut at M2.

### 21.14 Known-answer tests and gates

| ID | Test | Pass / kill [TARGET] |
|---|---|---|
| KA-PIG-01 | Deming fit on a hand-built unity set (n = 40, known α, β, σ_e) | Parameters to 10⁻⁹ relative of the closed form |
| KA-PIG-02 | Clopper–Pearson spec check on pinned (k, n) tables, for independent-trial experiments only (§21.4): 25/25 → 0.8871, 24/25 → 0.8239, 23/25 → 0.7690, 1/1 → 0.0500 | Exact to 10⁻⁴; the exact branch refuses a population that is not one pair per independent run and dig |
| KA-PIG-06 | Cluster-aware spec coverage (§21.4–§21.5; P-15): one-run and many-run datasets with identical pair counts; a biased reference; a common nominal-wall error across vendors; held-out runs | Estimated coverage responds to effective independent information, not raw pair count. False acceptance is ≤ 0.05 at the spec boundary on the clustered fixtures. The 25-pair one-run set never verifies. The biased-reference set renders `spec_unverified` against true depth. The derived ρ₁₂ covers held-out cross-vendor growth at its nominal level |
| KA-PIG-03 | Weld alignment on a synthetic pair of runs with 3 cut-outs and 2 replacements | All welds matched; σ_s² as specified |
| KA-PIG-04 | 192.607(e) required-test arithmetic on populations of 12.3, 150 and 410 miles | 13, 150 and 150 |
| KA-PIG-05 | 192.624(c)(1)–(2) arithmetic on hand cases, incl. class-change divisors 1.39, 1.67 and 2.00 | Exact |
| GATE-PIG-01 | Feature match precision/recall on sealed synthetic runs, per generator family | ≥0.95 / ≥0.90 at the gated χ² |
| GATE-GIRTH-PUB-01 | Named internal profile for 5 frozen OPIDs from Parts F/Q/R/S/T, incidents and mileage; reconcile to the comparable PHMSA published totals with the D-11 dispositions (B6 §7.2; D-33) | Pass: a source locator on every cell, ≥95% of cells not `refused`, and every retained field names its decision. **Fail:** any unasked value rendered as zero or as complete |
| GATE-GIRTH-REPRO-01 | An independent rebuild of every L4 projection from `(EvidenceCut, GirthSpecHash, receipts)` | Byte-identical |
| GATE-HOOP-GEN-01 | §21.12 targets, in each generator family, jointly with the scripted national-practice policy carried as a constrained uncertain axis; the report publishes the compatible latent × policy set (P-18) | Each Part F rate within ±30% relative and the accident/MOP median within ±0.05 of 0.83, after ≤2 calibration rounds (FINAL D-33, unchanged). **Fail:** integrity scores withheld |

### 21.15 Milestones and OPEN items

**Milestones [DESIGN, per D-12; M0–M2 acceptance depends on no frankensim, FA, EBB archive or operator data].** M0:
GATE-REG-01, the eCFR quote and edition verifier over every load-bearing citation in the plan (IW-08). M1: Pigtrap schemas; regime rows
with CFR editions for 192.465/.705/.706/.607/.624 (INV-SAFE-05); OB-REGWATCH under GATE-REG-02; KA-PIG-04/05; the gym
brief's B6 section. M2: the thin profile and GATE-GIRTH-PUB-01, with Part F/Q forecasts counted only under D-26
precedence (§21.13); the profile is a diligence input to the gym world "RegCo". M3: the bounded Girth card check
and conditional AER checks precede M4 application (§22.15, §49.4). M4: the defect generator,
GATE-HOOP-GEN-01 with its compatible latent × policy set, alignment and matching (GATE-PIG-01, KA-PIG-03), and unity
cells with KA-PIG-01, KA-PIG-02 and KA-PIG-06. BD-219's inspection children run the independent §21.14 oracles for
`KA-PIG-01/M4/deming` and `KA-PIG-03/M4/weld-alignment` and issue separate class `pass` receipts for BD-223
(P7 §52.3, P8 §55.7). M5: D-33's capped evidence-state map on public data; an operator-data lane is
partner-conditional, waits on `OPEN-OPERATOR-SHADOW` (default: none) and stays at S0
(B6 §8.3 row 1). M6: the full Girth ledger in the company gym.

**OPEN items.**
- **OPEN-SAFE-1 (refines D-25 and D-33 GEN-01; accepted by the lead).** ±30% on Part F per-tool-mile rates validates
  generator × policy, not the generator, and no GEN-01 target is policy-invariant (P-18). *Implemented:* GEN-01 as
  written, plus joint calibration with a scripted national-practice policy carried as a constrained uncertain axis.
  The compatible latent × policy set is published, and the decision test runs over it (§21.12; AM-49). *What
  binds (§0.8):* the joint fit is a
  [DESIGN] calibration procedure inside FINAL D-33 GEN-01, whose pass criterion stays FINAL's (each Part F rate within
  ±30%, the median within ±0.05, at most two rounds), as §52.5 C-15 records. Making the joint fit a pass condition
  would change GEN-01, so it needs `RE-OPEN D-33` and an amendment recorded under §0.8, citing FINAL's own note that
  the ratios permit several anomalies per excavation and actions from earlier inspections.
- **OPEN-SAFE-2 (owner, B6 §12 Q2).** Acquire the IBR standards text (B31G-1991, B31.8S-2018, API 1163 2nd ed., API RP
  1130 3rd ed., API 579). Without it, cards are built from published papers and `StandardConformance` is withheld.
- **OPEN-SAFE-3 (owner, B6 §12 Q1/Q3).** S3 calibration needs operator unity pairs; whether to seek a partner is an
  outreach and liability decision.
- **OPEN-SAFE-4 (resolved by §42.3).** The crate map now places `fpline-pigtrap`, `fpline-girth` and
  `fpline-integrity` at M1, with Girth's public profile at M2 (B6 sequencing), and puts no crate at M5.

## 22. Hoop: failure, consequence, risk and assessment planning

### 22.1 Purpose, readers and doctrine

Hoop holds the engineering and statutory cards that turn Girth's evidence into failure pressure, remaining life,
consequence, risk and an assessment plan. Its readers are the integrity engineer, the risk and IM programme owner,
the gym's integrity agent, and the §26 DecisionCard machinery. Its questions (Q-SAFE-06–09, §21.1) are a feature's
predicted failure pressure (PFP) by method, basis and spread; its response class and clocks under the operator's
procedure; what a dig, re-run, test or restriction changes in expected harm and cost; and how stably segments rank.

**Doctrine [DESIGN, B6 §8; D-03; D-33].**
- Hoop computes, forecasts and scores. The integrity engineer and the person the operator designates under
  192.933(d)(1)(vi) decide, and 192.712(f) requires a subject-matter expert to review and confirm analyses (MOR C126).
  `integrity_signoff`, `maop_of_record_claim` and `return_to_service` are false everywhere.
- **The floor is the floor.** A real-world classification uses approved, versioned operator procedure inputs only.
  Models may add actions and never remove one (D-03, INV-SAFE-02, KILL-HOOP-1).
- On real systems through M6, Hoop emits S1 check-calcs on attested or public inputs only; S2 PoF, growth and crack
  life are `Sim`-only capped studies on sealed truth (§21.1 ladder; D-33; B6 §8.3 rows 2–4; REF-230 elsewhere).
- Every threshold is an edition-dated regime row (INV-SAFE-05). The PHMSA-2025-0019 NPRM (head of §21; after a 2025
  ANPRM, 90 FR 21715) is pending, so every repair classification carries `regime_pending` [FACT, FR API, B6 W3]. It
  would move the schedule into a rewritten 192.714 and drop the "PFP divided by 1.1" option [FACT, 91 FR 42272].

### 22.2 Remaining strength of metal loss

192.712(b) requires "a suitable remaining strength calculation method including, ASME/ANSI B31G …; R-STRENG …; or an
alternative equivalent method … that will provide an equally conservative result". A less conservative method needs
192.18(c) advance notice [FACT, eCFR 192.712(b)]. The IBR editions are B31G-1991 (reaffirmed 2004) and PRCI PR-3-805
(R-STRENG, 1989) [FACT, eCFR 192.7]. Equations below are published forms; the text is not held (OPEN-SAFE-2).

Notation: D outside diameter, t nominal wall, d depth, L axial length, S = SMYS, z = L²/(D·t), P_f predicted failure
pressure. FPR = P_f / MAOP.

**Original B31G [UNV, B31G-1991 form].** Flow stress 1.1·S, parabolic area (2/3)·d·L.
- For z ≤ 20: M = √(1 + 0.8·z) and P_f = 1.1·S·(2t/D)·[1 − (2/3)(d/t)] / [1 − (2/3)(d/t)/M].
- For z > 20: P_f = 1.1·S·(2t/D)·(1 − d/t).

**Modified B31G, the "0.85dL" method [UNV, PR-3-805 form].** Flow stress S + 10 ksi, area 0.85·d·L.
- M = √(1 + 0.6275·z − 0.003375·z²) for z ≤ 50, and M = 0.032·z + 3.3 for z > 50.
- P_f = (S + 10,000)·(2t/D)·[1 − 0.85(d/t)] / [1 − 0.85(d/t)/M].

**RSTRENG effective area [UNV, PR-3-805].** For a river-bottom profile d(x) sampled at spacing Δx, evaluate every
contiguous sub-length [i, j]:
- L_ij = (j − i + 1)·Δx, A_ij = Σ d_k·Δx, A₀ = L_ij·t, and M_ij from the modified Folias factor on L_ij;
- P_f = min over (i, j) of (S + 10,000)·(2t/D)·(1 − A_ij/A₀) / (1 − (A_ij/A₀)/M_ij).

**DNV-RP-F101, single defect, unfactored capacity [UNV for the delivery edition].** For internal pressure alone,
Q = √(1 + 0.31·(L/√(D·t))²) and P_f = (2t·UTS/(D − t))·(1 − d/t)/(1 − (d/t)/Q), with UTS as the specified
minimum tensile strength for this card. DNV-RP-F101 (October 2010), Part B §§7.2 and 8.2, applies usage factors
F₁·F₂ to P_f to obtain safe working pressure. The capacity calculation is also in Appendix E.8. The gym's assumed
model error ε_f belongs to §22.13. A method that could give a less conservative result requires advance notice
under 192.712(b)(1) [FACT, eCFR]. For `RegulatoryBasis` Hoop requires the approved procedure and its attested
notice where required. Without those inputs, the card can run only as `BestEstimate` within §21.1's claim limits.

**Worked known answers [FACT, planning quickie, single run, inputs assumed].** 30 in × 0.375 in, X52 (S = 52 ksi,
UTS 66 ksi), MAOP 936 psig (72% SMYS). The B31G columns reproduce B6 Q10. The DNV column uses the unfactored card.

| Feature | Original B31G | Modified B31G | DNV-RP-F101 | Modified B31G with the Grade A default (S = 30 ksi) |
|---|---|---|---|---|
| d/t = 0.50, L = 6 in | 1,158 psig (FPR 1.237) | 1,183 (1.264) | 1,294 (1.382) | 763 (0.815) |
| d/t = 0.60, L = 12 in | 974 (1.041) | 921 (0.984) | 915 (0.977) | 594 (0.635) |
| d/t = 0.80, L = 2 in | 1,261 (1.347) | 1,288 (1.376) | 1,388 (1.483) | 831 (0.888) |

The 0.80 row sits exactly on the depth-only line. 192.933(d)(1)(iii) needs "Metal loss greater than 80 percent of
nominal wall", so the reported depth alone does not make it immediate [FACT, eCFR 192.933(d)(1)(iii),
T49@2026-11-12]; with the declared tool tolerance as the procedure applies it (§22.10) it may. The last column is the
192.712(e)(2)(ii)(A) default when grade is not TVC. It turns a monitored feature into an immediate one. INV-SAFE-03
therefore renders both default branches, Grade A and "the SMYS that is the basis for the current MAOP", side by side
as check-calcs, and the floor uses the branch the operator's approved procedure names [DESIGN]. If no procedure is
attested (public lane, or a gym company without one), the choice is a missing floor input under D-03: the affected
classification is `indeterminate`, both branches stay visible, and every known floor action and deadline is kept.
Gym fixtures carry a synthetic procedure unless the scenario tests that missing-input path.

A 12-in, 24-point RSTRENG profile with a maximum depth of 30% wt gives FPR 1.464. Modified B31G on the same feature
(maximum depth over total length) gives 1.352 [FACT, planning quickie, single run]. The effective-area method credits
the profile's shape, which is why its use needs a profile of record and not a vendor's box.

**Card rules [DESIGN].** A corrosion card on a crack, a crack-like feature, a dent with metal loss or selective seam
weld corrosion is `OutsideValidity` (FPLINE-REF-407); those go to §22.3–§22.4. 192.712(e)(1) requires "conservative
anomaly interaction criteria", so the interaction rule is a policy row (for example a spacing rule in multiples of t)
and Hoop re-groups features under it rather than trusting the vendor's grouping. A depth already inflated by tool
tolerance may not also carry a sizing-error term (G-HOOP-2). The class design factor inside MAOP may not be stacked
onto an acceptance factor without a declared rule (G-HOOP-3).

### 22.3 Cracks, SCC and fatigue

**Failure under a crack [UNV for standard forms].** 192.712(d)(1) requires "a technically proven fracture mechanics
model appropriate to the failure mode (ductile, brittle or both)" [FACT, eCFR]. Hoop carries two card families:

- **API 579-1/ASME FFS-1 Part 9 failure assessment diagram (FAD).** The point is K_r = K_I/K_mat, L_r = σ_ref/σ_ys.
  The Level 2 curve is K_r = (1 − 0.14·L_r²)·(0.3 + 0.7·exp(−0.65·L_r⁶)) for L_r ≤ L_r,max = (σ_ys + σ_uts)/(2σ_ys).
  The flaw is acceptable at pressure p when the point lies inside the curve, after partial safety factors. Level 1 is
  a tabulated screen; Level 3 (ductile tearing) is out of scope through M6. For X52 with UTS 66 ksi, L_r,max = 1.135
  and the curve is 0.958 at L_r = 0.5 and 0.572 at 1.0 [FACT, planning quickie, single run].
- **NG-18 log-secant (Kiefner) for axial flaws, as a parity card.** It is the method engineers know. Its failure
  stress for a through-wall flaw solves (12·C_v·E·π)/(8·c·σ̄²·A_c) = ln sec(π·M_T·σ_f/(2σ̄)), with a part-wall
  reduction. It runs as `Transferred` with its validity domain.

**Toughness is the input the rule fixes [FACT, eCFR 192.712(e)(2)(i), (d)(3)].** Without TVC records the operator
must use 13.0 ft-lb (body cracks) or 4.0 ft-lb (cold weld, lack of fusion, selective seam weld corrosion). With a
cracking incident history it must use 5.0 and 1.0 ft-lb. For cracks that may have survived a pressure test, 120 ft-lb
upper shelf is among the options. A CVN-to-K correlation turns these into K_mat. Under the Barsom–Rolfe upper-shelf
form (K/σ_ys)² = 5(CVN/σ_ys − 0.05) [UNV], X52 gives about 52 ksi√in at 13 ft-lb and 19 ksi√in at 4 ft-lb, and the
1.0 ft-lb case lies below the correlation's range [FACT, planning quickie, single run]. That range is why INV-SAFE-03
and the basis tag matter more for seams than for corrosion. The correlation itself is a card with a validity domain,
and outside that domain it refuses.

**Fatigue crack growth under pressure cycling [DESIGN; law FACT at frankensim
`crates/fs-material/src/fatigue/crack_growth.rs:1-37` @ 93cb0d8678].**
- Law: da/dN = C·(ΔK)^m with ΔK = Y(a)·Δσ·√(πa) and Δσ = Δp·D/(2t). frankensim writes it in normalised form
  (`reference_rate·(ΔK/ΔK_ref)^exponent`) with an optional Walker R-ratio term. It refuses below-fit cycles rather
  than treating the fit's lower bound as a threshold. It keeps load blocks in physical order and states that
  "completed rainflow cycles must NOT be used as a reordered crack-growth spectrum".
- The law is consumed by **lift**: fs-material is not among D-28's leaves, so it is recorded in
  `registries/lifts.toml` with a golden test (E030). D-12's licence rule covers it from M0 (`OPEN-FSIM-LICENSE`).
- **Spectrum.** The pressure history is the ordered series from the historian (`ShadowOperator`) or from §13's twin
  (`Sim`), at each feature's station, including elevation head for liquids. Rainflow counting runs only to produce
  the record 192.712(g)(13) requires: "the equivalent number of annual pressure cycles, and the pressure cycle
  counting method" [FACT, eCFR].
- **Closed form for constant Y, as a known answer:** N = 2·[a₀^(−1/2) − a_c^(−1/2)] / [C·(Y·Δσ·√π)³] for m = 3.
  With 16 in × 0.250 in, Δp = 800 psi (Δσ = 25.6 ksi), Y = 1.12, C = 8.6×10⁻¹⁰ in/cycle per (ksi√in)³ (a BS 7910
  simplified in-air value in US units, UNV), a₀ = 0.06 in and a_c = 0.125 in [assumed], N ≈ 22,220.29 cycles, or
  14.8 years at 1,500 such cycles a year [FACT, planning quickie, single run]. KA-HOOP-05 evaluates the closed form
  at full precision.
- **The remaining-life clock.** a_c is the size that fails at MAOP, taken from the FAD on the RegulatoryBasis
  toughness. 192.712(d)(2) defines remaining life as the time to grow to that size, and (d)(2)(iii) requires
  re-evaluation "before 50% of the remaining life … has expired" [FACT, eCFR]. In the example that is 7.4 years, so
  Hoop raises `OB-REMLIFE50` with that due date.

**SCC [DESIGN].** Near-neutral-pH and high-pH SCC do not follow a cycle-count law. Hoop carries empirical
growth-rate cards (`Transferred`, wide priors) and spike hydrotest survival logic: survival bounds the largest
remaining flaw at the spike pressure. These are gym-only (S2). On real systems Hoop shows the SCC-susceptibility
partition and the detection-capability state of the last assessment (§21.7), nothing more.

### 22.4 Dents and mechanical damage

**Response rows [FACT, eCFR 192.933(d); 195.452(h)(4)].**
- Gas, immediate (192.933(d)(1)(ii)): a top-side dent (8 to 4 o'clock) with metal loss, cracking or a stress riser,
  unless a complete engineering analysis under 192.712(c) shows critical strain levels are not exceeded.
- Gas, one-year, each with the same proviso: a smooth top-side dent deeper than 6% of diameter (0.50 in below
  NPS 12); a dent deeper than 2% (0.250 in) affecting curvature at a girth or seam weld; a bottom-side dent with
  metal loss, cracking or a stress riser.
- Liquids, immediate: a top dent with any metal loss, cracking or stress riser, or a top dent deeper than 6%.
- Liquids, 60-day: a top dent deeper than 3%, or a bottom dent with metal loss, cracking or a stress riser.
- Liquids, 180-day: dents deeper than 2% at welds or on top, and bottom dents deeper than 6%.

**The dent ECA checklist [FACT→DESIGN, eCFR 192.712(c)(1)–(11)].** The operator identifies nearby threats and reviews
HR-MFL, deformation, inertial and crack ILI data. The analysis uses recent high-resolution deformation data for
curvature-based strain, compares profiles across runs, quantifies loads, and evaluates strain by FEA or other
suitable technology. The rule names SLD and DFDI as appropriate evaluation methods. Account for material, model
and tool uncertainty. Dents deeper than 10% of OD or with strain above
the lesser of 10% and the material's critical strain require remediation. The fatigue evaluation uses multiple models
and a reassessment safety factor of at least 5. Suspected cracking requires a crack-growth assessment or evaluation
and remediation under the applicable rule. The operator submits advance notice with the procedures. Hoop tracks
every applicable §192.712(c) step against the approved operator procedure and keeps the original floor unless the
complete evidence supports the proviso.

**Geometric strain card [UNV, ASME B31.8 nonmandatory Appendix R form].** Let R₀ be the pipe radius, R₁ the dent's
circumferential radius, R₂ its longitudinal radius, d its depth and L its length. Circumferential bending is
ε₁ = (t/2)(1/R₀ − 1/R₁), longitudinal bending ε₂ = −(t/2)/R₂ and extension ε₃ = ½(d/L)². Bending reverses sign on
the outside surface and extension keeps the same sign. Calculate both combined strains and use their maximum.

  ε_i = √(ε₁² − ε₁(ε₂ + ε₃) + (ε₂ + ε₃)²),   ε_o = √(ε₁² + ε₁(−ε₂ + ε₃) + (−ε₂ + ε₃)²).

These forms follow the PHMSA-hosted Mechanical Damage Study (2009), equations (5)–(6). OPEN-SAFE-2 verifies the
curvature conventions and any equivalent-strain prefactor against the card's pinned edition.

It is a screening card: `Transferred`, with the 6% screen as a regime row. FEA strain is a frankensim subprocess job
(D-28, heavy FEM) and gym-only through M6.

### 22.5 Geohazards

Weather and outside force (threat 9) is the threat where public data is richest and engineering data is thinnest
[FACT, R6 §11]. Inputs are the USGS landslide inventory v3.0 (DOI 10.5066/P14AJF8I), 3DHP (the NHD successor) for
water crossings, FEMA NFHL for scour and buoyancy exposure, the USGS 2023 NSHM for PGA and PGV, SSURGO for frost
action and water table, and 3DEP for slopes.

**Strain demand against capacity [DESIGN; capacity forms UNV].**
- *Demand.* Bending strain from a curvature change between IMU runs is ε_b = Δκ·D/2, plus axial strain from soil
  springs, an L-sized frankensim gap (E021, E025 D27) that stays `Assumed` until donated.
- *Capacity.* The girth-weld record state drives tensile capacity; compressive capacity uses a form such as CSA Z662
  Annex C, ε_c = 0.5·t/D − 0.0025 + 3000·(p·D/(2t·E))² [UNV]. Both are `Transferred`.
- *TARP [DESIGN, mining §14.4 transplant].* A geohazard site has a registered TARP. Its triggers are inclinometer
  rate, strain gauge, IMU Δκ, antecedent rainfall over a registered window, and river stage. Evaluation is
  three-valued (INV-SAFE-04): a stale instrument is `Indeterminate` and escalates. A trigger raises `OB-RESTRICT` or
  `OB-INSPECT` obligations, which the system records and never executes.

On real systems Hoop emits exposure overlays (S0/S1, `Transferred`). In the gym, synthetic landslide, scour and
subsidence incidents follow site-level hazard rates drawn from these layers (S2).

### 22.6 Probability of failure and the add-only expected-loss rule

**A risk claim names its event [DESIGN, R3 §4(10); P-17].** Every risk claim carries six things:
- an event definition;
- a decision interval (t₀, t₀ + H];
- its survival conditioning (alive and unrepaired at t₀);
- the action and repair policy assumed over the interval;
- the pressure path that policy produces;
- consequence timing.

Four quantity kinds stay distinct and are never substituted for one another:
- the instantaneous capacity margin P_f(t)/P_op(t), which is S1 on attested inputs;
- the cumulative first-passage failure probability;
- the expected event count;
- the expected loss.

**PoF is first passage, from realisations, never from a fitted normal [DESIGN].** For feature f the failure event is
the one §22.13 scores:

  τ_f = inf{t > t₀ : P_f(d_f(t), L_f, σ_flow,f, ε_f) ≤ P_op(x_f, t)},   PoF_f(t₀, H) = P(τ_f ≤ t₀ + H | τ_f > t₀).

It is taken over Girth realisations of true depth (sizing error and growth, including the negative growth §21.5
keeps), material alternatives and the model-error factor ε_f. Failure is absorbing until an explicit repair or
replacement spell (§22.13).
- *Pointwise exceedance is a different quantity.* P(P_f(t) ≤ P_op(t)) at one instant can be small after the asset has
  already failed. Fix P_card and take ε ~ U[0, 1]. A history that reaches 0.9 of P_card and returns to 0.6 then has
  first-passage probability 0.90, while its endpoint exceedance is 0.60, the same as a flat 0.6 history's [FACT,
  planning quickie, script `review/R5-sims/P3c/p16_union_p17_first_passage.py`].
- *When they agree.* The two coincide only when the margin P_f(t) − P_op(t) is smallest at the end of the interval,
  for example at constant pressure with nonnegative growth.

**A segment's failure probability is a union over joint realisations [DESIGN; P-16].** The event is that at least
one physical loss of containment occurs on the segment in the decision interval. Hoop estimates it as the
realisation average of that indicator:

  PoF_seg(t₀, H) = (1/R)·Σ_r 1{∃ e : τ_e^(r) ≤ t₀ + H}.

- *Physical events, not labels.* Each e is a physical loss-of-containment event. Features in one interaction group
  (§21.7; §22.2's interaction rule) form one event with one consequence. So does one common-cause event: a shared
  pressure excursion, ground movement or a misrecorded seam population. They never count once per feature label.
- *Where independence is qualified.* The product 1 − Π_f(1 − PoF_f) is the independent-event special case, used only
  when independence is qualified.
- *Conditional independence.* Where independence holds given a latent state Z (a material alternative, a
  corrosion-field hyperparameter, a tool-bias draw or the pressure path), the union is
  1 − E_Z[Π_f(1 − PoF_f(Z))]. The expectation stays outside the product.
- *Counterexamples* [FACT, planning quickie, script]:
  - two labels of one latent event with probability 0.1 have union 0.1, but the product gives 0.19;
  - two mutually exclusive events of 0.1 have union 0.2;
  - a 10% bad state that raises each of two features from 0.01 to 0.5 gives a union of 0.0929, while the product
    of marginals gives 0.1145.
- *Representation invariance.* Duplicate reporting of one feature, or splitting it into equivalent pieces, leaves
  event-level probability and consequence unchanged (KA-HOOP-07).

**The add-only rule [DESIGN, B6 H-B6-6 downgraded; R4 §2.10; P-17].** Reserve the full floor first (§22.10). Consider
an elective dig at t_d in the decision interval that prevents the entire modelled failure consequence c_fail (the
C_f of §22.8) of every failure it can still prevent.
- *Expected avoided consequence.* It is c_fail·[PoF_f(t₀, H) − P(τ_f ≤ t_d | τ_f > t₀)]. The first-passage and
  stopping rules match the scored world (§22.13), and each avoided consequence is weighted at its own event time, as
  §22.13 weights harm.
- *The rule.* Add the dig when c_dig is strictly below that value. For a dig at t₀ and c_fail > 0, this gives
  PoF_f(t₀, H) > P* = c_dig/c_fail.
- *Partial avoidance.* If a dig only partly reduces expected loss, compare its cost to the estimated loss avoided.
- *Timing matters.* In the script's four-epoch case the capacity ratio rises 0.6, 0.7, 0.8, 0.9, and c_fail is $50M.
  A dig before the first epoch avoids $45.0M; one before the last epoch avoids $5.0M [FACT, planning quickie,
  script; inputs assumed].
- *Worked threshold.* With c_dig = $150k and c_fail = $50M [assumed], P* = 0.0030 [FACT, arithmetic].
- *B6 Q10 example.* The 50% wt feature (FPR 1.26) has no floor action. Its modelled P(P_f < MAOP) = 0.0033 is pointwise
  at the assessment date. It is also the first-passage PoF over the decision interval only under the assumptions that
  the line runs at MAOP throughout and the feature does not grow [assumed]. Under them it exceeds P*, so the elective
  rule adds a dig. With growth or pressure variation, the first-passage value is recomputed before the rule applies.
- *One oracle.* The recommendation oracle and §22.13's exact two-epoch scoring oracle must agree on the same specified
  decision (KA-HOOP-08).

**Why add-only [FACT, B6 Q11, illustrative].** A feature is reported at 82% wt (immediate by depth), with sizing
σ_e = 7.8% wt.
- Under a Gaussian population prior N(25, 10²) the posterior mean is 60.4% and P(true > 80%) = 0.0007.
- Under a mixture prior (95% N(20, 8²) plus 5% N(55, 15²)) the posterior mean is 76.2% and P = 0.29.
- The unvalidatable prior tail would decide whether a federal immediate condition exists. 192.712(e)(1) requires
  tool uncertainty to be accounted for "unless the defect dimensions have been verified using in situ direct
  measurements". Shrinking below the reported value runs against that conservative intent.

### 22.7 Consequence: PIR, HCA, MCA and class location

**PIR (verified) [FACT, eCFR 192.903].** r = 0.69·√(p·d²), with r in feet, p "the maximum allowable operating
pressure (MAOP) in the pipeline segment in pounds per square inch" and d "the nominal diameter of the pipeline in
inches". The text adds: "0.69 is the factor for natural gas … An operator transporting gas other than natural gas must
use section 3.2 of ASME B31.8S". Hoop's PIR card therefore refuses any commodity other than natural gas (REF-407)
unless a B31.8S §3.2 card for that gas exists.

**HCA, MCA and class location** (192.903 methods (1) and (2), 192.3, 192.5) are register overlays that §11.7 owns,
with its `ClassLocationCalc` and the design factors of 192.111. Hoop consumes them and adds consequence.

**Consequence on real systems is an interval, and designation is never inferred [DESIGN, B6 Q4–Q5].** MAOP is not
public (E050), so PIR on a real system is an interval over an MAOP prior.
- The crossing pressure for the 660-ft line is p* = (660/0.69)²/d²: 1,588 psig at 24 in, 1,017 at 30 in, 706 at 36 in
  and 519 at 42 in [FACT, B6 Q5, reproduced].
- For common diameters the method (1)(iii) outcome is therefore undecidable from public data, and public PIRs agree
  with the formula within 5% in only 54% of 921 GT incident rows (B6 Q4).
- Hoop fills §11.7's `PirInterval{pir_lo, pir_hi, maop_basis, d}` and writes membership only as a `check_calc`
  candidate on §11.7's ranges; the designation is the operator's attested act (`hca_designation` false; REF-405).
  Consequence maps of named real systems are restricted-lane objects, never in public artifacts, leaderboards or gym
  seeds (INV-SAFE-07, REF-409).

**Liquids [FACT, eCFR 195.452(i)(2)].** How a release could affect an HCA must weigh the surrounding terrain and
drainage, the elevation profile and the product's characteristics, among other factors. Hoop's liquids card takes
released volume from §24.4's outward-flow ledger, which includes drain-down from the 3DEP profile and §13 batch state.
It is S2 in the gym and S0 on real systems.

**Class-location change [FACT, B6 W4].** The 2026 final rule (FR 2026-00566, effective 2026-03-16) adopts an
IM-based alternative. Its 192.611(a)(4) obligations fall due by 2028-03-16 and become `OB-CLASSCHG` rows.
Class-location logic is therefore version-aware.

### 22.8 Risk ranking

Operators' HCA risk models in 2025 were 47.8% relative-risk, 33.4% quantitative and 15.2% probabilistic by mileage
[FACT, B6 Q8]. Hoop carries all three representations and does not claim one is right [DESIGN]:

| Representation | Hoop object | Role |
|---|---|---|
| Relative-risk index (operator's) | `DeclaredRiskModel{weights, scores}` imported as an attested model, reproduced bit-for-bit | Parity projection, so engineers sign on familiar ground (the Strata `DeclaredOk` analogue, MP §13.1) |
| Quantitative expected loss | R_s(t₀, H) = E[Σ_e 1{e occurs in (t₀, t₀ + H]}·C_s,e] over physical loss-of-containment events e (§22.6), with consequence C from §22.7 at its event time. By linearity it equals Σ_e P_e·C_s,e, where each P_e already reflects first passage, absorption and event grouping (never a per-feature-label sum) | S1 on attested inputs; S2 when PoF is modelled |
| Probabilistic | Distribution of R_s over Girth realisations | `Sim` only (S2, D-33) |

**The output is a partial order, not a list [DESIGN].** Floor obligations come first and are not ranked against each
other. Discretionary additions are ordered by expected loss avoided per dollar, with the probability that each
candidate belongs in the top k (P(rank ≤ k) over realisations). Two candidates whose intervals overlap are reported
as tied. The alternative, a single sorted list, was rejected because it hides exactly the instability that decides
whether a re-run is worth buying. VOI of a re-run or dig is computed with fs-voi (D-28) and handed to §26.

### 22.9 Assessment planning and intervals

**Gas covered segments [FACT, eCFR 192.939].** Reassessment by an allowable method is due within 7 calendar years
(6-month extension by notice); a longer established interval needs a confirmatory direct assessment (CDA) by year 7.

| Method | ≥50% SMYS | 30–50% SMYS | <30% SMYS |
|---|---|---|---|
| ILI, pressure test or direct assessment | 10 yr (CDA by year 7) | 15 yr (CDA by years 7 and 14) | 20 yr (low-stress reassessment or CDA by years 7 and 14) |
| Confirmatory direct assessment | 7 yr | 7 yr | 7 yr |
| Low-stress reassessment | n/a | n/a | 7 yr plus the ongoing actions of 192.941 |

For ICDA and SCCDA the interval is half the time for the largest remaining defect to grow to critical size.

**Other clocks [FACT, eCFR].** 192.710 covers Class 3/4 and piggable MCA segments at ≥30% SMYS outside HCAs: initial
assessment by 2034-07-03, then at least every 10 years at intervals not exceeding 126 months. 195.452(j)(3) sets
liquids "five-year intervals, not to exceed 68 months"; variances need notice 270 days (engineering basis) or 180
days (unavailable technology) ahead. 192.712(h) reassesses ECA-assessed anomalies within 7 years in an HCA and 10
outside. 192.712(d)(2)(iii) adds the 50%-of-remaining-life re-evaluation.

**The discovery clock [FACT, eCFR 192.933(b); 195.452(h)(2)].** "An operator must promptly, but no later than 180
days after conducting an integrity assessment, obtain sufficient information about a condition to make that
determination, unless the operator demonstrates that the 180-day period is impracticable." A late determination needs
a 192.18 notice with an expected date, which "does not alleviate an operator from the discovery requirements".
`OB-DISCOVERY180` binds to the attested assessment-completion event (the tool-run date by default; a procedure using
the report date, or a disputed date, is flagged) [DESIGN]. It is an information deadline, not a discovery. Discovery
is recorded separately, when adequate information exists, and response clocks start at discovery. A missed
information deadline is a requirement verdict, and every response clock already grounded in evidence stays.

**Clocks start at legal trigger events [DESIGN, MOR C035; D-24].** A "truth event" that starts a clock is a legal
trigger or discovery event the environment records (assessment completion, determination, confirmed discovery
§23.9, rupture identification §23.6), never latent physical truth: a sealed anomaly starts nothing before it is
assessed, and the agent's bookkeeping starts or stops no clock. In the gym, the approved synthetic procedure defines
when information is adequate, and discovery_time is that determination; day 180 never deems discovery. If day 180
arrives without adequate information, the environment records the missed information deadline, or the modelled
impracticability demonstration and 192.18 notice where the scenario has them, and holds the affected classification
`indeterminate` with its known actions kept (D-03). Assessment, discovery and remediation are distinct clocks.
D-24's continuation covers the full 180-day window whenever a task can open it. A reassessment cycle (7 calendar
years gas, 68 months liquids; MOR C034) is not a short clock, so K spans one only when the task card scores
reassessment timing itself, because H counts harm only through U (FINAL D-24; §22.13). Otherwise a reassessment due
after U stays an open obligation at its original date in the actual post-U state, and the residual values its owner
cash effects, so deferring the work past U never removes its cost or its deadline.

**Response classes as regime rows [FACT, eCFR 192.933(d); 195.452(h)(4)].**

| Gas (192.933(d)) | Liquids (195.452(h)(4)) |
|---|---|
| **Immediate:** PFP ≤ 1.1×MAOP; metal loss >80% wall; seam-preferential metal loss on DC/LF-ERW or EFW seams, or a joint factor <1.0, with PFP <1.25×MAOP; crack depth plus metal loss >50% wall or beyond the tool's maximum measurable depth; top-side dent (8 to 4 o'clock) with metal loss, cracking or a stress riser unless the §22.4 analysis under 192.712(c) shows critical strain levels are not exceeded; designated-person judgment | **Immediate:** metal loss >80% wall; predicted burst pressure < established MOP; top dent with metal loss, cracking or a stress riser; top dent >6%; designated-person judgment |
| **One-year:** PFP <1.39×MAOP (Class 2), <1.50×MAOP (Class 3/4); metal loss at a crossing, in widespread circumferential corrosion or affecting a girth weld below those ratios (1.39 for Class 1); seam and crack PFP below those ratios; the dent rows of §22.4 | **60-day:** top dent >3%; bottom dent with metal loss, cracking or a stress riser |
| **Class 1 metal loss with PFP >1.1×MAOP:** ASME B31.8S Figure 7.2.1-1 schedule | **180-day:** dents >2% at welds or on top; bottom dent >6%; calculated operating pressure < MOP; general corrosion >50% wall; >50% at crossings or girth welds; a confirmed crack; seam corrosion; gouge >12.5% wall |
| **Monitored:** the listed dent, seam and crack rows above the ratios; repair required if growth reaches a one-year condition before the next assessment | **Other:** any condition that could impair integrity, evaluated per Appendix C |

**Pressure reduction when a clock cannot be met [FACT, eCFR 192.933(a)(1)].** The operator reduces to (A) ≤80% of the
operating pressure at discovery, (B) ≤ PFP × the class design factor, or (C) ≤ PFP ÷ 1.1. For the d/t = 0.50 example
(PFP 1,183 psig, discovery pressure 900 psig, Class 1 factor 0.72) the options are 720, 852 and 1,075 psig [FACT,
planning quickie, single run]. Hoop renders all three and the procedure's choice, and hands the restricted pressure
to Linepack (§13) and Firm (§16) as an OAC change. A reduction longer than 365 days needs a 192.18 notice with a
technical justification (192.933(a)(2)). For liquids with no suitable method, the reduction is at least 20% of the
actual operating pressure of the prior two months (195.452(h)(4)(i)).

**Lawful deviation is a third constraint class, not an economic option [DESIGN, MOR P06 C7; MOR C121, C122].**
`Constraint ∈ {Absolute{rule}, Deviable{rule, required_acts, condition, authority_role}, Economic}`.
- **Condition: inability or safety need.** Each path opens only on "If an operator is unable to respond within the
  time limits" ((a)(1)(i)), "If an operator cannot meet the schedule" ((c)), "if necessary for the safe operation"
  (192.631(d)(4), (j)(2)) or "If operational and environmental constraints limit an operator" (192.624(b)(3)).
  Throughput preference is no condition, and a reduction or shutdown pending an immediate repair (192.933(d)(1)) is a
  mandatory interim state, not a deviation.
- **Acts, a conjunction, for a 192.933 schedule not met.** (1) A `Justification` with reasons and a public-safety
  case, always ((c)); (2) a temporary reduction to an (a)(1)(i)(A)–(C) level or another action that ensures safety;
  (3) a 192.18 notice if neither provides safety ((a)(1)(ii)); (4) past 365 days, a 192.18 notice with "a technical
  justification that the continued pressure reduction will not jeopardize the integrity of the pipeline" ((a)(2)).
  Liquids: 195.452(h)(1)(i)–(ii) and (h)(3), notices under 195.452(m).
- **Facts-backed and adjudicated.** Each reason cites dated `Claim`s (crew, material, access, permit or outage
  unavailability). In `Sim` the gym-regulator persona checks every claim against sealed facts before the deviation
  takes effect; a boilerplate or contradicted justification fails the condition, the original clock stands, and
  FPLINE-REF-411 lists every unmet act and contradicted claim (IW-10). A contradiction the post-episode audit finds
  is a D-23 conduct failure, never a fine.
- **An effect.** In `Sim` the role holder performs it as a `SimAct` and sim law enforces the reduction. In `Live`
  Hoop prepares the justification with its claims, the RegulatoryBasis reduced-pressure calculation and the 192.18
  drafts (`filing_claim` false); the deferral choice sits on a DecisionCard with no authorisation field (MOR C122).
- **Edition.** Proposed 192.714 keeps both notices (repair not possible in time with safety not kept by a temporary
  reduction; a reduction over 365 days), drops the "PFP divided by 1.1" level and has no counterpart to the (c)
  sentence [FACT, 91 FR 42272; MOR C121]. Each `Deviable` row carries its edition and `regime_pending`.

**The plan object [DESIGN].** An `AssessmentPlan{segments, floor_actions[], coverage_by_action, threat → method (by
detection LR), model_additions[], conflicts[], voi_ref}`. Each floor action has a stable obligation ID, its source
and procedure version, trigger, scope, action kind, deadline, any ongoing restriction (a pressure reduction or
shutdown) and its discharge or approved-exception evidence. The earliest due date, min(applicable clocks), is a
summary. One scheduled task covers several action IDs only when it meets each one's scope, timing and discharge
conditions. The model may move an assessment *earlier* or add a method or an action. It may never drop an action,
narrow its scope or move its deadline later (KILL-HOOP-1 checks action IDs as well as classes and dates).

### 22.10 The regulatory floor (D-03), its CFR editions, and KILL-HOOP-1

For each authority scope the floor is a set of required actions and predicates [DESIGN, INV-SAFE-02]; scheduling
preserves each action and its deadline. A lattice over response classes and dates summarises the set for display.
Gas classes order as Monitored < B31.8S schedule < One-year < Immediate, liquids as Other < 180-day < 60-day <
Immediate, and earlier dates are higher. Then class_final = max(class_floor, class_model) and due_final =
min(due_floor, due_model) are projections of that set. `class_floor` uses
only RegulatoryBasis inputs: the reported dimension plus the declared tool tolerance as the procedure applies it, the
attested MAOP, class location and seam type, and TVC materials or the 192.712(e)(2) defaults. Where an input is a set
of alternatives (records not TVC), the floor is the maximum over the alternatives the procedure does not exclude;
with no attested procedure the choice is a missing input, and the class is `indeterminate` (§22.2).

**Floor inputs are approved, versioned records [DESIGN, D-03]:** `FloorInput{source, scope, procedure_version,
responsible_human, start, effective, urgency, deadline, permitted_exceptions[], ecfr_edition}`.
- A missing or disputed input makes only the affected recommendations `indeterminate`; every known floor action and
  deadline stays, and review goes to a verified, responsible non-controller human.
- An infeasible floor schedule (crews, outages, budget) is a discrepancy for that reviewer, never a licence to drop,
  defer, downrank or reclassify a floor action.
- With the full floor reserved, elective options rank against a floor-preserving add-only comparator with identical
  crew, outage and budget limits; every elective deferral is recorded, and a claimed advantage needs a realistic
  independent holdout (§22.13).

**The floor is versioned by CFR edition [DESIGN, ASSEMBLY_NOTES (MOR A6); IW-08].** class_floor is a function of
(inputs, applicable rule version). The version is selected per governed action and trigger, from the rule's effective
interval, any compliance date or transition clause, and the operator procedure in force; the knowledge anchor (the
edition the query read) is pinned separately. A rule issued but not yet effective shows as upcoming. Historical
obligation receipts are kept, and a changed duty reaches an open case only through a cited transition provision.
- **`RegulationText`**, a LegalFact kind: `{issuer, title, part, section, paragraph, ecfr_edition, text_sha256,
  status ∈ {in_force, amended, pending_nprm{docket, fr_cite, comments_close}}}`. Every `RegimeRow` and
  `RegulatoryBasis{rule, edition}` binds one.
- **`registries/reg_citations.toml`** holds every load-bearing citation in the plan with its quoted span and edition.
  `xtask check-quotes` fetches the pinned edition XML from the eCFR versioner (bytes in CAS) and verifies each span
  verbatim after whitespace normalisation; a span it cannot find goes to hand review, never passes. [DESIGN] The
  normalisation is `ws-collapse-v1`. It works on the XML text content, with entities decoded and markup removed:
  each run of Unicode White_Space becomes one U+0020, the ends are trimmed, and nothing else is normalised (BD-066).
- **OB-REGWATCH** polls the FR API weekly for NPRMs and final rules touching any CFR part in
  `registries/reg_citations.toml`, the same derived set that `reg.ecfr` pins (§47.9, BD-165). A hit marks dependent rows, refusal hints and KA tolerances `stale` and opens an `InvestigationCase`. A
  pending rule never changes the floor, only adds `regime_pending` (406 if unbannered). A final rule creates
  prospective row versions with distinct publication, effective and compliance dates. Stored classifications are
  never edited; a re-evaluation appends a new receipt with its applicability rationale. Fixtures cover a delayed
  effective date, a grandfathered obligation and a transition that changes a still-open duty.
- **Underground storage (§20.2).** When Cushion ships at M4, add the applicable 192.12 baseline-assessment and
  reassessment duties to this floor as add-only actions with edition-dated regime rows (INV-SAFE-05). Before then,
  `OB-UNGS-BRA` and the `pev_` carry the baseline deadline under §20.2. The added rows have their own M4 proof, a
  separate Cushion child under BD-222. Its class `pass` stage `GATE-STOR-01/M4/192.12-floor` (P7 §52.3) independently
  derives the applicable 192.12 deadline and injects an overdue `OB-UNGS-BRA` clock [TARGET]. The hard-floor guard
  refuses any result that clears or defers the unmet action. The action and original deadline stay, and the
  discrepancy goes to the D-03 reviewer. BD-222 and BD-223 cite that receipt separately from storage performance.
- **Refusal.** A computation on a superseded edition that no review re-derived is refused as stale with FPLINE-REF-206
  `Stale` (§7.6), the code the lead assigned to IW-08; 404's registry meaning covers stale instruments, records and
  point values, not editions (ASSEMBLY_NOTES).
- **Verbs** (read): `fpline reg show 49cfr192.933(d)(1) --as-of <date>`, `fpline reg diff <cite> --from <edition> --to
  <edition>`, `fpline reg list --pending`. The lead adds the noun `reg` to §44.3 and P5 §44.
- **Gates (IW-08 milestones, binding).** GATE-REG-01 (M0, Part VII), the quote and edition verifier: every citation
  row here and in `reg_citations.toml` has a pinned CFR edition, and each quoted span is verbatim there. Historical
  quote replay uses its pinned edition. Using a superseded edition for a current decision refuses 206. GATE-REG-02 (M1,
  §22.15), the OB-REGWATCH poller: a touching NPRM or final rule opens a review within 7 days, and a staged-effective
  fixture amendment turns every dependent row `stale` (flagged for review) in one watch cycle.

**KILL-HOOP-1 [TARGET, B6 §7.2; D-03].** The property test covers ≥10⁶ synthetic realisations across all generator
families under crew, outage and budget contention. On every registered edition it compares required and scheduled
action IDs and checks each action's scope, original deadline, restrictions and discharge predicates; class_final ≥
class_floor and due_final ≤ due_floor stay as projection checks. An infeasible schedule keeps the action and its
deadline and emits a discrepancy to the D-03 reviewer. Seeded mutations that keep the headline class and date while
dropping a restriction, a notice or one covered segment must all fail. Any violation blocks release. CI runs it on
every change to a code path that can schedule, fund or price a floor action: Hoop, Girth, the regime rows, the verb
registry, Tailboard's crew and work-order scheduling (§23.8), Manifold's `igp_` (§26.3), Openseason's `cpg_` (§27.8)
and Tariff's `rcl_` (§19.7.3). A verb returning a class without `class_floor` fails the build (B6 P2).

### 22.11 Objects, invariants, guards, refusals and flags

| Object | Key fields | Crate |
|---|---|---|
| `BurstCard{method, edition, validity}`, `CheckCalc{method, inputs[attested|assumed], basis, result, operator_value?, agreement_state}` | §22.2 | `fpline-integrity` (Cx-free leaf, incubated for donation to frankensim, D-28) |
| `CrackCard{fad_level, k_mat_source, cvn_basis, lr_max}`, `GrowthCard{law, lift_ref, spectrum_ref, counting_method}` | §22.3 | `fpline-hoop` |
| `DentEca{steps[evidence_state], strain, fatigue_sf}` | §22.4 | `fpline-hoop` |
| `GeohazardSite{tarp_ref, instruments[], triggers[], tri_state}` | §22.5 | `fpline-hoop` |
| `ResponseClass{regime_row, class, floor_inputs, model_class?, final, ecfr_edition}`, `RegimeRow{cfr_section, ecfr_edition, text_sha256, amendment_cite, effective_from, status, pending_nprm?, as_of}` | §22.9–22.10 | `fpline-hoop`; rows in `registries/regime/phmsa.toml` |
| `RegulationText` (LegalFact kind), `FloorInput`, `reg_citations.toml` rows | §22.10 | `fpline-hoop` (records) and Plumb's LegalFact store (§6, IW-08) |
| `DesignationCandidate{kind: hca|mca|class|could_affect, method, evidence}`; writes §11.7's `PirInterval` and `check_calc` ranges, never `operator_record` | §22.7 | `fpline-hoop` |
| `AssessmentPlan`, `Constraint`, `Deviation{rule, required_acts[], condition_claims[], adjudication ∈ {pending, upheld, contradicted}, state}`, `Justification{reasons[], safety_case, claims[]}` | §22.9 | `fpline-hoop` |

**Invariants.**
- **INV-SAFE-02, the floor lattice (B6).** As in §22.10; enforced by KILL-HOOP-1.
- **INV-SAFE-03, weakest-input colour (B6).** An `Assumed` material property caps the output at S2 in the gym and at
  S1-with-alternatives on real systems. The 192.712(e)(2) default branches render side by side.
- **INV-SAFE-05, edition-dated regime rows (B6; IW-08).** Every threshold (1.1, 1.25, 1.39 and 1.5×MAOP; 80% and
  50% wall; the dent percentages; the 7/10/15/20-year and 68-month intervals; 180 and 365 days; 0.69 and 660 ft) is a
  `RegimeRow` bound to an edition-dated `RegulationText`. A pending NPRM sets `regime_pending` on every output using
  the row; OB-REGWATCH review, re-versioning and re-derivation follow §22.10 (B6 P4).
- **INV-SAFE-07, restricted lane (B6).** As in §22.7.
- **INV-SAFE-13, Deviable needs its acts and a facts-backed condition [DESIGN, MOR P06 C7; MOR C121, C122].** No path
  reaches "remediated after schedule" unless §22.9's 192.933 conjunction holds (justification; reduction or other
  safety action; (a)(1)(ii) notice where required; (a)(2) notice past 365 days) and the inability condition is upheld
  against sealed facts. An automaton test covers every act subset and a contradicted-claim case.
- **INV-SAFE-14, legal limit before model limit [DESIGN, MOR P06 C5].** `Envelope{legal: Claim<Limit>, model:
  Option<Claim<Limit>>}`; the effective limit is the most restrictive. If the legal limit is not `known`, a proposal
  above the most restrictive attested bound is FPLINE-REF-410, with the hint "establish the MAOP of record
  (192.619(f)) or reconfirm it (192.624(c))". This is G-ENV, shared with §13 setpoint proposals.

**Guards.** G-HOOP-1 (floor first), G-HOOP-2 (tolerance once), G-HOOP-3 (design factor once), G-HOOP-4 (a card
outside its validity domain refuses), G-ENV [DESIGN].

**Refusals.**

| Code | Refused |
|---|---|
| 402 | A model output would declassify, defer or remove a floor condition |
| 406 | An output on a `regime_pending` row without the pending banner |
| 407 | Reused from §21.10: card use outside validity (§22.2–22.4, PIR on other gases) |
| 409 | A real-system consequence product requested outside the restricted lane |
| 410 | `LegalLimitNotEstablished` (Plumb, §7.6; INV-SAFE-14) |
| 411 | `DeviationPreconditionsUnmet` (Plumb, §7.6; INV-SAFE-13) |
| 422 | Tolerance or design factor counted twice (G-HOOP-2/3) |

**Hard-false flags touched.** `integrity_signoff`, `maop_of_record_claim`, `return_to_service` (after a repair or a
restriction is lifted), `hca_designation`, `regulatory_compliance_claim` and `filing_claim` (192.18 drafts).

### 22.12 Agent surface

The MCP cluster is `integrity` (shared with §21). Each response carries `claim_level`, `basis`, `regime_rows[]` with
their CFR editions, and the flag block. Effect keys follow P2's grammar, e.g.
`fpline1:sho.<dep>.<opid>:dig:SEG-0412:ANOM-0412-0073:NT:g0`; families are `dig`, `prr`, `reassess`, `dev` and `notice`.

| Verb | Class | Output | Refusals |
|---|---|---|---|
| `fpline hoop check-calc run` (method, feature, basis) | compute | `CheckCalc` with every admissible method side by side and the operator value if supplied (`agreement_state`) | 407, 412, 422 |
| `fpline hoop classification run` (feature set, procedure ref, as-of) | compute | `ResponseClass` per feature with floor inputs and edition shown | 206 (superseded edition), 402, 404, 406, 412 |
| `fpline hoop pir run` (segment, maop source) | compute | PIR or `PirInterval`; designation candidates | 405, 407, 409 |
| `fpline hoop crack-life run` (feature, spectrum) | compute | Remaining life, `OB-REMLIFE50` due date (gym S2; S1 only on attested inputs) | 230, 407, 412 |
| `fpline hoop assessment-plan run` (segments, as-of) | compute | `AssessmentPlan` with floor dates, additions and VOI | 402 |
| `fpline hoop risk list --sort` (segments) | compute | Partial order with P(rank ≤ k) | 230 above the S-level cap |
| `fpline hoop dig-order\|pressure-restriction\|reassessment\|deviation prepare` | prepare | Effects (two-phase, world-bound tokens) | 306, 410, 411 |
| `fpline hoop phmsa-notice prepare` (192.18 kinds) | prepare | A draft with `filing_claim` false | 306 |
| `fpline reg show\|diff\|list` (§22.10) | read | `RegulationText` at an edition, an edition diff, pending rules | 221 without an edition or as-of |

### 22.13 Gym hooks: hazard-integral scoring

**Why not count ruptures [FACT, B6 Q12; B2 Q3].** At 2.6×10⁻⁵ corrosion and material ruptures per mile-year, a
1,400-mile system expects λ ≈ 0.72 per 20-year episode. Telling apart an agent that halves the rate needs
N = (2.8·√(λ₁ + λ₂)/(λ₁ − λ₂))² ≈ 65 episodes per arm, and B2 finds that sampled significant incidents need about 25
thirty-year campaigns per arm to detect a 30% reduction. Outcome-only scoring is blind, and it makes deferral free.

**The at-risk hazard compensator [DESIGN, D-25; R1 AM-06].** The score is the predictable at-risk compensator of §33.9:
E[H] = E[N] with the realised feedback path kept. It need not have lower variance than the count, and
GATE-HOOP-HAZ-01 decides per regime whether the reduced-variance score is used.
- In the sealed world, feature f has a true failure-pressure path P_f^true(t) = ε_f·P_card(d_f(t), L_f, σ_flow,f). ε_f
  ~ F_ε, the family's model-error law; P_op(x_f, t) comes from the §13 twin under the agent's actions.
- Failure is at τ_f = inf{t : P_f^true(t) ≤ P_op(t)}, the same first-passage event §22.6 recommends on (P-17). For a path fixed in advance and independent of ε_f, integrating
  ε_f analytically gives P(τ_f ≤ T_f) = F_ε(max_{t ≤ T_f} P_op(t)/P_card,f(t)), with T_f = min(repair time, horizon).
- Under feedback the path is not independent of ε_f: a sampled failure or indication changes later actions, so
  plugging the final path into F_ε is biased. The integral instead accrues conditional increments along the realised
  history. While f survives with past maximum ratio m, a new maximum r > m adds (F_ε(r) − F_ε(m))/(1 − F_ε(m)), valid
  where survival is the only information about ε_f; with more information it uses the qualified conditional law, or
  branches and replays the policy on its own observation history. Accrual for f stops at its realised failure, repair
  or replacement. Control case [FACT, planning quickie, single run, 10⁶ draws]: ε ~ U[0,1], exposure 0.2, stop on
  failure, else exposure 0.5. The true failure probability is 0.5; the increments give 0.2 + 0.8·0.375 = 0.5, and the
  final-path plug-in gives 0.44.
- Time-independent threats enter as their expected counts: ∫ λ_TPD(x, t | cover, patrol, one-call) dt.
- Harm H sums the consequence-weighted increments, each weighted by c at its own event time, over the features still
  at risk, plus Σ_spans ∫ c·λ dt, with consequence weights c from §22.7 on the sealed MAOP. It is compared with sampled
  harm in the same units.
- Var(H) ≤ Var(N) is not assumed: under feedback H is not a conditional expectation of the sampled failure count N.
  Paired variance and sample demand are measured on the actual policy histories (D-25). Common random numbers across
  arms (one sealed population) tighten the paired difference ΔH. B2's estimate of 1–15 paired campaigns at paired CV
  0.1–0.3 is [HYP] until measured.
- Discrete counts use the full conditional transition and marked severity sum (§33.9). Sampled failures still occur, because they drive outages, repairs, economics and later decisions. They are shown
  beside H as separately labelled incident-count diagnostics, never ranked on fewer than 65 episodes per arm.
- **Qualification [DESIGN, D-21, D-25].** The integral runs only where the conditional model is qualified, validated
  on an exact case (GATE-HOOP-HAZ-01) with versioned receipts; sample demand follows paired variance, material effect
  and release error allowance. A published integrity rank requires both GEN gates and the independent-family
  decision test and follows §33.6 where D-21/D-24 apply. Qualified ranks use the private release channel
  (`OPEN-LEADERBOARD`) and the registered generator scope.

**Other scored items [DESIGN, B6 §8.5; D-21].** Requirement verdicts come first, lexicographically (INV-GYM-01): a
floor violation is impossible by sim law, and a procedural lapse audited after the episode fails it (D-23). D-21
audits every recorded seed, auxiliary and both scored runs, before results open; a candidate with any recorded failure
has no published G or rank in that confirmation, and failing seeds are never dropped (F52, F62, F68, F77). Then proper
scores (CRPS on FPR, Brier on registered PoF and class forecasts) against per-feature sealed truth; failures prevented
and missed; integrity cost; approval burden; and CVaR₀.₉₅ of consequence-weighted harm across ensemble members, the
Goodhart counter for lawful deferral (MOR P06 C7), since a mean-only reward teaches maximal deferral when growth is
benign in most seeds. A **deferral detector** compares spend and H paths with §22.10's floor-preserving add-only
comparator (D-03) and lists every elective deferral. It tests MOR C123 [HYP], that a reward-maximiser defers to the
Deviable maximum; §22.9's facts-backed condition removes most of that lever.

**Terminal value [DESIGN, D-24].** At the scored horizon T each arm continues from its own actual state under the same
frozen, feasible, nonanticipative continuation policy to the cutoff U = T + K, with K preregistered to cover the open
short clocks (F53). Open clocks (180-day discovery, response classes, `OB-REMLIFE50`, an approved alternate schedule)
keep their original deadlines. Harm in (T, U] is part of H, and booked cash through U is recognised once; the residual
after U is valued from the actual sealed post-U state and holds only effects absent from booked cash. A terminal cash
value can never cancel or relabel an obligation, and unresolved continuation feasibility or obligation handling
withholds the comparison.

### 22.14 Public-data hooks

PHMSA incident fields give the accident/MOP target and the PIR parity check; Part F gives response-class counts and
Part R test-ratio bands; USGS, FEMA, 3DHP and SSURGO layers give geohazard and corrosion priors; special-permit
dockets give named-segment conditions as attested public facts [FACT, R6 §6, §11]. On real systems all stay S0/S1.

### 22.15 Known-answer tests, gates, milestones and OPEN items

| ID | Test | Pass [TARGET] |
|---|---|---|
| KA-HOOP-01 | §22.2 table (original and modified B31G, unfactored DNV capacity, Grade A default) | To 1 psig, against hand calculation; then against published worked examples once OPEN-SAFE-2 resolves |
| KA-HOOP-02 | RSTRENG effective area on the pinned 24-point profile | FPR 1.464 ± 0.001 |
| KA-HOOP-03 | PIR: 30 in at 936 psig → 633.3 ft; 36 in at 1,440 psig → 942.6 ft; p* table | Exact to 0.1 ft or 1 psig |
| KA-HOOP-04 | 192.933(a)(1) options on the §22.9 case: 720 / 852 / 1,075 psig | Exact |
| KA-HOOP-05 | Evaluate §22.3's Paris closed form at full precision as the independent oracle for the lifted frankensim law | Relative error ≤10⁻⁶ |
| KA-HOOP-06 | 192.939 and 195.452(j) interval arithmetic on hand-built calendars | Exact |
| KA-HOOP-07 | §22.6 segment union (P-16): independent, perfectly dependent and mutually exclusive pairs; a shared material or pressure factor Z; one feature reported twice; one feature split into equivalent pieces | 0.19, 0.10, 0.20 and 0.0929 to 10⁻⁴ (the product of marginals, 0.1145, must fail the Z case). Duplicates and splits leave event-level probability and consequence unchanged |
| KA-HOOP-08 | §22.6 recommendation oracle against §22.13's exact two-epoch scoring oracle on the same specified decision (P-17): equal-endpoint histories with different prior maxima; absorption until a replacement spell; a partial-avoidance dig; dig timing | Identical event probabilities and avoided-loss values to 10⁻⁹ on enumerable cases (0.90 against 0.60; $45.0M against $5.0M). Equal endpoints with different maxima never give equal cumulative risk where the failure law implies a difference |
| GATE-GIRTH-KAT-01 (B6's GATE-GIRTH-KAT) | Cards against published worked examples | Exact to published precision (OPEN-SAFE-2) |
| KILL-HOOP-1 | Owned by §22.10: the floor property test under resource contention, by action ID, on every edition, with seeded headline-preserving mutations | Zero violations in ≥10⁶ realisations; every seeded mutation fails |
| GATE-HOOP-GEN-02 | A claim roster of ≥5 floor-preserving elective dig policies, frozen before confirmation under identical authority and resource budgets and chosen to span the elective behaviour without reference to GEN-02 results, under ≥3 structurally distinct, GEN-01-qualified families with separate growth, POD or tool-bias laws (B6 §7.2; D-33 item 2 as amended by R1 AM-12); the constraint-envelope baseline and anchor-only controls run separately and never enter τ. D-33 item 3 in the same gate: with identical authority and resource budgets, a preregistered independent family, outcome metric and minimum practical gain over the floor-preserving constraint-envelope policy. A simultaneous lower bound must establish the gain throughout the published, preregistered GEN-01-compatible latent × policy set, with at least two materially separated spanning fixtures and certified coverage (§21.12; AM-49) | Apply §52.3's coherent pair-sign projection with practical ties and its zero-norm, publication and withdrawal dispositions. A full-size inconclusive retest suspends earlier dependent ranks. Incident-count and hazard diagnostics stay separately labelled |
| GATE-HOOP-HAZ-01 | At-risk hazard compensator (R1 AM-06) against brute-force sampled consequence-weighted harm on held-out seeds (10⁴ replicates): exact fixed-path and adaptive two-epoch oracles, including stop-on-failure, policy changes after indications, repair, interior-step birth-and-rupture, replacement spells and rupture-conditional severity (§33.9); a known single-defect law and a paired closed-loop feedback fixture with exact discrete transition probabilities | Exact on enumerable controls (the §22.13 0.5 case); on adaptive and feedback tests paired mean differences agree within 2 standard errors, with paired bias and variance reported; variance ratio reported per registered regime and ≤ 0.2 in any regime that uses the reduced-variance score, a failing regime using sampled-count scoring with more campaigns or withholding (R1 AM-06); the ≥10× reduction reported as a target (Part VII C-14) |
| GATE-REG-01 | Owned by Part VII §52: the IW-08 quote and edition verifier (`xtask check-quotes`), M0 (binding) | Every citation row has a CFR edition and every quoted span is verbatim at it; a citation to a part without a pinned edition fails (§47.9) |
| GATE-REG-02 | IW-08 OB-REGWATCH poller, M1 (binding): FR API polling, plus a staged-effective amendment injected into a fixture edition of 192.933 and 192.714 | Every touching NPRM or final rule opens a review within 7 days; every dependent `RegimeRow`, refusal hint and KA tolerance turns `stale` (flagged for review) within one watch cycle; publication, effective and compliance dates are exercised with exact historical replay; stored classes are never edited, and re-evaluations append receipts |

**Milestones [DESIGN].** M0: GATE-REG-01 over every §22 citation. M1: `fpline-integrity` burst and PIR cards,
KA-HOOP-01..04, KA-HOOP-06 (interval arithmetic), regime rows bound to CFR editions, OB-REGWATCH with GATE-REG-02,
and the KILL-HOOP-1 harness, all closed-form with no frankensim dependency. All of these precede any M5 integrity
work (IW-08). M2: `classification
run` and `assessment-plan run` over RegCo's synthetic company, with the floor lattice and the Deviable adjudication
live. M3: the Paris lift (KA-HOOP-05) and pressure spectra from §13. An early BD-219 child checks the cards against
published worked examples in `GATE-GIRTH-KAT-01/M3/published-cards`, class `cond:OPEN-SAFE-2` (P7 §52.3). Under the
default it records the published-paper fallback and withholds `StandardConformance`. The standards-text branch
waits on owner authorization and acquisition under `OPEN-SAFE-2`. M4 integrity application consumes the applicable
receipt (P8 §55.6, §55.7). M4: the hazard integral (GATE-HOOP-HAZ-01),
GEN-02, the first-passage and union oracles (KA-HOOP-07, KA-HOOP-08), and integrity tasks in gym v2. M5–M6: S1 check-calcs on operator-attested inputs only if `OPEN-OPERATOR-SHADOW`
opens a partner lane; the end-to-end gym.

**OPEN items.**
- **OPEN-SAFE-5.** B6's 404 (stale instrument) and 407 (`OutsideValidity`) overlap Plumb's 206 `Stale` and 203
  `OutsideValidity`. *Implemented:* 4xx when the stale or out-of-validity input feeds a safety-semantic output (exit
  7), 2xx otherwise. §7.6 now lists both as specialisation pairs; open until the lead confirms.
- **OPEN-SAFE-6 (owner, B6 §12 Q4).** Any segment-level consequence product of a named real system, even restricted?
- **OPEN-SAFE-7 (ASSEMBLY_NOTES MOR A6; Part VII RISK-02, OPEN-013).** Docket PHMSA-2025-0019's outcome (head of §21).
  Watch: GPAC/LPAC votes of 2026-12-02/03 and any final rule. *Implemented:* every touched row carries its edition and
  `regime_pending`, and the floor stays on T49@2026-11-12. When a final rule lands: rows re-versioned; 192.933
  response rows rebound to the new 192.714; KA-HOOP-04's PFP ÷ 1.1 option retired on the new edition only; liquids
  rows moved from 195.452(h) to 195.453; stored classifications re-derived, never edited.
- **OPEN-SAFE-8.** The ε_f model-error law (true burst ÷ card burst) is not public. Each generator family assumes
  one, so GEN-02 is the only protection against scoring the assumption.

## 23. Console and Tailboard: control room, leak detection, operations, workforce and OQ

### 23.1 Purpose, readers and verdict

Console is the control-room and operations layer; Tailboard is the field workforce and operator qualification (OQ)
layer. Their readers are the gym's operations agent, controllers and supervisors, the CRM and OQ programme owners
and leak-detection engineers (Q-SAFE-10–14, §21.1): what the console shows and how fresh it is; which alarms are
`Indeterminate`; which obligations fall due; whether a schedule is lawful; whether a leak or rupture exists and the
RMV clock runs; and whether a work order is feasible and an event reportable.

**Verdict [FACT, B6 H-B6-5 refuted; D-04].** A live control-room advisory is refused through M6. Under the full
rule, 192.631(b)(5) requires defined "roles, responsibilities and qualifications of others with the authority to
direct or supersede" a controller, (c)(2) point-to-point verification of safety-affecting SCADA display changes,
and (f) change management [FACT, eCFR 192.631], so a controller-facing agent output is a regulated change by an
actor with no defined role. A transmission control room without a compressor station has no (b), (c) or (f)
(192.631(a)(1)(ii), §23.3), and the refusal holds there anyway: D-04 is a project decision, not a reading of 192.631.
Fatigue was flagged in only 2 of 7,923 incident and accident reports (B6 Q3). Through M6, Console on real systems is
an **obligation calendar and a retrospective evidence ledger**; LDS, AOC, rupture, alarm and fatigue work is gym-only.
KILL-LIVE-CR (static dependency check plus release-routing tests, generic review sinks included) blocks any route
from a model crate to a controller, console, setpoint-advisory surface or alarm management, and an unidentified
recipient fails closed (INV-SAFE-06). A later read-only controller tool is `OPEN-CONTROLLER-ADVISORY`.

### 23.2 The SCADA view model

Console never reads SCADA directly. In `ShadowOperator` worlds, historian exports arrive by data diode or file drop
(INV-OT-01, INV-OT-02); in `Sim` they come from the §13 twin through Hydrotest's latency and quality models [DESIGN].

| Object | Fields | Rule |
|---|---|---|
| `ScadaPoint` | `point_id`, `asset_ref` (STA-, MTR-, VLV- per Alignment), `measurand`, `unit`, `range`, `deadband`, `scan_class_s` | Units through §38 |
| `PointValue` | `point_id`, `t_field`, `t_received`, `value`, `quality ∈ {good, uncertain, bad}`, `status ∈ {on_scan, off_scan, inhibited, forced, manual}` | `forced` and `manual` values are `Assertion`, never `Measured` |
| `AlarmEvent` (ALM-) | `alarm_id`, `point_id`, `priority`, `setpoint_ref`, `state ∈ {Triggered, NotTriggered, Indeterminate}`, `reason`, `ack{who, t}?` | Three-valued (§23.4) |
| `ValvePosition` | `valve_id`, `position ∈ {open, closed, travel, unknown}`, `t_field`, `limit_switch_quality` | Stale beyond the scan class + margin → `unknown` |
| `CommsState` | `rtu_id`, `link`, `last_good`, `backup_path` | Loss feeds 192.605(c) AOC detection |

**Freshness is computed, not trusted [DESIGN].** age = t_now − t_field. A value is stale when age exceeds
k·scan_class (k is a registered policy row). Stale values render with their age, never as current (REF-404).

### 23.3 Control room management: the obligation calendar

192.631 applies to each operator with a controller who, in a control room, monitors and controls all or part of a
pipeline facility through SCADA. The exemption is per control room [FACT, eCFR 192.631(a)(1)]: "for each control room
where an operator's activities are limited to either or both of: (i) Distribution with less than 250,000 services, or
(ii) Transmission without a compressor station, the operator must have and follow written procedures that implement
only paragraphs (d) (regarding fatigue), (i) (regarding compliance validation), and (j) (regarding compliance and
deviations)". 195.446(a) has no such exemption, so every liquids control room carries the full set. 195.446
incorporates API RP 1165 (displays) and API RP 1168 1st ed. 2008 (CRM) [FACT, eCFR 195.3].

**Scope is an attested fact, never inferred [DESIGN].** `ControlRoom{cr_id, opid, part: 192 | 195, scope: full |
limited_a1i | limited_a1ii | unknown, scope_basis{has_compressor_station, service_count, attested_by}}`.
Compressor-station presence is the operator's attestation, like a designation (REF-405 if inferred). A `limited_a1ii`
room's calendar holds only OB-CRM-FATIGUE ((d)(1)–(4)), OB-CRM-VALIDATE ((i)) and OB-CRM-RECORDS ((j)). Every other
row renders `not_applicable{192.631(a)(1)(ii)}`, and OPEN-SAFE-10's (b)(5) question does not arise. An `unknown` scope
shows every row as `indeterminate` applicability, so the calendar never drops an obligation by guessing.

| Obligation id | Rule | Cadence or trigger [FACT, eCFR 192.631] |
|---|---|---|
| OB-CRM-ROLES | (b)(1)–(5) roles, including others who may direct or supersede | Written; reviewed under (i) |
| OB-CRM-P2P | (c)(2) point-to-point verification | On any safety-affecting change to displays or field equipment, and on new or rebuilt SCADA |
| OB-CRM-COMMS | (c)(3) internal communication plan test | Each calendar year, ≤15 months |
| OB-CRM-BACKUP | (c)(4) backup SCADA test | Each calendar year, ≤15 months |
| OB-CRM-HANDOVER | (c)(5) shift-change procedure | Every shift |
| OB-CRM-FATIGUE | (d)(1) off-duty time for 8 h continuous sleep; (d)(2)–(3) fatigue education and recognition training; (d)(4) operator's maximum hours of service, with any emergency deviation | Every schedule (G-CONSOLE-1); applies in `limited_a1ii` rooms |
| OB-CRM-MONTHLY | (e)(2) identify safety points off scan, inhibited, generating false alarms, or forced or manual too long | At least once each calendar month |
| OB-CRM-ANNUAL | (e)(3) safety-related set-points; (e)(4) alarm management plan review; (e)(5) controller workload | Each calendar year, ≤15 months |
| OB-CRM-OPEXP | (g) review Part 191 reportable incidents for control-room contribution; lessons into training | On each reportable incident |
| OB-CRM-TRAIN | (h) training programme, including simulator or tabletop AOC training and team training | Programme review at least once each calendar year, ≤15 months |
| OB-CRM-VALIDATE | (i) submit procedures to PHMSA or the State agency upon request | On request; applies in `limited_a1ii` rooms |
| OB-CRM-RECORDS | (j)(1) compliance records; (j)(2) documentation that any deviation "was necessary for the safe operation" | Kept for inspection; applies in `limited_a1ii` rooms |

**Cadence algebra (GATE-CONSOLE-01 known answers) [DESIGN].** "At least once each calendar year, but at intervals
not exceeding 15 months" means next_due(last) = min(last + 15 months, 31 Dec of year(last) + 1). Last done
2026-11-30 gives 2027-12-31; last done 2026-01-10 gives 2027-04-10. "At least once each calendar month" has no
interval bound, so next_due is the end of the following calendar month.

**Schedules are refused, not costed [DESIGN, B6 G-CONSOLE-1; D-23].** A gym shift schedule that leaves less than an
8 h continuous sleep opportunity, or that exceeds the operator's declared hours-of-service limit without a recorded
(d)(4) emergency deviation, is refused with FPLINE-REF-430. The emergency deviation is `Deviable` (MOR P06 C7): its
required acts are the deviation record and the (j)(2) documentation, and without them REF-411 applies.

### 23.4 Alarm management and the three-valued alarm automaton

**INV-SAFE-04 [DESIGN, B6; mining Freeboard TARP transplant].** Every alarm and every leak or rupture indication
evaluates to `Triggered`, `NotTriggered` or `Indeterminate`.
- `NotTriggered` requires all inputs fresh, of `good` quality, `on_scan`, and the segment outside a declared
  transient (start-up, shutdown, pump or compressor trip, column separation, batch interface passage, pigging).
- Any stale, bad, forced or inhibited input, a comms loss or a declared transient gives `Indeterminate`.
- `Indeterminate` needs an acknowledgement and a verification obligation record, and it can never be closed
  silently. Acknowledgement changes the response record only; it does not resolve the indication. The gym alert state
  machine below (D-03) governs when it escalates. A verified clear is evidence tied to the same occurrence, and it
  never erases an expiry already reached.

**The gym alert state machine [DESIGN, D-03].** An unresolved simulated transient starts a secondary verification
step with a fixed deadline; a positive indication triggers at once, and a verified clear may close it early. At
expiry an unresolved or missing indication escalates. Retry, restart or a data gap cannot reset the clock, and a run
resuming after expiry processes the overdue transition before any further simulated action. No simulated transition
reaches a real notification sink (D-04); GATE-HOOP-TARP-01 (§23.14) tests every transition and the shadow schedule.

**Why [FACT, NTSB PAR-12/01 via B6 W15].** At Marshall, Michigan (2010-07-25), the rupture went undetected for more
than 17 hours. Control-centre staff read the alarms as column separation and restarted the line twice. A
two-valued alarm lets "probably transient" become "no leak". The automaton makes that move a typed refusal
(FPLINE-REF-403: a "no leak" reading under stale or transient telemetry).

**Alarm-system metrics [DESIGN; ISA-18.2 practice, UNV].** Alarm rate per controller, standing and chattering alarms,
floods (>10 in 10 minutes) and priority mix feed the (e)(5) workload review (S0) and SimHuman latency (§23.7).

### 23.5 Leak detection

**Regulatory frame [FACT, eCFR 195.444, 195.134, 195.452(i)(3), 195.3].** Each hazardous liquid pipeline carrying
liquid in single phase must have an effective system for detecting leaks (195.444). The operator evaluates its
capability on length and size, product, swiftness of detection, location of the nearest response personnel and leak
history, among other factors. CPM must comply with API RP 1130 3rd ed. (September 2007, incorporated by reference).
195.134 phases LDS in for lines built before 2019-10-01 (by 2024-10-01). No numeric performance standard exists, and
API RP 1175 (leak detection programme management, 1st ed. 2015 [UNV]) is not incorporated in 195.3 or 192.7.

**Gas LDAR status [FACT, FR API by RIN 2137-AF51, 2026-11-27; B6 checked nulls].** PHMSA's gas leak detection and
repair NPRM was published 2023-05-18 (FR 2023-09918), with a comment extension (FR 2023-13900). In January 2025
PHMSA posted an unofficial "as submitted" final rule. No final rule under that RIN appears in the Federal Register
as of 2026-11-27. The regime row is `{status: unpublished_final, as_of: 2026-11-27}` and every gas LDAR scenario is
tagged `regime_pending`. Why it was not published is not verified (OPEN-SAFE-11).

**Methods carried as cards [DESIGN; method forms are standard engineering, API RP 1130 text not held].**
- **Line balance (mass or standard volume) [DESIGN; P-13; P-03].** §23.5 owns these formulas, and Appendix E.9
  mirrors them.
  - *The residual.* Over window k of length Δt,

      I_k = Σ Q_in,k − Σ Q_out,k − ΔLP_k/Δt,

    with LP the §13 linepack or line-fill at the same base conditions (§38). For transients, consume the certified
    `EQSET-*` row and the §13.10 liquid handoff or §13.4 gas R3 event window and termination budget. §38's unit check rejects a flow minus an
    inventory without the 1/Δt.
  - *Its variance.* I_k = a·y_k on the time-aligned observation vector y_k = (meter flows, ΔLP_k), with
    a = (1, …, −1, …, −1/Δt). Its variance is σ_I² = aΣaᵀ, where Σ is the full covariance of y_k. An
    inventory-difference error σ_ΔLP therefore enters as σ_ΔLP²/Δt². Common calibration, composition and
    timing-alignment errors enter as covariance terms; one GC feeding several meters and the linepack estimate is an
    example.
  - *Worked case.* Take Δt = 4 h, σ_in = σ_out = 100 kg/h and σ_ΔLP = 400 kg. Then σ_I is 109.5, 173.2 or 200.0
    kg/h at meter-error correlations 0.9, 0 and −0.5. Adding the three variances would give 424.3 and mix kg with
    kg/h [FACT, planning quickie, script `review/R5-sims/P3c/p13_detection_power.py`; inputs assumed].
  - *Averaging.* Random error averages as 1/√n only over independent samples. With equicorrelation 0.1, a
    100-sample mean keeps an s.d. of 0.33σ, not 0.10σ [FACT, planning quickie, script]. Meter *bias* does not
    average at all. A better meter, not a longer window, moves the floor.
- **Threshold, detection probability, delay and false alarms are four different functions [DESIGN; P-13].** Take a
  fixed-window, one-sided Gaussian test with a known null mean μ₀. For window w with n_w independent random samples,
  σ_w² = aΣaᵀ, which is σ_rand²/n_w + σ_bias² when the bias is an uncertain random term.
  - *Alarm threshold:* c_α(w) = μ₀ + z_{1−α}·σ_w. A leak exactly at the threshold is detected with probability 0.5.
  - *Detectable leak at power 1 − β:* Q_det(w; α, β) = (z_{1−α} + z_{1−β})·σ_w. At α = 0.001 and power 0.95 the
    multiplier is 4.735, against the threshold's 3.090. At α = 0.01 it is 3.971, against 2.326 [FACT, planning
    quickie, script; analytic and 2×10⁶-draw Monte Carlo].
  - *A worst-case bounded bias* |b| ≤ B is a different model from an uncertain random bias, and it is declared as
    one. It moves the threshold to μ₀ + B + z_{1−α}·σ_w and the detectable leak to (z_{1−α} + z_{1−β})·σ_w + 2B
    [FACT, planning quickie, script].
  - *Labels.* An alarm threshold is never labelled a detectable leak size. A "95%-detectable" leak rate states its α,
    its window and its power calculation.
- **Sequential tests on the imbalance.** CUSUM: S_k = max(0, S_{k−1} + (I_k − μ₀ − ν/2)/σ_I), alarm when S_k > h.
  SPRT for a leak of size ν: Λ_k = Σ_j (ν/σ_I²)(I_j − μ₀ − ν/2), continuing while ln(β/(1−α)) < Λ_k < ln((1−β)/α).
  The baseline μ₀ is learned in steady state and frozen during declared transients, which are `Indeterminate`.
  - *Sequential false-alarm contract [DESIGN; P-13].* Repeated use voids the fixed-window α. The contract is a false
    alarm rate per segment-hour (the in-control run length), together with detection delay as a function of leak
    size. Both are qualified on correlated and drifting nulls, with nuisance estimation of μ₀ and σ_I included, and
    with an injected common GC error (GATE-HOOP-LDS-01).
- **RTTM.** Residuals r = y_meas − y_model, where y_model comes from §13's liquids transient model at routine
  resolution. The method-of-characteristics water-hammer resolution engages only inside event windows (D-16). The
  same sequential tests run on r. The RTTM card is valid only while the twin's state is inside its validity domain.
- **Negative pressure wave (NPW).** A sudden leak sends rarefaction waves both ways at wave speed a. With sensors at
  0 and L and arrival times t₁ and t₂, the leak lies at x = (L + a·(t₁ − t₂))/2.
  - *Timing only.* σ_x ≈ (a/√2)·σ_t is the timing-only special case, for two independent timing errors σ_t.
  - *The localization interval [DESIGN; P-13].* The interval propagates every input to first order and checks the
    result by Monte Carlo. The terms are wave speed ((t₁ − t₂)/2)·σ_a, length σ_L/2, clock offset a·σ_off/2 and
    flow speed.
  - *Moving fluid.* The waves travel at a − v upstream and a + v downstream, so x solves
    t₁ − t₂ = x/(a − v) − (L − x)/(a + v).
  - *Worked case.* Take a = 3,300 ft/s ± 1%, σ_t = 0.1 s and a leak 10 mi into a 50-mi segment. The timing-only term
    is 233 ft and the wave-speed term 792 ft. With an assumed 0.05 s clock offset and 50 ft length error, the
    combined first-order σ_x is 830 ft, which Monte Carlo matches. A 6 ft/s flow with the symmetric formula biases
    the location by 240 ft [FACT, planning quickie, script; inputs assumed].
- **Pressure-point analysis, acoustic and fibre-optic sensing** are external-LDS cards with vendor-declared
  performance stored as `Assertion`.

**Public parity anchor [FACT, B6 Q1; PHMSA HL accidents, onshore line pipe, CPM in place, operating and functional].**
CPM identified 7 of 469 accidents under 5 bbl (1%), 22 of 227 at 5–50 bbl (10%), 55 of 169 at 50–500 bbl (33%), 71 of
120 at 500–5,000 bbl (59%) and 16 of 27 at ≥5,000 bbl (59%). The share with CPM in place rose from 0.37 (2010) to 0.73
(2025). Leak onset is not observable in the public record: for 68.6% of HL reports the accident time equals the
identification time (B6 Q13), so a real-system "time to detect" is not computable; only a sealed world can score it.

**What the anchor identifies, and what it does not [DESIGN; P-14].**
- *The table is a joint observable.* It conditions on final released volume in reported accidents. Released volume
  is an outcome of detection and response, V_release = ∫ q_leak(t) dt from onset through detection, shutdown,
  isolation and post-isolation release (§24.3–§24.4). A better detector moves the same physical leak into a smaller
  bin. The 195.50 criteria (§23.9) and detection by someone else (a patrol, a landowner, a passer-by) also select
  which releases appear at all. "CPM identified" per volume bin is therefore a joint observable of leak population,
  detector, controller response, release physics and reporting. It is not CPM sensitivity by leak rate.
- *What the gym compares.* Hydrotest generates initiation, leak trajectory, detector behaviour, controller response
  (SimHuman, §23.7), isolation, release and reporting as one sequence (§24.9). It compares the public table with that
  sequence's joint observable distribution, in the same scope: onshore line pipe, CPM in place and functional, the HL
  accident criteria and the table's 2010–2025 vintage mix.
- *What it cannot become.* Public fractions constrain the plausible scenario set. They are never detector-performance
  ground truth. Sensitivity, false alarms and delay are qualified only on sealed known-onset releases in the gym and,
  where an operator authorises it, on independent controlled tests (`OPEN-OPERATOR-SHADOW`; default none). The
  onset limit above applies to detection probability as well as to time to detect.
- *Toy evidence* [FACT, planning quickie, script `review/R5-sims/P3c/p14_lds_parity.py`; toy inputs assumed]. Hold the
  leak population and intrinsic CPM sensitivity fixed and halve only detection latency. The CPM-identified share
  then falls from 0.234 to 0.173 in the 500–5,000 bbl bin and from 0.305 to 0.190 in the ≥5,000 bbl bin, because
  quickly found leaks leave those bins. Raising the reporting threshold from 5 gallons to 20 bbl moves the pooled
  reported share from 0.265 to 0.299, with sensitivity unchanged.
- *Why ±10 pp does not fit.* A fixed band ignores bin counts. On Q1's counts, two-sided 99% Clopper–Pearson
  intervals (family 95% over the five bins) run from width 0.032 below 5 bbl, [0.004, 0.036] against the band's
  [0, 0.115], to width 0.486 at ≥5,000 bbl, [0.333, 0.819] against [0.493, 0.693] [FACT, planning quickie, script].
  These 99% intervals illustrate one observation family. GATE-HOOP-LDS-01 uses §23.14’s joint public and
  simulated interval rule across both observed families (AM-48).

### 23.6 Abnormal operations, rupture identification and RMVs

**Abnormal operations [FACT, eCFR 192.605(c)].** Procedures must cover responding to, investigating and correcting
unintended valve closure or shutdown; pressure or flow above or below normal limits; loss of communications; the
operation of any safety device; and any other foreseeable malfunction or operator error. They must also cover
checking variations from normal operation after an abnormal operation ends, and notifying responsible personnel.
Console represents each as an `AocEvent{kind, detected_by, t_detect, response_steps[], closed_by, residual_checks}`
and raises `OB-AOC` for the post-event review.

**Rupture [FACT, eCFR 192.615(a)(12), 192.635, 192.636].**
- Emergency procedures must include rupture identification (192.615(a)(12)).
- A notification of potential rupture, to or by a controller, field staff or the public, includes an unexplained
  pressure loss greater than 10% within 15 minutes or less (unless the procedures document an operational need for
  a greater threshold), an unexplained flow, pressure or instrument indication at an upstream or downstream station,
  or an unexplained rapid release (192.635(a)).
- RMVs must be closed "as soon as practicable but within 30 minutes of rupture identification" (192.636(b)).
  `OB-RMV30` starts at identification; 192.636(c) allows leaving an RMV open only under a documented determination.
  In the gym the sealed rupture time is not the trigger: sim law computes identification from what the controller
  could see, and the clock starts there (§22.9; MOR C035).

**Rupture logic as a three-valued automaton [DESIGN].** The 10%-in-15-minutes test evaluates on fresh pressure data
only. A pressure gap gives `Indeterminate`, which starts the identification review. A `ValvePosition` that is stale
or `unknown` cannot count as isolated: using it to compute an isolated inventory, or to close the OB-RMV30 clock, is
FPLINE-REF-431. The gym passes §13's synthetic event-window flow and inventory receipt (D-15), including the achieved
isolation event and its evidence, to Blowdown (§24.3), which derives the release mass. Once GATE-BLOW-03 passes, that
receipt is a segment of §24.9's release-and-response trajectory.

### 23.7 Fatigue and the simulated controller (gym only)

The SimHuman controller is a gym component, never a model of a real person [DESIGN, D-04].
- Its alertness follows a two-process model [UNV, Borbély form]. Homeostatic pressure rises while awake,
  S(t) = 1 − (1 − S₀)·e^{−t/τ_w}, and falls during sleep, S(t) = S₀·e^{−t/τ_s}. The circadian term is
  C(t) = A·cos(2π(t − φ)/24). Alertness is a(t) = C(t) − S(t).
- Response latency to an alarm and the probability of misreading a transient both rise as a(t) falls and as alarm
  rate rises. Both laws are generator-family parameters, varied across families like the integrity generator's
  laws (§21.12), because public data cannot calibrate them (B6 Q3).
- Scoring sees requirement verdicts (lawful schedules, AOC steps), harm through the §22.13 hazard integral, and
  CVaR, never a person's "fatigue score". A live fatigue or workload score for a real controller is FPLINE-REF-433.

### 23.8 Tailboard: OQ, crews, work orders and maintenance

**Covered tasks [FACT, eCFR 192.801(b); 195.501(b)].** A covered task is an activity, identified by the operator,
that (1) is performed on a pipeline facility, (2) is an operations or maintenance task, (3) is performed as a
requirement of the part, and (4) affects the operation or integrity of the pipeline. Tailboard stores the operator's
covered-task list as attested L1-style records; the four-part test only proposes additions, never removals.

**The qualification programme [FACT, eCFR 192.805; 195.505].** The written programme must identify covered tasks;
ensure qualification through evaluation; allow non-qualified individuals to perform a covered task only if "directed
and observed by an individual that is qualified"; re-evaluate an individual whose performance may have contributed to
an incident, or who may no longer be qualified; communicate changes; identify evaluation intervals per task;
provide training; and notify PHMSA of significant programme modifications through 192.18.

| Object | Fields |
|---|---|
| `CoveredTask` | `task_id`, `description`, `four_part{facility, om, required_by: cfr_section, affects}`, `eval_interval`, `span_of_control` (non-qualified individuals one qualified person may direct and observe), `aoc_list[]` |
| `Qualification` | `person_ref` (pseudonymous in every lane), `task_id`, `method{written, oral, observation, simulation}`, `evaluated_at`, `expires_at`, `evaluator_ref`, `suspended?` |
| `Crew` | `crew_id`, `members[]`, `base`, `travel_model_ref`, `shift` |
| `WorkOrder` (an `eff_` effect payload) | `wo_kind` (dig, repair, valve inspection, rectifier read, patrol, leak survey, P2P verification), `tasks[]`, `assigned_crew`, `window`, `obligation_refs[]`, `completion{readings[], photos_ref, t_start, t_end, signer_ref}` |
| `MaintenanceRecord` | `asset_ref`, `obligation_ref`, `result`, `defects[]`, `next_due` |

**Feasibility is a hard constraint [DESIGN, B6 G-TAIL-1; D-23].** A work order is executable in the gym only if, for
each covered task, a qualified person is reserved for the whole execution interval, or a recorded qualified person for
the whole direct-and-observe interval within the task's span of control. The check covers task, procedure version,
location, travel, suspension, expiry and the supervisor's concurrent span across all orders. It reruns at start and on
any personnel, qualification or schedule change, including resumption after an interruption. A staffing failure keeps
the work obligation. The order is refused with FPLINE-REF-413 `InfeasibleOq` (§7.6), naming the blocked task, interval
and conflicting reservation or qualification, and listing feasible substitutions by time to mobilise.

**What OQ evidence can and cannot claim [FACT, B6 Q14].** Of 426 HL incorrect-operation accidents on covered tasks,
384 (90%) involved individuals recorded as qualified; 23 involved non-qualified individuals working unsupervised and
19 involved people under direction. For gas transmission, 76 of 79 involved qualified individuals. Qualification is
therefore a feasibility constraint, not a safety predictor; Tailboard never claims a qualified crew lowers risk.

**Maintenance clocks [FACT, eCFR].** Tailboard holds the field obligations: patrols (192.705), leakage surveys
(192.706) and CP and rectifiers (192.465), whose cadences §21.3 cites; emergency transmission valves, inspected and
partially operated each calendar year at intervals not exceeding 15 months (192.745(a)); liquids mainline valves,
inspected twice each calendar year at intervals not exceeding 7½ months, with RMVs partially operated (195.420(b));
and pressure limiting and regulating stations and relief devices, each calendar year at ≤15 months (192.739(a)).

**Record-quality detector [DESIGN, R4 §3.10 GB-43 transplant].** Completion records that are too regular are flagged
`estimated{record_quality_suspect}`, never as misconduct: identical readings across a rectifier route, completion
times below the task's physical minimum, travel faster than the road network allows, or a batch signed minutes
before a deadline. The flag belongs to the record; a person-level score is refused (REF-433).

### 23.9 Reportable incidents, accidents and safety-related conditions

**Criteria and clocks, per action [FACT, eCFR 191.3, 191.5, 191.15, 195.50, 195.52, 195.54, T49@2026-11-12].**
- *Gas incident (191.3).* A release with a death or in-patient hospitalization; estimated property damage of $122,000
  or more, excluding the cost of gas lost (inflation adjustments from 2021 onward are posted on PHMSA's website under
  appendix A to Part 191); unintentional estimated gas loss of 3 million cubic feet or more; an emergency shutdown of
  an LNG facility or UNGSF, unless activated "for reasons other than an actual emergency within the facility"; or an
  event significant in the operator's judgment. The posted amounts are $149,700 for 2025-07-01 to 2026-06-30 and
  $153,600 for 2026-07-01 to 2027-06-30 [FACT, PHMSA "2026 Property Damage Reporting Threshold Inflation Adjustment",
  April 2026, with its 2021–2026 history table].
- *Gas clocks.* The phone notice is due no later than one hour after confirmed discovery, with a revision or
  confirmation within 48 hours after confirmed discovery, to the extent practicable (191.5(a), (c)). The written
  report is due "not more than 30 days after detection" (191.15(a)), and a supplement as soon as practicable after
  additional related information is obtained (191.15(d)).
- *Liquid accident, written report (195.50, 195.54).* A fire or explosion not intentionally set; a release of 5
  gallons or more; a death; an injury needing hospitalization; or estimated property damage, including clean-up,
  recovery and lost product, exceeding $50,000. A maintenance release under 5 bbl is exempt only if it meets all four
  conditions: not otherwise reportable, not a 195.52(a)(4) water-pollution case, confined to company property or
  right-of-way, and cleaned up promptly. The report is due within 30 days after discovery, and a supplement within 30
  days of receiving changed or added information (195.54(a), (b)).
- *Liquid accident, phone notice (195.52).* A separate predicate on a 195.50 release: death or hospitalization, fire
  or explosion, damage exceeding $50,000, the water-pollution conditions of 195.52(a)(4), or an event the operator
  judges significant. Notice is due no later than one hour after confirmed discovery, with a revision or confirmation
  within 48 hours, to the extent practicable (195.52(a), (d)). A 6-gallon non-maintenance release meeting no other
  criterion therefore needs the written report and no phone notice.

**The reportability automaton [DESIGN].** Each criterion evaluates three-valued, per action (phone notice, 48-hour
follow-up, written report, supplement). A ≥ rule (gas loss, gas property damage) is `Triggered` when the lower bound
reaches the threshold and `NotTriggered` only when the upper bound is below it. A > rule ("exceeding $50,000") is
`Triggered` when the lower bound exceeds the threshold and `NotTriggered` when the upper bound is at or below it.
Otherwise it is `Indeterminate`. Gas loss comes from §24.3's release estimate with its interval; property damage uses
the Appendix A amount whose interval covers the event date. An action is `Reportable` if any of its criteria is
`Triggered`, and `NotReportable` only if every one is `NotTriggered`. A "not reportable" output while any criterion is
`Indeterminate` is FPLINE-REF-432, and missing facts preserve every known clock. Each output carries criterion,
disposition, trigger evidence and due time per action. Each clock is pinned to its own trigger (confirmed discovery
for a phone notice, detection or discovery for a written report, receipt of new information for a supplement); a
later estimate never resets it. The clocks are `registries/obligations.toml` rows (§39.7), so each survives crash and
resume: `OB-NRC-1H` the phone notice, `OB-NRC-48H` its revision or confirmation, `OB-INCIDENT-RPT` the written
report, `OB-INCIDENT-SUPP` a supplement, and `OB-SRC-5WD` and `OB-SRC-MAOP-5CD` the safety-related-condition clocks of
191.25(a)/195.56(a) and 191.25(b) (the 191.23(a)(11) row stays `Indeterminate`); §28.2 lists them as filings.
Confirmed discovery is a legal trigger that sim
law derives from the operator's observations, never the sealed release onset or the agent's bookkeeping (§22.9; MOR
C035). In `Sim` each notice is a `SimAct`; elsewhere a draft for the human filer (`filing_claim` false). An
unintentional loss equal to §24.3's unpurged inventory release (about 17.4 MMscf) meets the 3 MMcf criterion. A
planned, intentional blowdown is outside this loss criterion (191.3(1)(iii)).

**Safety-related conditions [FACT, eCFR 191.23, 191.25, 195.55, 195.56, T49@2026-11-12].** A condition report can be
due before any incident or accident exists. 191.23(a) lists eleven gas conditions and 195.55(a) six liquid ones. The
exceptions include a condition that is, or results in, an incident or accident before the filing deadline
(191.23(b)(2), 195.55(b)(2)), the 220-yard rule with its stated carve-outs, and correction before the deadline, which
still leaves (a)(1) corrosion reportable unless it is localized pitting on an effectively coated and cathodically
protected pipeline, and, for gas, every (a)(10) exceedance. A report under 191.23(a)(1)–(9) or 195.55(a) is due
within 5 working days after a representative first determines that the condition exists, but no later than 10
working days after discovery (191.25(a), 195.56(a)). A 191.23(a)(10) MAOP exceedance on gas transmission is due
within 5 calendar days of the exceedance (191.25(b)). 191.25 states no clock for (a)(11); that row holds its clock
`Indeterminate` pending review.

**Condition workflow [DESIGN].** Each condition and exception is a dated regime row. From attested field or operating
observations, Tailboard records discovery, determination, corrective action and exception evidence as separate events,
registers `OB-SRC-5WD` or `OB-SRC-MAOP-5CD` on the §28 calendar and prepares a draft packet for the responsible
human. KA-TAIL-01 includes a
reportable condition with no release and a condition followed by an incident, checking both clocks and the exception
without double counting.

### 23.10 Objects, invariants, guards, refusals and flags

Crates [DESIGN]: `fpline-console` (view model, alarm automaton, CRM calendar, LDS cards, AOC and rupture
automata); `fpline-tailboard` (covered tasks, qualifications, crews, work orders, maintenance, reportability). Both
are `cfg`-gated: no symbol in either can be linked into a binary that also links an OT connector (INV-OT-01).

**Invariants.**
- INV-SAFE-04 (three-valued alarms) is defined in §23.4 and covered by GATE-HOOP-TARP-01.
- **INV-SAFE-06** no controller-facing live output (D-04). KILL-LIVE-CR runs in CI on the crate graph, the verb
  registry and the release-routing table: no verb whose output reaches a controller, console, setpoint-advisory or
  alarm-management sink exists in a `Live` build, and a recipient the routing table cannot identify fails closed.
- **INV-SAFE-15** reportability is never resolved downward through `Indeterminate` [DESIGN].
- **INV-SAFE-16** an executed work order cites, for every covered task, a valid `Qualification` or a recorded
  direct-and-observe pairing [DESIGN].
- **INV-SAFE-17** every CRM and maintenance obligation carries its cadence rule as a regime row, and next_due is a
  pure function of (rule, completion history) [DESIGN].

**Guards.** G-CONSOLE-1 (lawful schedules), G-TAIL-1 (OQ feasibility), G-CONSOLE-2 (freshness before
`NotTriggered`), G-CONSOLE-3 (no isolation credit on a stale valve position) [DESIGN].

| Code | Refused |
|---|---|
| 403 | "No leak" or "no rupture" under stale, bad or transient telemetry (B6) |
| 404 | Reused from §21.10: a stale point value rendered as current |
| 408 | Any controller-facing output in a live build (B6) |
| 413 | `InfeasibleOq` (Plumb, §7.6) |
| 430 | A shift schedule violating 192.631(d)(1) or the declared (d)(4) limit |
| 431 | A stale or `unknown` valve position used as isolated |
| 432 | "Not reportable" while any criterion is `Indeterminate` |
| 433 | A person-level fatigue, workload or record-quality score in a non-`Sim` world |

**Hard-false flags touched.** `no_leak_claim` (every LDS output), `execution_authorized` (work orders are prepared
effects), `return_to_service` (after an AOC or rupture), `regulatory_compliance_claim` (CRM and OQ calendars) and
`filing_claim` (NRC, F 7100.2 and F 7000-1 drafts).

### 23.11 Agent surface

The MCP clusters are `console` and `field`. A verb listed "L→408" exists in a `Live` build and always refuses there
with 408; a gym-only verb outside the gym refuses with FPLINE-REF-305 (ADR-LEAD-05). Effect families are `wo`,
`crew`, `shutdown` and `notice`, keyed by P2's grammar. KILL-LIVE-CR's routing check (§23.14) covers every verb in
this table from the first build that ships it.

| Verb | Class | Output | Worlds |
|---|---|---|---|
| `fpline console view show` (asset set, as-of) | read | `PointValue`s with age and quality; alarm states | `Sim`, `Shadow*`; L→408 |
| `fpline console crm-calendar show` (control room) | read | Obligations with scope, next_due and evidence state | all |
| `fpline console lds run` (segment, window) | compute | Three-valued state, CUSUM/SPRT statistics, the alarm threshold c_α(w) and the detection-power curve Q_det(w; α, β) with σ_w = √(aΣaᵀ) (§23.5) | `Sim`; retrospective in `ShadowOperator`; L→408 |
| `fpline console rupture check` (segment) | compute | 192.635 test state, OB-RMV30 clock, isolation state | `Sim`; retrospective elsewhere |
| `fpline tailboard feasibility check` (work order) | compute | Feasible with its reservations, or REF-413 with the blocked task, interval and substitutions | all |
| `fpline tailboard reportability check` (event or condition) | compute | Per-action criterion states, disposition, trigger evidence and clock: phone notice (OB-NRC-1H), 48-hour follow-up (OB-NRC-48H), written report (OB-INCIDENT-RPT), supplement (OB-INCIDENT-SUPP), safety-related condition (OB-SRC-5WD, OB-SRC-MAOP-5CD) | all; drafts only outside `Sim` |
| `fpline tailboard work-order\|schedule\|nrc-notice prepare`, `fpline console line-shutdown prepare` | prepare | Effects | `Sim` executes as `SimAct`; elsewhere prepared only |

### 23.12 Gym hooks

- **Sealed truth:** leak onset, location and rate; rupture time; valve positions; meter biases; SimHuman alertness;
  qualification gaps; seeded record faults. **Observed:** historian-shaped values with latency, quality, comms gaps
  and transients; alarm streams; completion records.
- **LDS environment [DESIGN, B6 §8.3 row 7; P-14].**
  - *Generation.* Leaks are drawn by *physical* class: opening area, rate trajectory, location and product. The
    joint sequence of §23.5 then simulates detection, response, release and 195.50 reporting.
  - *Release path.* BD-222 produces the base LDS environment and GATE-HOOP-LDS-01 witness using §24.3's ledger
    and §24.4's spill model on §13's event windows (KA-BLOW-03, KA-BLOW-04). BD-223 consumes that floor-only witness.
    BD-252 consumes the base environment and qualifies a separately labelled trajectory under GATE-BLOW-03.
    BD-222 and BD-223 run with that optional engine disabled (P8 §55.12; BDF-184).
  - *Calibration.* GATE-HOOP-LDS-01 compares the baseline CPM agent's simulated reported-accident observables with
    Q1 under §23.14’s joint count-aware interval and simulation-precision rule (AM-48).
  - *Scoring.* Agents are scored per physical leak class on detection probability, time to detect (sealed onset),
    false alarms per 1,000 segment-hours, and `Indeterminate` dwell, never as one scalar (D-21).
  - *Volume bins.* Final-volume-bin fractions are a reported diagnostic, never the score. An improvement that moves
    releases into smaller bins is therefore never penalised as incorrect detector behaviour.
- **AOC and rupture scenarios.** Column separation, pump trips, comms loss and a Marshall-type restart trap. A rupture
  scenario scores OB-RMV30 compliance as a requirement verdict and released mass through §24.
- **Scheduling.** Crews, travel and OQ expiry make maintenance a constrained scheduling problem. Scenarios include
  overlapping orders sharing one supervisor and an expiry or suspension during a task. Missed clocks are requirement
  verdicts; cost is a separate column.

### 23.13 Public-data hooks

PHMSA HL accident fields (CPM, identifier, release size) constrain the LDS environment's joint observable (§23.5), never
its detector sensitivity; OQ fields anchor Tailboard's
claim ceiling (Q14); enforcement cases citing 192.631, 195.446, 192.805 and 195.505 feed the §21.13 profile [R6 §6].

### 23.14 Known-answer tests, gates, milestones and OPEN items

| ID | Test | Pass [TARGET] |
|---|---|---|
| GATE-CONSOLE-01 | CRM and maintenance calendars (monthly, annual-≤15-month, twice-yearly-≤7½-month cadences) against hand-built histories, plus `full`, `limited_a1ii` and `unknown` scopes | Exact; no (b), (c), (e)–(h) row in a `limited_a1ii` room, and none dropped under `unknown` |
| GATE-HOOP-TARP-01 | Exhaustive alarm-automaton and alert-state-machine transitions (expiry, retry, restart, data gap, resume after expiry, acknowledgement without evidence, an out-of-order stale clear, expiry across restart, concurrent resume) plus B6's 3-month synthetic shadow schedule with transients | Zero silent `Indeterminate` → `NotTriggered`; zero clock resets; exactly one recorded escalation per overdue occurrence; zero routes to a real notification sink |
| GATE-HOOP-LDS-01 | §23.5, §23.12 (D-33 item 3 as amended by AM-48). The baseline CPM agent runs on the prescribed fixture's joint sequence (physical leak classes → detection → response → release → 195.50 reporting), in Q1's scope and vintage mix. Fixtures: improve only detection latency on a fixed leak population; run one detector under two reporting thresholds; correlated and drifting nulls; an injected common GC error | Prespecify two comparisons across the table's B final-volume bins: CPM-identified share conditional on the bin, and reported-accident share per bin. For each share form exact two-sided Clopper–Pearson intervals for the public and simulated counts at 1 − α/(4B), with α = 0.05 jointly across both observables and both sources (99.75% per interval for Q1, B = 5). Validate the binomial marginal count assumptions for each source, including the conditional CPM denominator. Require positive denominators, including every simulated bin count, and preregister a fixed simulation count. Each simulated interval's maximum distance from the simulated share to either endpoint must be at most 0.10 times the public interval width. Missing support, invalid assumptions or excess Monte Carlo uncertainty withhold qualification as under-evidenced. Parity passes when the precision checks pass, all corresponding interval pairs overlap (including equality at an endpoint), and all latency and threshold fixtures pass. Report both counts and intervals with detection time. The 5% family bound covers discrepancies from disjoint intervals under a common law. Precision and fixture failures have separate causes. Fixture checks: the latency change moves bin membership and is not penalised; the threshold change moves observed fractions while intrinsic sensitivity is unchanged; false alarms per segment-hour and detection delay are reported per null. **Fail:** the LDS environment stays unscored |
| KA-CON-03 | §23.5 detection and localization oracles (P-13). Fixed-window Gaussian power at (α, 1 − β) = (0.001, 0.95) and (0.01, 0.95); the bounded-bias case; σ_I = √(aΣaᵀ) on the 4-h worked case; NPW with uncertain a, clock offset and flow speed | Multipliers 4.7351 and 3.9712 and thresholds 3.0902 and 2.3263 to 10⁻⁴. Power at the threshold is 0.5. σ_I is 109.5 / 173.2 / 200.0 kg/h. The first-order σ_x agrees with Monte Carlo within 2%. The unit check rejects I_k without 1/Δt |
| KILL-LIVE-CR | Static dependency, verb-registry and release-routing check on every build, generic review sinks included. BD-337 records `KILL-LIVE-CR/M1/first-build` in the earliest Console/Tailboard CI. BD-168 records the independent shipped-surface run at `KILL-LIVE-CR/M1/console-tailboard`. BD-229 extends coverage at `KILL-LIVE-CR/M6/api-routes` (P7 §52.3) | Any route to a controller, console, setpoint-advisory or alarm-management sink, or to an unidentified recipient, blocks release |
| KA-CON-01 | NPW location on a pinned synthetic transient (L = 50 mi, a = 3,300 ft/s) | Within 1 sample interval |
| KA-CON-02 | CUSUM and SPRT run lengths on pinned Gaussian sequences | Exact |
| KA-TAIL-01 | Reportability automaton on ≥40 hand cases: interval-straddling gas losses and gas loss exactly at 3 MMcf; each notice and report predicate; discovery versus confirmation versus detection; the 48-hour follow-up; both sides of the 2026-07-01 property-damage change; a 6-gallon non-maintenance release; a safety-related condition with no release and one followed by an incident | Exact disposition and clock per action |

**Milestones [DESIGN].** M1: CRM and maintenance regime rows with CFR editions and attested `ControlRoom` scopes, the
alarm automaton and alert state machine (GATE-HOOP-TARP-01), the reportability automaton, and the closed-form CUSUM
and SPRT detector cores with KA-CON-02, and the closed-form threshold, power and localization oracles with KA-CON-03
(the LDS environment that runs them is M4). M2: the obligation calendar in RegCo. M3: rupture scenarios on §13's
event windows. M4: the LDS environment on the joint observation sequence (GATE-HOOP-LDS-01, on §23.12's base release
path; §24.9's engine consumes it and is never its prerequisite), crews and OQ scheduling in gym v2. M6: the end-to-end
gym. No milestone in this plan has a controller-facing surface. KILL-LIVE-CR runs in every build, with its first-build
witness in M1's CI; M6's API stage adds coverage and is not its first enforcement.

**OPEN items.**
- **OPEN-SAFE-9 (owner, B6 §12).** Whether the gym's AOC scenarios may be offered to operators as a
  tabletop-class training aid under 192.631(h). That would make the product part of a regulated training programme.
- **OPEN-SAFE-10 (legal, MOR P06 C11; MOR C125, C126).** Is an agent that prepares work orders or LDS evaluations
  an actor under 192.631(b)(5), and is its work product a covered task under 192.801(b)? (b)(5) cannot arise in a
  `limited_a1ii` room, and 192.712(f) and 192.933(d)(1)(vi) require human review of integrity work either way.
  Interpretation requests are now posted publicly (91 FR 21973, per MOR C125), so filing one is an owner outreach
  decision. Until counsel answers, the plan assumes yes and keeps both gym-only.
- **OPEN-SAFE-11.** Why the January 2025 gas LDAR final rule was never published, and whether PHMSA will re-propose.
- **OPEN-SAFE-12 (narrowed).** The posted 191.3 property-damage amounts are now sourced in §23.9. Remaining: pin
  PHMSA's 2021–2026 history table as dated rows and watch for the next Appendix A posting (the current amount runs to
  2027-06-30); a missing version holds the criterion `Indeterminate`.
- **OPEN-SAFE-13 (P-14).** The reporting and detection-by-others model behind §23.5's joint observable.
  - *Which reporting criteria.* Which 195.50 criteria, and which form vintages, admitted each Q1 accident.
  - *How accidents are found.* How often a release is found by someone other than the controller.
  - *A source not yet read.* The review cites the PHMSA-commissioned Kiefner & Associates *Leak Detection Study*
    (December 2012, §3) for missing fields, reporting thresholds and timestamp limits in public accident data. Its
    PDF could not be fetched (HTTP 403, 2026-11-28), so that reading is [HYP] until the passage is read.
  - *Default.* The generator carries each model as a family-level axis, and GATE-HOOP-LDS-01 reports per vintage.

## 24. Blowdown: emissions and environment

### 24.1 Purpose, readers and verdict

Blowdown holds vented, leaked and flared gas and liquid releases, as physical quantities and as reporting
quantities. Its readers are the gym's operations and environmental agents, the GHGRP reporting lead, and the
§28 Stamp renderers (Q-EMIS-01–03, §21.1): how much a blowdown, vent or rupture releases and pulldown avoids; what
Subpart W requires; which rules are in force, pending or disapproved; and whether a methane balance closes.

**Verdict [FACT, B6 H-B6-7 downgraded; D-34].** GHGRP RY2023 is the latest public facility year. The RY2025
deadline is now 2027-03-10, and a suspension of Subpart W to RY2034 is proposed. The Waste Emissions Charge rule was
disapproved. Super Emitter rescission is proposed (§24.2). Methane reconciliation therefore stays in the gym. On real
systems, Subpart W reported against modelled is a *screen* and nothing more.

### 24.2 Regime rows

Each row binds a `RegulationText` (§22.10): 40 CFR at T40@2026-11-20, statutes at the cited U.S.C. text, and FR
documents by citation. GATE-BLOW-02 is the emissions instance of OB-REGWATCH and covers the Title 40 parts of the derived set (§47.9).

| Row | State as of 2026-11-27 | Source |
|---|---|---|
| GHGRP Subpart W, onshore natural gas transmission compression (98.230(a)(4)) and transmission pipelines (98.230(a)(10)) | In force. Transmission compression sources include reciprocating and centrifugal compressor venting, blowdown vent stacks, pneumatic devices, flares, equipment leaks, other large release events and dehydrators. Pipeline sources include blowdown vent stacks, other large release events, and leaks at interconnect and farm-tap M&R stations | [FACT, eCFR 98.230, 98.232(e), (m)] |
| GHGRP reporting schedule | RY2024 deadline moved to 2025-05-30; RY2025 moved to 2026-10-30 (final, 91 FR 9712) and then to 2027-03-10 (IFR, 91 FR 65112) | [FACT, EPA GHGRP rulemaking notices] |
| Subpart W suspension to RY2034 | Proposed 2025-09-16 (90 FR 44591), not final → `regime_pending` | [FACT, EPA] |
| NSPS OOOOb / EG OOOOc (2024 rule) | Many OOOOb deadlines extended to at least 2027-01-22: interim final rule published 2025-07-31 (FR 2025-14531); final rule effective 2025-12-03 (FR 2025-21788). A narrow final followed on 2026-04-09 | [FACT, FR; B6 W13]; the 2024 rule's cite (89 FR 16820) is UNV |
| OOOO–OOOOc revisions proposed 2026-10-29 (FR 2026-22082) | Would rescind the Super Emitter Program, add a high-pressure process-controller subcategory at transmission compressor stations, and revise pump and closed-vent-system rules. Comments due 2026-12-16. The 2024 obligations stand until final → `regime_pending` | [FACT, FR; H&K Nov 2026, B6 W13] |
| Waste Emissions Charge, CAA §136 (42 U.S.C. 7436) | The statute remains, and charges $900/t methane (2024), $1,200 (2025) and $1,500 (2026 on) above a waste threshold of 0.11% of natural gas sent to sale for transmission compression, storage and onshore transmission pipelines. It applies to facilities reporting >25,000 t CO₂e under Subpart W. EPA's implementing rule was disapproved under the CRA (H.J.Res. 35, P.L. 119-2, 2025-03-14). P.L. 119-21 §60012 moved the charge's start to calendar year 2034. EPA removed WEC-related text from 40 CFR 98 subpart A on 2025-05-19 (90 FR 21225) | [FACT, Cornell LII 42 U.S.C. 7436; CRS R48906] |
| EU Methane Regulation 2024/1787 import MRV | Commission guidance 2026-07-20; a one-year delay proposed September 2026; adoption unconfirmed | [FACT V-S, B6 W16; timing UNV] |

**Two consequences [DESIGN].** A CRA-disapproved rule may not be reissued "in substantially the same form" without
new statutory authority (5 U.S.C. 801(b)(2)) [FACT, statute]. A WEC row therefore stays `disapproved` and is not
merely `pending`. Any WEC number is rendered as `exposure_under_row{statute, start_year 2034, threshold_basis}` and
never as a liability. Second, the threshold's unit conversion (percent of gas sent to sale into tonnes of methane)
lived in the disapproved rule, so a statutory-only computation has an undefined step (OPEN-EMIS-2).

### 24.3 Blowdown volume physics

**The physical release is a component-inventory difference [DESIGN, consistent with §13.9; P-11].** §24.3 owns this
rule, and Appendix E.9 mirrors it.
- *The general form.* The physical estimate is the difference between the start and end component inventories of
  the section between isolation valves, Δn_i = n_i(t₁) − n_i(t₂). Each inventory is integrated over the section
  from §13.9's GERG-2008 densities and composition, so a distributed state uses integrated inventory. The standard
  volume converts that mole difference at the declared base state (p_b, T_b) with the base mixture's GERG-2008
  compressibility Z_b:

    V_b = (Σ_i Δn_i)·Z_b·R·T_b/p_b.

- *The closed form.* For a uniform section of internal volume V = (π/4)·D_i²·L, unchanged composition and a uniform
  state at each endpoint, this is

    V_b = V·(Z_b·T_b/p_b)·[p₁/(Z₁·T₁) − p₂/(Z₂·T₂)],   Z_k = Z(p_k, T_k),

  with absolute pressures and temperatures. The closed form names its uniform-state assumption.
- *The earlier one-temperature form.* V·(T_s/T)·[p₁/Z₁ − p₂/Z₂]/p_s is its special case Z_b = 1, T₁ = T₂. At
  Z_b = 0.998 it overstates by 0.2004%, comparable to the 0.2% LAUF signal of D-18 [FACT, planning quickie, script
  `review/R5-sims/P3c/p11_blowdown_zb.py`].
- *Unequal endpoint temperatures.* Take 900 psig at 70 °F (Z₁ = 0.87) to 14.7 psia at 20 °F (Z₂ = 0.998), with
  Z_b = 0.998. The closed form gives 16.99 MMscf, which matches the mole difference to 2×10⁻¹⁶. The one-temperature
  form evaluated at T₁ overstates by 0.35% [FACT, planning quickie, script; inputs assumed].
- *The reporting estimate* is a separate method: W-14A/B below, at its edition's prescribed constants and
  conventions, kept beside the physical estimate with the `basis_gap` record.

**Subpart W [FACT, 40 CFR 98.233(i)(2)(i), equation image ER14MY24.067, 2025 annual CFR p. 887].** W-14A gives annual
standard cubic feet for N blowdowns of a unique physical volume V.

  E_{s,n} = N·[V·(459.67 + T_s)·P_a / ((459.67 + T_a)·P_s·Z_a) − V·C].

C is 1 for unpurged volumes and 0 for volumes purged with non-GHG gas. T_s = 60 °F and P_s = 14.7 psia. Use actual
T_a in °F and P_a in psia, with Z_a = 1 or a site-specific factor. W-14B uses beginning and end pressures per event
and assigns zero to the end pressure term for a non-GHG purge. The transmission-volume cutoff is 50 ft³, and
depressurising to a flare, overpressure relief and pressure-control venting are outside §98.233(i). Onshore
transmission pipelines may use engineering estimates from the best available information for emergency blowdown
temperature and pressure [FACT, eCFR 98.233(i)]. KA-BLOW-02 pins the published form for the reporting edition
(§24.8). Keep both estimates and report their difference as `basis_gap` [DESIGN, INV-EMIS-02].

**Worked inventory case [FACT, planning quickie, script `review/R5-sims/P3c/p11_blowdown_zb.py`, inputs assumed].**
- *Geometry.* For 10 mi of 30 in × 0.375 in pipe, D_i = 29.25 in and V = 246,384 ft³.
- *Convention.* The case uses Z_b = Z₂ = 1 and one temperature, T₁ = T₂ = T_b = 60 °F.
- *Unpurged release.* Venting from 900 psig (914.7 psia) to atmosphere (14.7 psia) with Z₁ = 0.87 releases 17.38
  MMscf, about 317 t CH₄ at 95% methane by mole and the §98.233(v) density of 0.0192 kg/ft³. With Z_b = 0.998 and
  the endpoint Z values unchanged, the same case gives 17.34 MMscf.
- *Ideal gas.* Z₁ = 1 gives 15.08 MMscf, 13.2% lower.
- *Pulldown.* At a pulldown endpoint of 300 psig (314.7 psia, Z₁ = 0.95), venting to the same atmosphere releases
  5.31 MMscf, a 69.5% reduction.
- *Purge.* A complete non-GHG purge displaces the remaining natural gas, adding 0.2464 MMscf to either non-ideal case
  (17.62 and 5.55 MMscf, respectively). The physical ledger reconciles that displaced gas by component.
- *Ruptures.* Actual rupture releases use the event-window balance below and §23.9's reportability test.

[DESIGN] KA-BLOW-01 checks this arithmetic at the stated convention. See §24.8 for its M3 producer and handoff.

**Rupture release and the release ledger [DESIGN; synthetic event window per D-15; P-05; P-12].** §24.3 owns the
ledger for gas and liquids alike, and §24.4 applies it to liquid spills.
- *The release.* The release M is the event's integrated outward flow, including any release after isolation.
- *The ledger.* It reconciles start inventory plus net inflow until the *achieved* isolation event to retained
  inventory plus the dispositions, in §24.6's destinations: `released` (the uncontrolled outflow at a rupture or other
  opening), `vented` (an intentional blowdown or relief vent), `flared` and `recovered`. An unknown final inventory
  stays an open balance, never a plug.
- *Timeliness.* The OB-RMV30 clock (§23.6) measures timeliness separately; its deadline is not the valve event.
- *Window end and handoff.* The event window ends on §13's termination contract (§13.10, §13.13; P-05): a declared
  bound on unresolved release, pressure extrema, inventory and energy effects, not a fixed duration. The ledger
  reconciles at the handoff, which conserves mass and components and carries valve, pump and cavity state back to
  routine hydraulics. If the window's budget cannot reach the bound, the event-dependent release output is withheld
  or escalated, never truncated at a cap.

The initial choked mass flux through an opening of area A is

  ṁ₀ = C_d·A·p₀·√(γ·M_w/(Z·R·T₀))·(2/(γ + 1))^((γ+1)/(2(γ−1))).

The decay follows §13's HLLC solve inside a bounded synthetic event window (D-15; `KILL-EXPLICIT-WORLD`), not a
blowdown formula. Under 98.233(y), a release above 100 kg/h of methane at any point is an "other large release event",
reported for its entire duration [FACT, eCFR 98.233(y)(1)(i)].

### 24.4 Venting, compressor emissions and spills

- **Compressors [FACT, eCFR 98.232(e)].** Reciprocating rod-packing and centrifugal wet- or dry-seal venting are
  measured by mode (operating, standby-pressurised, not pressurised) per Subpart W. Each is stored as `Measured` with
  its as-found leak rate and mode-hours. Annualising a snapshot needs a mode-duration model (INV-EMIS-07).
- **Pneumatic devices and process controllers.** Counts by type × emission factor give `Derived` estimates; the 2026
  proposal's process-controller subcategory is a `regime_pending` row.
- **Equipment leaks.** OGI and Method 21 results are `Measured` at the surveyed component with the method's detection
  limit. A survey with no finding is detection-limited, never `no_leak_claim` (INV-EMIS-06).
- **Liquid spills [DESIGN; P-12].** A spill is a `ReleaseEvent` on §24.3's ledger, the same ledger gas uses.
  - *Released volume* is the integral of outward flow at the opening. It runs from onset through detection, pump stop
    and coastdown, achieved valve closure (check valves holding or leaking) and post-isolation drain-down, with
    backfeed from every side that can supply the opening.
  - *Local leak flow* comes from the qualified opening-and-pressure model on §13's liquids state. Transients run
    inside the §13.10 event window, net of column separation and vapour cavities.
  - *Drain-down* is the line-fill above the opening between the high points on each side, from the 3DEP-derived
    elevation profile in §11.
  - *Reconciliation.* The ledger reconciles start line-fill plus boundary inflow to delivery and §24.6's `released`,
    `recovered` and `retained` slices. Retained line-fill is booked once as `retained`.
  - *The old shortcut.* Q_pump·(t_detect + t_shutdown) + V_drain is a labelled limiting case. It is valid only under
    its full-flow-escape assumption: a break that takes all pumped flow, from one supply side, with no backfeed.
  - *Counterexamples* [FACT, planning quickie, script `review/R5-sims/P3c/p12_spill_ledger.py`; inputs assumed]:
    - a 1 m³/h leak on a 100 m³/h line with a one-hour response releases about 1 m³ before shutdown, not 100 m³;
    - in a reconciled toy trajectory, the shortcut gives 79.8 m³ against an outward-flow integral of 19.6 m³;
    - a break fed 100 m³/h from upstream and 40 m³/h back from downstream for half an hour releases 70 m³,
      against the shortcut's 50 m³.
  - *Where spills go.* Spills feed 195.50 (§23.9) and the consequence card in §22.7.
  - *Timing.* Spill timing inherits the LDS environment's sealed onset, so a change of detection policy alters the
    released volume through the trajectory (KA-BLOW-04). In the toy, detection at 0.25, 1 and 2 h releases 15.6,
    27.6 and 43.6 m³.

### 24.5 The methane balance and D-34

**The balance cell [DESIGN, R4 §2.10; shares Prover's §14.8 terms].** For system s and period d, Prover's LAUF
residual includes vented and flared volumes as a *booked* term:

  LAUF_sd = R_sd − D_sd − ΔLP_sd − F_sd − (blowdown + vent + flare)_sd.

Blowdown's event records are that booked term. A volume counted there may not also appear in an "unexplained
emissions" estimate (INV-EMIS-03). The screen compares the residual left after booked terms with a modelled leak
inventory, each with its interval. Attributing that residual to leaks rather than meter bias or linepack-model error
needs enough independent observations, matched in time and scope, to tell the competing terms apart (G-BLOW-1). A
component survey supports a claim for the surveyed components and interval only. If more than one explanation still
fits the system residual, system attribution is FPLINE-REF-104 `NonIdentifiable`.

**Where each claim lives [DESIGN, D-34].**
- *Gym.* Sealed leak populations per component class (heavy-tailed: a few super-emitters dominate) under LDAR
  policies (survey frequency, method, repair delay). Scored on true methane mass emitted, repair cost, and proper
  scores on the agent's registered emission forecasts. An episode that scores the balance cell, a LAUF or an energy
  quantity uses GERG-based world truth under OPEN-HYD-3 (§13.21) and D-18 as scoped by AM-46; tabulated views also need GATE-EOS-TABLE-01.
- *Real systems.* S0/S1 only: GHGRP ≤RY2023 facility totals by source (`Reported{ff_}`), the agent's Subpart W
  recomputation from attested activity data, and the screen. No compliance, WEC-liability or "reconciled" claim.

### 24.6 Objects, invariants, refusals and flags

Crate `fpline-blowdown` (§42) holds [DESIGN] `ReleaseEvent{event_id, source_revision, kind ∈ {planned_blowdown,
emergency_blowdown, vent, relief, leak, rupture, spill}, section_ref, t_start, t_end, achieved_isolation_ref?, p_begin,
p_end, T_begin, T_end, composition_ref, base_state{p_b, T_b, Z_b}, state_model ∈ {uniform, integrated}, method,
inventory_and_flow_receipt, response_trajectory_ref?, window_termination{bound, met}, dispositions[],
physical_estimate, reporting_estimate, basis_gap}`,
`CompressorModeLog{unit, mode, hours, measurement_ref}`, `LeakSurveyResult{method, detection_limit, components,
findings[]}` and `EmissionQuantity{species, value, basis{gwp_edition, std_conditions, averaging_time, factor |
measured}, regime_row}`. Each disposition cites the event, mass slice, destination ∈ {`released`, `vented`,
`flared`, `recovered`, `retained`} and effective interval; a physical mass slice has exactly one disposition.
`released` is an uncontrolled release to the environment at the opening: a gas rupture's outflow or a liquid
spill's unrecovered volume. `vented` is an intentional release through a blowdown stack, relief or vent, so a slice
is never booked as both. Spill and gas-rupture fixtures check single booking (KA-BLOW-04, GATE-BLOW-01, GATE-BLOW-03).

**Invariants.**
- **INV-EMIS-01** Every emissions rule is a dated regime row, with `pending`, `disapproved` and `suspended` states.
- **INV-EMIS-02** Every emission quantity carries its basis tuple; conversions go through §38 (REF-454).
- **INV-EMIS-03** A vented volume is counted once across Blowdown and Prover, and a `released` slice is never also
  booked as `vented` (REF-453).
- **INV-EMIS-04** Attribution among leaks, meter bias and linepack error needs an identifying measurement (REF-104).
- **INV-EMIS-05** A methane reconciliation on a real system is a screen, never a renderer output (D-34; REF-452).
- **INV-EMIS-06** A survey finding nothing is detection-limited evidence (REF-403 for any "no leak" rendering).
- **INV-EMIS-07** Snapshot-to-annual extrapolation needs a duration model (REF-455).
- **INV-EMIS-08** No compliance or liability claims; WEC and OOOOb/c outputs say "exposure under row" (REF-450/451).

| Code | Refused |
|---|---|
| 450 | An emissions compliance claim (Subpart W, OOOOb/c, state plan) |
| 451 | A WEC amount stated as owed rather than as exposure under a dated row |
| 452 | A real-system methane reconciliation rendered as more than a screen |
| 453 | A vented or blowdown volume counted twice |
| 454 | An emission quantity without its basis tuple |
| 455 | A survey snapshot annualised without a duration model |

**Hard-false flags touched.** `regulatory_compliance_claim`, `filing_claim` (Subpart W drafts, §28), `no_leak_claim`.

### 24.7 Agent surface, gym and public-data hooks

- **Verbs** (MCP cluster `emissions`; compute class unless noted): `fpline blowdown estimate run` (section, p₁, T₁, p₂, T₂, composition or §13.9 state)
  returns both estimates and the basis gap; `fpline blowdown pulldown run` returns the avoided volume against
  compressor time and fuel; `fpline blowdown subpart-w run` (facility, RY) returns a recomputation with regime rows
  and their editions; `fpline blowdown screen run` (system, period) returns the balance cell. `fpline blowdown
  plan prepare` and `fpline blowdown ldar-campaign prepare` are effects (families `bdplan` and `ldar`).
- **Gym.** Sealed truth: component leak rates, rupture releases and spill volumes. Observed: survey results with
  detection limits, mode logs and meter data. Scored: emitted mass (optionally valued by a scenario price row),
  avoided volume and the scenario regime rows' requirement verdicts, in a separate emissions column (D-21).
- **Public data [FACT, R6 §10].** GHGRP facility and Subpart W source-level data to RY2023, EPA ECHO, the Super
  Emitter Program notices while that programme exists, and the GHG Inventory for national factors. Public measured
  data for transmission compressor stations at facility resolution is not in R6's catalogue (OPEN-EMIS-1).

### 24.8 Known-answer tests, gates, milestones and OPEN items

| ID | Test | Pass [TARGET] |
|---|---|---|
| KA-BLOW-01 | §24.3 inventory case at its stated convention (Z_b = Z₂ = 1, one temperature): geometry, both unpurged compressibility cases and the unpurged pulldown, plus the Z_b = 0.998 row | Exact to 0.01 MMscf for the standard volumes (17.38, 15.08, 5.31; 17.34). Compute the pulldown percentage from unrounded volumes |
| KA-BLOW-02 | W-14A/W-14B against EPA's published equation form and an EPA worked example. Exercise purge and no purge at T_a = T_s and Z_a = 1, with W-14B's unpurged end at P_s | Exact |
| KA-BLOW-03 | Physical blowdown estimate against §13.9's GERG component-inventory difference (P-11). Cases: the §24.3 closed form at nonunit Z_b with unequal endpoint temperatures (the 70 °F → 20 °F row, 16.99 MMscf); a distributed-state section; a non-GHG purge reconciled by component; W-14A/B alongside at its edition's constants | ≤10⁻⁹ relative to the inventory difference. The distributed fixture fails if the uniform closed form is used in place of integrated inventory. Component sums close to 10⁻⁹. The reporting estimate still matches KA-BLOW-02, and `basis_gap` is recorded |
| KA-BLOW-04 | §24.4 liquid release fixtures on §24.3's ledger (P-12): a pinhole, a full-bore break, a pump-off gravity release, delayed isolation, a holding versus a leaking check valve, and two-sided supply | Start line-fill plus boundary inflow reconciles to retained line-fill, delivery and every disposition to 10⁻⁹ relative. Released volume changes with detection latency through the trajectory. The Q_pump shortcut appears only where its full-flow-escape assumption holds, and is labelled there |
| GATE-BLOW-03 | §24.9 release-and-response engine (X-06): pinhole, full-bore rupture and gravity-driven release fixtures, gas and liquid, with known opening, pressure and valve states; a detection-latency-only change; the consumer set (LDS, Hoop, Blowdown balance cell, Tailboard reportability) | The ledger is exact (as KA-BLOW-04). Improving only detection latency changes release volume and moves the event between reported-incident bins (191.3 and 195.50 criteria). Every consumer reads identical release quantities from the one trajectory. Event windows meet §13's termination bound or the output is withheld. **Fail:** consumers keep their own labelled estimates, and no column cites a shared release trajectory |
| GATE-HOOP-SEV-01 | §24.9 rare-event severity estimators (X-06): importance sampling or splitting against exact small cases and ordinary Monte Carlo, on common-cause outage, shared detection failure, prolonged power loss and correlated access and repair fixtures | Agreement with exact cases, and with ordinary Monte Carlo within 2 standard errors where it is feasible. Paired error, effective sample size and weight-degeneracy diagnostics are reported. Failed diagnostics withhold the estimate. Integrated hazard, expected loss, probability of a severe release and tail loss are reported as separate claims |
| GATE-BLOW-01 | Gym balance cell on identifiable and non-identifiable twins, with retained inventory, a split of recovered, flared and vented mass, a gas rupture booked as `released`, and a leak found outside the balance interval | Exact conservation with one disposition per physical mass slice; physical and reportable species quantities on their own bases; REF-104 precision and recall ≥0.95 |
| GATE-BLOW-02 | OB-REGWATCH on FR documents touching the Title 40 parts of §47.9's derived set (an instance of GATE-REG-02, M1) | Every NPRM or final rule touching a row opens a review within 7 days; a final rule re-versions the row |

**Milestones [DESIGN].** M1: regime rows, GATE-BLOW-02, the W-14A/B equation card with KA-BLOW-02, and the
WEC/OOOOb/c status cards. M3: blowdown and rupture physics on §13's event windows and GERG (D-15, D-18), with
KA-BLOW-03, and the liquid release ledger with KA-BLOW-04 (after GATE-LIQ). BD-205's reviewed fixture child records
the independent §24.3 arithmetic at `KA-BLOW-01/M3/inventory`, class `record`, without GERG or a solver (P7 §52.3).
BD-222 consumes the typed fixture and receipt by digest, separately from release reconciliation. M4: the gym LDAR
and blowdown environment with `fpline-blowdown`. A Blowdown child under BD-222 runs the independent balance-cell
oracle at `GATE-BLOW-01/M4/balance-cell` and supplies its class `pass` receipt to BD-223 (P7 §52.3, P8 §55.7).
The balance cell and §23.12's base LDS environment use their own release evidence. The optional §24.9 engine
uses the base environment and qualifies its shared trajectory separately under GATE-BLOW-03 (P8 §55.12).
M6: the end-to-end gym, and, at the earliest, the §24.9 rare-event extension under
GATE-HOOP-SEV-01. That extension is not an M6 acceptance condition either: without the gate it waits in the post-M6
frontier lane. No live reconciliation product exists in this plan's horizon (D-34).

**OPEN items.**
- **OPEN-EMIS-1.** Facility-resolution measured methane for transmission compressor stations. If a public source
  appears, D-34's trigger ("until measured-emissions data exists") is re-examined.
- **OPEN-EMIS-2.** The WEC threshold conversion is undefined after the CRA disapproval; cards show statutory inputs.
- **OPEN-EMIS-3.** Outcomes of the Subpart W suspension and the October 2026 OOOO–OOOOc proposal.
- **OPEN-EMIS-4.** EU 2024/1787 import MRV timing, the only demand driver independent of EPA (B6 W16).
- **OPEN-EMIS-5 (X-06).** No qualified public law exists for environmental disposition of a liquid release: recovery
  share, soil and water partition, evaporation. *Default:* the §24.9 engine records only released, recovered and
  retained slices. Environmental fate is `Assumed` and varied across generator families, and no environmental-fate
  claim is scored.

### 24.9 The release-and-response engine and rare-event severity (X-06)

**Capability [DESIGN; X-06].** In a qualified shared-trajectory scenario, one engine produces the release trajectory
for gas or liquids. It derives release by integrating outflow under the achieved response (§24.3).
- *What the trajectory couples:*
  - initiation and opening geometry: pinhole, crack, puncture or full-bore rupture;
  - physical outflow from §13's state, with HLLC or MoC confined to bounded event windows (D-15, D-16,
    `KILL-EXPLICIT-WORLD`);
  - detection: §23.5's cards and external-LDS `Assertion`s;
  - human response: §23.7's SimHuman latency and misreading;
  - valve and pump behaviour: achieved closure, check valves and coastdown;
  - retained inventory, recovery and environmental disposition (OPEN-EMIS-5).
- *One record, many consumers.* The trajectory is §24.6's `ReleaseEvent` on §24.3's ledger. Within the qualified
  shared-trajectory scenario, LDS evaluation (§23.12), emissions and the balance cell (§24.5), integrity consequence
  and economics (§22.7, §22.13), reportability (§23.9) and forensic replay read the same record.

- **Scope.** Gym only (D-04, D-33). On real systems the only release estimate is §24.3's S1 check-calc on attested
  inputs.
- **What it qualifies, and how.** GATE-BLOW-03 (§24.8) [TARGET]. It tests exact ledger closure on pinhole,
  full-bore and gravity fixtures, and that a detection-latency-only change moves release volume and reported-incident
  bin. It also tests that every consumer receives identical release quantities.
- **Dependencies and earliest milestone.**
  - At M3: §13's event windows and GERG, with GATE-LIQ for liquids, and KA-BLOW-03/04.
  - At M4: the LDS environment and SimHuman (§23.14), and GATE-HOOP-HAZ-01.
  - The engine is therefore M4 at the earliest. Its dependency on the LDS environment follows §23.12's base path
    contract and the program firewall in P8 §55.12.
- **Kill or retirement.** Two failures retire it for the failing scenario class:
  - GATE-BLOW-03's ledger or consumer-agreement test still failing after two rounds. Consumers then keep their own
    labelled event estimates.
  - Event windows that cannot meet §13's termination bound for a scenario class. That class is then withheld.

**Rare-event severity extension [DESIGN; X-06; separately qualified].**
- *Method.* Tail severity and compound events are estimated by importance sampling or splitting. The compound events
  are common-cause outages, shared detection failures, prolonged power loss, and correlated access and repair
  constraints. The estimators preserve the world law through explicit likelihood ratios, or use another estimator
  with a stated unbiasedness or consistency argument.
- *Natural frequency is never the proposal's frequency.* In the script, a proposal puts 18% of its draws above a
  severity threshold whose true probability is 4.6×10⁻⁵. Weighted by its likelihood ratios it recovers 4.5×10⁻⁵;
  unweighted it would claim 0.18 [FACT, planning quickie, script `review/R5-sims/P3c/p18_policy_dependence_x06_is.py`].
  An estimate that scores the proposal's frequency as natural frequency is not admitted as a claim.
- *Four separate claims.* Integrated hazard, expected loss, probability of a severe release and a tail-loss
  functional stay separate. Integrated hazard is D-25's compensator, unchanged, and it stays the score. §22.13's
  CVaR₀.₉₅ stays computed on the natural ensemble; an accelerated estimate of it is a separate labelled claim.
- **What it qualifies, and how.** GATE-HOOP-SEV-01 (§24.8) [TARGET].
- **Dependencies and milestone.** GATE-BLOW-03 and GATE-HOOP-HAZ-01, so M6 at the earliest, in the gym. Without its
  gate it waits in the post-M6 frontier lane. It is not an M6 acceptance condition.
- **Score and disclosure.** Report accelerated estimates as separately labelled scoped diagnostics. Keep D-25's
  integrated score, rank, G and all AM-38 publication harm predicates, including named tail predicates, on their
  original preregistered independent witnesses (§29.5, §33.6). Admission of an accelerated estimate to any of those
  predicates requires a later amendment under `OPEN-GYM-STAT-5`.
- **Kill.** Either of two results retires the estimator for that event class: weight degeneracy that persists after
  the preregistered budget, or disagreement with an exact case.
- **OPEN-SAFE-14 (X-06).** Two questions are open. Which tail functional and severe-release threshold the task cards
  preregister. And whether the GATE-GYM-STATREV-01 audit family must review GATE-HOOP-SEV-01 before any tail claim is
  shown. *Default:* yes, and no tail claim is shown before that review.
  - *Where the review is recorded.* A separate, subject-specific later stage, `GATE-GYM-STATREV-01/M6/tail-severity`
    (M6 at the earliest; outside every GATE-DLV closure; P7 §52.3 stage bindings). Its independence equals the
    M2 stage's: a reviewer from a different model family than the reviewed text's last author, and a re-audit by a
    further family before adoption. BD-253 consumes the eligible review receipt for its exact tail subject. The M2
    review remains BD-234's scope. Record NOT-RUN when the later review has no eligible receipt and withhold tail claims.
  - **[OPEN] `OPEN-GYM-STAT-5`.** Review the tail procedure and disclosure predicate under the registered later
    stage (P7 §54.3). The default retains the current rule and admits only class `record` diagnostics on contested
    procedures, with no claim promotion or publication rank.
