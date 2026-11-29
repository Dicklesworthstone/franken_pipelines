# Round 5 amendment fragments: P3a (G03)

Integrator: G03 (round-5 P3a, §11–§14). Under L5-02, a fragment is written only where a P3a-primary item cannot be
applied without contradicting binding text. Binding text here means `planning/PLAN_SPINE_D_B7_FINAL.md`,
`planning/PLAN_SPINE_D_R1_STATS.md`, `planning/PLAN_SPINE_D_R2_STATS.md`, an ADR, `planning/PLAN_SPINE.md` §D and
the round 1–4 lead rulings (§0.8 precedence).

**One fragment is written: AM-R5:P-08.** It also carries P-10's heating-value clause, because both items amend the
same D-18 sentence. Each other P3a-primary item was checked against binding text on 2026-11-28, with these results.

| Item | Binding clause checked | Result |
|---|---|---|
| P-01 gravitational energy | No binding energy equation. FINAL D-15 binds "energy-coupled one-dimensional Euler" without stating its terms | No conflict. The corrected form is the Euler energy equation. |
| P-02 physical state, permission, protection | PLAN_SPINE §D D-23 ("Hard rules are physics or refusals, never fines. These are physics: filed rate, scheduling priority, the penalty revenue credit to shippers, tracker true-ups, and SoC walls."). MAOP appears in no binding decision text; FINAL, R1 and R2 stats contain no "MAOP" | No conflict. Actor commands beyond the envelope are D-23 refusals. Exogenous excursions are recorded physics. |
| P-03 appendix regressions | No binding friction or loss-prior formula | No conflict. |
| P-04 liquid reversal | PLAN_SPINE §D D-16 ("Liquids run as steady incompressible hydraulics plus tracked batch parcels, with exact volume conservation.") | No conflict. Signed resistance keeps D-16's model. |
| P-05 MoC grid and handoff | PLAN_SPINE §D D-16 ("Method-of-characteristics water hammer runs only in event windows."); PLAN_SPINE D-15 bullet (HLLC "allowed only for event windows such as a rupture or blowdown, and never to advance the world"); FINAL D-15 ("If no validated event path meets the same contract, refuse the event-dependent output."). "Δx/a", "Courant" and the one-hour figure appear in no binding file | No conflict. MoC still never advances the world, and an unmet termination criterion withholds output as FINAL D-15 requires. |
| P-06 tabulated GERG | FINAL D-18 ("within a demonstrated validity domain and the D-15 error contract") | No conflict. Measurand-allocated table error tightens the D-15 contract and does not relax it. |
| P-07 compressor control | FINAL D-14 station-fuel null battery (`KILL-PHYS-NULL`) | No conflict. The battery still gates the annual level claim, and action response is an added claim. |
| P-09 parameter cards | No binding card schema | No conflict. |
| P-23 experiment-design compiler | PLAN_SPINE §D D-01 actor authority; D-37 (VOI computed, never asserted) | No conflict. Real tests stay prepared work items. |

## AM-R5:P-08 · EOS admission by fluid family and measurand

**Supersedes.**

1. `planning/PLAN_SPINE_D_B7_FINAL.md`, D-18 (line 156), the [DESIGN] paragraph's second sentence, verbatim:

```text
Use qualified GERG-2008 or AGA-8 DETAIL, appropriate to the stated validity domain, with time-aligned composition and thermodynamic inputs for model-derived PVT, energy, measurement and loss claims.
```

2. `planning/PLAN_SPINE_D_B7_FINAL.md`, D-10 (line 27), the sentence that imports D-18's scope, verbatim:

```text
D-18 applies to model-derived PVT, energy, measurement and loss claims and to rich-gas model qualification.
```

3. `planning/PLAN_SPINE.md` §D, D-18 (lines 437–438), first two sentences, verbatim:

```text
Peng–Robinson is used for hydraulics. GERG-2008 and AGA-8 DETAIL must land in the same milestone as the first energy, measurement or loss claim (M3 at the latest).
```

4. `planning/PLAN_SPINE_D_R2_STATS.md`, AM-18, the P5 replacement text (line 211), whose first clause restates the
   world-truth rule as context, verbatim:

```text
  GERG-based truth; Peng–Robinson truth is allowed only when none is scored (OPEN-HYD-3).
```

It continues P5's sentence "An episode that scores a LAUF, energy or measurement quantity uses" (P5 §43.6, lines
1705–1706 on 2026-11-28).

FINAL's supersession index already supersedes item 3 with FINAL D-18. It is listed so that the sync pass does not
revive its unscoped wording. `PLAN_SPINE_D_R1_STATS.md` has no D-18, GERG or DETAIL text. `PLAN_SPINE_D_R2_STATS.md`
has only item 4 (grep for `D-18`, `GERG` and `DETAIL`, 2026-11-28).

**Replacement.**

For item 1, replace the sentence with:

```text
Admit an equation of state or property law per fluid family, composition representation, phase, state domain and measurand. For natural-gas mixtures, use qualified GERG-2008 or AGA-8 DETAIL, appropriate to the stated validity domain, with time-aligned composition and thermodynamic inputs for model-derived PVT, energy, measurement and loss claims. For crude oil, condensate, refined products, NGLs, CO₂-rich and hydrogen-rich streams and any other fluid family, use the law that the family's admission record names and qualifies for that measurand, phase and domain, for example a custody volume-correction standard for liquid CTL and CPL; GERG-2008 is admissible for such a family only where every component and state lies inside its qualified domain. A family with no qualified law for a measurand refuses that claim. Heating value is its own measurand, computed from composition on a cited combustion basis and never as an equation-of-state output; the equation of state supplies only the compressibility for a real-gas volumetric basis.
```

