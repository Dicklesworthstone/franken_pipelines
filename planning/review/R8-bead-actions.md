# Round 8 bead actions for PR4

[DESIGN; L8-03] The rows queue tracker work for polishing round PR4. Batch membership follows
`planning/beads/batches/Bnn.md` and `br` ids follow `external_ref` in `.beads/issues.jsonl` (read-only snapshot:
357 issues, SHA-256 `86e281c369b2418283910d25afbc4e101bf56182f37cff604e3a41481eaa7be7`; no beads were edited in
this pass). Rows marked **check/retain** name beads from the R8 class-M quoter audit or `BDF8-15` that already
carry the controlling wording: verify them without churning correct text.

**Full-corpus script audit notes [FACT]:**

- **BDF8-15 (`L8-01`):** Across all 357 beads, only `BD-165` (`B07`), `BD-189` (`B08`), `BD-258` (`B10`), and
  `BD-373` (`B10`) quote `GATE-TRF-06` check 3 (`0` additional beads). `BD-184` (`B07`) and `BD-204` (`B08`)
  reference the owning stage rules without quoting check 3.
- **R8 class-M quoter audit (`R8-from-beads.md`):** All **29** named beads across `BDF8-04`, `BDF8-09`,
  `BDF8-10`, `BDF8-11`, and `BDF8-14` are listed below (`13` body/title refreshes and `16` check/retain rows).
- **L8-02 (`266` canonical refusal codes / `704 BasisLinkedNegotiated`):** Across all 357 beads, **1** bead cites
  `266` canonical codes / formal rows (`BD-009` in `B01`; `BD-036` mentions `266` only as remap code `252→266`),
  and **0** beads name `704 BasisLinkedNegotiated` (every bead naming 704 already uses
  `NegotiatedFormulaUnauthorized`, and `BD-018`/`BD-036` already target all 268 live codes including `625` and
  `711`).

## B01

| Finding | Plan and br ids | PR4 action |
|---|---|---|
| L8-02 (BDF8-01) | BD-009 (`fpl-bd-009-w8h`) | **Body and notes change.** Refresh the live bootstrap lint observation from `"still reports 266 formal rows"` / `"remain 266 formal rows"` to `268` canonical codes after the lead's `REGISTRIES.md` §1.3 mirror (`625 AdvisoryTrialProtocolUnregistered` exit 7, `711 DecidableUndueDiscrimination` exit 3, and `704 NegotiatedFormulaUnauthorized`; `0` errors and the `22`-warning baseline) and update the pinned `REGISTRIES.md` digest expectation. Retain the dated PR1/PR3 266-row observations as historical receipts and keep `bootstrap_provenance_only` as a negative regression fixture. |
| BDF8-04 | BD-003 (`fpl-bd-003-sws`), BD-001 (`fpl-bd-001-gvy`), BD-002 (`fpl-bd-002-2v7`), BD-007 (`fpl-bd-007-t7t`), BD-008 (`fpl-bd-008-2wz`) | **Check/retain (no churn).** `BD-003` already enforces §42.4 and §57.7 rule 4 (`BUDGET-AMEND` ADR at 100%, CI block at 1.15× of the governing budget, never waiving the ceiling). `BD-001`, `BD-002`, `BD-007` and `BD-008` quote `BD-003`'s title `"block at 1.15×"`, which stays correct. |
| BDF8-10 | BD-004 (`fpl-bd-004-1sv`), BD-005 (`fpl-bd-005-hpc`) | **Body change.** Refresh the copied `BD-170` title in both downstream lists from `"outside every acceptance closure"` to `"outside every M0–M2 acceptance closure"` (§§55.2, 55.4, 55.10, App. F.1, D-12, §57.6). |

## B02

