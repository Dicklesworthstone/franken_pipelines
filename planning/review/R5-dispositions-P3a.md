# Round 5 dispositions: P3a (§11–§14), group G03

Integrator: G03 (Claude). Source items: `planning/review/R5-ext1.md`, routed by `R5_ROUTING.md`. Every item was
applied (L5-01). Arithmetic and numerical claims are reproduced by numpy-only scripts in
`planning/review/R5-sims/P3a/`, run with `python3 -I`, each with its `.out` file. Line numbers refer to
`planning/draft/P3a_network_fluids_hydraulics_measurement.md` as of the end of this pass (2,246 lines).

**Counts.** Agree 15, somewhat 3, disagree 0, LEAD 0.

| Item | Verdict | What changed (§, lines) | Reason |
|---|---|---|---|
| P-01 gravitational energy | agree | §13.4 energy equation with g·z in storage and flux, the equivalent −ṁ·g·dz/dx source form, and w_ext (1043–1050); the datum-invariance paragraph (1051–1061); §13.9 HHV inventory distinguished from thermodynamic energy (≈1306); KA-HYD-06 (1707); §13.20 M4 (≈1741) | The old form stored e + u²/2 and transported h + u²/2 + g·z, so a datum shift c added −g·c·A·∂ρ/∂t. In `p01_energy_datum.py` the corrected forms agree to 7×10⁻¹³ K and move by 9×10⁻¹³ K under a 1,000 m shift, while the old form moves 0.21 K. The per-step budget closes to 6×10⁻¹⁷. |
| P-02 physical state, permission, protection | somewhat | §13.2 item 5 rewritten as three records (992–1017); §13.3 `OperatingEnvelope`, `ProtectiveDevice`, `EnvelopeExcursion` (1031–1033); §13.7 maximum-discharge override; §13.8 protective-device failure row (1295–1296); INV-HYD-13 (1600); REF-490 scope (≈1628); §13.17 scoring and event families (1662–1673); KA-HYD-09 (1710); §11.5 pressure-limit basis, §11.6 step 2, §11.13 legal versus mechanical state (409) | The principle is right, and 49 CFR 192.619(a)–(b) is confirmed (eCFR API, title 49 current to 2026-11-25, accessed 2026-11-28). The review's example is wrong for its purpose. 30 in × 0.250 in X52 at 1,440 psi gives a hoop stress of 86.4 ksi (1.66 × SMYS), beyond a Barlow burst estimate near 1,100 psi on a 66 ksi SMTS [HYP: API 5L not read]. It therefore illustrates rupture, not an intact excursion. I replaced it with 110% of a 624 psig Class 1 MAOP, which is 79.2% of SMYS. |
| P-03 appendix regressions | agree | §13.5 retracted construction restated as one-sided limits ±16π·D·μ·ε and a jump of 32π·D·μ·ε (1103–1107); §13.6 "one versioned law definition" with the retracted-form check (1178–1185); §14.9 constrained loss (2022–2028); KA-MEAS-07 | The Part's own text said "a signed jump of 16π·D·μ·ε", which is off by a factor of 2 (script). K.2's prior puts 25.25% of its mass on λ < 0 and the posterior 19.04%, both reproduced. P9 has already labelled K.2 with the same figures. |
| P-04 liquid reversal | agree | §13.10 L1 with [f·L/D + ΣK_dir(u)]·ρ·u\|u\|/2 and directional K (1345–1356); u* = \|u\|·√(f/8), with variance accumulating in both directions (1388–1393); §13.11 signed friction heating (1454); KA-HYD-08 (1709) | At u = −1.5 m/s the u² form returns +808 kPa where −808 kPa is physical, a dissipation of −0.77 MW. u* = u·√(f/8) makes K negative (script). |
| P-05 network MoC grid and handoff | agree | §13.10 network grid (1403–1422), window lifecycle (1425–1434), conservative handoff (1435–1440), 2L/a as the screening case; §13.3 `EventWindow`; §13.13 R3 and L2 rows; INV-HYD-14; REF-133 and REF-230 descriptions; GATE-LIQ text; GATE-LIQ-EVENT-01 (1715); OPEN-HYD-7 (1785) | Courant 1 exact on three pipes of 10.0, 7.3 and 13.1 km needs Δt ≤ 1/840 s and 23,957 cells. At Δt = 0.5 s, wave-speed adjustment moves the third pipe's Joukowsky head by +1.7%. A 3,000 km round trip takes 1.67 h, longer than the old one-hour cap. Karney and Ghidaoui (1997) is cited [UNV: publisher returned 403]. |
| P-06 tabulated GERG derivatives | agree | OPEN-HYD-3 table contract (1763–1778); GATE-EOS-TABLE-01 (1716); §13.9 physical-attribution pointer; §13.13 EOS axis; §13.17 world EOS | On a PR methane stand-in, a 1 MPa × 10 K table with 0.419% density error gives 1.631% isothermal wave-speed error, a 3.309% jump in (∂ρ/∂p)_T across a cell edge, and a 2.69% artificial parcel step against a 0.2% signal. These are properties of the stand-in and the grid, and the text says so. |
| P-07 compressor control qualification | agree | §13.7 map qualification (1212–1218), controller state and recycle (1253–1259), declared load-sharing rule (1263–1269), action-response qualification (1271–1284); §13.3 `StationModel` fields; §13.8 recycle-valve row; GATE-CMP-RESP-01 (1717); OPEN-HYD-8 (1790) | "Equal Q_a/N (equal surge margin)" was false unless the surge lines coincide: at 0.030 with surge lines 0.020 and 0.026, the margins are 50.0% and 15.4%. Two maps with identical historical fuel give −0.37% and +0.81% for the same dispatch shift (script). |
| P-08 EOS admission by fluid and measurand | agree | §12.2 item 2 (515); §12.3 `AdmittedLaw` and `EosReceipt` fields (546–547); §12.4 law admission rule and table (605–625); §12.6 per-measurand liquid and NGL laws; §12.12 gas and liquids truth (≈883); INV-FLU-01 (837); G-FLU-1; REF-121; KA-FLU-08; INV-HYD-04 scoped to gas; §13.17 world EOS; INV-MEAS-06; GATE-MEAS-05 | A literal D-18 forbids lawful crude and NGL custody arithmetic or forces a natural-gas model outside its domain. This needs AM-R5:P-08. |
| P-09 separate GERG and PR cards | agree | §12.4 parameter-card families table, with the GERG reciprocal rule and NIST FACT (579–598); §12.8 rows renamed (≈783); INV-FLU-08 (838); requested `ParameterFamilyMismatch` (860); KA-FLU-06 (913) | NIST `GERG2008.cpp` (read 2026-11-28) shows non-unity reducing parameters and the β_ji = 1/β_ij rule. Reusing β for the swapped order moves the T_r pair term by −0.27% (script). |
| P-23 experiment-design compiler | somewhat | New §14.19 (2206–2246): objects, typical programs, execution and authority, qualification, dependencies and retirement; §14.9 hand-off from refused attribution; verb `design run` (2129); GATE-MEAS-DESIGN-01 (2170); OPEN-MEAS-5 (2202); §14.17 M4 | The capability is sound and the 50/50 rank example reproduces (rank 1, still 1 after doubling, 2 with one anchor). I agree only in part with the review's scope. "Smallest practical program" needs cost, interference and permission models that do not exist for real systems (OPEN-MEAS-5), and decision value needs Manifold's VOI (M4). So the Part runs it in the gym at M4, retires it per question class when its realized resolution misses the prediction, and limits real tests to prepared, authorized work items. |
| A-01 period close (§14.7/§14.10 side) | agree | §14.7 "physical side of the ClosePolicy" (1940–1952) points to §39.6, which owns the policy; §14.10 tracker component (2053–2056); INV-MEAS-02 (2087); KA-MEAS-06 aliased to KA-SUB-15 at M1 (2163) | P5 (A-01 primary) wrote the four-component `ClosePolicy` in §39.6. My first draft also called §14.7 canonical, with a divergent status enum, so I cut it back to P3a's side under L5-10. Both counterexamples reproduce: 0 versus −10 Dth, and 10 Dth versus 0. |
| A-02 equation-set identity (§13.4 side) | agree | §13.4 equation-set paragraph (1062–1071), registered as `EQSET-*` rows owned by §43.2; storage derivative with −12.31%; §13.13 rung registry header (1503); KA-HYD-07 with its KA-SUB-16 numerics leg | ∂ρ/∂p by finite difference matches the formula to 10 digits, and the constant-Z coefficient is 12.31% low on the PR stand-in. **Preserved:** constant-Z steady box flow telescopes exactly. It is reproduced at 234.1036448713422 kg/s for n = 1–128 (≤ 6.7×10⁻¹⁵ relative), and KA-HYD-01 is unchanged. |
| E-06 dispatch response (§13.7 side) | agree | §13.7 action-response qualification; INV-HYD-12 (1599) aligned with §34.8 and AM-R5:E-06 | A level claim does not qualify a response claim. P4's §34.8 owns the rule and §34.9 the record. P3a points to both and adds the station-specific fixture. |
| X-02 causal response lab (P3a side) | agree | GATE-CMP-RESP-01 and OPEN-HYD-8 supply the station response evidence; §13.7 points to §34.9 | The laboratory is P4's. P3a owns the compressor record and its gate, as P4 §34.9 says. |
| X-08 medium packs (P3a side) | somewhat | §12.6 medium packs (685–692); §12.4 `co2` and `h2_blend` rows; §12.15 M5–M6; OPEN-FLU-6 (951); §13 opening statement (962–964); `Route` notes (90) | I applied AM-R5:X-08's P3a copies. "Somewhat" because P3a has no evidence base for any pack before M5. Hydrogen being one of GERG-2008's 21 components qualifies no blend range, seal or material by itself [HYP]. P3a can only reserve the boundary and refuse until a pack gate passes. |
| P-24 storage and processing (P3a side) | agree | §13.12 storage and processing fidelity (1490–1500) | Cushion (P3b) owns the ladder. Linepack consumes storage type and rung, keeps the holder ratchet apart from aggregate deliverability, and takes processing elections as a component-conserving boundary. |
| P-20 route reconstruction (P3a side) | agree | §11.3 five location objects (104–120); §11.14 NPMS and 3DEP rows (427–430); GATE-NET-RECON-01 extension (458); OPEN-NET-4 and OPEN-NET-5 (487–493) | Consistent with D-17's metamorphic tests and with P6 §48.6, which now cites §11.3 as owner. |
| P-10 heating value (P3a side) | agree | §12.5 "heating value never comes from an EOS" (654–661); KA-FLU-05 (912); the heating-value sentence inside AM-R5:P-08 | P-10 is P7-primary (G10). The sentence in AM-R5:P-08 yields to G10's wording if G10 writes AM-R5:P-10. |

