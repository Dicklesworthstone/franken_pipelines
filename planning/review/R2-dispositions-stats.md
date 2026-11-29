# Round 2 statistics dispositions

The source verdicts are from `R2-stats-reaudit.md` (A) and `R2-stats-reaudit-b.md` (B). The applied entries and their reproduced outputs are in `planning/PLAN_SPINE_D_R2_STATS.md`.

| Item | Re-audit verdict | Decision | AM | Landed or reason | Evidence under `planning/review/` |
|---|---|---|---|---|---|
| R2-cod3-stats-01 | CONFIRMED-DEFECT/REVISE-FIX | APPLY REVISED | AM-15 | P4 §§35.5–35.6; P7 §52.3 GATE-GYM-SEAL-01 | [r2_01_seal_bounds.py](R2-reaudit-sims/r2_01_seal_bounds.py), [probe_revisions.py](R2-stats-integration-sims/probe_revisions.py) |
| R2-cod3-stats-02 | CONFIRMED-DEFECT/REVISE-FIX | LEAD-R3 | — | §33.4, §33.6 and GATE-GYM-TV-01 tail rule unchanged; revised reverse test mixes incompatible extrema | [r2_02_tail_hurdle_exploit.py](R2-reaudit-sims/r2_02_tail_hurdle_exploit.py), [probe_revisions.py](R2-stats-integration-sims/probe_revisions.py) |
| R2-cod3-stats-03 | CONFIRMED-DEFECT/REVISE-FIX | APPLY REVISED | AM-16 | P4 §§34.2–34.3; P7 §52.3 GATE-GYM-NULL-01 | [r2_03_switching_null_contract.py](R2-reaudit-sims/r2_03_switching_null_contract.py), [probe_revisions.py](R2-stats-integration-sims/probe_revisions.py) |
| R2-cod3-stats-04 | CONFIRMED | APPLY | AM-17 | P9 K.6, including twelve recomputed rows and the Panel W explanation | [04_rebase_intervals.py](R2-cod3-sims/04_rebase_intervals.py), [k6_gym_campaign.py](R2-stats-integration-sims/k6_gym_campaign.py) |
| R2-cod3-stats-05 | CONFIRMED-DEFECT/REVISE-FIX | APPLY REVISED | AM-18 | P4 §§30.2, 33.6 rule 1, 33.10; P5 §43.6; P9 E.12 pointer | [05_invalid_pairs.py](R2-cod3-sims/05_invalid_pairs.py), [b_cod2_09_asymmetric_invalid.py](R2-reaudit-sims/b_cod2_09_asymmetric_invalid.py), [probe_revisions.py](R2-stats-integration-sims/probe_revisions.py) |
| R2-cod3-stats-06 | CONFIRMED-DEFECT/REVISE-FIX | APPLY REVISED | AM-19 | P4 §§32.5, 37.9; P7 §§52.3, 54.4 GATE-GYM-AUDIT-01 and OPEN-GYM-8 | [06_audit_availability.py](R2-cod3-sims/06_audit_availability.py), [probe_revisions.py](R2-stats-integration-sims/probe_revisions.py) |
| R2-cod3-stats-07 | CONFIRMED | APPLY | AM-20 | P4 §34.6; P7 §52.3 KILL-GYM-HACK; P1 BET-05 and P8 §§55.4, 57.5 pointers | [07_exploit_median.py](R2-cod3-sims/07_exploit_median.py), [r2_07_median_projection.py](R2-reaudit-sims/r2_07_median_projection.py) |
| R2-cod3-stats-08 | CONFIRMED-DEFECT/REVISE-FIX | APPLY REVISED | AM-21 | P4 §31.4; P7 §§52.3, 52.5 GEN-02 and C-16; P3c §22.15; P1 BET-12 and P8 §§55.7, 57.5 pointers | [r2_08_semiorder_nanmax.py](R2-reaudit-sims/r2_08_semiorder_nanmax.py), [probe_revisions.py](R2-stats-integration-sims/probe_revisions.py) |
| R2-cod3-stats-09 | CONFIRMED-DEFECT/REVISE-FIX | APPLY REVISED | AM-22 | P4 §§33.7, 36.5; P2 §10.4; P7 §52.3 GATE-GYM-VALIDITY-01; P9 E.13; P1 and P6 transfer pointers | [09_fallback_receipts.py](R2-cod3-sims/09_fallback_receipts.py), [b_cod2_08_real_lane_fallback.py](R2-reaudit-sims/b_cod2_08_real_lane_fallback.py), [probe_revisions.py](R2-stats-integration-sims/probe_revisions.py) |
| R2-cod3-stats-10 | CONFIRMED-DEFECT/REVISE-FIX | APPLY REVISED | AM-23 | P4 §§30.8, 33.6, 35.3, 35.9, 37.5; P8 §§55.5, 57.5 and P9 E.12/K.6 | [10_alpha_admission.py](R2-cod3-sims/10_alpha_admission.py), [probe_revisions.py](R2-stats-integration-sims/probe_revisions.py) |
| R2-cod3-stats-11 | CONFIRMED-DEFECT/REVISE-FIX | APPLY REVISED | AM-24 | P4 §§33.9, 33.11; P3c §§22.13, 22.15; P7 §52.3 GATE-HOOP-HAZ-01; P9 E.12 | [11_hazard_interior_birth.py](R2-cod3-sims/11_hazard_interior_birth.py), [probe_revisions.py](R2-stats-integration-sims/probe_revisions.py) |
| R2-cod3-stats-12 | CONFIRMED-DEFECT/REVISE-FIX | APPLY REVISED | AM-25 | P2 §10.6 GasDayPit and Coverage; P9 E.13 | [12_monitor_budget.py](R2-cod3-sims/12_monitor_budget.py), [probe_revisions.py](R2-stats-integration-sims/probe_revisions.py) |
| R2-cod3-stats-13 | CONFIRMED | APPLY | AM-26 | P4 §§30.8, 33.4 | [13_sealed_horizon.py](R2-cod3-sims/13_sealed_horizon.py) |
| R2-cod3-stats-14 | CONFIRMED | APPLY | AM-27 | P4 §§33.5, 37.9; P7 §§52.3, 54.4 GATE-GYM-BOUND-01 and OPEN-GYM-14; P9 glossary, E.12, K.6 | [14_headroom_box.py](R2-cod3-sims/14_headroom_box.py), [r2_14_box_and_k5_verify.py](R2-reaudit-sims/r2_14_box_and_k5_verify.py) |
| R2-cod3-stats-15 | CONFIRMED | APPLY | AM-28 | P4 §§33.6, 34.5, 37.3–37.5; P7 §§52.3, 53, 54.3; P0 §0.8, P1 and P8 §§55.5, 55.9 delivery pointers; P9 B, K.6 | [15_uncalibrated_rank.py](R2-cod3-sims/15_uncalibrated_rank.py), [s375_worked_campaign.py](R2-stats-integration-sims/s375_worked_campaign.py) |
| R2-cod3-stats-16 | CONFIRMED | APPLY | AM-29 | P4 §§33.4, 33.11; P9 E.12, K.5 | [16_terminal_expectation.py](R2-cod3-sims/16_terminal_expectation.py), [k5_rofr_post_u.py](R2-stats-integration-sims/k5_rofr_post_u.py) |
| R2-cod3-stats-17 | MISREADING | No change | — | T1 kill premise and proposed across-run undefined case cannot coexist. AM-05 governs. | [r2_17_t1_impossibility.py](R2-reaudit-sims/r2_17_t1_impossibility.py) |
| R2-cod2-07 | CONFIRMED-DEFECT/REVISE-FIX | APPLY REVISED | AM-30 | P4 §§30.2, 30.7–30.8, 35.3–35.4, 37.5–37.6; P7 §52.3 GATE-GYM-SEAL-01; P9 K.6 | [b_cod2_07_crn_pairing.py](R2-reaudit-sims/b_cod2_07_crn_pairing.py), [s375_worked_campaign.py](R2-stats-integration-sims/s375_worked_campaign.py), [probe_revisions.py](R2-stats-integration-sims/probe_revisions.py) |
| R2-cod2-08 | CONFIRMED-DEFECT/REVISE-FIX | APPLY REVISED | AM-31 | P4 §§36.3–36.4, 36.7; P2 §10.4 and P9 E.13 via the AM-22 schedule | [b_cod2_08_real_lane_fallback.py](R2-reaudit-sims/b_cod2_08_real_lane_fallback.py), [probe_revisions.py](R2-stats-integration-sims/probe_revisions.py) |
| R2-cod2-09 | CONFIRMED-DEFECT/REVISE-FIX | APPLY REVISED | AM-32 | P4 §§30.2, 30.7 GYM-E4; P4 §§33.6, 33.10 and P5 §43.6 via AM-18 | [b_cod2_09_asymmetric_invalid.py](R2-reaudit-sims/b_cod2_09_asymmetric_invalid.py), [probe_revisions.py](R2-stats-integration-sims/probe_revisions.py) |
| R2-cod2-18 | CONFIRMED-DEFECT/REVISE-FIX | APPLY REVISED | AM-33 | P4 §§31.3, 31.8, 37.5; P7 §52.3 GATE-GYM-ENS-01; P8 §55.5 and BD-186 | [b_cod2_18_design_aliasing.py](R2-reaudit-sims/b_cod2_18_design_aliasing.py), [probe_revisions.py](R2-stats-integration-sims/probe_revisions.py) |
| R2-cod2-19 | CONFIRMED-DEFECT/REVISE-FIX | APPLY REVISED | AM-34 | P4 §§29.3, 36.4–36.7; P2 §10.4; P7 §52.3 GATE-RQ-01/GATE-GYM-VALIDITY-01; P8 §55.5 and BD-193; P6 pointer | [b_cod2_19_sparse_family_neff.py](R2-reaudit-sims/b_cod2_19_sparse_family_neff.py), [probe_revisions.py](R2-stats-integration-sims/probe_revisions.py) |
| R2-cod1-17 | CONFIRMED-DEFECT/REVISE-FIX | APPLY REVISED | AM-35 | P7 §§51.8, 52.3 GATE-CORE-13/GATE-MEAS-02; P2 §10.7, P3a §14.16, P4 §33.11 and P8 §55.5/BD-193 | [b_cod1_17_proper_score_controls.py](R2-reaudit-sims/b_cod1_17_proper_score_controls.py), [probe_revisions.py](R2-stats-integration-sims/probe_revisions.py) |

