# Round 5 dispositions: P3c (§21–§24), group G05

- **Review.** The review is `planning/review/R5-ext1.md`, and the bundle is `planning/review/R5_bundle_G05.md`. The
  reviewer is a GPT-family model. This integrator is Claude, which makes the work cross-family (L5-09). I knowingly
  departed from L5-09 nowhere.
- **Scripts.** Every number written into the Part comes from a numpy-only script in
  `planning/review/R5-sims/P3c/`. Each runs with `python3 -I`, and `run_all.py` writes each output next to its
  script as a `.out` file.
- **Worked examples.** The R1 and R2 statistics-integration sims (`R1-stats-integration-sims/*.py`,
  `R2-stats-integration-sims/*.py`) were rerun and reproduce. No P3c change moves a number in §37.5, K.5 or K.6.
- **Preserve-lists.** The review's preserve-lists were kept:
  - §21.4–§21.5's selected-dig, no-call POD and replacement-epoch warnings;
  - §22.13's adaptive at-risk compensator (R1 AM-06), which is unchanged. P-17 points the recommendation at its
    event rather than changing it;
  - the separation of regulatory and physical blowdown estimates;
  - the rupture-release event ledger.

| Item | Verdict | What changed (§, lines in the post-R5 file) | Reason |
|---|---|---|---|
| P-11 | agree | §24.3 l.1747–1771: the physical release is a component-inventory difference converted at the declared base state (p_b, T_b, Z_b). The closed form V_b = V·(Z_b T_b/p_b)[p₁/(Z₁T₁) − p₂/(Z₂T₂)] names its uniform-state assumption, and the old one-temperature form is labelled as its special case. §24.3 worked case l.1785–1797: the Z_b = Z₂ = 1 convention is stated, a 17.34 MMscf row is added at Z_b = 0.998, and the purge is reconciled by component. Also: `ReleaseEvent` fields (§24.6 l.1875–1878); the `estimate run` inputs (§24.7 l.1907); KA-BLOW-01 and KA-BLOW-03 (§24.8 l.1923, l.1925); KA-BLOW-03 at M3 (l.1933–1934). W-14A/B unchanged | Verified by `p11_blowdown_zb.py`. 1/0.998 − 1 = 0.2004%. The closed form equals the mole-inventory difference to 2.2×10⁻¹⁶ with nonunit Z_b and unequal temperatures. The one-temperature form is off by +0.35%, +2.6% and +1.0% on three cases. The worked numbers reproduce: 17.38, 15.08 and 5.31 MMscf, 69.5%, 0.2464 MMscf and 317 t. The regulatory method keeps its prescribed constants |
| P-12 | agree | §24.4 l.1828–1849: a spill is a `ReleaseEvent` on §24.3's ledger, with opening flow, pump coastdown, achieved closure, check valves, backfeed, cavities and drain-down. The Q_pump shortcut becomes a labelled limiting case. §24.3 l.1798–1809: the ledger is declared common to gas and liquids. §22.7 l.886–888: the liquids card reads the ledger. KA-BLOW-04 (§24.8 l.1926) at M3 after GATE-LIQ | Verified by `p12_spill_ledger.py`: 1 m³ against 100 m³ for the review's example; a toy trajectory reconciled to 4×10⁻¹³, where the shortcut gives 79.8 m³ against 19.6 m³; two-sided supply, 70 m³ against 50 m³; latency 0.25, 1 and 2 h → 15.6, 27.6 and 43.6 m³ |
| P-13 | agree | §23.5 l.1358–1396: I_k = a·y_k with σ_I² = aΣaᵀ, σ_ΔLP entering as σ_ΔLP²/Δt², covariance terms, correlated averaging, and four separate functions. Those functions are the threshold c_α, the power-based Q_det = (z_{1−α} + z_{1−β})σ_w, the bounded-bias case (+B, +2B) and a sequential false-alarm and delay contract. NPW l.1397–1410: the timing-only σ_x becomes a special case of a full first-order interval with wave speed, length, clock offset and flow speed. Also: §23.11 `lds run` output (l.1638); KA-CON-03 (§23.14 l.1677) at M1 (l.1684–1685) | Verified by `p13_detection_power.py`. z₀.₉₉₉ = 3.0902, and with power 0.95 the multiplier is 4.7351. z₀.₉₉ = 2.3263, and (z₀.₉₉ + z₀.₉₅) = 3.9712σ, as L5 asked. Power at the threshold is 0.5000 by Monte Carlo. The 4-h aΣaᵀ case gives 109.5, 173.2 and 200.0 kg/h, against 424.3 for the mixed-unit sum. Equicorrelation 0.1 leaves a 100-sample mean at 0.33σ. NPW: 233 ft timing-only, 792 ft wave-speed term, 830 ft combined (Monte Carlo 830), and a 240 ft flow-speed bias. Bounded bias: power 0.9500 at (z_a + z_b)σ + 2B |
| P-14 | agree | §23.5 l.1420–1444: the public table is reframed as a joint observable. The gym compares it with the joint sequence's observable distribution in the same scope, and public fractions are never detector ground truth. Toy evidence and count-aware intervals are added. §23.12 l.1649–1657: leaks are drawn by physical class, scored per physical class, and volume bins become a diagnostic. §23.13 l.1666–1667. GATE-HOOP-LDS-01 row (§23.14 l.1676): count-aware comparison and the two acceptance fixtures. OPEN-SAFE-13 (l.1702–1708). The binding text is changed by **AM-R5:P-14**, since FINAL D-33 item 3 fixes ±10 pp | Verified by `p14_lds_parity.py`. Halving only latency lowers the CPM share in the 500–5,000 bbl bin from 0.234 to 0.173 and in the ≥5,000 bbl bin from 0.305 to 0.190, so a ±10 pp share target penalises a better detector. Raising the reporting threshold from 5 gal to 20 bbl moves the pooled share from 0.265 to 0.299 with sensitivity fixed. The 99% Clopper–Pearson widths range from 0.032 (469 accidents) to 0.486 (27 accidents). The review's S6 (Kiefner 2012) returned HTTP 403, so no FACT rests on it; it is [HYP] under OPEN-SAFE-13 |
| P-15 | agree | §21.4 l.172–199: a coverage test on a declared `QualificationPopulation`. The exact Clopper–Pearson branch applies only to independent-trial experiments, otherwise a cluster-aware hierarchical procedure with qualified false acceptance is used. Agreement is distinguished from accuracy, and 104 is added for a verified-against-truth request. §21.5 l.238–245: ρ₁₂ is derived from shared sources, not set to 0 across vendors. Also: Q-SAFE-02 (l.31); the L4 receipt (l.261); `ToolPerformanceCell` (l.360–362); the `unity run` verb (l.432); KA-PIG-02 tightened and KA-PIG-06 added (§21.14 l.554–555); M4 (l.571–572) | Verified by `p15_cluster_unity.py`. The pair-level bound for 25/25 is 0.8871 (= 0.05^(1/25)), and for 1/1 it is 0.0500. The pinned k ≥ 24 holds (0.8239 at 24, 0.7690 at 23). With a true share of 0.70 and 90% run-shared variance, false acceptance is 0.4405 for 1 run × 25 pairs, against 0.0014 for 25 runs. A shared reference bias gives 99% agreement but 75% accuracy. The source is NIST/SEMATECH Dataplot, "Confidence Limits for a Proportion", <https://www.itl.nist.gov/div898/software/dataplot/refman1/auxillar/propconf.htm>, read 2026-11-28: the limits invert the binomial CDF in n trials |
| P-16 | agree | §22.6 l.813–833: the segment PoF is the realisation average of the union indicator over *physical* loss-of-containment events (interaction groups and common causes count once). The product is the qualified-independence special case. 1 − E_Z[Π(1 − p_i(Z))] keeps the expectation outside the product. Also: §21.6 change-of-support pointer (l.270–273); §22.8 R_s over physical events (l.902); KA-HOOP-07 (§22.15 l.1205) at M4 (l.1220) | Verified by `p16_union_p17_first_passage.py`. One latent event at 0.1 has union 0.1003 by Monte Carlo, while the product gives 0.19. Independent events give 0.19 and mutually exclusive events 0.20. With a shared Z the correct union is 0.09291 (Monte Carlo 0.09305), against 0.11452 for the product of marginals. A feature reported twice stays at 0.10 |
| P-17 | agree | §22.6 l.784–812: every risk claim names its event, interval, survival conditioning, policy, pressure path and consequence timing. Four quantity kinds are kept apart, and PoF is first passage with absorption. Add-only rule l.835–853: expected avoided consequence over the interval, dig timing, and the B6 Q10 0.0033 relabelled pointwise with its equality assumptions stated. Also: §22.13 pointer (l.1144); Q-SAFE-09 (l.38); KA-HOOP-08 (l.1206) at M4 | Verified by the same script. Equal endpoints with different prior maxima give first passage 0.8998 against pointwise 0.5995. Dig timing avoids $45.0M against $5.0M. The §22.13 control case reproduces 0.5. The adaptive compensator is preserved |
| P-18 | agree | §21.12 l.480–500: no GEN-01 target is policy-invariant. The national-practice policy becomes a constrained uncertain axis, the compatible latent × policy set is published, the decision test must hold on ≥2 combinations, and a failed identification leads to a data request or a bounded claim. Also: OPEN-SAFE-1 (l.578–581); GATE-HOOP-GEN-01 row (l.562); GATE-HOOP-GEN-02 row (l.1209). The binding text is changed by **AM-R5:P-18**, adding to D-33 item 3. GEN-01's pass criterion and the ASSEMBLY_NOTES joint-calibration ruling are unchanged | Verified by `p18_policy_dependence_x06_is.py`. On one fixed latent population, removal policy moves failures from 17,191 to 1,725 per 10⁶, and pressure policy moves the accident/MOP median from 0.882 to 0.796, more than GEN-01's ±0.05 tolerance. The "policy-invariant" weighting was P3c's own text, not a lead ruling (ASSEMBLY_NOTES confirms only the joint fit) |
| X-06 | agree | New §24.9 l.1951–2001: one release-and-response engine coupling initiation, outflow, detection, SimHuman response, valves and pumps, retained inventory, recovery and disposition, with one `ReleaseEvent` read by every consumer. Gym only. GATE-BLOW-03 (§24.8 l.1927) at M4, not an M4 acceptance condition, with kill criteria. The rare-event extension uses IS or splitting with explicit likelihood ratios and four separate claims. It never enters D-25's score, rank or G without a later amendment. GATE-HOOP-SEV-01 (l.1928) at M6 at the earliest, else the post-M6 frontier lane; not an M6 acceptance condition. OPEN-EMIS-5 (l.1946–1949), OPEN-SAFE-14 (l.1999). Pointers: §23.5, §23.6 (l.1469–1470), §23.14 M4 (l.1687–1688) | Labels are [DESIGN] and [TARGET] only (L5-01, L5-06). The IS check in the script recovers 4.5×10⁻⁵ against an exact 4.6×10⁻⁵ only with likelihood ratios; without them it would claim 0.18. Placement respects D-12: M5 is reserved for D-33's evidence map. D-15, D-16 and `KILL-EXPLICIT-WORLD` bound the event windows, and D-04 keeps the engine off real controllers |
| P-03 (secondary; §23.5 side) | agree | §23.5 l.1358–1365 is the owning statement: the 1/Δt is kept and made explicit, §38's unit check rejects flow minus inventory without it, and E.9 is named as the mirror. The E.9 fix itself is P9's | My side holds no regression. E.9's missing /Δt is listed for P9 under the cross-Part notes |
| P-05 (secondary; §24.3 side) | agree | §24.3 l.1805–1809: the event window ends on §13's termination contract (a declared bound on unresolved release, pressure extrema, inventory and energy), not a fixed duration. The handoff conserves mass and components and carries valve, pump and cavity state. The output is withheld or escalated when the bound is unreachable. The `ReleaseEvent.window_termination{bound, met}` field records the outcome | The design belongs to P3a (G03, §13.10/§13.13). No AM-R5:P-05 fragment existed at writing time; if G03 writes one, the sync pass adds the cite to §24.3 |