## Registry requests (L5-05)

**Refusal codes.**
- New: `ParameterFamilyMismatch`, domain class, a free 12x number (125 suggested). It covers a parameter card of
  one EOS family, or with a wrong component order or reciprocal rule, offered to another family's law. The Part
  carries it as "Requested: `ParameterFamilyMismatch`".
- Description changes:
  - FPLINE-REF-121: "EOS or law not admitted for the claim's fluid family, phase, state domain and measurand (§12.4)".
  - FPLINE-REF-133: "Δt above the rung limit, or an MoC Courant number aᵢ·Δt/Δxᵢ above 1 on any pipe of the window's
    declared grid (§13.10)".
  - FPLINE-REF-230: adds "or with an unmet window termination criterion, or an action-response claim outside its
    qualified action region (§13.7, §13.10)".
  - FPLINE-REF-490: "A proposed actor action … or whose discharge would leave the attested `OperatingEnvelope`
    (MAOP or MOP floor). It refuses commands only; an exogenous excursion is recorded, never refused (§13.2)".

**Known answers.** KA-FLU-06 (M3, with KA-FLU-01), KA-FLU-08 (M3; `cond:OPEN-FLU-3` for the liquid leg), KA-HYD-06
(M4), KA-HYD-07 (M3; numerics leg KA-SUB-16), KA-HYD-08 (M3), KA-HYD-09 (M3 records and solver; M4 gym faults),
KA-MEAS-06 (M1 with GATE-CLOSE-01; alias of KA-SUB-15's cases), KA-MEAS-07 (M2). KA-FLU-07 was skipped because it is a
retired historical citation.

**Gates.** New: GATE-LIQ-EVENT-01 (M3), GATE-EOS-TABLE-01 (M3), GATE-CMP-RESP-01 (M4), GATE-MEAS-DESIGN-01 (M4, gym).
Text changes: GATE-LIQ ("a per-pipe Courant number above 1 refuses"), GATE-MEAS-05 (non-gas custody needs its own
admitted law), GATE-NET-RECON-01 (error model and P-20 fixtures).

**Invariants.** New: INV-FLU-08, INV-HYD-13, INV-HYD-14. Text changes: INV-FLU-01, INV-HYD-04, INV-HYD-12,
INV-MEAS-02, INV-MEAS-06.

**Opens.** New: OPEN-NET-5, OPEN-FLU-6, OPEN-HYD-7, OPEN-HYD-8, OPEN-MEAS-5. Extended: OPEN-NET-4 (L2 grid), OPEN-HYD-3
(table contract).

**Verb.** `fpline prover design run` (compute; §14.13).

**Other names for the glossary and the id registry.**
- Law id `LAW-HYD-FRICTION` (§13.6), or an `EQSET-*` sub-row if the registry prefers one family.
- Objects: `OperatingEnvelope`, `ProtectiveDevice`, `EnvelopeExcursion`, `EventWindow`, `AdmittedLaw`,
  `ObservationCandidate`, `ObservationProgram`.
- Card families: `PrMixingPair`, `GergReducingPair`, `GergDeparturePair`, `GergDepartureModel`,
  `PureComponentCoefficients`.
- Location objects: `SourceGeometry`, `ReconstructedGeometry`, physical chainage, reported mileage, LRS calibration.

## Cross-Part notes

**P7 (§52.3; G10).** P7 already mirrors KA-FLU-06/08, KA-HYD-06/07/08, KA-MEAS-06/07, GATE-LIQ-EVENT-01,
GATE-EOS-TABLE-01, GATE-CMP-RESP-01, GATE-MEAS-DESIGN-01, and the GATE-LIQ Courant text. Four things are still needed:
- **Add KA-HYD-09** (P-02, new in this pass): M3, with an M4 gym leg.
- **Align KA-FLU-06's milestone.** P3a says "M1–M3, with KA-FLU-01", and P7 says "M3, with KA-FLU-01 (… BD-207)".
  Either is acceptable, but the two must match.
- **Rescope GATE-MEAS-05 (P7 line 522)** to natural-gas families, per AM-R5:P-08.
- **Wire P-03's seeded regressions as executable checks.** P9 G.1 lists them, and P3a §13.6's cross-reference check
  is their P3a owner. The regressions are the √(ṁ² + ε²) product, Re < 2,000, inventory without /Δt, u² friction and
  u* = u√(f/8).

**P8 (beads from BD-238).** Proposed scopes; P8 numbers and merges, and P7 already cites BD-207 to BD-217 for several
rows, so reuse those where they match.

| Bead | Item | Scope | Milestone | Gate or KA |
|---|---|---|---|---|
| BD-238 | P-01 | Datum-free energy form through storage, boundary flux, station work and thermal receipts | M4 | KA-HYD-06 |
| BD-239 | P-02 | `OperatingEnvelope`, `ProtectiveDevice`, `EnvelopeExcursion`; REF-490 command-only scope; gym protective-device fault family | M3, M4 | KA-HYD-09, INV-HYD-13 |
| BD-240 | P-03 | Law-definition generator and the retracted-form cross-reference check | M3 | P9 G.1 seeds |
| BD-241 | P-04 | Signed L1, directional K cards, nonnegative u* | M3 | KA-HYD-08 |
| BD-242 | P-05 | `EventWindow` grid methods, lifecycle, termination, conservative handoff | M3 | GATE-LIQ-EVENT-01, INV-HYD-14 |
| BD-243 | P-06 | Potential-based or consistency-enforced tabulated GERG world | M3 | GATE-EOS-TABLE-01 |
| BD-244 | P-07 | Map coordinates and domain, recycle paths, `controller_state`, load-sharing rule, station action-response fixture | M4 | GATE-CMP-RESP-01 |
| BD-245 | P-08 | `AdmittedLaw` records and the admission matrix | M3 | KA-FLU-08 |
| BD-246 | P-09 | Card-family schemas and `ParameterFamilyMismatch` | M1–M3 | KA-FLU-06, INV-FLU-08 |
| BD-247 | P-23 | Experiment-design compiler (gym) and `fpline prover design run` | M4 | GATE-MEAS-DESIGN-01 |
| BD-248 | A-01 | Prover's physical-balance inputs to the §39.6 `ClosePolicy` | M1 | KA-MEAS-06, GATE-CLOSE-01 |
| BD-249 | A-02 | Storage Jacobian from the full EOS derivative | M3 | KA-HYD-07, KA-SUB-16 |
| BD-250 | P-03 | Constrained loss posterior (λ ≥ 0) and prior-independent refusal | M2 | KA-MEAS-07 |
| BD-251 | P-20 | Five location objects and the reconstruction error model | M1–M3 | GATE-NET-RECON-01 |

**P9 Appendix E.** The owning formulas, stated exactly. P9 line numbers are as read on 2026-11-28 and drift under
concurrent edits, so the sync pass should match rows by their leading formula:
- **E.1 energy (owner §13.4).** ∂(ρA(e + u²/2 + g·z))/∂t + ∂(ṁ(h + u²/2 + g·z))/∂x = −π·D_o·U_o·(T − T_env) + w_ext.
  The equivalent form is ∂(ρA(e + u²/2))/∂t + ∂(ṁ(h + u²/2))/∂x = −ṁ·g·dz/dx − π·D_o·U_o·(T − T_env) + w_ext, where
  w_ext is the declared external work per unit length, zero outside station and pump elements. The P9 row starting "A ∂(ρE)/∂t" (line 807 on
  2026-11-28) matches except for w_ext. It should add w_ext, or state that pipe rows have w_ext = 0.
- **E.1 storage derivative (owner §13.4).** (∂ρ/∂p)_{T,x} = (M/(Z·R·T))·[1 − (p/Z)·(∂Z/∂p)_{T,x}]. P3a's example is a
  PR methane stand-in at 7 MPa and 288.15 K, where the constant-Z coefficient is 12.31% low. P9's 14.0% (Z = 0.86,
  ∂Z/∂p = −2×10⁻⁸ Pa⁻¹ [HYP]) is arithmetically consistent and may stay with its label.