| Finding | Plan and br ids | PR4 action |
|---|---|---|
| BDF8-11 | BD-041 (`fpl-bd-041-4ep`), BD-042 (`fpl-bd-042-c2s`), BD-039 (`fpl-bd-039-lrq`), BD-040 (`fpl-bd-040-k1z`), BD-043 (`fpl-bd-043-odk`) | **Check/retain (no churn).** `BD-041` and `BD-042` already state `fpline gate run` is lab lane only and refused in Live-advisory mode, and `BD-039`, `BD-040` and `BD-043` state `"lab lane"`, matching §44.3 (`G, S; L→305`) and §51.11. |

## B03

| Finding | Plan and br ids | PR4 action |
|---|---|---|
| BDF8-09 | BD-061 (`fpl-bd-061-5qs`), BD-078 (`fpl-bd-078-6j2`) | **Body change.** `BD-061` owns `NoticeBasis` and stores the signed adjustment (`−0.0055`) under the field name `offset`; label that field as the signed adjustment `a` so `offset` keeps §19.8.5 and App. E.11's subtracted-term sign (`offset = −a`, RM26-6 `a = −0.0055` → `offset = 0.0055`). Align `BD-078`'s prose reference (`"adjustment_y is the signed NoticeBasis.offset"`) with `BD-061`'s signed adjustment label while keeping `BD-078`'s `offset = −adjustment_y` formula and double-negation test. |

## B04

| Finding | Plan and br ids | PR4 action |
|---|---|---|
| BDF8-09 | BD-105 (`fpl-bd-105-8xw`) | **Body change.** Add §19.8.5 and App. E.11's sign rule (`offset = −a`, RM26-6 `a = −0.0055` → `offset = 0.0055`) alongside the copied `I = PPI-FG_{y−1} / PPI-FG_{y−2} − offset` multiplier formula. |
| BDF8-11 | BD-236 (`fpl-bd-236-e76h`), BD-097 (`fpl-bd-097-en2`) | **Body change on `BD-236`; check/retain on `BD-097`.** Split `BD-236`'s combined `"Read-class fpline gate check/compute-class fpline gate run GATE-RB-01 --cut <anc_> --commit <sha> (§44.3; modes GSL)"` statement so `gate check` keeps `GSL` while compute-class `gate run` is lab lane only (`G, S; L→305 WorldMismatch`, §44.3 and §51.11). Retain `BD-097`, which already refuses `gate run` in Live-advisory with `305 WorldMismatch` and keeps `--from-record` lab-only. |

## B05

| Finding | Plan and br ids | PR4 action |
|---|---|---|
| BDF8-14 | BD-133 (`fpl-bd-133-zcd`), BD-317 (`fpl-bd-317-wsuc`) | **Check/retain (no churn).** Both already separate `NumericalStatus` (`Exact` or `MonteCarlo{se, gap}`) from `VoiStatus` (`Positive`, `Negative`, or `Indeterminate{se}`) per §26.5 and the refreshed Appendix A glossary. |

## B06

None — no `BDF8-15`, R8 class-M quoter audit, or `L8-02` (`266` / `704 BasisLinkedNegotiated`) hits in B06.

## B07

| Finding | Plan and br ids | PR4 action |
|---|---|---|
| BDF8-10 | BD-170 (`fpl-bd-170-gbt`) | **Title and body change.** Refresh the title (`"bounded, and outside every acceptance closure"`) and body (`"it sits in no acceptance closure"`, `"The §57.6 check must show BD-170 outside every acceptance closure"`) to `"outside every M0–M2 acceptance closure"` / `"in no M0–M2 acceptance closure"`, and note that the spike's recorded result (pass or fail) informs `BD-205` and the M3 design freeze (§§55.2, 55.4, 55.10, App. F.1, D-12, D-28). Preserve the §57.6 M0–M2 firewall check and the `BD-205 → BD-170` edge. |
| BDF8-15 (L8-01) | BD-165 (`fpl-bd-165-21kj`) | **Body change.** Promote the `[DESIGN, proposed at enrichment]` check-3 default (`"record it as not applicable before renders exist"`) to the ruled `L8-01` contract for `GATE-TRF-06/M1/synthetic` (§19.9, §52.3, §55.4): checks 1 and 2 are the stage pass rule over the declared M1 synthetic scope; check 3 applies only to generated rows that already exist for that scope, otherwise the stage records a typed pre-render disposition and claims no render parity. Keep full zero-drift render generation at M4 (`BD-258`, `BD-373`) with zero M0–M2 deliverable or firewall change (`L6-04`). |

