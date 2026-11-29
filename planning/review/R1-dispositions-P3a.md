# Round 1 dispositions: P3a (§11–§14, network, fluids, hydraulics, measurement)

Part file: `planning/draft/P3a_network_fluids_hydraulics_measurement.md`. Bundle: `planning/review/R1_bundle_P3a.md`
(21 items). Lead decisions applied as `(lead)`. Physics and measurement claims were re-checked before applying. The
checks were Python arithmetic, the NIST AGA8 page and FINAL D-10/D-12/D-14/D-15/D-18/D-19/D-30. No cargo was run.

| Item | Verdict | What changed (§, lines) | Reason |
|---|---|---|---|
| R1-cc2-02 Binding sources | agree (lead) | Conventions bullet "Binding decisions" (l. 10–11) now cites §0.8. P3a has no "lead decision n" sites; the two "lead's FLU-1 ruling" mentions are an ASSEMBLY ruling already written into §12.9 and are left alone | Lead accepted as written. §0.8 does not exist until P0 lands it, so the bullet carries `<!-- plan-lint: allow XREF-BROKEN -->`. Remove it at assembly |
| R1-cc2-06 Registry-backed tables | agree (lead) | §13.19 GATE-HYD-T6 row (l. 1420): retired → retargeted to SYS-GAS-2 by §52.5 C-07, counted only with KILL-PHYS-NULL, with §52.3 holding the pass rule | Lead accepted, with C-07 as the resolution. The citation was adjusted. FINAL D-14 states only that GTN's run-hours null "passes the station threshold". The 92% figure is the fixture's 12 of 13 stations (`.assembly/PLAN_CHECK.md:13140`, ASSEMBLY_NOTES l. 252), so the row now cites it that way |
| R1-cc2-09 Stale notes | agree (lead) | §11.12: the duplicated 4-column header is removed (−2 lines) | The P3a side is only the duplicated header |
| R1-cc2-12 One CompanyBrief | agree (lead) | §11.12 CompanyBrief paragraph cut from 17 lines to 4 (B1 only, §44.3 canonical, REF-248 kept) | Lead: §44.3 is canonical. §11.1 and §11.16 still point to the B1 section |
| R1-cod1-01 Frankensim lifts | somewhat (lead) | None | The only `-` match in P3a is a table separator. The hunks are Part II and Part V text. The lead's closure-inspection part belongs to §43.4 (P5) |
| R1-cod2-04 Tracker sign | somewhat | §14.10 opening rewritten. The ledger is keyed by system, component, period, service and tariff basis. The determinant comes from the cited clause. Filed, derived and posted true-up values are stored separately. A missing-basis status replaces monthly imputation from annual p.520. The §19.4 sign convention is stated. §14.3 `FuelRetentionLedger` gets the new keys | The sign error is real: adding a positive B (an over-recovery credit) to the next requirement doubles it. That formula is P3b's. P3a's roll-forward sign was consistent, but its monthly grain was unsupported by annual filings. **Left out:** the reviewer dropped P3a's explicit retained/actual definition. I kept it, with the determinant generalised, because KA-MEAS-03 needs a computable quantity |
| R1-cod2-07 Allocation closure | agree | §14.6: the sum runs over accounts, including the typed OBA account, with the 95/100/−5 illustration. Allocations are signed counts of the settlement quantum. The PDA owns the determinant, rounding and residue. An undefined denominator refuses (FPLINE-REF-101). The pro-rata row follows the PDA's weights. REF-101 reuse text updated | Correct under 18 CFR 284.12(b)(2)(i). The OBA leg must be −5 for Σ = M. Added: a named code for the undefined-denominator refusal, and the *Why* line kept |
| R1-cod2-08 EOS inventory gap | somewhat | §13.9 inventory paragraph: M_s and M_r are both kept, with G = `eos_model_gap` and ΔG as a model-basis discrepancy outside booked L&U. Attribution needs a coupled GERG trajectory (OPEN-HYD-3) or a bound on ΔG, plus a TARGET fixture. INV-HYD-04, the §13.1 Prover row and the §14.8 Δlinepack row are aligned | Correct: only the solver mass inherits the box scheme's exact closure. A post-processed ΔM_r = ΔM_s + ΔG shows false loss at zero net flow. **Left out:** the reviewer's §14.8 evidence text, which dropped the evidence classes. Kept `ModelledUncalibrated`/`ModelledCalibrated{calib_}`, gated on GATE-HYD-CAL. Also kept the *Why* line and the cited PR and ideal-gas FACTs |
| R1-cod2-10 Branch feasibility and fuel evidence | agree | §13.1 Scheduler row: R1 for steady capability, a qualified transient when start state, linepack or time-varying limits matter, and typed refusal or certificate (REF-131). INV-HYD-12 splits station fuel (D-14 battery, REF-220) from electric or shaft energy (a D-10 holdout on the same quantity and units) | Matches FINAL D-15 (transient when inventory changes matter) and FINAL D-10's text on analogous energy claims word for word. Kept "refuses unless it beats the best null" |
| R1-cod2-11 Observable bias contrasts | somewhat | §14.9: the constant 50/50-split counterexample is added. A new **Observation-design check** paragraph adds estimability before the prior, a nuisance subspace, and anchors that anchor only what they observe (SOS and reference gas update diagnostics only). REF-104 gains the design-check condition. G-PROV-1 is replaced, because it cannot fire under λ ≥ 0. INV-MEAS-05 is aligned | Correct. Marginal and pairwise checks can miss an unsupported direction. SOS checks path and timing, not profile bias, and a reference-gas check covers composition and HV, not volume. The D-08 thresholds (0.8, ½ prior) are unchanged, and OPEN-MEAS-4 stands. **Left out:** the reviewer deleted the non-identifiability exposition (λ against common bias). I kept it, written with ρ_d, because it is the reason the refusal exists |
| R1-cod2-12 Canadian regimes | somewhat | §11.8 Canada bullet: Firm and Tariff resolve a Canadian service's `JurisdictionalBasis` from the CER or provincial instrument, never the US regime at the border. An unsupported rule is `Refused(Undetermined)`. The first adapter is a CER liquids service (§18.8). The register supplies the jurisdictions, the tariff or order, the CAD basis and the border provenance | Agree on substance and D-09. **Left out:** the reviewer had the register resolve the basis. INV-NET-08 keeps that computation in Firm and Tariff. Kept the AER/BCER/Saskatchewan list and the "CSA Z662 never mapped onto 192.5" rule |
| R1-cod2-16 Line geometry and custody basis | agree | §13.10 batch paragraph: geometric occupancy at the L1 reference state plus a separate custody amount. The 980.39 m³ arithmetic was checked. Pinned quanta and receipts, carried fractional displacement, and a TARGET fixture. §13.3 `BatchParcel` gets `custody_amount{base}`. GATE-LIQ reads "parcel amount exact on each declared basis" | Correct: one integer cannot be both line volume and GSV. Kept the *Why*, the *Alternative beaten* and the 33-day FACT |
| R1-cod2-20 Zero-flow residual and check valve | agree | §13.5: the momentum term is φ(ṁ) = f(Re)·ṁ\|ṁ\|, with laminar limit 16πDμ·ṁ, a smooth join, derivative and dissipation tests, and the old ε-regularisation listed as an alternative beaten. The steady limit reads "temporal terms removed" (FINAL D-15). §13.8 check valve: 0 ≤ ṁ ⟂ Δp_open + Δp_loss(ṁ) − Δp ≥ 0 | Verified: 64/Re·ṁ\|ṁ\| = 16πDμṁ, which is Hagen–Poiseuille, and with s(ṁ) the old form jumps by ±16πDμε at zero. The old check-valve law forbade any reverse differential and accepted above-cracking Δp at zero flow |
| R1-cod2-21 Stable hydraulic identity | agree | §11.4 ft↔m row: exact rational scale, display-only rounding. §11.6 steps 6–8: grid-exact telescoping; element hash on topology, rational distances from the physical origin, attributes and facility id, without epoch or absolute measure; `ProvenanceMap` keyed by graph and snapshot. Consequences and KA-NET-03 cover a nonzero origin, a non-round-trip unit and a provenance-only correction | Real contradiction: hashing absolute measures broke the claimed `graph_id` invariance under offset re-station (KA-NET-03). "Exact … with a recorded rounding rule" was self-contradictory. The cases moved into the KA-NET-03 row rather than prose |
| R1-cod2-24 Composition evidence | somewhat | §12.3 `C6PlusSplit` fields: measured lump and basis, independent evidence, uncertainty; an inferred split is a Claim. §12.5 CER GJ paragraph → **Public energy basis**. G-FLU-3 refuses only the composition or quality inference. §14.5 Quality evaluates limit by limit with `indeterminate` and a TARGET | The "37.80 in every year" universal contradicts FINAL D-14: Emerson I posts a constant 37.500, and the CER Border factor varies by day. **Left out:** the reviewer dropped the method enum, the scoped B1 fact and the list of limits. I kept all three, stating B1's 37.80 as a fact about the series B1 read |
| R1-cod2-25 Analytic answers and mesh error | agree | KA-HYD-01 and -02 rows rewritten. §13.9 worked case adds m = 3,125,855.63 kg (R = 8.31446261815324), p̄ = 6.28 MPa exactly, box-scheme exactness for ṁ, and the O(Δx²) inventory error | Re-ran it: the displayed 3.126×10⁶ is off by 4.6×10⁻⁵ relative, so a 10⁻⁹ gate against it fails. The box momentum residual reproduces ṁ exactly at any mesh, while inventory error is −1.9×10⁻⁵ at 16 elements |
| R1-cod2-26 Card decision coverage | agree | §12.8 tranche targets add first-consumer coverage (X52 Barlow, a coating and soil heat fixture, crude viscosity and vapour pressure), with unlicensed, absent and out-of-domain cases in the denominator. GATE-FLU-CARDS-01 row. §12.15: first law donation at M3, M4 later donations | Changes the acceptance decision, so it is not ceremony. Fixes the internal M3 ("by M3") vs M4 ("first law donation") conflict. Dropped the redundant inline [TARGET] (the column is TARGET) |
| R1-cod2-28 Manufactured M3 without GasLib | agree | §11.14 GasLib sentence; §13.18 GasLib row (optional supplement, GasLib-40 listed, scale use needs the full transient workload); GATE-PHYS-VER (manufactured and pinned references required, GasLib supplemental, reported apart); §13.20 M0–M1; OPEN-HYD-4; OPEN-HYD-6 ("GasLib lane", no M3 acceptance waits) | "OPEN-HYD-6 blocks M3" and the GasLib-dependent GATE-PHYS-VER contradict FINAL D-12 ("No M0–M5 acceptance waits on an owner decision") and D-19 ("A pinned manufactured equivalent needs no approval"). Kept the Schmidt et al. citation and the CC BY 3.0 evidence note. See the cross-Part notes on ASSEMBLY_NOTES |
| R1-cod2-30 One Viking contract | agree | §11.14 Viking paragraph cut from 13 lines to 5: pointers to FINAL D-14, §50.10 (roster procedure), §13.19 and §14.15. The KILL-PHYS-NULL row pointer now reads §11.14 → §50.10 | The canonical procedure exists in P6 §50.10 and P7 OPEN-024, so this is a safe cut. The P3b §19.8.7 side is P3b's |
| R1-cod2-32 EOS state and phase in the oracle | agree | §12.9 "Published points, then tables" bullet; TARGET exercise (dew/bubble pair, permutation, two-phase on a single-phase claim → REF-124); kept "nor a real loss mechanism" (FINAL D-18) | Checked pages.nist.gov/AGA8 (2026-11-28). `Test Data.xls` holds "binary mixtures of every component" and the NG compositions, "along the dew and bubble curves", with "many … outside the range". The old "200 compositions × grid" wording misdescribed the oracle |
| R1-cod2-33 Out-of-band balance | agree | §14.7 equation → signed R_physical on a declared boundary. Close keeps the workpaper, the acceptance band must be sourced, a tariff retention factor is a charge or title transfer, refusal holds the frozen workpaper (REF-102). Title-and-physical follows the D-30 money-only bridge. INV-MEAS-02. Aligned §14.3 `PeriodClose`, REF-102 reuse text, `balance-close prepare` output and the §14.15 Statements-of-Rates row | A Statement of Rates gives retention percentages, not a physical L&U band. Sending title quantities through FA contradicts FINAL D-30 ("Keep physical quantities … in the domain ledger"). Kept the [FACT, V-P/V-S] labels on the 6 + 3 window |

