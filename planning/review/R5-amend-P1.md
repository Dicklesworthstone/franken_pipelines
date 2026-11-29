# Round 5 amendment fragments from Part I (G01)

Written by the G01 integrator (Claude family) under R5_LEAD_DECISIONS L5-02, for the lead to assemble into
`planning/PLAN_SPINE_D_R5_EXT.md`. G01 is primary for X-08 and A-09. A-09 needs no fragment: it adds §0.9 and
conflicts with no binding clause. Its only binding-file need is an S4 outline row, listed under "Registry requests" in
`R5-dispositions-P0.md`.

## AM-R5:X-08 · Scope D-15 and D-16 to their qualified media, and admit other media only through medium packs

**Supersedes.**
- `planning/PLAN_SPINE.md` §D, D-16, exact quote:
  "**D-16 Liquids** run as steady incompressible hydraulics plus tracked batch parcels, with exact volume
  conservation. Method-of-characteristics water hammer runs only in event windows. Source: B1 H-B1-7."
- `planning/PLAN_SPINE_D_B7_FINAL.md`, D-15 (first **[DESIGN]** paragraph, first sentence), exact quote:
  "Use one spatial gas residual for isothermal or energy-coupled one-dimensional Euler with implicit θ time advance."

Neither clause is changed for the media it was written for. The amendment adds the scope that both clauses left
implicit. D-18's equation-of-state text is not touched here; AM-R5:P-08 (G03, primary for P-08) scopes it by fluid and
measurand, and this fragment relies on that one.

**Replacement.**
- D-15, first sentence, becomes: "Use one spatial gas residual for isothermal or energy-coupled one-dimensional Euler
  with implicit θ time advance, for natural gas within the composition and state domain its admitted laws qualify."
  The rest of D-15 is unchanged.
- D-16 becomes: "**D-16 Liquids** (crude, condensate, refined products and NGL in single-phase service, within the
  domain their admitted laws qualify) run as steady incompressible hydraulics plus tracked batch parcels, with exact
  volume conservation. Method-of-characteristics water hammer runs only in event windows. Source: B1 H-B1-7."
- New clause, **D-16a Other media through medium packs**: "Any other medium or regime is admitted only through a
  separately qualified medium capability pack. This covers a hydrogen blend outside the qualified natural-gas
  composition range, CO₂ in any phase, and two-phase, dense-phase or supercritical service. A pack declares its own
  equation set for any regime the D-15 and D-16 engines do not cover. It also declares its admitted laws by fluid and
  measurand (as AM-R5:P-08 defines admission), its material and seal cards, its metering conversions, its transient
  and integrity laws, and its legal propositions, each with a validity boundary. Each pack passes its own gate,
  covering that medium's own failure mechanisms. A pack never inherits another medium's phase behaviour,
  decompression, seal, compressor or material qualification because units or components match. Until a medium's pack
  gate passes, a route carrying that medium has no physical, measurement or loss claim, and the request refuses with
  the law-admission refusal. A pack reuses the claim, rights, evidence, decision and workflow layers unchanged.
  No pack, and no pack's withdrawal, weakens D-15, D-16 or D-18 for natural gas and the existing liquids, or any
  M0–M4 gate."

**Why.** The plan's route model already admits `co2` and `h2` commodities (P3a §11), and its fluid cards admit
`co2` and `h2_blend` kinds (P3a §12.3). But D-15 and D-16 are worded universally, as "the gas residual" and "Liquids".
A CO₂ dense-phase pack would need compressible dense-phase hydraulics and decompression behaviour, which is neither
D-15's natural-gas Euler nor D-16's incompressible liquids. Read literally, the binding text either forces CO₂ into an
engine that does not represent it or forbids the program the owner asked for. The review's X-08 asks for a
principled extension point with independently qualified domain laws. Scoping the two clauses keeps every existing
natural-gas and liquids commitment exact, and it turns other media into an explicit, separately gated admission
instead of a silent gap (L5-06: hydrogen and CO₂ packs are gated separately).

**Verification.**
- Source item: `planning/review/R5-ext1.md`, X-08 ("A CO₂ pack, for example, cannot inherit gas-only phase behavior
  or decompression assumptions just because its units match. A hydrogen scenario cannot inherit existing seal,
  compressor or material qualification without supporting evidence.").
- Binding-text check (grep, 2026-11-28): no clause in `PLAN_SPINE.md` §D, `PLAN_SPINE_D_B7_FINAL.md`,
  `PLAN_SPINE_D_R1_STATS.md` or `PLAN_SPINE_D_R2_STATS.md` mentions hydrogen or CO₂ transport, and no clause scopes
  D-15 or D-16 by medium.
- Consistency: P3a §12.4's admission matrix (as amended for P-08) already maps `co2` and `h2_blend` to "None until
  the medium pack qualifies (§12.6)", and P3a §12.6 places the first medium pack at M5 at the earliest. This fragment
  makes the binding text agree with them.
- No numeric claim is made, so no script is needed.

**Copies (every Part statement that must follow).**
- P1 §1.5 Scope ("Not yet qualified" bullet), §1.10 (program table and "X-08 in full"), GOAL-012, GOAL-013,
  OPEN-THESIS-4. Applied by G01, citing this placeholder.
- P3a §12.3 (`FluidCard` kinds), §12.4 (admission matrix rows for `co2` and `h2_blend`), §12.6 (medium packs),
  §12.15 (M5–M6), §12.16 (OPEN-FLU-6) and the §13 opening statement of the gas and liquids engines (G03).
- P3a §11 `Route.commodity`: a `co2` or `h2` route has no physical claim until its pack gate passes (G03).
- P5 §43.2: each pack's equation set enters as its own `EquationSet` rung and never alters the gas or liquids rungs
  (G08).
- P7 §52.3: GATE-MEDIUM-LIQ-01, GATE-MEDIUM-H2-01, GATE-MEDIUM-CO2-01 and KILL-MEDIUM; §54: OPEN-THESIS-4.
  P8: the X-08 epic (P7+P8 integrator).
- P9 Appendix A (MediumPack) and Appendix G row §1.5–§1.10 (G01, applied).
