# B10 polish notes, round PR1 (Claude)

This round covers batch B10: the 20 WP-31 program-lane and frontier-lane epics BD-244 to BD-263 (X-01 to X-08, E-17 to E-19, P-23, P-24 and C-21; §55.12). It acted on all 17 enrichment proposals (P-B10-01 to -17), on the single checker failure (BD-261: `GATE-MKT-03-M6`), and on a line-by-line review of every bead against the plan and the §0.8 binding files: AM-36 to AM-51 in R5_EXT, and AM-51 for X-08. It also applied L5-06, under which no program weakens an M0–M2 acceptance or gate. The work was split by program across seven Claude sub-workers (F1 to F8, with no F5). One coordinator merged their results, audited for drops and checked the graph. Each sub-worker's section below is tagged with an HTML comment.

Final checker run: `python3 planning/tools/beads_check.py` on BD-244 to BD-263 and BD-372 to BD-383 reports 32 of 32 clean and 0 failures, with 0 nodes in cycles.

## 1. Beads changed

- Coordinator pass (after the forks): BD-255 restored the KA-CRYO-01 price and volume inputs ($0.25 and $0.20/gal; 540,000 gal; shrink 35,640 MMBtu at $3; fees $16,200 + $5,000) and the FPLINE-REF-502 `CxOutsideConfined` pointer that the rewrite had dropped. BD-261 restored the AUD-MANIP separation that BD-249 provides (§31.5, §32.5; OPEN-GYM-8 codifies it), the GATE-PHYS-VER citation (BD-209) in the envelope's qualification scope (kept as [DESIGN, proposed at enrichment]), 502, and RISK-01 beside OPEN-FSIM-LICENSE. BD-262 restored the D-27 crate line. These came from a drop audit that compares every id in the enrichment body with the polished one. Every remaining drop is a correction the fragment below records: an invented id, a wrong code, or 305 replaced by the plan's code.
- All 20 beads: the title, labels, priority and status are unchanged. Every body is rewritten as a new file under `planning/beads/polish/PR1/B10/`. The bodies grew from about 417 KB to 525 KB in total; BD-255 and BD-261 are about 3-5% shorter, from compression only, and their content was audited as above.

<!-- F1 -->
- BD-244 (fpl-bd-244-xu8x):
  - fixed refusal 704's name (`NegotiatedFormulaUnauthorized`, not `BasisLinkedNegotiated`) and named every refusal from §7.6;
  - set the family owners from §42.6's table (legal §16.3.6/§19.3/§19.6, record `lpr_` §19.6.1; exploit-defense §35.7, with `dfc_` fields in §34.6);
  - aligned the close unit cases with §39.6's worked fixtures (gas and liquids) and fixed the fixture paths (`R5-sims/P5/a01_close_policy.py`; `R5-stats-integration-sims/probe_am36_defense.py`);
  - labelled the 11.6%/12.4% storage figures as illustrative-correlation computations, not GERG-2008;
  - scoped AM-36's supersession exactly (AM-20's roster median retained) and kept D-21/D-24 frozen and unconverged;
  - marked the invented xtask subcommands, anchor-diff kind, TBASIS ids and the 1996 exact day as [DESIGN];
  - added owning-object handles for the EquationSet/BuildProfile seeds, OPEN-THESIS-5, the KILL-SPEC measures, KA-CAP-03 known answers, a Children list (BD-372 plus 5 proposed M3 tasks, P-B10-09) and the BD-165/BD-243 dependencies.
- BD-245 (fpl-bd-245-0b8p):
  - inlined Appendix G.1's 15 rows with owners, checks and seeds;
  - made BD-258 the single Appendix J legal renderer (P-B10-07) and added C-32's meaning lint;
  - added the G.1 object kinds outside §42.6's nine families, OPEN-THESIS-5 and the KILL-SPEC closure rule (§57.7 rules 6 and 8);
  - corrected RISK-60's meaning and replaced the invented log gate "GATE-SPEC-01/G1-GEN";
  - added Children: 5 proposed M4 tasks and a proposed G.1 test bead.
- BD-258 (fpl-bd-258-yujq):
  - enumerated the full 7xx set with §7.6 names;
  - removed the unsupported "192.636(b) 30-min RMV" citation and corrected the legal bases of 411 (`Deviable` rows) and 490 (195.406(b) plus the attested envelope);
  - added the non-CFR authority watch (BD-063, §47.10), 108 `EditNotSupersede`, and C-21 as the single glossary/J/gate renderer consumed by BD-245;
  - flagged the missing §44.3 verb row and the M4-scope question;
  - added the BD-373 child and a Children list.

<!-- F2 -->
- BD-246 (fpl-bd-246-ku2f): corrected "~0.3% of throughput per station" to §13.7's illustrative [HYP]-input arithmetic (0.32% HHV for one station); inlined the exact e06 fixture model (f_i = a_i·x + b·x², b = 1e-5, a1 = 0.010, a2 = 0.014, q = 900, noise sd 0.148, s* formula) and the AM-37 audit fixtures (100-station N0 0.7032%, N2 absorbs 66.7% of +450 MMcf, LR coverage 0.9743/0.9494); added §34.9's "other action families" rule (storage, contract, filing date, capital; capital price response only under §31.5), FPLINE-REF-408 for `linepack … prepare` outside the gym, refusal names, BD-221 (reads ivq_, no edge by firewall) and BD-250 interfaces, OPEN-OPERATOR-SHADOW default, INV-GYM-24, AM-37 quoted exactly; relabelled the schema id as proposed; Children list with BD-374; two new acceptance items (other families; closure placement).
- BD-263 (fpl-bd-263-sgx6): added OPEN-HYD-8 (a §55.12 X-02 OPEN that was missing) with its default; replaced FPLINE-REF-305 with FPLINE-REF-408 for routing perturbations to `ctl` effects in Shadow/Live (305 kept for gym-only verbs); added FPLINE-REF-283 and -306; fixed crate placement (fpline-decide cannot import fpline-prover under L-1; composition in fpline-gym-world / fpline-service); added the registered finite world grid so GATE-CORE-20's finite-set certificate can run on the continuous fixture; replaced the invented log gate id `X02-PLANNER`; recorded the BD-242 no-edge reasoning; exact fixture model and 10-D numbers (53.33 added); Children note and a proposed planner-acceptance test bead.
- BD-248 (fpl-bd-248-eorr): corrected the 50/50 anchor geometry (anchor row [1,0] on meter 1 projecting on the missing [1,−1] contrast; 24→48 months as in the p09 script); removed the wrong FPLINE-REF-305 for an outside-gym `design run` (a GSL verb, so 305 cannot fire) and replaced it with diagnostics-only output [DESIGN]; added FPLINE-REF-267, -306 (MeasurementAuthority role for `fieldtest`) and -350; corrected BD-218's role (M4 gym v2, not "Manifold VOI integration"); refined P-B10-15 into a concrete acyclic placement; added the certificate-first acceptance item, §14.19's typical programs, D-08's refusal rule, KA-MEAS-01 inputs, Children list with BD-376.