**Counts.** 11 agree, 0 somewhat, 0 disagree, 0 LEAD (L5-02 replaces LEAD with fragments). Every item's central
claim reproduced in a script. One supporting source could not be fetched: the S6 PDF behind P-14, recorded as [HYP].

## Registry requests

All refusal codes cited are existing ones (104, 206, 230, 403, 404, 407, 410–413, 420–422, 430–433, 450–455), so no
new code is needed. The lead allocates final numbers; these are the free numbers taken from a grep of all Parts.

- **KA rows:**
  - KA-PIG-06 (cluster-aware spec coverage, M4);
  - KA-HOOP-07 (union over physical events, M4);
  - KA-HOOP-08 (recommendation and scoring oracle agreement, M4);
  - KA-CON-03 (threshold, power and localization oracles, M1);
  - KA-BLOW-04 (liquid release ledger, M3).
- **Gates:**
  - GATE-BLOW-03 (release-and-response engine, M4, not an acceptance condition);
  - GATE-HOOP-SEV-01 (rare-event severity, M6 at the earliest or the post-M6 frontier lane, not an acceptance
    condition).
- **OPENs:**
  - OPEN-SAFE-13 (LDS reporting and detection-by-others model; the Kiefner 2012 passage unread);
  - OPEN-SAFE-14 (tail functional, and audit-family review of GATE-HOOP-SEV-01);
  - OPEN-EMIS-5 (environmental fate of liquid releases).