## B08

| Finding | Plan and br ids | PR4 action |
|---|---|---|
| BDF8-09 | BD-192 (`fpl-bd-192-bafa`), BD-471 (`fpl-bd-471-q73n`) | **Body change.** Add §19.8.5 and App. E.11's sign rule (`offset = −a`, RM26-6 `a = −0.0055` → `offset = 0.0055`) alongside the copied `I = PPI-FG_{y−1} / PPI-FG_{y−2} − offset` / `offset_y` multiplier formula in both beads. |
| BDF8-15 (L8-01) | BD-189 (`fpl-bd-189-y1xq`) | **Body change.** Replace the unconditional zero-drift check-3 bullet in item 7 (`"the glossary and Appendix J rows match the registry with zero drift"`) with the ruled `L8-01` scoped check-3 contract for `GATE-TRF-06/M2/regco` (§19.9, §52.3, §55.5): checks 1 and 2 are the stage pass rule over the declared RegCo 7xx scope; check 3 applies only to generated rows that already exist for that scope, otherwise the stage records a typed pre-render disposition and claims no render parity. Keep the separate M2 receipt, consumed-only `BD-165` citation, carried-forward ancestry, and zero M2-to-M4/WP-31 dependency (`L6-04`). |

## B09

| Finding | Plan and br ids | PR4 action |
|---|---|---|
| BDF8-10 | BD-205 (`fpl-bd-205-auk8`) | **Body change.** Refresh `"which sits outside every acceptance closure"`, `"already outside every closure"`, and `"(BD-170 ran the M1 spike stage, outside every closure)"` to `"no M0–M2 acceptance closure"` / `"outside every M0–M2 closure"`, preserving the `BD-205 → BD-170` edge and `BD-205`'s independent M3 admission proof (§§55.2, 55.4, 55.10, App. F.1, §57.6). |
| BDF8-11 | BD-210 (`fpl-bd-210-79bq`) | **Check/retain (no churn).** Already places `fpline gate run` in the lab lane matching §44.3 (`G, S; L→305`) and §51.11. |

## B10

| Finding | Plan and br ids | PR4 action |
|---|---|---|
| BDF8-04 | BD-244 (`fpl-bd-244-xu8x`), BD-245 (`fpl-bd-245-0b8p`), BD-251 (`fpl-bd-251-lei8`), BD-257 (`fpl-bd-257-c8b1`) | **Body change.** Replace the stale rule-4 wording (`"blocks at 1.15× until a BUDGET-AMEND bead is approved"` / `"without a BUDGET-AMEND bead"` / `"until a BUDGET-AMEND"`) with §42.4 and §57.7 rule 4: a `BUDGET-AMEND` ADR raises the budget or splits the crate at 100%, CI blocks at 1.15× of the governing budget, and an approved amendment changes the budget the ceiling is measured against rather than waiving the ceiling. |
| BDF8-14 | BD-263 (`fpl-bd-263-sgx6`) | **Check/retain (no churn).** Already uses §26.5's split between `NumericalStatus` (`Exact` or `MonteCarlo{se, gap}`) and `VoiStatus`. |
| BDF8-15 (L8-01) | BD-258 (`fpl-bd-258-yujq`), BD-373 (`fpl-bd-373-dwi6`) | **Check/retain (no churn).** Unchanged under `L8-01`: keep full M4 check-3 zero-drift render generation (`BD-258`), independent verification (`BD-373`), failure withholding of renders and refusal-backed assurances, and WP-31 exclusion outside every `GATE-DLV` closure while validating `BD-165` and `BD-189`'s earlier stage receipts (and their typed pre-render dispositions) for their declared scopes. |