<!-- F3 -->
- BD-247 (fpl-bd-247-evqx): moved `dsc_`/`amb_` from `fpline-claim` to their plan home, `fpline-forecast` (§42's crate summary says it holds "ambiguity contracts and decision-sufficiency certificates (§10)"), and proposed splitting the evaluator from the decision binding. Named the missing do-nothing failure as FPLINE-REF-283 MissingDoNothing; added 281 AssertedVoi and 187 ToleranceUnregistered. VOI known answers are now exact rationals (190/3, 40/3). Added GATE-CORE-20's §52.3 fallback, AM-41's audit status (it needs GATE-GYM-STATREV-01; D-21/D-24 stay frozen), the deciders for OPEN-CORE-17 and OPEN-CORE-18, the GSL-verb versus OPEN-CORE-18 clarification and a station-family unresolved unit test. Added a Children list (BD-375 plus T1-T4) with a coverage check, the new upstream BD-193 (amb_, GATE-CORE-18) and the transitive providers BD-162 and BD-132. Rewrote the short fields.
- BD-254 (fpl-bd-254-qanl): moved the service to its plan home, `fpline-gym-shadow` (§29 object index), with scorer-side custody in `fpline-gym-scored`. Removed the misapplied FPLINE-REF-409, which refuses §22 restricted-lane consequence products, and recorded the missing OPEN-GYM-16 code for the lead. Added 614 ReplayMismatch, the licence run-manifest refusal (ANTIGOAL-014), GATE-GYM-CHALLENGE-01's §52.3 fallback and GATE-CORE-21's bounded-null clause. Added the "correlated outages" family that §31.9 lists. Resolved P-B10-04 as a conditional-generator table with no hard edges. Gave full paths for probe_am49_compatible.py and audit_am45_observation_operator.py, which the enrichment cited by bare name. Added the E-WORDING exploit. Corrected RISK-11's likelihood from M to L and corrected OPEN-CORE-17's default wording (the enrichment added "until GATE-GYM-CHALLENGE-01 closes it", which the plan does not say). Labelled invented counts [DESIGN]. Added a Children list (T1-T4; T4, the test bead, still needs an id). Rewrote the short fields.
- BD-256 (fpl-bd-256-vky5): inlined §16.3.10's typed contract-design surface. Corrected the eight §27.14 search dimensions: the enrichment listed the deliverability envelope as a dimension and dropped "escrow and staged diligence". Corrected 790-794, which are certificate and abandonment codes, not undue discrimination, and changed 624 to 623 GymNumberAsEvidence. Added refusals 106, 222, 201, 203, 728, 729, 730, 286, 290 and 291, and the L1 and L2 input lists from the §27.14 stage table. Added the c02, c04, c09, c17 and c19 known answers, the undue-discrimination code gap, the edge analysis for BD-185 and BD-165 (both transitive) and BD-258 (not added), and a Children list (BD-378 plus T1-T2). Rewrote the short fields.

<!-- F4 -->
- BD-249 (fpl-bd-249-76sf): rewrote the body, acceptance and notes.
  - Fixed: the gym-tier activation order was attributed to D-23. It comes from §31.5; D-23 is the post-episode audit rule.
  - Fixed: OPEN-MKT-1's default now follows §54.4: only operations with a recorded compatible grant under §47.5, otherwise unavailable. §15.10's "private use only" is noted alongside.
  - Fixed: the 3xx/301 refusal claim is replaced by §15.4's statement, which names the block only. Added 702, 187 and 206.
  - Fixed: literal tolerances (1e-9) are replaced by tolerances.toml rows (INV-COUP-05).
  - Added: the `cond:OPEN-MKT-3` closure semantics (§51.10).
  - Added: the §42.3 layer constraint on `fpline-hub`, whose only dependency is `forecast`.
  - Added: INV-COUP-01 and -02 for the independent solver.
  - Added: the union of the §15.8 and §52.3 GATE-MKT-03 lists.
  - Added: the K set from the c22 script (500 to 900, with the nonbinding case 800 → 900).
  - Added: what OPEN-MKT-2's default means for AUD-MANIP.
  - Added: GATE-CAPX-01 reads the scope limitation by record only, never by an edge (firewall).
  - Added: a Children section (BD-377 and two proposed M4 tasks).
- BD-261 (fpl-bd-261-yq9r): rewrote the body, acceptance and notes.
  - Fixed: the checker's R failure. The id `GATE-MKT-03-M6` does not exist; the plan's wording is GATE-MKT-03's "M6 program stage" (§52.3).
  - Fixed: RISK-36's likelihood is M, not H.
  - Fixed: refusal names now match §7.6: 201 NoClaimInDomain, 203 OutsideValidity, 132 RungOutsideValidity, 490 SurgeAllowanceExceeded, 135 BeyondMachineLimits.
  - Fixed: the unqualified-envelope negative test now expects 203, not 201. §16.3.1 keeps 201 for a missing envelope.
  - Fixed: the plan's `dve_` fields (§16.2) are now listed apart from the enrichment's extensions.
  - Added: GATE-CMP-RESP-01's synthetic-oracle scope and OPEN-HYD-8.
  - Added: the §42.3 layer constraint, and the AM-37 binding.
  - Added: symmetric and asymmetric shared-station clearing fixtures. The enrichment's "a pipe-only expansion changes nothing" holds only when branch demand is symmetric.
  - Changed: the M6 multi-system campaigns now sit with BD-227 (delivery). The pairing interface stays in scope.
  - Added: proposed children.
- BD-255 (fpl-bd-255-5s0n): rewrote the body, acceptance and notes.
  - Fixed: refusal 343 is RestrictedClass (L4 material, INV-DATA-05), not the code for protected EIA-191 data. It is replaced by 202 NotObservable on a `not_observable{withheld}` cell; this mapping is a DESIGN item, listed below.
  - Fixed: refusal names now match §7.6 (203, 230, 132, 170, 171, 775–779).
  - Added: S2 must keep GATE-STOR-01 parity (the "Qualifies" column of §20.2's S2 row).
  - Added: KA-STOR-03's M6 kill column.
  - Added: the 2.6499 versus 10.0000 Bcf case assumes constant Z. S2 with real Z must not be forced to reproduce it.
  - Added: the StorageLink flow-set interface (§13.12).
  - Added: under the D-12 default, GATE-STOR-03 can run only on an admitted public series.
  - Added: the §42.3 constraint on Cushion's dependencies.
  - Added: a Children section (BD-379 and two proposed M6 tasks).

<!-- F6 -->
- BD-251 (fpl-bd-251-lei8): corrected refusal 481 (OtConformanceClaim, not "non-one-way transport"); replaced the
  blanket "305 for any real-operator run" with mode-specific plan-backed mappings (305 in G per §44.3's "G is
  synthetic-only"; 344 GrantConditionsExceeded in S/L per §47.5; 350 OperatorDataOutsideLane for raw operator
  data); added the exact §44.3 rows (classes, effects, modes), the IW-10 `check` twin of `pack register`, and
  `survey raw register`'s human-only / no-MCP / G→305 rule (so the synthetic e2e registers in S); made `pack verify`
  (compute, effect none) return a value that the consuming gate's `gtr_` cites as a prerequisite witness instead of a
  status written by Survey; added the signature-envelope and reproducible keyed-PRF salt requirements that the
  GATE-DATA-10 rerun rule implies (the enrichment's "deterministic signature stays identical" claim was wrong once the
  signing instant is signed); added refusals 246, 250, 251; both candidate first tasks qualified on synthetic data so
  OPEN-DATA-11's choice needs no format change; added a Children list (BD-380 + proposed M4 child tasks); exact
  INV-DATA-05 class list; OPEN-FSIM-LICENSE rider carried in pack builds.
- BD-262 (fpl-bd-262-mqd7): made the dormant path explicit and testable (typed refusals 344/305/350, the `check` twin as
  a six-item precondition report, the `cond:OPEN-OPERATOR-SHADOW` `record` fallback, denial/expiry/narrower-approval
  invariance); added §51.10's "approved scope needs its own PASS" as a GATE-DATA-10 partner-run stage; bound the
  GATE-DATA-10 PASS precondition to the exact code digest; replaced the invented log gate id "X05-PARTNER-RUN" with
  `GATE-DATA-10` plus a stage key; quoted OPEN-SOC-AI's exact default; added 561 stale-witness, 301, 346, 481
  (corrected), 250, 251; replaced the persisted `ConsumingGateHandoff` record with `gtr_` witnesses (no new record or
  verb needed); removed the misattributed OPEN-MEAS-5 (it prices P-23 field tests) and added OPEN-GYM-17, OPEN-HYD-8;
  noted the conditional consuming-gate dependency on BD-246.
- BD-250 (fpl-bd-250-9xm0): moved `avt_` to `fpline-gym-reallane` and the synthetic reviewer generator to
  `fpline-gym-scored` (Part IV crate map; personas and seeds are scorer-sealed); stated that GATE-GYM-ADVISE-01 (kind K)
  qualifies estimators, not effects; withdrew the misused 411 (DeviationPreconditionsUnmet) and the 307 misuse; kept
  223 and 305 as marked mappings; added 108 EditNotSupersede, 623 GymNumberAsEvidence, 624 TransferWithoutValidity;
  corrected the AM-44 randomness wording (OS CSPRNG + keyed PRF for secrets, Philox only for reproducible streams);
  made the planted-effect fixtures consistent (constant-effect ITT 0.65 × −18% = −11.7%; heterogeneous truth from sealed
  potential outcomes); marked the specific ITT form and the Wald adopter estimator as DESIGN; replaced the
  non-vocabulary verb `analyze` with a closed-vocabulary proposal; recorded the T6 dependency gap; Children list
  (BD-382).

<!-- F7 -->
- BD-252 (fpl-bd-252-vptx). The body was rewritten (2,556 → 4,702 words) and the AC and notes reset.
  - **Refusals.** Fixed REF-607. The enrichment called it "unscreened fast liquid valve closure"; §7.6 defines 607 as UnmodelledChannel, and the fast-closure case is REF-137 FastTransientUnscreened. Added 122, 133 (StepAboveRungLimit), 139, 230 (unmet window termination criterion, §13.15), 408, 431 (StaleValveAsIsolated, §23.6), 432 (ReportabilityDownward), 433 and 614 (ReplayMismatch).
  - **Crates.** Moved valve and pump coastdown from `fpline-console` to the hydraulics crates: per §13.10 the valve τ(t) and pump WR² run-down are MoC boundary conditions.
  - **Invented fields.** `opening_geometry` and `IsolationReceipt` were invented `ReleaseEvent` fields; they are relabelled as carried by the trajectory and `achieved_isolation_ref`. The exact §24.6 field list is inlined.
  - **Sources and fixtures.** Corrected the counterexample source: §24.4 cites `p12_spill_ledger.py`, the register cites `r5_numeric_claims.py`. Added the full p12 numbers (79.81 vs 19.56 m³, 70 vs 50 m³, 15.6/19.6/27.6/43.6 m³) and the p14 numbers (0.234→0.173, 0.305→0.190, pooled 0.265→0.299).
  - **Inlined material.**
    - §23.9's 191.3 and 195.50 criteria, the three-valued automaton and the planned-blowdown exclusion.
    - Q1's five bins.
    - The §13.10 window lifecycle and termination criterion.
    - The choked-flow equation with units.
    - §23.6's handover ("once GATE-BLOW-03 passes, that receipt is a segment of the trajectory").
  - **Firewall.** Added a firewall rule: BD-222's LDS environment must keep its own release path. Added a firewall acceptance check.
  - **Structure.** Added a Children list with coverage and a proposed `fpline blowdown event show` read verb.
  - **OPENs.** Added OPEN-SAFE-14 (a program OPEN under §55.12), OPEN-HYD-7, OPEN-SAFE-13 and OPEN-HYD-3. Added tests for the planned blowdown, stale-valve isolation and the threshold metamorphic. KA-BLOW ownership was misattributed and is now corrected: -01/-02 to BD-166 (fixture BD-205), -03 to BD-206, -04 to BD-212.
- BD-253 (fpl-bd-253-qo73). The body was rewritten (2,408 → 3,716 words) and the AC and notes reset.
  - **STATREV review.** It is now an owned deliverable of this bead. BD-234's M2 record explicitly excludes GATE-HOOP-SEV-01, and the GATE-GYM-STATREV-01 scope (AM-36–AM-45, AM-48, AM-49) does not include it. The audit-family protocol is inlined.
  - **Kill.** Removed "> 2 SE disagreement with ordinary MC" from the kill. §24.9's kill is persistent degeneracy or exact-case disagreement only; MC disagreement fails the gate run.
  - **ESS.** The enrichment's invented `ESS/N < 0.01` threshold would withhold the plan's own correct p18 estimate. The diagnostic is redefined on h·w, using a polish rerun of p18: raw ESS 123 (0.06%), h·w ESS 21,497, the IS estimate −1.65 SE from exact, plain MC 1.5×10⁻⁵.
  - **Crates.** The resampling driver moves to `fpline-gym-world`, because Hoop cannot depend on the episode engine.
  - **Refusals.** Names fixed: 618 BannedWording; 623 GymNumberAsEvidence; 624 TransferWithoutValidity. Added 615, 616 and 617, with the mappings flagged as DESIGN. RISK-61's description is corrected.
  - **New material.** Added the AM-38 harm-roster interaction and made the frontier and isolation rules testable: bitwise D-25/rank/G invariance, closure checks, `Withheld{GateNotPassed}` and 616 for a rank citing severity. Inlined the D-25 compensator formula and the R1 AM-06 / R2 AM-24 provenance. Added a Children list (6 proposed children for the M6 round).

<!-- F8 -->
- **BD-257** (fpl-bd-257-c8b1): full rewrite.
  - **Refusal codes** corrected to their §7.6 and §12.10 names:
    - 203 → 123 `OutsideEosDomain` for out-of-domain requests;
    - added 124 `PhaseMismatch`, 136 `SlackLineOrNpsh`, 183, 618, 623 and 624;
    - the old "624 for real-world repurposing" is replaced by 623 (a gym number cited in a live artefact) and 624 (transfer wording).
  - **Equations and invariants.**
    - The invented reversal formula ("−f·(|u|·u)/(2D), K_T ≥ 0") is replaced by §13.10's signed L1 equation and its −808 kPa fixture (KA-HYD-08, P-04).
    - The INV-LIQ-01 property ("total parcel volume conserved exactly") was wrong. It is split into §13.10's per-parcel TARGET and INV-LIQ-01's segment-month balance within meter uncertainty.
  - **Interfaces.**
    - Added the verbs that exist in the plan: `assay liquid-props run` and `openseason stage run`.
    - Added the boundary rule between existing-liquids rows and pack rows, and the pack status record [DESIGN, proposed at polish PR1].
    - Mapped the repurposing arms onto `cpg_`, the `abn_` convert path (§27.7) and `xop_`.
  - **Structure.**
    - Added the Children subsection (BD-383, plus the proposed M5 tasks).
    - Added the KILL-MEDIUM check that the M0–M4 gate-record digests are byte-equal after withdrawal.
    - Confirmed BD-218 as §55.12's "capital records (M4)".
    - Stated that infrastructure is shared but evidence never is.
    - Rewrote the AC and notes.
- **BD-259** (fpl-bd-259-bs6y):
  - Relabelled the unsourced hydrogen physics as [UNV, background]: HHV of about 325 Btu/scf, the three-times volume, the μ_JT "negative warming" claim (now softened), and ASME B31.12.
  - Corrected the binding scope from "M0–M6 GATE-DLV" to AM-51's "any M0–M4 gate".
  - Changed 203 to 123. Confirmed that 132 `RungOutsideValidity` is correct for map domains (§13.7). Added 623.
  - Replaced the invalid "≤10⁻⁸ continuity as x_H2 → 0" invariant with exact same-law and pack load/unload metamorphics.
  - Made the `EQSET` row conditional (§43.2; AM-51's D-15 scope).
  - Added the children plan, the digest-equality withdrawal check and the reason for declining the edge. Rewrote the AC and notes.
- **BD-260** (fpl-bd-260-tz7j):
  - Relabelled the critical-point, impurity, decompression and Battelle statements as [UNV, background].
  - Corrected the binding scope to M0–M4. Changed 203 to 123 and 124. Added 130 `NewtonNonConvergence` for near-critical solves.
  - Marked `EQSET-CO2-DENSE` as a name proposed at enrichment.
  - Added the event-window rule (a KILL-EXPLICIT-WORLD analogue, with 230 withholding) and a constant-storage seeded mutation.
  - Separated the D-16a completeness AC from the gate pass rule. Added the Part 195 and F 7000-1.1 citation (§28.2).
  - Added the children plan and the reason for declining the edge. Rewrote the AC and notes.

## 2. Beads created

| Plan id | br id | Serves | Why |
|---|---|---|---|
| BD-372 | fpl-bd-372-w08t | BD-244 | GATE-SPEC-01 seeded-regression ([fault]) and independent-oracle suite: 5 seeds one at a time, owning-object attribution, dependency receipt, KILL-SPEC ledger; rule-9 BD-042 edge |
| BD-373 | fpl-bd-373-dwi6 | BD-258 | GATE-TRF-06 M4-stage known-answer suite: three checks on the full law-based refusal set, source-change reviews, unresolved safety, failure isolation; rule-9 BD-042 edge |
| BD-374 | fpl-bd-374-uxzl | BD-246 | [KA] GATE-GYM-RESPONSE-01 synthetic-stage suite (§34.9 fixtures F1-F10 on the synthetic oracle); rule-9 BD-042 edge; X-02's first gate |
| BD-375 | fpl-bd-375-su5b | BD-247 | [KA] GATE-CORE-20 battery (10-D cases C1-C5, planted reversing-world battery C6, AM-41 controls C7-C8) as BD-247's gate test child; rule-9 BD-042 edge; BD-247 integrates it |
| BD-376 | fpl-bd-376-des4 | BD-248 | [KA] GATE-MEAS-DESIGN-01 (gym) suite on held-out seeded worlds (five §52.3 pass conditions, per-class diagnostics fallback); rule-9 BD-042 edge; P-23's gate |
| BD-377 | fpl-bd-377-fvwz | BD-249 | [KA] GATE-MKT-03 suite (independent reference clearing in fpline-coupon, the union of the §15.8/§52.3 checks, impact test, cond:OPEN-MKT-3 closure paths); rule-9 test bead depending on BD-042; P-B10-14 item 2 |
| BD-378 | fpl-bd-378-7x7f | BD-256 | [KA] GATE-CAPX-03 (every L1 candidate), GATE-CAPX-04 (KA-CAPX-06 inside L2 plus auction fixture) and KILL-CAPX-LAB suite as BD-256's gate test child (merges P-B10-11 items 2 and 4); rule-9 BD-042 edge; BD-256 integrates it |
| BD-379 | fpl-bd-379-i6lf | BD-255 | [KA] P-24 upper-rung validation (S2 three public fields per storage type, R2 one public plant, KA-STOR-03 M6 withholding, GATE-STOR-03 admitted-dataset and not-attempted paths); rule-9 test bead depending on BD-042; P-B10-12 item 3 |
| BD-380 | fpl-bd-380-v2cr | BD-251 | Gives BD-251's qualifying gate GATE-DATA-10 its own [fault] test bead with a direct BD-042 edge (rule 9) |
| BD-381 | fpl-bd-381-t1zc | BD-252 | GATE-BLOW-03 gate suite ([e2e]) for X-06's release-and-response engine; carries the rule-9 BD-042 edge; BD-252 integrates it |
| BD-382 | fpl-bd-382-0pam | BD-250 | Gives BD-250's qualifying gate GATE-GYM-ADVISE-01 its own [KA] test bead with a direct BD-042 edge (rule 9) |
| BD-383 | fpl-bd-383-udhg | BD-257 | [KA] GATE-MEDIUM-LIQ-01 gate suite (mechanism tests vs independent references, repurposing comparison on synthetic company worlds, KILL-MEDIUM withdrawal with M0-M4 gate-digest equality); rule-9 BD-042 edge; BD-257 integrates it |

<!-- F1 -->
- BD-372 (fpl-bd-372-w08t), serves BD-244: `[fault]` GATE-SPEC-01. It runs the five seeds one at a time, checks owning-object attribution, the clean baseline, dependency-receipt set equality and one independent oracle per family, and writes the KILL-SPEC ledger.
- BD-373 (fpl-bd-373-dwi6), serves BD-258: `[KA]` GATE-TRF-06 M4 stage. It runs the three checks on the full refusal set, plus source-change reviews, unresolved safety, failure isolation and retirement telemetry.

<!-- F2 -->
- BD-374 · fpl-bd-374-uxzl · serves BD-246 · [KA] GATE-GYM-RESPONSE-01 synthetic stage (labels m3,wp-31,lane-program,polish-pr1; p3).
- BD-376 · fpl-bd-376-des4 · serves BD-248 · [KA] GATE-MEAS-DESIGN-01 (gym) (labels m4,wp-31,lane-program,polish-pr1; p3).

<!-- F3 -->
- BD-375 (fpl-bd-375-su5b), serves BD-247: [KA] GATE-CORE-20 certificate battery. Cases C1-C8 each give the input role, schema, locator, comparator and expected disposition, per §57.1. It includes the planted reversing-world battery, checked by an independent enumeration oracle, and §57.2 logs. Labels m3,wp-31,lane-program,polish-pr1; p3.
- BD-378 (fpl-bd-378-7x7f), serves BD-256: [KA] GATE-CAPX-03, GATE-CAPX-04 and KILL-CAPX-LAB suite. It covers every L1 candidate, KA-CAPX-06 inside the L2 search, the auction fixture, seeded invented-surplus mutations and the hindcast flip-margin test. Labels m6,wp-31,lane-program,polish-pr1; p3.

<!-- F4 -->
- BD-377 (fpl-bd-377-fvwz), serving BD-249: the [KA] GATE-MKT-03 suite. Labels m4, wp-31, lane-program, polish-pr1; priority 3.
- BD-379 (fpl-bd-379-i6lf), serving BD-255: the [KA] P-24 upper-rung validation. Labels m6, wp-31, lane-program, polish-pr1; priority 3.

<!-- F6 -->
- BD-380 · fpl-bd-380-v2cr · serves BD-251 · [fault] GATE-DATA-10 suite on synthetic Hydrotest known-answer data
  (seven seeded faults, signed-incomplete run, rerun identity, negative probes).
- BD-382 · fpl-bd-382-0pam · serves BD-250 · [KA] GATE-GYM-ADVISE-01 on synthetic reviewer populations with a planted
  effect (constant and heterogeneous fixtures, three refusals, logging separation).

<!-- F7 -->
- BD-381 (fpl-bd-381-t1zc) serves BD-252. It is the [e2e] GATE-BLOW-03 suite: the exact gas and liquid ledger, a latency-only bin shift, one-trajectory consumer agreement and window termination. Labels: m4, wp-31, lane-program, polish-pr1; priority 3; type test. It carries the rule-9 BD-042 edge.

<!-- F8 -->
- **BD-383** (fpl-bd-383-udhg): test, `[KA]`, serves BD-257. It is the GATE-MEDIUM-LIQ-01 suite:
  - the mechanism battery against independent references;
  - cross-medium non-reuse probes;
  - the three-arm repurposing comparison on synthetic company worlds;
  - KILL-MEDIUM withdrawal, with byte equality of the M0–M4 gate-record digests.

  Labels: m5, wp-31, lane-program, polish-pr1. Priority 3.

## 3. Edges added

- Total: 64 new `blocks` edges touching B10, and 0 removed (computed against `snapshots/issues-pre-pr1.jsonl`). Of these:
  - 12 epic -> new test bead;
  - 12 new test bead -> BD-042 (rule 9);
  - 36 new test bead -> fixture or contract providers;
  - 4 new epic upstreams: BD-244 -> BD-165, BD-244 -> BD-243, BD-245 -> BD-258 and BD-247 -> BD-193.
- Firewall: after the edges were added, the dependency closures of BD-107, BD-184, BD-204, BD-215, BD-223, BD-226 and BD-231 contain no WP-31 bead. The checker reports 0 cycles.
- P-B10-01 is resolved without edges: every one of the 20 epics already reaches BD-042 transitively, and each new test bead carries a direct BD-042 edge.
- Proposals declined, with reasons:
  - P-B10-02 for BD-185 and BD-165, P-B10-05 and P-B10-06: already transitive.
  - P-B10-02 for BD-258: optional; offered to the lead.
  - P-B10-03 (BD-263 -> BD-242): no ranked response claim.
  - P-B10-04 (BD-254 hard edges): §31.9 admits each family when its generator qualifies.
  - P-B10-08 (BD-259 and BD-260 -> BD-257): rule-6 freeze semantics, L5-06 and the per-pack KILL-MEDIUM.

<!-- F1 -->
- BD-244 -> BD-165 (fpl-bd-244-xu8x -> fpl-bd-165-21kj). §42.6 and §55.12 say X-01 needs legal propositions at M1–M2, and BD-165 holds GATE-TRF-06's M1 `lpr_` rows. BD-189 does not reach BD-165.
- BD-244 -> BD-243 (-> fpl-bd-243-2u82). GATE-SPEC-01 reuses §0.9's three seeds owned by BD-243, and §55.12 names "GATE-SPEC-02's bundle".
- BD-244 -> BD-372 (-> fpl-bd-372-w08t). The epic integrates its gate test.
- BD-245 -> BD-258 (fpl-bd-245-0b8p -> fpl-bd-258-yujq). §19.6.1 makes C-21 generate the glossary, Appendix J and gate text, so X-01 consumes that one renderer (P-B10-07). C-21 is not a program and must not depend on killable X-01.
- BD-258 -> BD-373 (-> fpl-bd-373-dwi6). The epic integrates its gate test.
- BD-372 -> BD-042, BD-243, BD-143, BD-139, BD-189, BD-165, BD-176, BD-206 (fpl-bd-206-mrcx). These are rule 9 plus the seed and oracle suppliers; BD-206's GATE-EOS-NIST is the "EOS oracle" that §42.6 names.
- BD-373 -> BD-042, BD-165, BD-189. These are rule 9 and GATE-TRF-06's M1 and M2 legs.

<!-- F2 -->
- BD-374 (fpl-bd-374-uxzl) -> BD-042 (fpl-bd-042-c2s): rule 9 (§57.7).
- BD-374 -> BD-213 (fpl-bd-213-i1xj): the synthetic oracle runs on Linepack in the world engine (§55.12 X-02 deps).
- BD-374 -> BD-133 (fpl-bd-133-zcd): VOI estimator for the zero-decision-value fixture (§34.9; §52.3).
- BD-246 (fpl-bd-246-ku2f) -> BD-374: the epic integrates its gate test.
- BD-376 (fpl-bd-376-des4) -> BD-042: rule 9.
- BD-376 -> BD-198 (fpl-bd-198-wnqu): E2 posteriors and the §14.9 observation-design check (§14.19; §55.12 "E2 (M2)").
- BD-376 -> BD-209 (fpl-bd-209-1hqm): the R2 twins (M3).
- BD-376 -> BD-218 (fpl-bd-218-3ci8): the M4 gym v2 where the gate runs.
- BD-376 -> BD-247 (fpl-bd-247-evqx): the unresolved partition that triggers the compiler.
- BD-248 (fpl-bd-248-eorr) -> BD-376: the epic integrates its gate test.
- Not added: BD-263 -> BD-242 (P-B10-03). The planner on the synthetic fixture makes no ranked TRK-SCHED-01 response claim; §55.12 needs BD-242 "only for a ranked response claim", and §34.9 runs the planner on the synthetic fixture.

<!-- F3 -->
- BD-375 (fpl-bd-375-su5b) -> BD-042 (fpl-bd-042-c2s): rule 9 (§57.7).
- BD-375 -> BD-198 (fpl-bd-198-wnqu): §14.9 E2 posteriors and the KA-MEAS-01 worlds, a §10.6 stage-1 dependency.
- BD-375 -> BD-133 (fpl-bd-133-zcd): the VOI estimator for the zero-decision-value case.
- BD-375 -> BD-193 (fpl-bd-193-8giq): the AmbiguityContract that GATE-CORE-18 qualifies ("M2 (BD-193)", §52.3).
- BD-247 (fpl-bd-247-evqx) -> BD-193 (fpl-bd-193-8giq): INV-CORE-31 requires every `dsc_` to name its ambiguity contract (§10.6, §10.7), and BD-247 could not reach BD-193 before.
- BD-247 -> BD-375: the epic integrates its gate test.
- BD-378 (fpl-bd-378-7x7f) -> BD-042: rule 9.
- BD-378 -> BD-218 (fpl-bd-218-3ci8): L0's KA-CAPX-04..06, aqc_/acq_ and the GATE-CAPX-01 hindcasts (§27.14 L0 row).
- BD-378 -> BD-189 (fpl-bd-189-y1xq): the C-01 basis-linked fixtures (AM-50, KA-TRF-03) and C-21's M2 leg.
- BD-378 -> BD-140 (fpl-bd-140-e7g): the C-04 envelope (KA-CAP-04).
- BD-378 -> BD-222 (fpl-bd-222-0n26): the C-09 vintaged make-up lots (KA-CAP-06).
- BD-256 (fpl-bd-256-vky5) -> BD-378: the epic integrates its gate test.
- Not added (P-B10-02, P-B10-04):
  - BD-256 -> BD-185 and BD-165: both are already transitive.
  - BD-256 -> BD-258: the plan maps C-21 to BD-165 and BD-189.
  - BD-254 -> BD-219, BD-222, BD-249 and BD-258: §31.9 admits each structural family only "after their own generators qualify". A hard edge would block stage 2 on other beads, and for BD-249 on another program.

<!-- F4 -->
- BD-377 → BD-042 (fpl-bd-377-fvwz → fpl-bd-042-c2s): rule 9 (§57.7).
- BD-377 → BD-216 (fpl-bd-377-fvwz → fpl-bd-216-hdyq): the recontracting value that check (d) uses (§15.8).
- BD-377 → BD-193 (fpl-bd-377-fvwz → fpl-bd-193-8giq): the forecast record and, through BD-163, the MarketDraw price-mode schema (§15.9 M1).
- BD-377 → BD-209 (fpl-bd-377-fvwz → fpl-bd-209-1hqm): the M3 physics in §55.12's X-04 dependencies.
- BD-249 → BD-377 (fpl-bd-249-76sf → fpl-bd-377-fvwz): the epic integrates its gate suite.
- BD-379 → BD-042 (fpl-bd-379-i6lf → fpl-bd-042-c2s): rule 9.
- BD-379 → BD-222 (fpl-bd-379-i6lf → fpl-bd-222-0n26): S1 and R1, `sab_`, KA-STOR-03's M4 cases and GATE-STOR-01's field items (§20.5).
- BD-255 → BD-379 (fpl-bd-255-5s0n → fpl-bd-379-i6lf): the epic integrates its validation suite.
- No new upstream edges on the epics:
  - P-B10-06 (BD-255 → BD-206 and BD-209) is already transitive.
  - BD-262 is deliberately not upstream of BD-255. It is a conditional partner run, and GATE-STOR-03 reads an admitted dataset by record.

<!-- F6 -->
- BD-380 (fpl-bd-380-v2cr) -> BD-042 (fpl-bd-042-c2s): §57.7 rule 9.
- BD-380 -> BD-213 (fpl-bd-213-i1xj): Hydrotest known-answer worlds (§50.11 M4 dependency; §55.12 X-05 row).
- BD-380 -> BD-050 (fpl-bd-050-laj): Survey CAS intake, RawObjects, receipts (§50.11 "§47.5 grants, §47.6 timestamps").
- BD-251 (fpl-bd-251-lei8) -> BD-380: the epic integrates its gate test.
- BD-382 (fpl-bd-382-0pam) -> BD-042: rule 9.
- BD-382 -> BD-149 (fpl-bd-149-e8u): approver ensemble / personas (§36.8 "the approver ensemble (M1)").
- BD-382 -> BD-221 (fpl-bd-221-s9bd): §55.12 E-18 dependency "gym v2 validity work"; D-26 registration machinery.
- BD-250 (fpl-bd-250-9xm0) -> BD-382: the epic integrates its gate test.
No other edges: every infrastructure bead the three epics use (BD-019 wording lint, BD-049 grants, BD-146, BD-157,
BD-193, BD-023) is already transitively upstream (checked with reach.py).

<!-- F7 -->
- BD-381 → BD-042 (fpl-bd-381-t1zc → fpl-bd-042-c2s). Rule 9, §57.7: a test bead depends on the log harness.
- BD-381 → BD-212 (→ fpl-bd-212-tma2). The KA-BLOW-04 liquid ledger fixtures, the L2 windows and GATE-LIQ-EVENT-01 (§24.9: "At M3 … GATE-LIQ for liquids, and KA-BLOW-03/04").
- BD-381 → BD-222 (→ fpl-bd-222-0n26). The LDS environment and Blowdown gym (§24.9: "At M4: the LDS environment and SimHuman").
- BD-381 → BD-219 (→ fpl-bd-219-514n). GATE-HOOP-HAZ-01 and the Hoop consumer (§24.9 M4 dependency).
- BD-252 → BD-381 (fpl-bd-252-vptx → fpl-bd-381-t1zc). The epic integrates its gate suite (the M2 pattern: BD-204 → BD-237).
- Not added: P-B10-05 (BD-252 → BD-206 / BD-209), which is already transitive. No edge to BD-218: §24.9 names no gym-v2 dependency.

<!-- F8 -->
- BD-383 → BD-042 (fpl-bd-383-udhg → fpl-bd-042-c2s): rule 9, the logging harness.
- BD-383 → BD-212 (→ fpl-bd-212-tma2): the D-16 engine, plus the KA-HYD-08, GATE-LIQ, KA-MEAS-04 and GATE-LIQ-EVENT-01 fixtures and baseline digests (§55.6).
- BD-383 → BD-206 (→ fpl-bd-206-mrcx): GATE-EOS-NIST and the KA-FLU-08 admission matrix, with baseline digests (§55.6, row "BD-206, BD-207").
- BD-383 → BD-218 (→ fpl-bd-218-3ci8): the synthetic company worlds and capital records for the repurposing comparison (§1.10, §55.12).
- BD-257 → BD-383 (fpl-bd-257-c8b1 → fpl-bd-383-udhg): the epic integrates its gate suite.

## 4. Proposals for the lead

- **Housekeeping (coordinator error).** A shell redirect mistake by the B10 coordinator created 15 stray files in the project root: `009 165 185 206 209 212 213 216 218 219 222 242 243 249 258`. Each is 260 bytes or less and holds reachability-script output. Under RULE 1 they were not deleted. Please remove them, or approve their removal.
- **Missing test beads (ids exhausted at 12).** The 12 ids were spent one gate test bead per program. These epics still have no gate test child; give each one at its milestone planning round:
  - BD-245: Appendix G.1 seeded regressions and zero drift;
  - BD-254: GATE-GYM-CHALLENGE-01 and GATE-CORE-21, [fault];
  - BD-263: the planner acceptance, [e2e];
  - BD-261: GATE-MKT-03's M6 stage, [KA];
  - BD-253: GATE-HOOP-SEV-01;
  - BD-262: the partner-run receipt, coverage and release;
  - BD-259: GATE-MEDIUM-H2-01;
  - BD-260: GATE-MEDIUM-CO2-01.

<!-- F1 -->
- An edge outside the batch: BD-189 -> BD-165. GATE-TRF-06's M2 leg extends the M1 leg's `lpr_` registry, yet BD-189 does not reach BD-165.
- A §44.3 / `registries/verbs.toml` row for `fpline tariff proposition show <lpr_> --as-of <date>`. §19.10 lists it as class `read`, but grep finds no §44.3 row (GATE-VERBS-01).
- A new `[fault]` test bead for BD-245, "Appendix G.1 fifteen-row seeded regressions and zero-drift views" (depends on BD-042; BD-245 depends on it). No id was left.
- Confirm the non-7xx law-based refusals in GATE-TRF-06's M4 set (301, 321, 411, 490 proposed).
- Decide whether BD-258 should depend on BD-216, BD-218 and BD-222, the M4 delivery epics that implement 720–730, 790–794 and 775–779. No edge was added, because rows can precede their firing code.
- Redundancy, none removed: BD-244's direct edges to BD-139, BD-143, BD-165, BD-176, BD-189 and BD-243 are now also implied through BD-372. Keep them, since they mirror §55.12, or prune them at the lead's discretion.

<!-- F2 -->
- Verb rows (P-B10-16): no §44.3 verb reads `ivq_` or runs/shows an X-02 experiment plan. Proposed: `fpline gym response show <ivq_>` (read, none, G; S,L→305; §34.9; M3) and a planner entry point (`fpline gym response plan run`, compute, none, G; or a planner option on `fpline manifold voi run`), via ADR (the verb vocabulary is closed; "show" and "run" are already in it).
- Test bead for BD-263 (no id left in B10): an `[e2e]` planner-acceptance test (ranking, scripted-controller execution, measured [0.389,0.611]→[0.557,0.611] reduction, Shadow-mode prepared-request path), depending on BD-042, BD-246/BD-374, BD-247 and BD-248/BD-376; BD-263 should depend on it.
- Layering (P-B10-15): the lead chooses between (a) a plain finite signal-model value type in fpline-claim, produced by fpline-prover and valued by fpline-decide, composed in fpline-gym-world (gym) and fpline-service (GSL); or (b) a VOI trait in fpline-claim implemented by fpline-decide. Both keep L-1 acyclic and add no crate. The same composition question applies to BD-263's planner.
- Edge outside the batch, no action needed: BD-221 (M4 delivery) reads ivq_ from BD-246 and BD-242 "else it is not published"; having no edge is correct (firewall). Noted for the lead's closure check.

<!-- F3 -->
- BD-254 needs its gate test bead (T4). It is a [fault] bead for the GATE-GYM-CHALLENGE-01 and GATE-CORE-21 battery plus the dsc_/ivq_ revocation checks; it depends on BD-042, and BD-254 depends on it. No PR1 id was left, because B10 spent one id on the first gate of each program.
- When BD-254's structural-family tasks are created at the M5 round, each should depend on its generator:
  - compressor map: BD-242;
  - defect dependence and correlated outages: BD-219;
  - reporting selection: BD-222, and BD-252;
  - tariff applicability: BD-258;
  - market response: BD-249;
  - publication process: BD-221.
- An optional edge BD-256 -> BD-258, if the lead wants L1's legality-first refusals to require GATE-TRF-06's full lineage. The plan does not require it.
- P-B10-16: register `fpline gym challenge run|show <wcx_>` by ADR as a G-only row (compute/read; effect none), or confirm that the service stays scorer-internal with no verb.
- Assign §7.6 codes for the OPEN-GYM-16 export guard and for a term that needs undue discrimination (see Plan defects).
- §57.5 BD-256 row: add BD-185 to Depends on, to match §55.12. No graph change is needed because the edge is transitive.

<!-- F4 -->
- Decompose BD-249's gym endogenous-price tier as a child at M4's planning round. That child should depend on:
  - BD-218 (fpl-bd-218-3ci8), gym v2 with the capital tasks;
  - GATE-GYM-AUDIT-01's producer, once M2's decomposition names one (§57.8 lists GATE-GYM-AUDIT-01 among the ids that have no producer yet).

  The edges belong on the child, not the epic, so that GATE-MKT-03 (a Part III gate) does not wait on gym v2.
- BD-261 has no test bead, because the ids were spent one per program. At the M6 planning round, create a `[KA]` test bead for GATE-MKT-03's M6 program stage with certified envelopes:
  - it depends on BD-042, BD-377 (to reuse its harness), BD-242 and BD-216;
  - BD-261 depends on it;
  - add tasks for an envelope compiler and for the clearing extension.
- Child tasks for BD-249 (P-B10-14):
  1. the fpline-hub clearing module;
  2. the gym tier (pairing and AUD-MANIP).
- Child tasks for BD-255 (P-B10-12):
  1. the S2 reservoir models and StorageLink;
  2. the R2 curves and election evaluator.
- P-B10-17: the struct names `ClearingResult` and `CoupledClearingResult` and their schema ids stay `[DESIGN, proposed at enrichment]`. They need a decision in ids.toml and fpline-formats before M4.

<!-- F6 -->
- **Verb rows for `avt_` (P-B10-16, corrected).** The enrichment's `fpline gym advise register|show|analyze` uses
  `analyze`, which is not in §44.3's closed verb vocabulary. Proposed instead: `fpline gym trial register <spec>`
  (prepare; record → `avt`; G at M4; S, L→305 while OPEN-GYM-15/OPEN-005 default), its IW-10 `check` twin,
  `gym trial show <avt_>` (read; none; GSL), `gym trial run <avt_>` (G only), `gym trial verify <avt_>` (compute; none).
  `trial` as a gym sub-noun needs the lead's/ADR's confirmation.
- **Refusal codes for GATE-GYM-ADVISE-01.** §36.8/§52.3 require three refusals (mandatory-act/prohibited-act/hard-duty/
  release-authority randomisation at registration; adopter-only analysis; outcome or analysis changed after
  registration) but §7.6 has no codes. Proposal: register three codes in the free 625–629 gym block (e.g.
  `AdvisoryDesignInadmissible`, `AdopterOnlyAnalysis`, `AnalysisChangedAfterRegistration`).
- **GATE-DATA-10 partner-run stage.** Register a `partner-run` stage of GATE-DATA-10 in `gates.toml`, class
  `cond:OPEN-OPERATOR-SHADOW`, producer BD-262, so §51.10's "approved scope needs its own PASS" has a stage key.
- **Pack suspension/reinstatement record.** §50.11 requires suspending all packs on an allowlist breach, but `pack
  verify` is compute (writes nothing) and no record verb exists. Proposal: `fpline survey pack withdraw <pack>`
  (record; authorized human; no MCP) for suspension, with reinstatement by registering a reviewed version; or an
  equivalent lead ruling.
- **Conditional consuming-gate edge.** If OPEN-DATA-11 selects the compressor-response task, BD-262's consuming gate is
  §34.9 real scope (BD-246). Not added as an edge (it would block the meter-reconciliation option); the lead may add
  BD-262 -> BD-246 once OPEN-DATA-11 is decided.
- **Dispatch note:** the coordinator's brief listed "KA-DATA-11 to -13" under §50.11; those ids are the fallback
  roster, right-spell panel and copula gates (§49–§50.10) and are unrelated to X-05.

<!-- F7 -->
- **GATE-BLOW-01 has no owning bead.** It is the gym balance-cell identifiability gate, M4 per §52.3 line 18636 and §24.8; it appears in no bead's title or body. It is a precondition for the balance cell that GATE-BLOW-03's consumer reads. Proposal: name it in BD-222 (the Blowdown gym), which is outside the batch.
- **BD-234 and P-B08-234-SEVERITY.** No bead or gate stage owns the M6 STATREV-family review of GATE-HOOP-SEV-01. BD-253 now owns commissioning it. The lead may prefer a registered later stage of GATE-GYM-STATREV-01 (see the plan defects).
- **Verb rows** [DESIGN, proposed at polish PR1]:
  - `fpline blowdown event show <event_id>` (read, none, G) for forensic replay and reviewers;
  - `fpline hoop severity show <event_class_id>` (read, none, G) for diagnostics and disposition.
  Both need §44.3 / `verbs.toml` rows (GATE-VERBS-01).
- **M6 planning round.** Six child beads are proposed for BD-253 (listed in its Children), including a [KA] GATE-HOOP-SEV-01 battery test bead. No ids are allocated in F7.

<!-- F8 -->
- **P-B10-08 declined as hard edges** (BD-259 → BD-257 and BD-260 → BD-257). Under §57.7 rule 6, a KILL-MEDIUM withdrawal of the liquid pack would freeze both downstream packs. That contradicts:
  - per-pack KILL-MEDIUM (§52.3, "Per pack");
  - L5-06's separate gating;
  - §55.12's "none passes on another's evidence".

  The edges would also hard-code OPEN-THESIS-4's default (liquid first), which is still the owner's decision. **Proposal:** a shared WP-31 task, "D-16a medium-pack framework", covering the pack manifest, the AdmittedLaw matrix extension, the pack status record, the KILL-MEDIUM transitions and the 121 wiring. BD-257, BD-259, BD-260 and BD-383 would depend on it. It needs a plan id from a later allocation; F8 had only BD-383.
- **Missing test beads.** Test beads for BD-259 (`[KA] GATE-MEDIUM-H2-01`) and BD-260 (`[KA] GATE-MEDIUM-CO2-01`) were not created because the ids ran out. Create them when the frontier lane is decomposed (§57.1). Each must depend on BD-042.
- **Existing edges are correct.** The direct edges BD-259 → BD-206/BD-218 and BD-260 → BD-206/BD-218 are right. The liquids lane (BD-212) and gas physics (BD-209) are already reached transitively.

## 5. `[DESIGN, proposed at polish]` items

<!-- F1 -->
- [DESIGN, proposed at polish PR1]:
  - BD-244: owning-object handles for the EquationSet (P-03, A-02) and BuildProfile (A-04) seeds;
  - BD-244: KILL-SPEC measures (upkeep = changed contract and generator lines, CI minutes and review minutes per `registry_epoch`; drift removed = real SemanticMismatch findings that `plan_lint` missed);
  - BD-372: one named independent oracle per family (KA-CAP-03 for TimeBasis; the KILL-GYM-HACK fixtures for DefenseContract) beyond §42.6's three;
  - BD-372: seed ids `SEED-*`;
  - BD-245: the G.1 object kinds (Estimand, numerical contract, EventWindow, AdmittedLaw, OperatingEnvelope) as typed contract kinds;
  - BD-245: log `gate` "GATE-SPEC-01" for the generation-phase views.
- Kept as [DESIGN, proposed at enrichment]:
  - the SemanticContract, SemanticMismatch and DependencyReceipt envelopes (P-B10-17);
  - the `xtask spec` subcommand names, the anchor-diff kind `semantic_invalidation` and TBASIS-* ids;
  - the module layouts;
  - the `lpr_` additions (version, review_disposition, dependents);
  - the 1998-06-01 replay date;
  - the non-7xx law-based refusal list;
  - the `proposition show` effect and modes.

<!-- F2 -->
- [DESIGN, proposed at polish PR1] BD-246: refusal diagnostics carry the offending estimand or out-of-domain action coordinates and the nearest boundary; `scripts/e2e/x02_response_lab.sh`.
- [DESIGN, proposed at polish PR1] BD-263: crate placement (decide core plus gym-world/service composition); a registered finite grid of a1−a2 over [−0.004, 0.004], endpoints included, for the stage-1 check; a "no positive net value" diagnostic naming the binding term; log `gate` = `program:BD-263` for non-gate steps; a planner verb row.
- [DESIGN, proposed at polish PR1] BD-248: outside-gym `design run` returns `DiagnosticOnly{OPEN-MEAS-5}` with no real-test price; per-direction sensitivity diagnostics; the refined P-B10-15 placement.
- [DESIGN, proposed at polish PR1] BD-374 / BD-376: suite location in fpline-gym-battery; driver script names.
- Kept [DESIGN, proposed at enrichment]: the ivq_ schema id `franken.gym.intervention_qualification.v0` and the `ExperimentPlan` / `ExperimentOutcomeReceipt` names (P-B10-17); `fpline gym response show` (P-B10-16); P-B10-15 (refined); BD-263's candidate menu and 2·SE agreement criterion; BD-248's extra ObservationProgram fields.

<!-- F3 -->
- [DESIGN, proposed at polish PR1] BD-247:
  - the exhaustive evaluator in `fpline-forecast`, with the decision binding and VOI connector in `fpline-decide`;
  - 305 WorldMismatch for a `dsc_` in a Live-advisory artifact;
  - `sufficiency show` diagnostics: worst world, runner-up, and the partition with its separating dimensions.
- [DESIGN, proposed at polish PR1] BD-254:
  - the 611 barrier, enforced by the scorer's custody;
  - an anytime (prefix-stable) search, so that the budget is monotone;
  - the 1,000-run count for the constraint-soundness test;
  - the refusal used for the OPEN-GYM-16 guard;
  - the `wcx_` diagnostic view, which shows the altered assumptions beside the matched evidence.
- [DESIGN, proposed at polish PR1] BD-256:
  - the auction fixture's bidder counts and signal law;
  - until a code exists, a term that needs undue discrimination is removed and listed in `refusals` with the 284.7(b)(1) predicate id;
  - the 500-configuration sweep count.
- [DESIGN, proposed at polish PR1] BD-375:
  - fixture locators under data/fixtures/core/sufficiency/;
  - 50 cases as the default size of the planted battery;
  - 305 for the Live case.
- [DESIGN, proposed at polish PR1] BD-378:
  - fixture locators under data/fixtures/capx/lab/;
  - the auction fixture's parameters;
  - scripts/e2e/x07_lab_gates.sh.
- Kept from enrichment ([DESIGN, proposed at enrichment]):
  - the `dsc_` and `wcx_` field layouts;
  - the e2e script paths;
  - the module names `contract_lab` and `acq_lab`;
  - P-B10-16's verb rows.

<!-- F4 -->
All are `[DESIGN, proposed at polish PR1]`.
- BD-249: a `--price-mode price-taker|market-clearing` option on `fpline hub spread-value run`. Its output always carries:
  - the impact-test verdict;
  - the three `cat_` columns;
  - the multiplicity status;
  - when MarketClearing is withheld: the scope limitation, the failing GATE-MKT-03 check and the gate-record digest.
- BD-249 and BD-261: a layer constraint. §42.3 gives `fpline-hub` only `forecast` as a dependency, so it takes storage, contract and envelope constraints as typed inputs that each owner encodes into an S0 format. The composition runs in fpline-gym-world or the caller; anything else needs a §42.3 amendment by ADR.
- BD-255: the same rule for `fpline-cushion`, which reads Z through fpline-hydro rather than through a new `eos` edge.
- BD-377: the independent reference solver uses a different algorithm and a different authoring agent from the production solver.
- BD-261: symmetric and asymmetric shared-station clearing fixtures, extending the c04 case to clearing.
- BD-255 and BD-379: 202 NotObservable is the refusal when a `not_observable{withheld}` EIA-191 cell is used as a GATE-STOR-03 input.
- BD-255: a GATE-STOR-03 dataset admission record, with dataset id, licence or agreement, named fields, coverage, declared budget and source class.
- BD-255: rung-aware outputs on the cushion and cryo verbs. Each output names the rung used and the highest rung qualified. On a 230 refusal it also names the rung needed and the withholding record that blocks it.
- Kept from enrichment and labelled `[DESIGN, proposed at enrichment]`:
  - the welfare-maximising clearing formulation;
  - `ClearingResult` and `CoupledClearingResult`;
  - the `dve_` constraint form and the linepack-bound extensions;
  - "an M6 failure leaves the M4 tier unaffected";
  - the field names `fidelity_rung` and `validity_domain`;
  - the R2 component set;
  - the module names: hub `clearing`, and the cushion and cryo modules.

<!-- F6 -->
New `[DESIGN, proposed at polish PR1]`:
- BD-251/BD-380/BD-262: receipt signature envelope (body + {signing instant, signer, signature over BLAKE3(body) ‖
  instant}); rerun identity evaluated over body and signer, signature verified not compared.
- BD-251: reproducible salt from a keyed PRF over an operator-held secret, the pack digest and the input-set identity.
- BD-251: synthetic operator-side pack runner in `fpline-coupon` test code.
- BD-251/BD-262: refusal mappings 305 (G, non-synthetic pack), 344 (S/L, partner pack without grant), 350 (operator
  data with no partner lane).
- BD-262: GATE-DATA-10 PASS precondition bound to the exact `vpk_` code digest; the partner-run stage key; the handoff
  as `gtr_` `prerequisite_witnesses` (revising the enrichment's `ConsumingGateHandoff`).
- BD-250/BD-382: ITT estimator form chosen at registration; Wald/IV adopter estimator with exclusion restriction and
  monotonicity; mappings 108 (in-place `avt_` edit), 624 (transfer wording); synthetic paired-decision records in
  §37.1's shape for the M4 stage; the three proposed refusal codes; the `gym trial` verb rows.
Kept from enrichment: field names of `vpk_`, `pack_run`, `avt_` and the observation log; the `pack` module placement in
`fpline-harvest`; 223 for a ranking relabelled as an effect; 305 for a human population under the defaults.

<!-- F7 -->
New at polish PR1:
- **BD-252:**
  - the firewall rule (BD-222's LDS environment keeps a non-§24.9 release path);
  - destination enum {released, vented, flared, recovered, retained};
  - the `fpline blowdown event show` verb;
  - the constructed latency-bin unit fixture;
  - `release_trajectory_smoke.sh`.
- **BD-253:**
  - the diagnostics on h·w, plus Pareto-k̂ as an optional, non-gating diagnostic;
  - the driver placed in `fpline-gym-world`;
  - refusal mappings 616 and 618 for isolation and pre-review renders;
  - disposition reasons `GateNotPassed` and `NotAdmittedProposalFrequency`;
  - `fpline hoop severity show`;
  - the conservative AM-38 reading.
- **BD-381:** the fixture manifest path `fixtures/gym/release/gate_blow_03.toml`; creating a separate test bead.

Kept from enrichment: `RareEventSeverityClaim` (P-B10-17).

<!-- F8 -->
- New, [DESIGN, proposed at polish PR1]:
  - the boundary between D-16 rows and pack rows (BD-257 §2): existing-liquids rows are the M3 Keystone crude lane plus KA-FLU-08's crude leg, and the pack adds no EquationSet rung for single-phase liquids;
  - the pack status record {Qualifying, Qualified, Withdrawn}, with `rounds[]` and `missing_ceilings[]` (BD-257, BD-259, BD-260);
  - the mapping of repurposing arms to records: continued service = `cpg_`; repurposing = the `abn_` convert path plus its `rgc_` chain (§27.7); new build = `xop_` in `cpg_`;
  - the KILL-MEDIUM withdrawal check as byte equality of the named M0–M4 gate-record digests (BD-257, BD-259, BD-260, BD-383);
  - the CO₂ event-window rule, a KILL-EXPLICIT-WORLD analogue with 230 withholding (BD-260);
  - BD-383 as a separate test bead.
- Kept, still [DESIGN, proposed at enrichment]:
  - the `medium_packs::<medium>` module in `fpline-assay`;
  - "no new verbs";
  - the `EQSET-CO2-DENSE` name;
  - the e2e script paths `scripts/e2e/gate_medium_*_01.sh`.

## 6. Plan defects

- **§57.1 and §57.6: stale counts (coordinator).**
  - §57.6 says "None of the 17 program-lane beads lies in any GATE-DLV closure" (line 20915), but the same section and §55.12 count 20 (BD-244 to BD-263).
  - §57.6 check step 2 says "260 issues, 745 dependency edges" (line 20922), while its Facts give 263 beads and 754 edges.
  - §57.1 says "BD-001 to BD-260 are used here. Later beads take the next free id onward (BD-261)" (line 20364), but BD-261 to BD-263 are in the table.
- **§57.5 BD-256 row (coordinator, also found by F3).** Its Depends-on omits BD-185, which §55.12's X-07 dependencies column lists and the row's own acceptance cites. The graph is unaffected, because BD-185 is reached transitively.

<!-- F1 -->
1. §57.5's BD-244 row omits BD-165 and BD-243 from Depends on. §42.6 ("legal propositions at M1–M2") and §55.12's X-01 row ("legal propositions (M1–M2) … GATE-SPEC-02's bundle") both require them.
2. §42.6 and §52.3 GATE-SPEC-01 seed P-03 and A-02 (EquationSet) and A-04 (BuildProfile) into the M3 first slice, but those families compile only at M4–M6. The plan does not say how the slice can "name its owning object" for them.
3. Two owners for the exploit-defense family. The §42.6 family table says §35.7; the §52.3 KILL-GYM-HACK row says "§34.6 owns the fields" of `dfc_`. This conflicts with L5-10's one owning statement.
4. The Appendix G.1 "Semantic object" column uses five kinds (Estimand, numerical contract, EventWindow, AdmittedLaw, OperatingEnvelope) that are not in §42.6's nine-family table, so the generation phase has no stated family for them.
5. KILL-SPEC (§42.6; §52.3) has no defined measure for "upkeep per registry epoch" or "drift removed". OPEN-SUB-16 holds the retirement test, but no metric is stated.
6. §55.12's X-01 qualification "generated views match the registries" has no §52.3 gate id for the generation phase (BD-245).
7. The §57 graph: GATE-TRF-06's M2 leg (BD-189) does not depend on its M1 leg (BD-165).

<!-- F2 -->
- §42.3 / §14.19 / §14.13 (gap): `fpline prover design run` is a Prover verb whose value "is computed with Manifold's VOI machinery (§26.5)", but §42.3 gives fpline-prover (claim, eos) and fpline-decide (claim, forecast) no edge, and L-1 forbids unlisted same-layer edges. The plan names no composition point. The same gap applies to §34.9's planner ("built on §26.5's VOI machinery") consuming §14.19 candidates.
- §44.3 (gap): `ivq_` (§0.3, §34.9) has no read verb, unlike `dsc_` (`fpline sufficiency show`), so reviewers cannot inspect the record that the §52.3 GATE-GYM-RESPONSE-01 pass rule requires.
- §55.12 vs §34.9 (minor inconsistency): §55.12 lists X-02's OPENs as OPEN-GYM-17 and OPEN-HYD-8, while §34.9's OPENs row lists OPEN-GYM-17 and OPEN-OPERATOR-SHADOW. Both beads now carry all three.
- OPEN-GYM-17 has two definition rows (§54.4 line ~19213 and the Part IV open list line ~14231) with different decision wording. They do not contradict, but the id has a duplicate definition site.

<!-- F3 -->
- §27.14 (Conduct, "Legality first") requires `lgl_` to refuse, before valuation, any term that needs undue discrimination (284.7(b)(1)). But §7.6 has no refusal code for undue discrimination: 790-794 are certificate and abandonment codes, and 703 covers affiliate preference only. §26.4 also says that context-dependent rules such as undue discrimination are audited after the episode. The plan should either name the code or say that the alternative is removed and listed with its predicate id.
- §10.6 lists stage 1's dependencies as "local worst-case and flip-margin primitives (M0), §26.5-§26.6 VOI and flip margins (M1) and §14.9's E2 posteriors (M2)". It omits the AmbiguityContract (GATE-CORE-18, M2, BD-193) that INV-CORE-31 requires every certificate to cite, so §57.5's BD-247 row lacked BD-193. The graph was fixed at PR1.
- §57.5's BD-256 row omits BD-185 from Depends on. Yet §55.12's X-07 row lists "credit events (BD-185)", and the BD-256 row's own acceptance names BD-185 and BD-165. This is harmless, because both are transitively upstream.
- §31.9 sets the OPEN-GYM-16 default (counterexamples about real systems stay inside the project under unnamed ids), but no §7.6 code enforces it.
- Minor: §44.3 gives `fpline sufficiency run|show` the modes GSL, while OPEN-CORE-18's default bars a certificate from Live-advisory artifacts. The plan does not say which refusal applies in L.

<!-- F4 -->
- **GATE-MKT-03: §15.8 and §52.3 list the "six checks" differently.**
  - §15.8's six are: the fixture, binding, nonbinding, competing, formula, and storage displacement with islanding. It registers the impact test separately.
  - §52.3's pass rule has the impact test as the sixth check, and puts storage and islanding in the fixture column.

  The beads require the union of the two. The plan should state one list.
- **Mis-citation in §27.** "Market feedback" (about line 11779) and §27.14's L3 row (about line 11974) cite §15.6 for the impact test and the X-04 tier's qualification. The impact test is defined in §15.3.5 and §15.8; §15.6 is the gym-hooks table.
- **OPEN-MKT-1's default is stated two ways.** §15.10 says "private use only". §54.4's register row says "Only operations with a recorded compatible grant under §47.5; otherwise unavailable (INV-DATA-10)". The wording differs, and arguably so does the effect.
- **§42.3 gives no route for fpline-hub's clearing inputs.** `fpline-hub` depends only on `forecast`, yet §15.3.5 and §15.9 require clearing with storage, contracts and, at M6, certified Firm and Linepack envelopes. This is not a contradiction if owners encode those inputs as S0 records, but the plan does not say so.
- **§52.3's GATE-STOR-03 row names no refusal code** for an attempt on protected EIA-191 data. §20.5 says only "never run on protected EIA-191 working-gas data".

<!-- F6 -->
- **§52.3 GATE-DATA-10 / §50.9 (rerun rule).** "Every receipt field except the signing instant byte-identical on rerun"
  cannot hold if the signature binds the signing instant (it must, or the instant is forgeable); the signature changes
  with the instant. The rule should read "every field except the signing instant and the signature over it". Also,
  §50.11's "salted commitment" must use a reproducible salt for the rule to hold; the plan does not say so.
- **§36.8 vs §55.12/§55.9 (E-18 dependencies).** §36.8 says the M4 stage needs "T6's paired labels (§37.1)", but T6
  (GATE-GYM-HUMAN-01) is homed on BD-227 (M6, §55.9 table) and does not run under the OPEN-GYM-HUMANS default; §55.12
  names BD-221 (T8 validity) instead. The M4 dependency has no M4 producer.
- **§7.6 vs §36.8/§52.3.** GATE-GYM-ADVISE-01 requires three refusals that have no registered code (§7.6 claims to be
  the one registry, all 266 codes).
- **§44.3 vs §0.3/§36.8.** `avt_` is a registered prefix and §36.8 requires registration, but §44.3 has no verb row to
  register, show or analyse it (P-B10-16 confirmed).
- **§50.11 suspension.** "All packs are suspended pending review" has no recording verb: `pack verify` is compute
  (effect none) and no `pack` record verb other than `register` exists.

<!-- F7 -->
1. **§24.6 vs §24.3/§24.4.** §24.6's disposition destinations are "vented, flared, recovered, retained". §24.3's ledger books "rupture release, blowdown vent, flare, recovered", and §24.4 reconciles "released, recovered, retained". A liquid spill's unrecovered released slice, or a gas rupture release, has no §24.6 destination.
2. **§23.12 / §23.14 vs §24.9 / §55.12 (firewall ambiguity).**
   - §23.12 says the LDS environment's joint sequence "simulates detection, response, release (§24.9) and 195.50 reporting".
   - §23.14 says the M4 LDS environment uses "§24.9's engine where GATE-BLOW-03 has passed".
   - §24.9 lists the LDS environment as its own M4 dependency.
   - §55.12 says no program is an M3–M6 acceptance condition.
   The plan never states that GATE-HOOP-LDS-01 (BD-222, inside BD-223's GATE-DLV-04 closure) must pass on a non-§24.9 release path. Without that, a delivery gate could depend on a program.
3. **GATE-HOOP-SEV-01's review has no stage.** §52.3's GATE-HOOP-SEV-01 row and OPEN-SAFE-14's default require "GATE-GYM-STATREV-01's audit family" to review GATE-HOOP-SEV-01 before any tail claim. GATE-GYM-STATREV-01 is registered only as an M2 `pass` gate, whose scope (AM-36–AM-45, AM-48, AM-49; E-01, E-07, E-09–E-13, E-16) excludes it. No later stage is registered.
4. **AM-38 vs §24.9 (ambiguity).** AM-38 lets a task register "separately named tail predicates … such as a tail-loss functional, severe-release probability" on the harm roster that decides publication forms and multi-arm orders. §24.9 says the rare-event estimate "never enters … a rank". The plan does not say whether an accelerated estimate that passes GATE-HOOP-SEV-01 may supply such a roster status. BD-253 takes the conservative reading.

<!-- F8 -->
1. **No defined boundary for "existing liquids"** (§1.10 and §52.3 KILL-MEDIUM; AM-51 D-16 as amended; §12.6). AM-51's D-16 already covers "crude, condensate, refined products and NGL in single-phase service". §12.6 and §1.10 still route "richer NGL or refined-product operation" through a liquid product pack. KILL-MEDIUM protects the "existing-liquids rows" but never lists them, so nothing says which liquid rows a liquid-pack withdrawal removes. BD-257 states a rule [DESIGN]; the plan should state it.
2. **OPEN-FLU-6's default conflicts with KA-FLU-08 at M3** (§12.14, §52.3, §54.4).
   - OPEN-FLU-6's default says "Every §12.4 row outside the natural-gas rows stays refused", and OPEN-FLU-6 is due only at M5.
   - KA-FLU-08 (M3, `cond:OPEN-FLU-3`) requires that "a supported crude custody conversion uses its qualified CTL/CPL law and is not rejected as non-GERG".
   - Read literally, the default refuses the crude row that KA-FLU-08 must admit at M3. Either scope the default to rows beyond the M3 crude lane, or record the crude row's source and ceiling at M3.
3. **No measurand for NGL meter conversion** (§12.3 enum vs §12.4 and §12.6; minor). §12.6 requires "a separately qualified single-phase law for meter conversion" for NGL, with a certificate distinct from the flash split. §12.3's `measurand` enum has no meter-conversion member. Either add one or say which existing measurand meter conversion uses.

## 7. Verdict

**Batch verdict: material.** The changes include correctness fixes in all 20 beads: refusal numbers and names, crate homes, invented ids, wrong fixtures and equations, and missing OPENs. They also include 12 new gate test beads and 64 edges.

<!-- F1 -->
material

<!-- F2 -->
material (corrected refusal codes 305→408 and the wrong 305 in BD-248, the anchor geometry, a missing OPEN, BD-218's role and a crate-layering defect; added two gate test beads and ten edges)

<!-- F3 -->
material: crate-home corrections in BD-247 and BD-254, refusal-code corrections in BD-254 and BD-256, one new upstream edge, and two new gate test beads.

<!-- F4 -->
Material: correctness fixes to refusal codes, attributions, risk ratings and one checker failure; two test beads and eight edges added.

<!-- F6 -->
material (corrected refusal semantics and crate placement, a plan-inconsistent rerun rule made satisfiable, a dormant
path made testable, two new test beads with eight edges).

<!-- F7 -->
material

<!-- F8 -->
**Material.** Correctness fixes to refusal codes, equations, invariants and binding scope; one new test bead; five edges.
