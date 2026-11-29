# Round 8 integration dispositions

One class-R ruling applied (`BDF8-15` under `L8-01`). `L6-02` through `L6-06` remain in force: statistics stay
frozen, owner decisions stay owner-gated, M0–M2 changes are additive only with every firewall intact, registry
entries are reused, and `.beads/` remains the live task graph. `L8-02` (correction to `L7-05`: adding formal
rows `625 AdvisoryTrialProtocolUnregistered` and `711 DecidableUndueDiscrimination` and renaming `704` to
`NegotiatedFormulaUnauthorized` in `REGISTRIES.md` §1.3) was already applied by the lead; this pass did not edit
`REGISTRIES.md`. Under `L8-03`, the [PR4 handoff](R8-bead-actions.md) has **17** action rows across `B01`–`B10`
(`34` distinct beads: all `4` `BDF8-15` beads, all `29` beads in the five R8 class-M quoter audit entries, and
`1` `L8-02` bead).

| Finding | Rulings | Disposition by section | Registry allocation | LEAD-R9 |
|---|---|---|---|---|
| BDF8-15 | L8-01, L8-03, L6-04, L6-05, L6-06 | P3b §19.9 adds the owning scoped check-3 rule to `GATE-TRF-06`: at M1 and M2 (`BD-165`, `BD-189`), checks 1 and 2 are the stage pass rule over the declared scope; check 3 applies only to generated rows that already exist for that scope, otherwise the stage records a typed pre-render disposition and claims no render parity, while full render zero-drift stays M4's (`BD-258`, `BD-373`). P3b §19.6.1 points M1 and M2 to §19.9's scoped check-3 rule without moving any render deliverable out of M4. P7 §52.3 adds the same rule to the `GATE-TRF-06` gate row and points `GATE-TRF-06/M1/synthetic` (`BD-165`) and `GATE-TRF-06/M2/regco` (`BD-189`) to §19.9's scoped check-3 / typed pre-render disposition while leaving `GATE-TRF-06/M4/full-lineage` unchanged. P8 §§55.4, 55.5 and 55.12 point `BD-165`, `BD-189` and C-21's M4 row (`BD-258`, `BD-373`) to §19.9's rule while preserving WP-31's exclusion from every `GATE-DLV` closure and leaving §57's import tables untouched. | — (reuses `GATE-TRF-06/M1/synthetic`, `GATE-TRF-06/M2/regco` and reserved `GATE-TRF-06/M4/full-lineage`; no new refusal code, verb, FMT or OPEN id) | — |

## Verification

- [FACT] Edited Parts are confined to `P3b_commercial_scheduling_tariff.md` (§§19.6.1, 19.9),
  `P7_verification_gates_risks_opens.md` (§52.3), and `P8_delivery_milestones_beads.md` (§§55.4, 55.5, 55.12).
- [FACT] All protected files kept their starting SHA-256 digests unchanged:
  `planning/PLAN_SPINE.md` (`8f63b7a1e7c7be265246bd18437b6f230d5b11a1d1196ec373aa1b7bc00875d0`),
  `planning/PLAN_SPINE_D_B7.md` (`ff78a3a6f7aa7d3ab1a4c16ae6231608579f4c21c442c59b52ae039796e5be5e`),
  `planning/PLAN_SPINE_D_B7_FINAL.md` (`93d931a91d0a04340e19a820526ea7647df8c5b0ad6e54433a15c71c15e7f672`),
  `planning/PLAN_SPINE_D_R1_STATS.md` (`0bb1c0751190e703d4ff528908083ca0e7d88b4b7f9be9d7de7dd54984338b3d`),
  `planning/PLAN_SPINE_D_R2_STATS.md` (`61df6e3acea054d6edbf6e40e09ad709a0e8ec97b9d4c601185490b26e6e6b91`),
  `planning/PLAN_SPINE_D_R5_EXT.md` (`9f10833e5973498859d9f013a9671b86a0dd2ccd4f1e3b7419a460273ededddf`),
  `planning/draft/REGISTRIES.md` (`86c7a0477d703fde94ab5cf130692f5b77d2860a65a339619a4b374d53cbf091`),
  `planning/draft/P9_appendices.md` including Appendix H (`19d5fed118fbb77120945635e58a7b23b1bf53bb8ae5181a2ff34a7b6cefe447`),
  and `.beads/issues.jsonl` (357 issues; no `br` mutations executed).
- [FACT] Full read-only scan of `.beads/issues.jsonl` (357 issues, SHA-256
  `86e281c369b2418283910d25afbc4e101bf56182f37cff604e3a41481eaa7be7`):
  - **BDF8-15 (`GATE-TRF-06` check 3):** `BD-165`, `BD-189`, `BD-258` and `BD-373` are the only beads quoting
    `GATE-TRF-06` check 3 (`0` additional beads found).
  - **L8-02 (`266` canonical refusal codes / `704 BasisLinkedNegotiated`):** `BD-009` (`fpl-bd-009-w8h`, B01) is
    the sole bead citing `266` canonical codes / formal rows (`BD-036` has only the remap target `252→266`);
    **0** beads name `704 BasisLinkedNegotiated` (all 11 beads naming refusal 704 already use
    `NegotiatedFormulaUnauthorized`, and `BD-018`/`BD-036` already target 268 live codes including `625` and `711`).
- [FACT] `python3 planning/tools/plan_lint.py planning/draft/P*.md --quiet` exited 0 across all 13 Parts with
  `0` errors, the `22`-warning baseline (`FPIPE: 9`, per-file `NUM-UNLABELLED` summaries: `13`), and
  `canonical_codes: 268`.
