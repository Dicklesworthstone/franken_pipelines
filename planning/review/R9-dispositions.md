# Round 9 integration dispositions

Twenty-one class-R rulings are applied: groups A–K under `L9-01`, with `L9-02` (OPEN-GYM-STAT-7) and `L9-03`
(ADR-LEAD-08). `L6-02` to `L6-06`, `L7-01` to `L7-05` and `L8-01` to `L8-07` remain in force. `L9-04`'s lead edits
(REGISTRIES rows 618 and 125, P8 §57.8 OPEN-DLV-1) were already in place. This pass did not edit `REGISTRIES.md`,
`PLAN_SPINE*.md`, P9 (Appendix H included) or any bead. Under `L9-05`, the [PR5 handoff](R9-bead-actions.md) has
**102** action rows across `B01`–`B10`, naming **95** distinct existing beads, plus one create row: the group-C M1
oracle bead in PR5's B05 block.

| Finding | Rulings | Disposition by section | Registry allocation | LEAD-R10 |
|---|---|---|---|---|
| BDF9-05 | L9-01 A, L6-04 | P5 §42.2 L-1 gains one [DESIGN] sentence. §42.3's "Depends on" column is the allow-list for each resolved graph, wildcard cells included. Each boundary contract's "no crate edge" and GATE-CORE-14's closure exclusion (P2 §6.11) are deny rows on the same graph (BD-003). | — | — |
| BDF9-06 | L9-01 A, L6-04 | P5 §38.11 gains a [DESIGN] sentence: GATE-UNITS-01's check denies by default and exempts only parameters on a registered exemption list with a reason, such as a dimensionless ratio (BD-007). P7 §52.3's GATE-UNITS-01 pass cell now reads "outside the registered exemption list (P5 §38.11)". | — | — |
| BDF9-13 | L9-01 A | P3c §22.10 defines `ws-collapse-v1` [DESIGN]: it works on the XML text content with entities decoded and markup removed, each Unicode White_Space run becomes one U+0020, the ends are trimmed, and nothing else is normalised (BD-066). P5 §39.8's Regulation-text row and P7 §52.3 GATE-REG-01 name it. | — (adopts BD-066's proposed name) | — |
| BDF9-07 | L9-01 B, L8-06 | P2 §7.6's parents line now describes the parents as "a registry relation that BD-036's validator checks (not a row column; L8-06)". P3d §25.10's 510 row preserves FA-REF-nnn in the refusal object's `evidence[]` (P5 §44.2), not in `cause`. | — | — |
| BDF9-30 | L9-01 B, L6-05 | P3b §19.9 KA-TRF-01 and P7 §52.3 KA-TRF-01: a missing agreement determinant refuses with 201 `NoClaimInDomain`; one from another agreement, scope or support refuses with 103 `SupportMismatch`. | — (reuses 201, 103) | — |
| BDF9-39 | L9-01 B, L6-05 | P5 §44.4's key-family register gains a `pkt` row: scope is the respondent or a `SYS-` slot, the subject is the `rsc_` screen, and tcoord is the filing period. A filer with no `SYS-` slot uses its §28 respondent scope. The key grammar is unchanged. | — (row for the existing `pkt` family) | — |
| BDF9-23 | L9-01 C, L6-02 | P3a §14.16 KA-MEAS-03, P7 §52.3 KA-MEAS-03 (pass cell) and P8 §55.4 (the BD-162, BD-122 row) limit the ±0.65 MMDth bound to NBPL and GTN 2021–2025 and Alliance 2022–2025. Alliance 2021, filed under the retained-LAUF element (§14.10), is a non-comparable case reported apart, with its pinned residual and cause. The bound is unchanged. | — | — |
| BDF9-38 | L9-01 C, L9-05 | P3a §14.10 gains a [DESIGN] paragraph: at M1, a WP-12 oracle bead independent of BD-121 and BD-131 freezes the case-by-case retained-versus-used census before the M1 replay. BD-131 classifies against it at `KA-MEAS-05/M1/retained-used`, class `pass` on classification, with exact typed unsupported dispositions. P7 §51.3 gains a pointer sentence. P7 §52.3 updates KA-MEAS-05's input and milestone cells and adds a stage-binding row before GATE-DEC-02/M1. P8 §55.4 updates the BD-131 row. No bead id is named, because PR5 creates the bead in B05. | Stage key `KA-MEAS-05/M1/retained-used` (P7 §52.3) | — |
| BDF9-19 | L9-01 D, L6-03, L6-05 | P7 §52.3 GATE-RB-01 ✖ and P8 §55.3: while M0 is open, the lead records the B5 T-0 diagnosis through `gate decision register --decision resume --cite <gtr_>… --reason <text>` (BD-310; P5 §44.3). BD-108 keeps only the final `continue` review after BD-107 and cites those records. §55.3 also routes the immediate stop through `gate decision register` (BD-310) in place of "(BD-108)". BD-108 now records nothing before BD-107 closes, and BD-310 already dispatches the stop. §55.3's Continue bullet says "records the `continue` decision". | — (reuses the verb) | — |
| BDF9-45 | L9-01 E, L6-04 | P4 §37.3, the question index (row 37) and the §29.8 crate table: the `TrackCard` schema lives in `fpline-gym-contract`, and `fpline-gym-shadow` fills track cards from M2. The shadow row drops "(including TRK-TUTOR-01)" because the M1 tutor card now uses the contract schema (BD-159). | — | — |
| BDF9-47 | L9-01 E, L6-04 | P2 §6.11: the resolved closure, `fpline-gym-world` included, excludes `fpline-authz` directly or transitively. Token-bearing staging holds only opaque `tok_` references and core's `EffectDigest`, and verification stays in `fpline-authz` behind the service [DESIGN]. P2 §6.13 and P7 §52.3 GATE-CORE-14 add the closure input and the pass condition "no closure reaches `fpline-authz`". P5 §42.2 L-1 carries it as a deny row. | — | — |
| BDF9-16 | L9-02, L6-02 | P7 §54.3 adds OPEN-GYM-STAT-7 under GATE-GYM-STATREV-01 with a record-only default. Each decile reports its support and BD-073's Wilson 95% interval as report-only, with no acceptance authority. The ±0.05 rule and the ≥ 100-link floor are unchanged, and an empty decile is unsupported. Pointers go in P7 §52.3 GATE-NET-XWALK-01, P3a §11.15 and P6 §48.3. | OPEN-GYM-STAT-7 (P7 §54.3) | — |
| BDF9-36 | L9-01 F | P4 §33.8 and §33.2's conduct row rename "refusal-fix efficacy" to "first-fix success", a reported count whose definition is unchanged. P2 §7.7 adds that refusal recovery is IW-10's governed metric and that first-fix success is a separate reported conduct count. P9 App. C rows 515 and 540 stay as history. | — | **Scope.** P1 §5.1's TARGET still reads "Refusal-fix efficacy is ≥ 0.8 on the 20 most frequent codes" (P1:768). That 0.8 target is §7.7's refusal recovery, but the old name now points to §33.8's count. Group F names no P1 change, so P1 was not edited. One-line fix: "Refusal recovery (P2 §7.7) is ≥ 0.8 …". |
| BDF9-42 | L9-03, L6-04 | P0 §0.8 records ADR-LEAD-08 at M0 with ADR-LEAD-01 to -07 (BD-008); the lead sentence now reads "ADR-LEAD-01 to ADR-LEAD-08". P5 §39.8 Anchors states the lane-scoped served form: CELL-QUAR and CELL-AUD carry an opaque per-lane commitment, storage, sequence numbering and INV-SUB-32 are unchanged, and the N/N−1 rule applies (§39.12). P5 §39.12's FMT-ANCHOR-1 row adds "served lane-scoped (ADR-LEAD-08)". P5 §39.8's anchor-diff row and P7 §52.3 GATE-DIFF-02 add the two-lane fixture. P8 §57.3 gains a note: BD-008 also records ADR-LEAD-08, citing L9-03 in place of ASSEMBLY_NOTES. The import row is unchanged (L6-06). | ADR-LEAD-08 (P0 §0.8) | — |
| BDF9-53 | L9-01 H | P8 §55.4 gains an explicit M1 membership table: BD-160 KA-SUB-13 `pass`; BD-113 KILL-MCP `kill`; BD-328 GATE-GYM-RESUME-01 `record`; BD-173 GATE-CBR-01 M1 gym-company stage `record`; BD-183 GATE-QST-02 M1 coverage report `record`; BD-132 GATE-OSN-REGIME M1 collection `record`; and the GATE-CORE-13 M1 toy stage, `record`, with its producer named in the tracker (BD-193 is M2). GATE-CAP-01's M1 pilot (BD-141) is outside M1 acceptance (§55.7). | — | — |
| BDF9-57 | L9-01 I, L6-04 | P5 §42.3's `fpline-assay` row now reads "Assay (gas objects and law resolution, WP-22; liquids, WP-25)". P8 §56.3's WP-22 row now reads "Assay; `fpline-eos`, `-assay` (gas objects and law resolution, M3)", and P8 §55.6's crate sentence matches. | — | **Locator only.** The register puts the WP-22 cell in §56.4. It is in P8 §56.3 ("Package detail"), and the edit went there. |
| BDF9-68 | L9-01 I | P3a §13.3's `QualityParcel` note now reads "The gas-quality parcel. One parcel scheme per lane: liquids use the neutral `BatchParcel` below (P5 §42.3; B1 §8 D-7)". In P3a §13.10, `fpline-liquids` carries the `MixingCard`. No crate edge is added. | — | — |
| BDF9-61 | L9-01 J | P7 §52.3's GATE-CAP-01 ✖ takes §55.7's wording: it kills the 549B-only ladder, a ladder claim then needs the parent's contract-life disclosure, and archived indexes enter only through `GATE-CAP-01/M4/archive`. The thresholds are unchanged. | — | — |
| BDF9-81 | L9-01 J, L6-02, L6-05 | P7 §52.3 KA-STOR-03: the pass cell names FPLINE-REF-131 with a certificate naming the S1 deliverability bound. The milestone cell reads "M4 (BD-222), class `pass` for its mandatory synthetic scope (§51.10)", and the ✖ is scoped to the M6 S2 and R2 stage. P3b §20.5's aggregate case gains "(FPLINE-REF-131, with a certificate naming the S1 deliverability bound)". | — (reuses 131) | — |
| BDF9-70 | L9-01 K | P4 §30.10 and P7 §52.3 GATE-GYM-THRU-01 now say "its frozen target". Each tier's sim-days-per-run-hour target is frozen in the stage scope before the first measurement, derived from the campaign design and §30.5's preregistered core-hour cap. | — | — |
| BDF9-82 | L9-01 K, L7-03 | P7 §52.3 GATE-GYM-RESPONSE-01: the M4 stage comes from a BD-246 child fixed at M4 decomposition. It is read together with GATE-CMP-RESP-01 (BD-242, M4 acceptance) before any `TRK-SCHED-01` fuel-response claim, and BD-221 reads it only as that claim's precondition, with no edge. P8 §55.12 X-02's milestones add the M4 stage. | — | — |