- **Record and type names, all in existing crates:**
  - `QualificationPopulation` (`fpline-girth`);
  - `ReleaseEvent` gains `T_begin`, `T_end`, `composition_ref`, `base_state{p_b, T_b, Z_b}`, `state_model`,
    `response_trajectory_ref?` and `window_termination{bound, met}` (`fpline-blowdown`);
  - `ToolPerformanceCell` gains `population`, `clusters`, `reference_model` and `spec_check.method`.
- **No new verb word and no new effect family.** The `fpline blowdown estimate run` inputs gain T₁, T₂ and
  composition.
- **Amendment numbers.** AM-R5:P-14 and AM-R5:P-18 need AM numbers (AM-36 onward, assigned by the lead).
- **Beads (next free BD-238; the lead allocates):**
  - one new bead for §24.9's engine and GATE-BLOW-03, at M4. It depends on BD-205 (the M3 Blowdown fixture),
    BD-222 (the LDS environment) and BD-219 (the hazard integral);
  - one new bead for GATE-HOOP-SEV-01, at M6 or in the frontier lane. It depends on that engine bead, BD-219 and
    GATE-GYM-STATREV-01's audit.

## Cross-Part notes

Under L5-04, P7 and P8 are applied by the P7+P8 integrator and Appendix E.9 by P9. Each entry gives what that Part
needs.

