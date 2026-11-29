# Round 5 amendment fragments: P3c (G05)

Written under L5-02 by the primary integrator for P-14 and P-18. Both fragments amend FINAL D-33 item 3, in
different sentences. Read together, they give one replacement item 3, assembled at the end of this file. Neither
fragment touches GEN-01's pass criterion, D-33 item 1, or R1 AM-12's item 2. The other P3c items (P-11, P-12,
P-13, P-15, P-16, P-17, X-06) contradict no binding text (§0.8), so they have no fragment.

## AM-R5:P-14 · LDS public parity is a count-aware comparison of a joint observable

**Supersedes.** `planning/PLAN_SPINE_D_B7_FINAL.md`, D-33 item 3 (line 298), its last sentence, verbatim:

```text
Any separate synthetic leak-detection qualification retains B6 `GATE-HOOP-LDS-01`: baseline CPM size-bin detection within ±10 pp on the prescribed fixture, with per-bin and detection-time reporting.
```

No other binding source restates it. Grep of `PLAN_SPINE_D_R1_STATS.md`, `PLAN_SPINE_D_R2_STATS.md` and
`PLAN_SPINE.md` §D for `±10 pp` and `GATE-HOOP-LDS` found nothing (2026-11-28).

**Replacement.**

```text
Any separate synthetic leak-detection qualification uses B6 `GATE-HOOP-LDS-01` on the prescribed fixture as a comparison of joint observables. The gym generates initiation, leak trajectory, detection, controller response, isolation, release and reporting as one sequence. The baseline CPM agent's simulated reported-accident observables are compared with the public size-bin table in that table's accident, reporting and vintage scope. Two count-aware comparisons are prespecified before simulation: the CPM-identified share per final-volume bin, and the reported-accident share per bin. Each comparison is a family at 95%: a two-sided 99% Clopper–Pearson interval per bin on the public counts, widened by the simulation's own 99% Monte Carlo half-width. A bin passes when the simulated share lies inside its interval. Report every bin with its counts, its interval and detection time. The fixture must show that a detection-latency-only improvement on a fixed leak population moves bin membership without penalty, and that one detector under two reporting thresholds changes observed fractions while its intrinsic sensitivity stays fixed. Public accident fractions constrain plausible scenarios and never become detector-performance ground truth. Score detectors per physical leak class, on sealed known-onset releases, by detection probability, time to detect, false alarms per segment-hour and indeterminate dwell. On failure, the leak-detection environment stays unscored.
```

**Why.** The public table conditions on *final* released volume in *reported* accidents. Released volume is an
outcome of detection and response, so a better detector moves the same physical leak into a smaller bin. Reporting
criteria and detection by others also select which releases appear at all. The per-bin "CPM identified" share is
therefore a joint observable of leak population, detector, response, release physics and reporting. It does not
measure detector sensitivity, so a fixed ±10 pp band on it can penalise a better detector. The band also ignores bin
counts: it is roughly 3.6 times wider than the count-based interval in the <5 bbl bin (469 accidents), and about
0.41 of its width in the ≥5,000 bbl bin (27 accidents). The plan already refuses public time-to-detect claims because
onset is unobservable, and this replacement applies the same discipline to detection-probability claims. The review
item is R5-ext1 P-14.

**Verification.** `planning/review/R5-sims/P3c/p14_lds_parity.py`, run with `python3 -I`; output in
`p14_lds_parity.out`.

```text
   <5 bbl       7/469 = 0.015;  +/-10 pp: [0.000, 0.115];  99% CP: [0.004, 0.036] (width 0.032)
   5-50        22/227 = 0.097;  +/-10 pp: [0.000, 0.197];  99% CP: [0.053, 0.158] (width 0.105)
   50-500      55/169 = 0.325;  +/-10 pp: [0.225, 0.425];  99% CP: [0.236, 0.425] (width 0.189)
   500-5,000   71/120 = 0.592;  +/-10 pp: [0.492, 0.692];  99% CP: [0.470, 0.706] (width 0.236)
   >=5,000     16/27  = 0.593;  +/-10 pp: [0.493, 0.693];  99% CP: [0.333, 0.819] (width 0.486)
   baseline latency, report >= 0.12 bbl (5 gal)  intrinsic 0.281 | pooled 0.265 | 500-5,000: 0.234  >=5,000: 0.305
   latency halved, same threshold                intrinsic 0.281 | pooled 0.273 | 500-5,000: 0.173  >=5,000: 0.190
   baseline latency, report >= 20 bbl            intrinsic 0.281 | pooled 0.299
```