For item 2, replace the sentence with:

```text
D-18, as scoped by fluid family and measurand, applies to model-derived PVT, energy, measurement and loss claims and to rich-gas model qualification.
```

For item 4, read the full sentence as follows, leaving AM-18's invalid-evidence rule and the rest of its text
unchanged:

```text
  A gas episode that scores a LAUF, energy or measurement quantity uses GERG-based truth; Peng–Robinson truth is allowed only when none is scored (OPEN-HYD-3). A liquids episode's scored custody quantity uses its admitted liquid law.
```

Item 3 needs no new text. Its first sentence survives as FINAL D-18's first sentence ("Allow Peng–Robinson on
hydraulic rungs only within a demonstrated validity domain and the D-15 error contract."), which this fragment leaves
unchanged. The milestone clause survives as `GATE-EOS-NIST`.

`GATE-EOS-NIST`, the rich-gas sentence, the D-10 basis-preservation sentence and the heat-factor sentence of FINAL
D-18 are unchanged.

**Why.** The superseded sentence names two natural-gas models for every model-derived PVT, energy, measurement and
loss claim, whatever the fluid. Read literally, it either forbids lawful crude, product and NGL custody arithmetic or
forces a natural-gas model onto a fluid outside its domain. GERG-2008 is a 21-component natural-gas mixture model
[FACT, V-P: NIST `usnistgov/AGA8`, `AGA8CODE/C/GERG2008.cpp`, read 2026-11-28]. Its normal and extended validity
ranges come from Kunz and Wagner (2012) [UNV: not fetched]. Liquid custody volume correction is a separate standard
practice (API MPMS Ch. 11.1) [UNV: standard not fetched], and P3a §12.6 already carries it as a liquids law under
OPEN-FLU-3. Heating value is a combustion property of composition and not an equation-of-state output. P3a §12.5
computes it from component data on a cited basis, and KA-FLU-05 pins it. The amendment keeps every natural-gas
obligation of D-18, including NIST parity at 1×10⁻⁸ and the M3 landing, and makes the scope that the plan already
applies explicit. The review items are R5-ext1 P-08 and P-10.

**Verification.**
- P3a §12.4's law admission table and FPLINE-REF-121. Two exact checks are pinned as KA-FLU-08 [TARGET, M3]: an
  approved natural-gas custody calculation rejects a PR shortcut, and a supported crude custody conversion that uses
  its qualified liquid law is not rejected for being non-GERG.
- KA-FLU-05 [TARGET, M3] pins the heating-value side with three exact invariances: changing an EOS enthalpy zero
  leaves HHV unchanged; HHV and LHV differ only through the declared combustion-product convention; and energy per
  mole and its base-volume conversion reconcile through one composition and Z_b. Without component calorific data,
  the reported value keeps its basis or the derived value is withheld, never an EOS fallback.
- `python3 planning/tools/plan_lint.py planning/draft/P3a_network_fluids_hydraulics_measurement.md` reports 0 errors
  (2026-11-28).

**Copies.** P3a applies the replacement in §12.2 item 2, §12.3 (`AdmittedLaw`, `EosReceipt.admitted_law_ref`),
§12.4 (law admission rule), §12.5 (heating value), §12.6 (per-measurand liquid and NGL laws), §12.12 (gas and
liquids sealed truth), INV-FLU-01, G-FLU-1, FPLINE-REF-121, INV-HYD-04 (now gas inventory), §13.13 (the EOS axis),
§13.17 (world EOS, item 4's sentence), INV-MEAS-06 and GATE-MEAS-05. §13.4's closure ρ = pM/(ZRT) is a gas closure and needs no change. Other Parts hold
these copies (line numbers as read on 2026-11-28; the sync pass re-greps):
- P1 line 48 ("GERG-2008 and AGA-8 DETAIL, with NIST's public-domain reference code and test tables (D-18; §12)")
  and GOAL-013 (line 540). Both are natural-gas statements and stay true. GOAL-013 should add "for natural-gas
  families (D-18 as scoped by AM-R5:P-08)".
- P5 lines 73 and 126 (`rebase` takes Z_b from GERG-2008 or AGA-8 DETAIL). These are gas rebasing and stay true; add
  the §12.4 pointer. P5 §43.6 lines 1705–1706 take item 4's replacement sentence. P5 line 1673 (NIST parity) is
  unchanged.
- P3c line 1868 ("quantity uses GERG-based world truth, never PR (OPEN-HYD-3 amendment to D-18)"). Cite "OPEN-HYD-3
  (§13.21), under D-18 as scoped by AM-R5:P-08". A tabulated world also needs GATE-EOS-TABLE-01.
- P3d line 1182 (compressor head "with Z from GERG-2008 or AGA-8 once they land (D-18)"). This is gas and is
  unchanged.
- P7 line 522, GATE-MEAS-05 ("No model-derived PVT, energy, measurement or loss claim before GATE-EOS-NIST"). Scope
  it to natural-gas families, and add "a non-gas custody quantity only after its own admitted law qualifies (§12.4)".
  P7 line 485 (GATE-EOS-NIST) and line 909 (RISK-33) are unchanged.
- P9 line 381 (D-18 index row, "GERG-2008 and AGA-8 DETAIL for model-derived claims"). Change it to "for
  natural-gas model-derived claims; other families use their admitted law (AM-R5:P-08)". P9 line 288 (H-B1-9) is
  historical and unchanged.
