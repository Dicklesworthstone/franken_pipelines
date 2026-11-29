# Round 2 dispositions: P3c (§21–§24, Pigtrap/Girth, Hoop, Console/Tailboard, Blowdown)

Integrator: Claude subagent (P3c + P3d). Bundle: `planning/review/R2_bundle_P3c.md` (7 items, all from R2-cc2).
Binding sources applied: §0.8 order (R1_STATS, FINAL, ADRs, PLAN_SPINE §D), R2_LEAD_DECISIONS L2-03, L2-04, L2-06,
R1 rulings. Every rule changed here was grepped across P3c and P3d before editing (R2 addition 3); copies changed are
listed per row. Regulatory text was re-read at the eCFR versioner (T49@2026-11-12, current to 2026-11-25) on
2026-11-28: 191.5, 191.15, 191.23(a)(10)–(11), 191.25, 195.50, 195.52, 195.54, 195.56. No FACT was added in P3c that
the plan did not already carry; the §23.9 clock list restates the verified §23.9 FACTs.

| Item | Verdict | What changed (§, lines) | Reason |
|---|---|---|---|
| R2-cc2-01 | agree (L2-03) | No P3c text changed. | The P3c routing hit was the substring "company gym." in §21.15 (l. 519 before). Grep of P3c for `M5`, `igp_` and `abn_`: §21.15 (M5 = D-33's map, partner lane conditional) and §22.15 ("precede any M5 integrity work"; M5–M6 partner lane only) already match FINAL D-12. The P3d side is applied in P3d. |
| R2-cc2-02 | agree | §22.10 KILL-HOOP-1 CI trigger (l. 928–931): CI now runs it on every change to a code path that can schedule, fund or price a floor action: Hoop, Girth, regime rows, verb registry, Tailboard's crew and work-order scheduling (§23.8), Manifold's `igp_` (§26.3), Openseason's `cpg_` (§27.8), Tariff's `rcl_` (§19.7.3). | §19.7.3 already says KILL-HOOP-1 covers every `rcl_`-bearing alternative, and the test's own scope is crew, outage and budget contention, so the trigger set was too narrow. Grep: the CI trigger is stated only in §22.10 in every Part; §22.15's row and P7 §52.3 carry no trigger text. The P3d side (§27.8 floor binding, KA-CAPX-03) is in P3d. |
| R2-cc2-04 | agree | §23.9 automaton (l. 1365–1369): the clocks are `registries/obligations.toml` rows (§39.7), with `OB-NRC-1H`, `OB-NRC-48H`, `OB-INCIDENT-RPT`, `OB-INCIDENT-SUPP`, `OB-SRC-5WD`, `OB-SRC-MAOP-5CD`; the 191.23(a)(11) row stays `Indeterminate`; pointer to §28.2. §23.9 condition workflow (l. 1388–1389): "registers `OB-SRC-5WD` or `OB-SRC-MAOP-5CD` on the §28 calendar". §23.11 `reportability check` row (l. 1441): each clock named by id. | Round 1 left the ids optional (sync report: "round 2 may propose them"). §39.7 makes domain clocks durable only when registered, so five of six clocks did not survive resume. Rechecked at eCFR: 191.5(a)/(c) one hour and 48 hours after confirmed discovery; 191.25(a) 5 working days / 10 after discovery for (a)(1)–(9), 191.25(b) 5 calendar days for (a)(10); 191.25 has no clock for (a)(11) (a salt-cavern UNGSF falling below minimum pressure). I wrote "191.23(a)(11)" where the reviewer wrote "(a)(11)". The §20.2 hunk (`OB-UNGS-BRA`) is P3b's. The §28.2 rows are in P3d. |
| R2-cc2-10 | agree | §22.15 M1 (l. 1081–1083): adds KA-HOOP-06 (interval arithmetic). §23.14 M1 (l. 1477–1478): adds the closed-form CUSUM and SPRT cores with KA-CON-02, the LDS environment staying M4. §24.8 M1 (l. 1656–1657): adds the W-14A/B equation card with KA-BLOW-02. Copy: §24.3 (l. 1545) said KA-BLOW-02 pins W-14A "before M3"; now "at M1, §24.8". | P7 §52.3 tags all three M1 (checked: rows KA-HOOP-06, KA-CON-02, KA-BLOW-02), but the owning sections never placed them, so GATE-GATE-01's two-way check could not pass. The bead homes are P8's (Cross-Part notes). |
| R2-cc2-11 | somewhat | §22.9 clocks (l. 819–823): K covers the 180-day window when a task can open it. A reassessment cycle (7 calendar years gas, 68 months liquids; MOR C034) is not a short clock, so K spans one only when the task card scores reassessment timing itself, because H counts harm only through U (FINAL D-24; §22.13). Otherwise a reassessment due after U stays an open obligation at its original date in the post-U state, and the residual values its owner cash effects. | FINAL D-24 governs (§0.8 rule 1). It says K covers "the applicable short statutory clocks". §22.13 says the same ("K preregistered to cover the open short clocks"). The pre-round-1 text read "one reassessment cycle … where the task scores it" (`.assembly/PLAN_CHECK.md`). Harmonization shortened that to "where scored", which reads as "every scored integrity task". The change restores the original meaning and agrees with FINAL. **Left out:** the reviewer's claim that "the residual values the work and the hazard it leaves". D-24's residual values owner cash effects, and harm after U is outside H. I also replaced "Either way, deferral is never free" with the precise statement: deferral never removes the work's cost or its deadline. L2-04: this is a D-24 rule stated in P3c, not in P4, P7 or P9. It changes no FINAL or AM text and no number, so no script applies. The reviewer asks the lead to confirm C034's intent (Cross-Part notes). |
| R2-cc2-12 | somewhat | §21.15 OPEN-SAFE-1 (l. 525–529): *What binds (§0.8)*: the joint fit is a [DESIGN] calibration procedure inside FINAL D-33 GEN-01; the pass criterion stays FINAL's (±30% per Part F rate, ±0.05 on the median, two rounds), as §52.5 C-15 records; making the joint fit a pass condition needs `RE-OPEN D-33` and an amendment recorded under §0.8. Copy: §21.12 "Policy dependence" (l. 447–448): "This is the fitting procedure; the pass criterion is FINAL D-33 GEN-01's, unchanged." | "Spine wording still to be amended" had no route, and FINAL D-33 was never amended. The change states what binds without altering D-33, so it is not a RE-OPEN. **Changed:** the reviewer offered "an AM entry or ADR-LEAD record". Under §0.8 rule 2, ADRs amend only §D entries that FINAL does not supersede, and D-33 is superseded, so only an amendment of FINAL under §0.8 rule 1 can change it. I replaced "Until one lands, §52.5 C-15's wording describes the procedure" with "as §52.5 C-15 records". P7's C-15 row already describes the procedure, and P3c should not rule on P7's text. The ASSEMBLY_NOTES "After P3c landed" note ("Amend the D-25 wording") is pre-round-1 provenance (§0.8 rule 4), not a binding round-1 ruling. |
| R2-cc2-15 | agree | §21.15 OPEN-SAFE-4 (l. 534–535): "(resolved by §42.3)": pigtrap, girth and integrity at M1, Girth's profile at M2, no crate at M5. | Checked P5 §42.3: `fpline-pigtrap` M1, `fpline-girth` "M1, profile M2", `fpline-integrity` M1 and "M5 is empty". The item stays listed and is not deleted. The §54 row is P7's (Cross-Part notes). |
| Extra (cc2-18 / R2-cc1-09 defect class) | agree | §21.11 (l. 387): "(D-31; §44.3, identical …" closed as "(D-31; §44.3), identical …". §21.11 (l. 389) "lead decision 7" → ADR-LEAD-07. §23.11 (l. 1431) "lead decision 5" → ADR-LEAD-05. | Found by a paren-balance scan of the whole Part and by R2-cc1-09, which lists these lines (plan l. 6872 and 7900) in cc2's range. §0.8: "The plan cites them by id, never as 'lead decision n'." These are mechanical fixes, and no meaning changes. |

## Registry requests

- **Obligation ids** (R2-cc2-04; L2-06 lists OB ids as registry items). These are domain rows in
  `registries/obligations.toml` under §39.7's row schema, owned by §23.9, using the ids the reviewer proposed:
  - `OB-NRC-48H`: reserved at confirmed discovery; resolved by the 48-hour revision or confirmation, to the extent
    practicable (191.5(c), 195.52(d)).
  - `OB-INCIDENT-RPT`: reserved at detection (gas) or discovery (liquids); resolved by F 7100.2 or F 7000-1 within
    30 days (191.15(a), 195.54(a)).
  - `OB-INCIDENT-SUPP`: reserved on receipt of new or changed information; resolved by a supplement as soon as
    practicable (gas, 191.15(d)) or within 30 days (liquids, 195.54(b)).
  - `OB-SRC-5WD`: reserved at the first determination; resolved within 5 working days, and not later than 10 working
    days after discovery (191.25(a), 195.56(a)).
  - `OB-SRC-MAOP-5CD`: reserved at a 191.23(a)(10) exceedance on gas transmission; resolved within 5 calendar days
    (191.25(b)).

  `OB-NRC-1H` already exists in §23.9 and is not new.
- **No new refusal code, verb, gate or OPEN id.**

## Cross-Part notes

- **P7 (sync pass; L2-06, not edited here):**
  - §54.4 OPEN-SAFE-4 row → "Resolved (§42.3 re-timed the crates to M1)".
  - §52.3 GATE-HOOP-GEN-01 cites "(D-25)" for the generator. It should cite D-33 GEN-01 (cc2 note).
  - §52.5 C-15 should keep describing the joint fit as procedure. OPEN-SAFE-1's "what binds" now relies on it.
  - §52.3 KILL-HOOP-1: the widened CI trigger lives only in §22.10. If the register row ever states triggers, copy
    §22.10's list.
- **P8 (beads; L2-06, not edited here):**
  - Bead homes for OPEN-DLV-12, as cc2 proposed: KA-HOOP-06 → BD-167, KA-CON-02 → BD-168, KA-BLOW-02 → BD-166 and
    GATE-BLOW-02 → BD-165. Their owning sections now place all four at M1.
  - The new OB rows need a home in BD-168 (the reportability automaton) or the bead that writes
    `registries/obligations.toml`.
- **P3b:**
  - R2-cc2-04's §20.2 hunk (`OB-UNGS-BRA`) is P3b's. P3c §22 holds no 192.12 rows today (grep confirmed). If P3b
    adopts "they join §22.10's floor as add-only actions when Cushion ships (M4)", a later round should add those
    rows to §22.10 and INV-SAFE-05.
  - R2-cc2-09's "storage safety at §22" pointer has the same cause.
- **P3d** (same integrator): R2-cc2-02's §27.8 now cites KILL-HOOP-1's widened scope, and §28.2 now lists the
  §23.9 clocks as filings.
- **Lead:** please confirm R2-cc2-11. The pre-harmonization text tied the reassessment-cycle K to "where the task
  scores it". If MOR C034 meant every scored integrity task, revert §22.9 l. 819–823 and amend §22.13 to match.
  Either way, FINAL D-24 must govern.

## Lines before → after

1,650 → 1,666 (+16, +1.0%; limit +8% = 1,782). Lint: `python3 planning/tools/plan_lint.py
planning/draft/P3c_integrity_risk_controlroom_emissions.md` → 0 errors, 74 warnings (73 XREF-NOT-IN-SET, which
single-file linting expects, plus 1 NUM-UNLABELLED summary).