- **E.1 friction (owner §13.5).** φ(ṁ) = f(Re)·ṁ|ṁ|, with laminar limit φ = 16π·D·μ·ṁ. The retracted s(ṁ) form has
  one-sided limits ±16π·D·μ·ε and a jump of 32π·D·μ·ε. The P9 φ row (line 813) matches.
- **E.2 (owner §13.6).** f = 64/Re below Re = 2,300, the declared blend over 2,300–4,000, and Colebrook from 4,000.
  The P9 laminar row (line 830) matches.
- **E.5 L1 (owner §13.10).** p_in − p_out = ρ·g·(z_out − z_in) + [f·(L/D) + Σ K_dir(u)]·ρ·u|u|/2 − Σ_pumps ρ·g·H_pump.
  The P9 L1 row (line 862) writes ΣK; write ΣK_dir(u).
- **E.5 dispersion (owner §13.10).** K_T = 10.1·a·u*, u* = |u|·√(f/8), and the 1%–99% mixed length is ≈ 6.6·√(K_T·t)
  (6.58). The P9 K_T row (line 870) matches.
- **E.5 MoC (owner §13.10).** The P9 C± row (line 866) and the glossary MoC row (line 43) still print
  "Δt = Δx/a". Replace them with "per-pipe
  Courant number aᵢ·Δt/Δxᵢ ≤ 1 on the window's declared grid (wave-speed adjustment aᵢ' = Lᵢ/(nᵢ·Δt) with recorded
  |aᵢ'/aᵢ − 1|, space- or time-line interpolation, or multirate); Δt = Δx/a is the single-pipe case".