**P7: gates, KA rows, risks and OPENs.**
- **KA-BLOW-03** (§52.3 row ≈578). Test: "the closed form at nonunit Z_b and unequal endpoint temperatures (the 70 °F
  → 20 °F row, 16.99 MMscf); a distributed section; a non-GHG purge by component; W-14A/B alongside". Pass:
  "≤10⁻⁹ relative to the component-inventory difference; the distributed fixture fails under the uniform closed
  form; component sums close". Milestone M3 (P-11).
- **GATE-HOOP-LDS-01** (row ≈571). Replace "Baseline CPM agent vs B6 Q1 size-stratified detection rates | Within
  ±10 pp per size class" with P3c §23.14's joint-observable, count-aware comparison and its two fixtures (latency
  only; two reporting thresholds), citing AM-R5:P-14. The kill effect, "LDS environment unscored", is unchanged.
  RISK-51's mitigation "LDS scored per size class" becomes "LDS scored per physical leak class; public parity is a
  count-aware joint-observable comparison" (P-14).
- **KA-PIG-02** (row ≈551). The test becomes "pinned (k, n) tables for independent-trial experiments only: 25/25 →
  0.8871, 24/25 → 0.8239, 23/25 → 0.7690, 1/1 → 0.0500". Pass: "exact to 10⁻⁴; the exact branch refuses a
  clustered population". Add KA-PIG-06 at M4 (P-15).