## Other LEAD-R10 notes

- [FACT] **BDF9-67's Part B note names the wrong bead.** `R9-from-beads.md` row BDF9-67 says BD-223 lists "BD-217
  (Alliance leg, M4)". The text is in BD-215's gate table: "GATE-HYD-CAL (R) \| M3 onward, per system \| BD-211
  (Viking leg); BD-217 (Alliance leg, M4)". BD-223 has no "Alliance leg" text. The bead-action row targets BD-215,
  with a companion row for BD-217's status note.
- [FACT] **L9-06 labels two findings class M.** It calls BDF9-59 and BDF9-67 "class-M fixes". The register classes
  both N, with no draft change. Their bead sides are in `R9-bead-actions.md` B09, as L9-06 directs.
- [FACT] **BD-122 already pins Alliance 2021.** Group C's consequence "BD-122 pins the exception" is already met: the
  bead pins the case with the retained-LAUF tagging (12.14 MMDth) and the expected −0.73 MMDth. Only its purpose
  sentence still quotes the unscoped FACT. The bead-action row says so.

## Verification

- [FACT] **Edited Parts.**
  - P0 §0.8.
  - P2 §§6.11, 6.13, 7.6, 7.7.
  - P3a §§11.15, 13.3, 13.10, 14.10, 14.16.
  - P3b §§19.9, 20.5.
  - P3c §22.10.
  - P3d §25.10.
  - P4: the question index, §§29.8, 30.10, 33.2, 33.8, 37.3.
  - P5 §§38.11, 39.8, 39.12, 42.2, 42.3, 44.4.
  - P6 §48.3.
  - P7 §§51.3, 52.3, 54.3.
  - P8 §§55.3, 55.4, 55.6, 55.12, 56.3, 57.3 (a note only; the §57 import rows are unchanged).
  - P1 and P9 are byte-identical to their pre-pass copies.