**Counts:** agree 15 (4 lead), somewhat 6 (1 lead), disagree 0, LEAD 0.

## Registry requests

None. Every code used is existing: REF-101, 102, 104, 124, 131, 220 and 265. No new verb, gate or OPEN id.

## Cross-Part notes

- **P0 (cc2-02).** §0.8 must land. Remove the lint suppression comment on P3a's conventions bullet at assembly.
- **P7 §52.3 rows now differ from P3a (items not routed to P7).** This is an assembly defect under the conventions
  bullet unless P7, or cc2-06's generated blocks, follow:
  - KA-HYD-01 and KA-HYD-02: full-precision and discrete oracle, not "m = 3.126×10⁶ kg at 10⁻⁹".
  - GATE-PHYS-VER: manufactured cases required, GasLib supplemental.
  - GATE-FLU-CARDS-01: first-consumer coverage.
  - GATE-HYD-T6: P7's own cc2-06 side.
- **GasLib "blocking M3" (cod2-28) needs a lead ruling across Parts.** The phrase survives in P1 (l. 147, 722), P5
  (l. 857, 1191), P6 (l. 967), P7 (l. 100, 444, 944, 962) and ASSEMBLY_NOTES "After P8 harmonization"
  (l. 499–504).
  - That ruling's own default is "manufactured network alone", which does not block.
  - FINAL D-12 and D-19 govern under §0.8.
  - P3a now reads "GasLib lane; no M3 acceptance waits".