- **E.5 2L/a (the P9 Joukowsky row, line 868).** Add "the reservoir–pipe–valve screen; on a network L is the governing acoustic path,
  with boundary impedances".
- **E.5 liquids thermal (the P9 dT/dx row, line 871).** State the signed gradient (−dp/dx)_friction = f·ρ·u|u|/(2D).
- **K.2.** Already labelled as an unconstrained illustration with 25.25% and 19.04%. No change.
- **G.1 seed rows to add:**
  - network MoC grid: "Δt = Δx/a exactly" must fail;
  - tabulated EOS: an independent bilinear density table must fail;
  - law admission: "GERG for every custody claim" must fail;
  - operating envelope: "MAOP bounds are constraints in the solve" must fail.

**P5 (G08).** §39.6 owns the `ClosePolicy`, and P3a §14.7 now points there for the policy and owns only the physical
equation, as P5's own note asks. §43.2 owns the `EQSET-*` fields, and §43.3 owns the `NEWTON-*` policy. P3a §13.5 no
longer restates the merit, line-search or stopping rules, and §13.13 states one `EQSET-*` row per physical rung. P5
lines 73 and 126 (Z_b from GERG or DETAIL) should add the §12.4 pointer. P5 §43.6 lines 1705–1706 take AM-R5:P-08's
item 4 sentence.