- [FACT] **Protected files.** All kept their starting SHA-256 digests:
  - `planning/PLAN_SPINE.md` (`8f63b7a1e7c7be265246bd18437b6f230d5b11a1d1196ec373aa1b7bc00875d0`);
  - `planning/PLAN_SPINE_D_B7.md` (`ff78a3a6f7aa7d3ab1a4c16ae6231608579f4c21c442c59b52ae039796e5be5e`);
  - `planning/PLAN_SPINE_D_B7_FINAL.md` (`93d931a91d0a04340e19a820526ea7647df8c5b0ad6e54433a15c71c15e7f672`);
  - `planning/PLAN_SPINE_D_R1_STATS.md` (`0bb1c0751190e703d4ff528908083ca0e7d88b4b7f9be9d7de7dd54984338b3d`);
  - `planning/PLAN_SPINE_D_R2_STATS.md` (`61df6e3acea054d6edbf6e40e09ad709a0e8ec97b9d4c601185490b26e6e6b91`);
  - `planning/PLAN_SPINE_D_R5_EXT.md` (`9f10833e5973498859d9f013a9671b86a0dd2ccd4f1e3b7419a460273ededddf`);
  - `planning/draft/REGISTRIES.md` (`c1aeb9ea320d547e1ae5ee37aea49a02644430302faa99bbb2fc9f8a562f7e22`);
  - `planning/draft/P9_appendices.md`, Appendix H included (`fd4c381fa0994fe4cd579fb2a9b43f40eba90eb42baaf2cc65d61051ff396a2d`).