- **OPEN-SAFE-1** (§54.4, and the row 8 data source ≈101). "primary weight on policy-invariant targets" becomes "no
  target policy-invariant; the national-practice policy is a constrained uncertain axis; the compatible latent ×
  policy set is published; the D-33 item-3 gain must hold on ≥2 combinations (AM-R5:P-18)". §52.5 C-15 keeps the
  joint fit as procedure, and C-16 adds the compatible-set clause. The GATE-HOOP-GEN-02 row gains the same clause
  (P-18).
- **New rows:**
  - KA-HOOP-07 and KA-HOOP-08 (M4);
  - KA-CON-03 (M1, closed form; no M0–M2 acceptance change beyond a new M1 KA on the existing BD-168 detector core);
  - KA-BLOW-04 (M3);
  - GATE-BLOW-03 (M4; class `record`, not acceptance);
  - GATE-HOOP-SEV-01 (M6 or frontier; class `record`; it falls under GATE-GYM-STATREV-01's audit scope per
    OPEN-SAFE-14);
  - OPEN-SAFE-13, OPEN-SAFE-14 and OPEN-EMIS-5 in §54.4.
- **The frontier lane** that L5-06 asks the P7+P8 integrator to define must admit GATE-HOOP-SEV-01 if M6 does not
  carry it.

**P8: beads.**
- **BD-205** (M3 Blowdown fixture, ≈line 554). The acceptance text gains "17.34 MMscf at Z_b = 0.998". Add KA-BLOW-03
  (as revised) and KA-BLOW-04, which depends on GATE-LIQ's bead.
- **BD-222** (both rows, ≈622 and ≈1405). Replace "LDS within ±10 points per size class" with "GATE-HOOP-LDS-01's
  count-aware joint-observable comparison passes (AM-R5:P-14), with the latency-only and reporting-threshold fixtures".
- **BD-219** (≈1402). Add KA-HOOP-07 and KA-HOOP-08. The acceptance text gains "the compatible latent × policy set
  published; the D-33 item-3 gain on ≥2 compatible combinations (AM-R5:P-18)".
- **BD-168** (M1). Add KA-CON-03.
- **The M4 unity-cell bead** (with GATE-PIG-01). Add KA-PIG-06, and KA-PIG-02 as revised.
- **Two new beads** for GATE-BLOW-03 and GATE-HOOP-SEV-01, as in the registry requests.

**P9: Appendix E.9 mirror.** These are the corrected owning formulas, exactly as P3c states them.
- **§22.6 (P-17).**
  `τ_f = inf{t > t₀ : P_f(d_f(t), L_f, σ_flow,f, ε_f) ≤ P_op(x_f, t)}`;
  `PoF_f(t₀, H) = P(τ_f ≤ t₀ + H | τ_f > t₀)`. This first-passage form replaces "PoF_f = P(P_f ≤ P_op)".
- **§22.6 (P-16).**
  `PoF_seg(t₀, H) = (1/R)·Σ_r 1{∃ e : τ_e^(r) ≤ t₀ + H}` over physical loss-of-containment events e. It equals
  `1 − Π_f(1 − PoF_f)` only under qualified independence, and `1 − E_Z[Π_f(1 − PoF_f(Z))]` under conditional
  independence given Z. This replaces "PoF_seg = 1 − Π_f(1 − PoF_f)".
- **§22.6 elective dig.** Add when `c_dig < c_fail·[PoF_f(t₀, H) − P(τ_f ≤ t_d | τ_f > t₀)]`. For t_d = t₀ this is
  `P* = c_dig/c_fail` (0.0030 at $150k/$50M).