**P3c (G05).** Line 1868 should cite "OPEN-HYD-3 (§13.21), under D-18 as scoped by AM-R5:P-08". A tabulated world
also needs GATE-EOS-TABLE-01. §23.5's transient line balance and §24.3's blowdown consume the §13.10 event-window
handoff for liquids, the R3 window budget for gas, and the §13.4 `EQSET-*` rows.

**P6 (G09).** §48.6 already cites §11.3 as owner of the five location objects, and §49.5 already separates mechanical
feasibility from the legal envelope, in line with P3a §13.2. No change is needed.

**P4 (G07).** §34.8 and §34.9 own the E-06 rule and the `InterventionQualification` record, and P3a §13.7 and
INV-HYD-12 now cite them and AM-R5:E-06. The gym event catalogue should list protective-device failures (§13.17) as
sealed exogenous events. Under INV-GYM-03 a blocked command earns no credit, while an exogenous excursion is a world
event that adds no new score term (§13.17).

**P1 (G01).** AM-R5:X-08's P3a copies are applied: the §13 opening, the `Route` note, §12.4, §12.6, §12.15 and
OPEN-FLU-6.

**P3b (G04).** Cushion's storage ladder (P-24) should publish the storage type, the rung and the aggregate
deliverability bound that §13.12 consumes, apart from holder ratchets. INV-LIQ-01 (§18) stays the liquids
physical-balance owner that §14.7 cites.