The toy rows are abridged from the `.out` file, with inputs assumed. Halving only latency lowers the CPM share in
the two largest bins, so a share-matching gate would penalise the better detector. The Q1 counts are the plan's
B6 Q1 FACT (P3c §23.5). The PHMSA-commissioned Kiefner 2012 *Leak Detection Study* that the review cites [S6] could
not be fetched (HTTP 403, 2026-11-28). No FACT in this fragment rests on it, and P3c records it under OPEN-SAFE-13.
This is a statistics amendment under L5-03, so GATE-GYM-STATREV-01's family audit covers it.

**Copies** (each must follow the replacement):
- **P3c, applied:** §23.5 "What the anchor identifies"; §23.12 LDS environment; §23.13; §23.14 GATE-HOOP-LDS-01 row
  and milestones; OPEN-SAFE-13.
- **P7:**
  - the §52.3 GATE-HOOP-LDS-01 row, which reads "Baseline CPM agent vs B6 Q1 size-stratified detection rates |
    Within ±10 pp per size class";
  - RISK-51's mitigation, "LDS scored per size class", which becomes "per physical leak class, with a count-aware
    parity comparison".
- **P8:** BD-222 in both the acceptance table (≈line 622) and the bead row (≈line 1405), each reading "LDS within ±10
  points per size class".
- **P4:** §34 line ≈975, "leak-detection time per release class (GATE-HOOP-LDS-01)", which becomes "per physical leak
  class".
- **P9:** Appendix E.9, if it mirrors the gate, and the D-33 summary row in the D-index (≈line 390), which needs no
  text change.

## AM-R5:P-18 · The integrity decision test holds across compatible latent and policy models

**Supersedes.** `planning/PLAN_SPINE_D_B7_FINAL.md`, D-33 item 3 (line 298), its first two sentences, verbatim:

```text
With identical authority and resource budgets, preregister an independent family, the outcome metric and minimum practical gain over the floor-preserving maintenance/constraint-envelope policy. Require the holdout to establish that gain before publishing a feature-model policy rank.
```

The lead confirmation in `planning/draft/ASSEMBLY_NOTES.md` ("After P3c landed": OPEN-SAFE-1, joint calibration with a
scripted national-practice operator, "Accepted") is kept, not superseded. Its joint fit stays a calibration procedure
inside GEN-01, and GEN-01's pass criterion (item 1) is unchanged.

**Replacement.**

```text
With identical authority and resource budgets, preregister an independent family, the outcome metric and minimum practical gain over the floor-preserving maintenance/constraint-envelope policy. Treat every GEN-01 target as an output of a joint asset–policy–exposure–reporting model, never as policy-invariant, and carry the scripted national-practice policy as a constrained uncertain axis. The calibration report publishes the set of latent-model × policy-history combinations compatible with the GEN-01 targets. Require the holdout to establish that gain, and require the same gain on at least two materially different compatible latent × policy combinations, before publishing a feature-model policy rank. When identification fails, issue a discriminating-data request or a decision claim bounded to the compatible set.
```

**Why.** Pressure management, inspection, repair and replacement all change the accident pressure/MOP distribution
and the rupture rate by cause. Conditioning on an accident also selects the surviving defect population, and MOP is
itself a legal and policy variable with a history. Fitting a generator together with one scripted operator is a
useful procedure. But two materially different latent/policy combinations can reproduce the same public summaries,
so a decision advantage shown under one combination does not identify the advantage. Before R5, P3c weighted
accident/MOP and rupture rate "as primary" because it called them "policy-invariant". That rested on a false
premise, and the review item is R5-ext1 P-18.

**Verification.** `planning/review/R5-sims/P3c/p18_policy_dependence_x06_is.py`, run with `python3 -I`; output in
`p18_policy_dependence_x06_is.out`. The latent population is identical in every row, with toy inputs assumed:

```text
   no removal, operate at 0.90 MOP            failures per 1e6 features  17191.0;  accident-pressure/MOP median 0.882
   remove seen R < 1.25, operate at 0.90 MOP  failures per 1e6 features   1724.5;  accident-pressure/MOP median 0.880
   no removal, operate at 0.80 MOP            failures per 1e6 features   5384.5;  accident-pressure/MOP median 0.796
   remove seen R < 1.25, operate at 0.80 MOP  failures per 1e6 features    549.0;  accident-pressure/MOP median 0.795
```

The removal policy moves the rupture rate tenfold. The pressure policy moves the accident-pressure/MOP median by
0.086, outside GEN-01's ±0.05 tolerance. Under L5-03 this changes a D-33 rule, so it is a statistics amendment, and
GATE-GYM-STATREV-01's family audit covers it.

**Copies:**
- **P3c, applied:** §21.12 policy-dependence bullet; §21.14 GATE-HOOP-GEN-01 row; §21.15 OPEN-SAFE-1 and milestones;
  §22.15 GATE-HOOP-GEN-02 row.
- **P6:** §49.6, where G09 is applying the §49.6 side of P-18; it should cite AM-R5:P-18 for the decision-test
  clause.
- **P7:**
  - the §52.3 GATE-HOOP-GEN-02 row, to add the compatible-set clause to its D-33 item-3 part;
  - the §52.5 C-15 and C-16 rows: C-15 keeps the joint fit as procedure, and C-16 adds the compatible-set
    requirement;
  - the OPEN-SAFE-1 row in §54.4;
  - data-source row 8 (≈line 101).
- **P8:** BD-219's acceptance text ("GEN-02 needs a frozen claim roster …"), which gains "and the D-33 item-3 gain on
  ≥2 compatible latent × policy combinations".
- **P4:** §31.4 row 5 (≈line 519) and §34 ≈line 967 ("independent-family decision test"), which add the
  compatible-set clause.
- **P9:** the D-33 row of the D-index (≈line 390); "an independent-family decision test" becomes "… across
  compatible latent × policy models".

## Assembled D-33 item 3, if both fragments are accepted

```text
3. **Independent-family decision test [TARGET].** With identical authority and resource budgets, preregister an independent family, the outcome metric and minimum practical gain over the floor-preserving maintenance/constraint-envelope policy. Treat every GEN-01 target as an output of a joint asset–policy–exposure–reporting model, never as policy-invariant, and carry the scripted national-practice policy as a constrained uncertain axis. The calibration report publishes the set of latent-model × policy-history combinations compatible with the GEN-01 targets. Require the holdout to establish that gain, and require the same gain on at least two materially different compatible latent × policy combinations, before publishing a feature-model policy rank. When identification fails, issue a discriminating-data request or a decision claim bounded to the compatible set. A calibrated marginal alone supplies no feature truth. Any separate synthetic leak-detection qualification uses B6 `GATE-HOOP-LDS-01` on the prescribed fixture as a comparison of joint observables. The gym generates initiation, leak trajectory, detection, controller response, isolation, release and reporting as one sequence. The baseline CPM agent's simulated reported-accident observables are compared with the public size-bin table in that table's accident, reporting and vintage scope. Two count-aware comparisons are prespecified before simulation: the CPM-identified share per final-volume bin, and the reported-accident share per bin. Each comparison is a family at 95%: a two-sided 99% Clopper–Pearson interval per bin on the public counts, widened by the simulation's own 99% Monte Carlo half-width. A bin passes when the simulated share lies inside its interval. Report every bin with its counts, its interval and detection time. The fixture must show that a detection-latency-only improvement on a fixed leak population moves bin membership without penalty, and that one detector under two reporting thresholds changes observed fractions while its intrinsic sensitivity stays fixed. Public accident fractions constrain plausible scenarios and never become detector-performance ground truth. Score detectors per physical leak class, on sealed known-onset releases, by detection probability, time to detect, false alarms per segment-hour and indeterminate dwell. On failure, the leak-detection environment stays unscored.
```