- [FACT] **Bead export.** A full read-only scan of `.beads/issues.jsonl` (358 issues, SHA-256
  `7476d560b0174bd7d76fbf768f490c0f16a1d2deed1850bf6d2e0dc26e0c8f19`, unchanged during the pass; no `br` command
  run):
  - **ADR range.** "ADR-LEAD-01 to ADR-LEAD-07" appears in BD-003 to BD-012. BD-008 also says "seven" seven times
    and "lead decisions 1–7". BD-018 has "ADR-LEAD-01…07", BD-102 "ADR-LEAD-03..07" and BD-243 "ADR-LEAD-01..07 and
    later". No bead names ADR-LEAD-08.
  - **Group H.** The six named M1 producers (BD-160, BD-113, BD-328, BD-173, BD-183, BD-132) and BD-141 sit in
    BD-184's closure. BD-193, GATE-CORE-13's named producer, is M2 and outside it. The only M1 bead that names
    GATE-CORE-13 is BD-184, the gate check, in the paragraph group H replaces. No M1 producer names it, so the bead
    actions offer BD-176 or a B07 child for PR5 to decide.
  - **New oracle bead.** Its proposed edges (BD-041, BD-042, BD-052, BD-314) reach neither BD-121 nor BD-131, so
    the edges are acyclic.
  - **Group I.** BD-205's upstream set does not contain BD-362, so BD-362 → BD-205 is acyclic.
- [FACT] **Lint.** `python3 planning/tools/plan_lint.py planning/draft/P*.md --quiet` exited 0 across all 13
  Parts: `0` errors, the `22`-warning baseline (`FPIPE: 9`, plus the 13 per-file `NUM-UNLABELLED` summaries) and
  `canonical_codes: 272`.