**P2 (G02).** §14.19 relies on §10.4's `InterventionQualification` types and §10.6's `DecisionSufficiency`
certificate. The compiler serves only the case where no certificate exists.

## Amendment fragments written

- **AM-R5:P-08** · EOS admission by fluid family and measurand, in `planning/review/R5-amend-P3a.md`. It supersedes:
  - FINAL D-18's second [DESIGN] sentence;
  - FINAL D-10's D-18 scope sentence;
  - PLAN_SPINE §D D-18's first two sentences, already superseded by FINAL;
  - the R2-stats AM-18 world-truth clause.
- No other P3a-primary item conflicts with binding text. The fragment file's table lists the checks.

## Lines before → after

1,861 → 2,246 lines (+385, +20.7%). L5-10 lifts the growth cap. Lint (`python3 planning/tools/plan_lint.py
planning/draft/P3a_network_fluids_hydraulics_measurement.md`) reports 0 errors and 115 warnings. 101 warnings are
XREF-NOT-IN-SET, cross-Part section references that are expected when one file is linted alone, and the rest are the
NUM-UNLABELLED heuristic.

## Family disclosure (L5-09)

The reviewer of R5-ext1 is GPT-family, and this integrator is Claude, so review and integration are cross-family. Two
departures are deliberate:
- **The P-02 example.** I replaced the review's example rather than adopt it, because it describes rupture.
- **A-01.** I deferred to P5's ownership of the `ClosePolicy` rather than keep the canonical-§14.7 reading of my first
  draft.

## Not verified

- **API 5L SMTS for X52.** The 66 ksi figure is [HYP]; the standard was not read. Only the burst comparison depends on
  it, and the 79.2%-of-SMYS excursion does not.
- **Karney and Ghidaoui (1997).** The publisher page returned 403, so the citation is [UNV] in OPEN-HYD-7.
- **ThermoPower.** The source returned 404. No claim rests on it, and the controller-state and recycle text is
  [DESIGN].
- **Kunz and Wagner (2012), GERG-2008 validity ranges.** Not fetched, so [UNV] in AM-R5:P-08. The 21-component
  membership is confirmed from NIST's code.
- **API MPMS Ch. 11.1.** Not fetched; it remains under OPEN-FLU-3.