- **P2 / REGISTRIES (cod2-33).** The canonical REF-102 text still says "L&U outside the tariff band". P3a now uses
  "a close failing its sourced acceptance band or lacking title-settlement support". The code and number are
  unchanged. The §7.6 wording should follow.
- **P3b.**
  - **cod2-04:** §19.4 holds the B convention P3a now cites. Positive B is over-recovery owed to shippers, and
    F_next subtracts B_open.
  - **cod2-07:** §17.3.4 and INV-SCHED-01.
  - **cod2-12:** §18 (INV-LIQ-06, KA-LIQ-01).
  - **cod2-16:** INV-LIQ-01.
  - **cod2-30:** §19.8.7.
  - **cc2-12:** §19.8.8.
- **P3d (cc2-12):** §27.9. **P5:** §44.3 canonical CompanyBrief (cc2-12), and §43.4 closure inspection (cod1-01).
- **P6 (cod2-30).** P3a now points to §50.10 for the roster procedure, so keep that heading number.

## Lines before → after

1,782 → 1,842 (+60, +3.4%; limit +8% = 1,924). The cuts were the CompanyBrief (−13), the Viking paragraph (−8) and
the duplicated header (−2). The growth is mainly §13.9 inventory basis, §14.9 design check, §13.10 custody basis and
§13.5 friction. Nothing was deferred for size.

Lint: `python3 planning/tools/plan_lint.py planning/draft/P3a_network_fluids_hydraulics_measurement.md` reports 0
errors, with 66 warnings (heuristic NUM-UNLABELLED and XREF-NOT-IN-SET only).