- **§22.8.** `R_s(t₀, H) = E[Σ_e 1{e occurs in (t₀, t₀ + H]}·C_s,e] = Σ_e P_e·C_s,e` over physical events.
- **§23.5 (P-13, P-03).**
  - `I_k = Σ Q_in,k − Σ Q_out,k − ΔLP_k/Δt`; `σ_I² = aΣaᵀ` with `a = (1, …, −1, …, −1/Δt)`.
  - Threshold `c_α(w) = μ₀ + z_{1−α}·σ_w`, and detectable leak `Q_det(w; α, β) = (z_{1−α} + z_{1−β})·σ_w`, with
    `σ_w² = σ_rand²/n_w + σ_bias²` for independent random samples and a random bias.
  - Under a bounded bias |b| ≤ B, the threshold is `+B` and `Q_det` is `+2B`.
  - These replace E.9's "I_k = Σ Q_in − Σ Q_out − ΔLP_k; Q_min ≈ z√(σ_rand²/n + σ_bias²)", which also lacks the /Δt.
  - NPW: `x = (L + a(t₁ − t₂))/2`. `σ_x ≈ aσ_t/√2` is labelled the timing-only case, and the first-order interval
    adds `((t₁ − t₂)/2)σ_a`, `σ_L/2` and `aσ_off/2`, with `t₁ − t₂ = x/(a − v) − (L − x)/(a + v)` in moving fluid.
- **§24.3 (P-11).** `V_b = (Σ_i Δn_i)·Z_b·R·T_b/p_b`. The uniform closed form is
  `V_b = V·(Z_b·T_b/p_b)·[p₁/(Z₁T₁) − p₂/(Z₂T₂)]`. This replaces "V_std = V(T_s/T)[p₁/Z₁ − p₂/Z₂]/p_s", which is now
  labelled the Z_b = 1, T₁ = T₂ special case. The W-14A row is unchanged.
- **The D-index D-33 row** (≈390) needs the AM-R5:P-18 wording if the lead accepts it.

**P6** (G09, §49.6). It already removes "policy-invariant" (line ≈1046). It should cite AM-R5:P-18 for the
compatible-set decision clause. Its "onshore rupture rate of 3.9×10⁻⁵ per mile-year (B6 Q12)" is all-cause, while
P3c's 2.6×10⁻⁵ is corrosion and material; both are B6 Q12. Each should state its cause scope so the two never read as
one target.

**P4** (G07). §31.4 row 5 (≈519) and §34 ≈967 gain the AM-R5:P-18 compatible-set clause. §34 ≈975's "leak-detection
time per release class" becomes "per physical leak class" (AM-R5:P-14). E-15 (simulator and reality validity must
match the observation process) is the gym-wide form of P-14, and its integrator may cite P3c §23.5.

**P3a** (G03). §24.3 now relies on §13.10/§13.13 defining an event-window termination bound and a handoff that
carries valve, pump and cavity state (P-05). §24.4 relies on §13.10's qualified opening-and-pressure model for
liquids.

**P5.** P-03's proposed cross-reference check, under which a retracted formula cannot survive as an active appendix
equation, would be a lint rule. It could compare E.9 rows with the owning § formula hashes.

## Amendment fragments written

File: `planning/review/R5-amend-P3c.md`.
- **AM-R5:P-14.** It supersedes FINAL D-33 item 3's last sentence (the ±10 pp `GATE-HOOP-LDS-01` clause).
- **AM-R5:P-18.** It supersedes FINAL D-33 item 3's first two sentences, adding the compatible latent × policy
  requirement. The ASSEMBLY_NOTES OPEN-SAFE-1 ruling is kept.
- **Assembled text.** The file ends with the combined item 3, for use if the lead accepts both. Both fragments are
  statistics amendments under L5-03, within GATE-GYM-STATREV-01's audit scope.

## Lines before → after

- **The Part.** `planning/draft/P3c_integrity_risk_controlroom_emissions.md` went from 1,694 to 2,001 lines (+307,
  +18.1%; no growth cap under L5-10). Most of the growth is the new §24.9 (51 lines) and the §22.6, §23.5 and §21.4
  rewrites. No existing content was removed: every replaced formula survives as a labelled special case.
- **Lint.** `python3 planning/tools/plan_lint.py planning/draft/P3c_integrity_risk_controlroom_emissions.md` reports
  0 errors and 100 warnings: 99 XREF-NOT-IN-SET (cross-Part §-refs, expected in a single-file lint) and the
  NUM-UNLABELLED heuristic summary.
