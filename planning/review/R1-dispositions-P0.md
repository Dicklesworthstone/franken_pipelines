# Round 1 dispositions: Part 0 (document control)

Integrator: round-1 P0+P1 integrator. Bundle: `planning/review/R1_bundle_P0.md`, plus the §0.8 hunk of R1-cc2-02,
which names §0.7 and §0.8. That item was routed to P1, and the same integrator owns both Parts. Lead decisions:
`planning/review/R1_LEAD_DECISIONS.md`. Line numbers are those of `planning/draft/P0_document_control.md` after
integration.

| Item | Verdict | What changed (§, lines) | Reason |
|---|---|---|---|
| R1-cc2-01 WorkflowCards | agree (lead) | §0.3 prefix table: new row for `WF-` (§5.3, `registries/workflows.toml`) and `Q-` (§3, `registries/questions.toml`), line 87 | The lead accepted the item and asked P0 to add its row. `Q-` was also missing from §0.3, although §3 defines QuestionCards. |
| R1-cc2-02 Binding sources and ADR-LEAD-01..07 (§0.8 side) | agree (lead) | New §0.8 "Binding sources and precedence", lines 268–300. §0.4 reader table: the reviewer row now lists §0.8, line 178 | Accepted as written. Before applying it I checked the facts. `shasum -a 256 planning/PLAN_SPINE_D_B7_FINAL.md` gives `93d931a9…f672`, and the file ends "END OF D_B7 v8". The supersession list matches FINAL's index. ADR-LEAD-01..07 match the seven ASSEMBLY_NOTES rulings: ADR-LEAD-02 takes P5's harmonized amendment (`fpline-harvest::calib`), and BD-008 creates `docs/adr/`. One addition: the FACT label carries its check date ("recomputed 2026-11-28"). I did not edit the Contents hunk by hand, because `assemble_plan.py` generates the table of contents from the headings. |
| R1-cc2-06 Registry-backed tables | agree (lead) | §0.7 rule 7: four lines added on generated blocks, `plan_render.py` and the hand-edit lint, lines 261–264 | Accepted. The rule turns §52.5 C-32 into something a tool enforces, and C-32 was never carried out. The other sides are not in P0: §13.19 (P3a) and §52.3 and §52.5 (P7). |
| R1-cc2-09 Stale harmonization notes | agree (lead) | None in P0 | The item has no P0 side. Its one P0 match is a table-separator line (`\|---\|`). The P0 text the stale OPEN-THESIS-3 note points at (§0.4 items 2 and 9) is handled by R1-cc2-15. The P1 tombstone is in R1-dispositions-P1. |
| R1-cc2-15 §0.4 points to owners | somewhat (lead) | §0.4 item 2: the flag list becomes a pointer to §6.5 (14 lines → 3), lines 122–124. §0.4 item 9: the three gates and five slots become one paragraph (16 lines → 6), lines 148–153 | Applied with one factual correction. The reviewer's text says "SYS-HYD-1 (a manufactured network plus GasLib)", and so did the old text. That contradicts the binding lead note in ASSEMBLY_NOTES ("GasLib (this supersedes the earlier lead note on OPEN-HYD-6)"), FINAL D-14, P1 Finding 4, P3a and P6: GasLib enters only on owner-approved terms. Item 9 now says "a manufactured network; GasLib cases only on owner-approved terms, `OPEN-HYD-6`". It also marks Viking "provisional", as D-14 does. |
| R1-cod1-01 Frankensim lifts | somewhat (lead) | None in P0 | The lead applies only the closure-inspection part, in P5 §43.4, with the conditional M0 alternative in P7 OPEN-001. The P0 match is a table separator. §0.2 and §0.4 make no M0 lift claim to amend. |
| R1-cod2-07 Allocation closure | agree | None in P0 | This is a routing artefact: the P0 match is a blank or separator `-` line. I did not judge the substance here. P3a (§14.6) and P3b (§17.3.4) own it. |

## Registry requests

- **Prefixes.** `WF-` (company workflow card) and `Q-` (reader question card) join the §0.3 table. PLAN_SPINE S3
  lists neither, so the lead may want S3 to gain them.
- **Section.** §0.8 "Binding sources and precedence" is new. PLAN_SPINE S4 lists only 0.1–0.7, so `plan_lint` run on a
  single Part other than P0 reports `XREF-BROKEN` for every "§0.8" (see the cross-Part notes). Please add "0.8 Binding
  sources and precedence" to S4.
- **ADR ids.** ADR-LEAD-01 to ADR-LEAD-07, recorded at M0 by BD-008. They use the existing `ADR-` prefix and need no
  number allocation.

## Cross-Part notes

- **§0.8 references from other Parts.** R1-cc2-02 has every other Part cite §0.8: P1, P2, P3a, P5, P7, P8 and P9.
  Until PLAN_SPINE S4 lists 0.8, a single-file lint of any of those Parts fails on "§0.8". P1 writes "Part 0
  section 0.8" without the section sign to stay at 0 errors. Once S4 is updated, every site can go back to "§0.8".
- **§0.8 item 4 demotes ASSEMBLY_NOTES to provenance.** ASSEMBLY_NOTES holds binding lead rulings beyond the seven that
  become ADR-LEAD-01..07:
  - the GasLib and `OPEN-HYD-6` default;
  - GATE-EOS-NIST's absolute 10⁻⁸ tolerance near zero, alongside the relative ≤ 1×10⁻⁸;
  - the P5 §42 crate timing as canonical, with 31 crates at M0;
  - the D-19 workloads;
  - the `fpline-fa-bridge` → `fpline-books` edge from M2;
  - the wording lint as a module of `fpline-registry`.

  Before assembly, the lead should either record these as ADR-LEAD-08 onward or confirm that each owning Part carries
  it. Otherwise, after assembly they bind only through the Part text.
- **R1-cc2-15.** The P1 side (§1.9, §4.2, §4.3) is applied in P1. The corrected SYS-HYD-1 wording in §0.4 item 9
  agrees with P1 Finding 4, P3a and P6.
- **R1-cc2-01.** P5 (§44.3 verb and reader-surface rows, §44.7) and P7 (§52.3 GATE-WF-01 and GATE-ROBOT-02) add
  their rows. P1 §5.3 holds the canonical definition.
- **R1-cc2-06.** P3a (§13.19 GATE-HYD-T6) and P7 (§52.3 GATE-GYM-PARITY-01, §52.5 C-32).

## Lines before → after

`planning/draft/P0_document_control.md`: 282 → 300 (+18, +6.4%; the limit is +8%). Most of the growth is §0.8 (+34).
The §0.4 cuts recover 21 lines.

Lint: `python3 planning/tools/plan_lint.py planning/draft/P0_document_control.md` reports 0 errors and 104
warnings. All the warnings are XREF-NOT-IN-SET, NUM-UNLABELLED or FPIPE in a path, the same classes as before.
