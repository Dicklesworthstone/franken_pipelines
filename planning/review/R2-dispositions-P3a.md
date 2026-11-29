# Round 2 dispositions: P3a (§11–§14, Network, Assay, Linepack, Prover)

Integrator: Claude subagent (P3a + P3b). Bundle: `planning/review/R2_bundle_P3a.md` (3 items, all from R2-cc1).
Binding sources applied: the §0.8 order (R1_STATS, FINAL, ADRs, PLAN_SPINE §D), R2_LEAD_DECISIONS L2-04 and L2-06,
and the round-1 rulings. Before each change I grepped P3a for every other statement of the same rule (round-2
addition 3). Each copy I changed is listed in its row.

Primary-source check:
- **Fisher, *Control Valve Sizing*, Catalog 12 §2 (Emerson, February 2018).** I read the PDF text on 2026-11-28.
  - Table 2 on p. 2-3: N₇ = 1360 and N₉ = 7320 in scfh, psia and °R at standard conditions of 60 °F.
  - p. 2-12: "N7 can be used only if the specific gravity, Gg … N9 can be used only if the molecular weight, M".
  - p. 2-13: x above F_k·x_T or F_k·x_TP "must never be substituted in the expression for Y … This same limit on
    values of x also applies to the flow equations", so Y ≥ 0.667.
  - p. 2-14: a natural-gas sample problem using N₇ = 1360 with G_g.
  - Fisher is a vendor reproduction of the ISA-75.01.01 / IEC 60534-2-1 tables, so the label is V-S. I did not read
    the standard itself, and the row says so.
- **HHV/LHV = 1.108.** Not checked against a primary source. It stays [HYP], and the card computes it from the
  composition (§12.5).

| Item | Verdict | What changed (§, lines) | Reason |
|---|---|---|---|
| R2-cc1-04 | agree | §13.8 control-valve row (l. 1080 → 1082). The new row gives N₉ with molecular mass M, or N₇ with specific gravity G_g. x is capped at F_γ·x_T (F_γ·x_TP with attached fittings) in both Y and √x, so Y ≥ 0.667. The row states the constants 1,360 and 7,320 (scfh, psia, °R, 60 °F) and is labelled [FACT, V-S: Fisher Catalog 12 §2, Table 2 on p. 2-3 and pp. 2-12–2-13; the standard's own edition not fetched]. The C_v card records which constant and units it uses. I grepped P3a for N₇, x_T, F_γ and C_v. The only other use is the regulator row's Δp_valve(ṁ, C_v,max), which uses the same law and needed no change. | The defect is real. N₇ paired with M under-predicts flow by √28.96 = 5.38 for a given C_v. I checked the source against the reviewer's text and made four small additions. (1) The page reference: Table 2 is on p. 2-3, not p. 2-13. (2) x_TP, because the row already carries F_p, and with attached fittings the cap uses x_TP. (3) The 60 °F base of scfh. (4) Y ≥ 0.667, which follows from the cap. |
| R2-cc1-06 (P3a side) | agree | §14.1 measurement-agent row (l. 1483 → 1485): `fpline prover bias list --rank` (§14.9) with VOI from Manifold (§26). Grep: §14.9 (l. 1679) already says "a VOI from Manifold (§26)", and l. 1125's "Prover (§14.9)" is correct. | VOI belongs to Manifold (§26, D-37). The old pointer sent readers to Prover's posterior. The P3b side is in R2-dispositions-P3b. |
| R2-cc1-08 (P3a side) | agree | §13.7 illustrative arithmetic (l. 1052–1054 → 1052–1056): states η_mech = 1, an LHV heat rate of 8,500 Btu/hp·h and gas at 1,030 Btu/scf (HHV). Fuel is about 4,750 Dth/d on the LHV basis, or about 5,260 Dth/d (0.32%) on the HHV basis of the fuel ledger and p.508, with HHV/LHV = 1.108 [HYP; computed from composition, §12.5]. Copies changed: (a) §13.7 gas-turbine driver row (l. 1047): adds "by the composition's HHV/LHV ratio (§12.5), with the conversion recorded"; (b) §12.5 ideal-heating-value row (l. 572): "gross (HHV) and net (LHV)", so the §12.5 pointer names a property that exists; (c) §13.19 KA-HYD-05 (l. 1416 → 1418): head, shaft power, and fuel on the LHV and HHV bases, with η_mech and HHV/LHV pinned as fixture inputs; (d) §13.19 GATE-HYD-T6 pointer row (l. 1422 → 1424): modelled fuel is compared on p.508's HHV Dth basis, with each station's conversion recorded; (e) §14.8 fuel row (l. 1627 → 1629): "converted to the HHV Dth basis". Not changed: INV-HYD-12 and the GATE-CAL-NULL battery restate FINAL D-14, and their nulls are ratios of p.508 history, so they are basis-invariant. | I reran the arithmetic with Python 3: H_p = 36.79 kJ/kg, P = 17.35 MW = 23,273 hp, LHV fuel = 4,748 Dth/d on 1,648,000 Dth/d (0.288%), HHV fuel = 5,261 Dth/d (0.319%). The example reproduced only with the conversion skipped. A silent 10.8% basis error uses most of GATE-HYD-T6's ±15% band, and KA-HYD-05's 10⁻¹² pin would have locked it in. The ratio stays [HYP]. |

Counts: agree 3, somewhat 0, disagree 0, LEAD 0, LEAD-STATS 0.

## Registry requests

None. No new id, prefix, verb, code, gate, OPEN, OB id or bead.

## Cross-Part notes

- **P7 §52.3** (sync pass; L2-06, not edited here):
  - GATE-HYD-T6 (P7 l. 474) already carries "converted to the HHV Dth basis of p.508 with the conversion recorded
    per station". No action.
  - KA-HYD-05 (P7 l. 467, "K · compressor head | §13.7 arithmetic"): widen the test text to "compressor head, shaft
    power and LHV/HHV fuel (§13.7), η_mech and HHV/LHV pinned", to match P3a §13.19. The threshold (10⁻¹²) and
    milestone (M3) are unchanged.
- **P9 Appendix E** (formula index):
  - l. 789, the compressor example "fuel 4,750 Dth/d (0.29%)": change to "fuel 4,750 Dth/d (LHV) or about
    5,260 Dth/d (0.32%, HHV at HHV/LHV 1.108 [HYP]); η_mech = 1".
  - l. 790, the valve row "Q = N₇F_pC_v p₁Y√(x/(MT₁Z))": this repeats the defect. Change to "Q = N₉F_pC_v
    p₁Y√(x/(MT₁Z)) (or N₇ with G_g in place of N₉ and M); x capped at F_γx_T in Y and √x; Y = 1 − x/(3F_γx_T)".
- **P8:** none. KA-HYD-05 keeps its bead home.

## Lines before → after

1,844 → 1,846 (+2, +0.1%; the +8% limit is 1,991). Bytes 169,713 → 170,677 (+0.6%).

Lint: `python3 planning/tools/plan_lint.py planning/draft/P3a_network_fluids_hydraulics_measurement.md` gives
0 errors and 74 warnings: 73 XREF-NOT-IN-SET, which single-file linting expects, plus the NUM-UNLABELLED summary.