**Reserved sync.** R2-cod1-21's P8 §55.5 and §55.9 ranking copies now point to §§33.6 and 34.5 and the §52.3 gate. The §55.5 budget summary points to §§30.5 and 35.9. The §37.5 retire-then-reveal copy (R2-cod2-10) lands under AM-30. The §36.4/GATE-RQ-01 floor and eligibility wording land under AM-34, and the R2-cod2-14 changes remain the API and authority parity already in the sync record.

## LEAD-R3

**R2-cod3-stats-02.** Gemini's counter-simulation reproduced the single-inflated-hurdle qualification and reverse-erasure defects. Its revised rule says to block on a reversal at any admissible tail state, then directs the reader to use the smallest hurdle. The reverse-LCB maximum and smallest hurdle can occur at different values of the same sealed tail cash event. The following case has ten forward votes throughout the certified cash interval, a neutral cell and no reversal. Calling the mixed-extrema result a reverse vote blocks publication in both runs and misreports the evidence.

`python3 -I planning/review/R2-reaudit-sims/r2_02_tail_hurdle_exploit.py`

```text
Bug A (qual rescue): aux_hw=0.070 vs clean limit 0.050 (qual=False) vs tail-inflated limit 0.075 (qual=True)
Bug B (reverse erasure): clean -> fwd=10, rev=1, pub=False; single-inflated H_hi -> fwd=10, rev=0, pub=True; adversarial-box rule -> fwd=10, rev=1, pub=False
```

`python3 -I planning/review/R2-stats-integration-sims/probe_revisions.py`

```text
02: same-state maximum reverse margin -0.050M; separate-extrema margin +0.050M; false block with 10/12 forwards
```

Carry this unresolved rule under OPEN-GYM-STAT-1. Neither proposed tail rule was applied. Round 3 must verify coherent shared-tail states through qualification, null selection, both vote directions, G and the three-rate sign test, including the qualified denominator and complete-rule power. The worked campaigns stipulate zero omitted tail. AM-28 withholds dependent publication while the prerequisites are open.

## Convergence

The re-audits confirmed 22 of 23 findings. Six original fixes and 15 further-family revisions were applied (21 amendments). One revision goes to LEAD-R3 and one proposed finding was a misreading. The Round-1 fix-induced share was 12/22 (54.5%), or 13/22 (59.1%) including AM-09's cross-section horizon interaction. Round 2 needed revision on 16/22 proposals (72.7%, including mirror omissions). Integration found one defective revision among those 16 (6.25%).

D-21 and D-24 remain frozen and not converged. A fresh-family review and independent re-audit must run before M2 under GATE-GYM-STATREV-01. In addition to the deferred tail rule, audit the adopted rules in composition. Cover selection and feasible headroom against crossing nulls, common shocks and full-gate attainable power within the two-run budget, dependence and attempt-ledger control across retests, false conduct or seal dispositions at release scale, conditional continuation and marked hazards, transfer-roster power with fallback and target deduplication, coherent integrity τ and nonlinear exploit-comparator inference. The worked calculations and bounded fixtures establish no release-level calibration. OPEN-GYM-STAT-1 stays open until BD-202 qualifies on the frozen full rule.
