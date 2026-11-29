# PR4 B09 bead polish (cross-model round, Claude)

Batch: 32 beads (BD-205–BD-231, BD-242, BD-360–BD-363; WP-22, WP-24/25, WP-21, WP-30 and the M4–M6 epics). A Gemini
worker started the batch and hit its quota before applying anything; every B09 bead was unchanged against
`planning/beads/snapshots/issues-pre-pr4.jsonl` when this round applied its edits.

R8 actions: BDF8-10 on BD-205 is applied, and BDF8-11 on BD-210 is checked and retained (below). L8-01..L8-07 were
applied as standing rulings, keeping L6-02..L6-06 and L7-01..L7-05:
- statistics stay frozen, and no threshold, tolerance or count changed;
- owner-gated items stay owner-gated;
- M0–M2 changes are additive;
- the §55.10 and §57.6 firewalls hold;
- registry codes are reused from the 272-code registry, and no number was invented.

`beads_check.py` was clean for all B09 beads before and after (32/32). `br dep cycles` reports no cycles after the new
edge.

Method:
- Nine read-only cross-model reviewers worked on groups of 3–5 beads. The BD-209/210/361 reviewer wrote its edits file
  before it hit the rate limit, and its saved report is empty, so I re-verified each of its findings against the plan
  myself and reviewed those three beads inline.
- Every finding was checked against the plan by line number before it was applied.
- Arithmetic was recomputed, including BD-361's looping ratios and mutant, the KA-HYD-01 flows, BD-212's wave-speed
  rounding, BD-363's 90-day dates and BD-211's boundary-coverage margins.
- Findings I could not verify were dropped or rewritten.
- The applied bodies are in `B09/<plan-id>.md`.

## 1. Beads changed (32)

**WP-24 / WP-22 (leaves, EOS, Assay)**
- **BD-205.**
  - BDF8-10: all three phrases are refreshed. "Which sits outside every acceptance closure", "already outside every
    closure" and "(BD-170 ran the M1 spike stage, outside every closure)" now read "in no M0–M2 acceptance closure"
    (§55.4 line 20505, D-12).
  - The BD-205 → BD-170 edge and the independent `GATE-FSIM-LEAF-01/M3/admission` proof are stated explicitly.
  - D-28's wording is corrected. D-28 does not say "informs"; §55.2 does.
  - The stale "no §55 table names a producer" text now cites §52.3's stage table and §55.6's outside-acceptance list.
  - KA-FLU-04's producer is BD-206's thermo child, and child 1 supplies the adapter.
  - The GATE-FSIM-RECONV row is now §52.3's exact four-condition text, and the PR1 "conditions not written" defect is
    closed.
  - New child 8 is the registered "BD-205 watch child" (DRIFT and RECONV), split out of the M3 admission child.
  - Tests added: a drift report, a RECONV trigger, KILL-LEAF's "two consecutive bumps at step 3 or worse" with
    controls, LEAF-02 and DET-01 negatives, an LU oracle against `splu`, KA-BLOW-01 geometry and rounding, and
    INT-TOOLCHAIN-01/OPEN-SUB-7 logging.
  - Children 2 and 3 now depend on BD-042 and have e2e scripts (§57.7 rules 3 and 9).
  - Other fixes: BD-222's handoff of the KA-BLOW-01 receipt, the BD-360 path in the Lane cell, and the clarified
    300 psig pulldown sentence.
- **BD-206.**
  - The KA-FLU-08 milestone cell is now §52.3's exact text.
  - The stale "non-closure" note on `GATE-MEAS-05/M3/base-law` is fixed: it is a GATE-DLV-03 member that BD-215
    consumes.
  - New child 7 is KA-FLU-04's registered "BD-206 child" (`record`, upstream diagnostic), with its acceptance item and
    test assignment.
  - KA-FLU-06 now uses this epic's scoped oracle sources (§52.3).
  - Children 1 and 6 depend on BD-042.
  - New tests: the OPEN-SUB-6 no-clock default and the clock from an authorized opening (§41.6), and NIST's absolute
    test as a non-pass (μ_JT 7.2×10⁻⁵ K/kPa; relative 6.9×10⁻⁵).
  - BD-362's test names are mapped, and OPEN-FLU-6 is added.
- **BD-362.**
  - BD-215 depends on this bead directly; the Lane cell and Downstream now say so.
  - The "exact" quote is now exact, and the duplicate AC number "4." is fixed.
  - Acceptance now covers separate gas and liquid outcomes, pack-withdrawal replay, and the rule that synthetic CTL/CPL
    is not production custody (REF-121).
  - Expected refusal codes were added to the negative tests, plus a positive control for reported energy before
    GATE-EOS-NIST (D-10). The `e2e_meas05_static.sh` script that BD-206 cites is defined.
  - The OPEN-FLU-6 default is stated.
  - The crate home of `AdmittedLaw` is flagged (§5, §6).
- **BD-207.**
  - §55.6 now names "BD-207 child" for KA-FLU-06, "BD-206 children" for KA-FLU-05 and KA-BLOW-03, and BD-362 for
    KA-FLU-08.
  - R2T soil cards now come from BD-219's bounded Assay child, not BD-242 (§12.13, §12.15, §55.7).
  - The header's non-closure rows now carry their registered stage keys, and §55.6 lists all three as outside
    acceptance.
  - Also: §12.8 property coverage, the KILL-DONATE clock starting only from an authorized opening, and tests for the
    REF-503 passthrough, REF-125 wrong component order and the NGL flash/meter-conversion split.
- **BD-208.**
  - §55.6's "BD-208 children" and "BD-208 Survey children" rows are now cited.
  - GATE-NET-RECON-01 gets its error-model qualifier, and the GATE-DATA-06 stage key is added.
  - New tests: the §11.15 P-20 county fixture, 110 MeasureOffRoute and 211 MeasureCalibrationEstimated, and the
    exact international versus US survey foot (85 FR 62698).
- **BD-360.**
  - It is now the stand-alone `pass` witness on every covered build.
  - Both ends of the event window are mutated (pre-open and post-termination R3 steps refuse 139).
  - A §13.10 budget-boundary case is added (230 when the budget cannot reach the criterion).
  - The receipt is keyed to the candidate build. The `gate register` verb class and the 139/138 refusal text are
    added.

**WP-24 / WP-25 (gas and liquids physics)**
- **BD-209.**
  - KILL-SURR-AUTH is a §55.6 M3 acceptance row (`M3/surrogate`, `kill`), not a non-closure row. The section heading
    and paragraph are rewritten, and the AC is fixed.
  - `EventWindow` and `BatchParcel` are neutral `fpline-formats` records (§13.3, §42.3). The `fpline-hydro` deps now
    include formats.
  - The stage keys `GATE-PHYS-VER/ADEQ/M3/synthetic` are added.
  - New child 15 is the registered KA-CON-01/M3/npw-fixture controls child (outside M3 acceptance).
  - Named tests were added for 131, 132, 134, 135 and 232, and the names of 232 and 530 are completed.
  - The posterior records EBB scheduled quantities as unavailable under the OPEN-EBB-HARVEST default.
  - GATE-HYD-DLP now reads "M3 Viking and M4 Alliance".
  - A bound-witnesses acceptance item is added, and the title note is corrected.
- **BD-210.**
  - BDF8-11 is retained. "`fpline gate run` (compute) runs the benchmark" stays in the lab lane (§44.3 line 16570:
    `G, S; L→305`; §51.11), and no edit touched that line.
  - The false "adding an event never lowers end-to-end time" property became a deterministic event-accounting check,
    because wall time is ThreadVariant.
  - The stage keys are added, and `halved_step_headroom_factor` is defined.
  - A distinct-subjects acceptance item is added.
- **BD-361.**
  - The stale "§55.6 names no M3 producer" text now cites §55.6 and the §52.3 stage row naming BD-361.
  - The wrong-exponent mutant is pinned: Q^1.5 gives errors of +1.4%, +2.6% and +2.9% and fails. x = 1 detects
    nothing, and Q^1.9 stays within 0.58%.
  - "Stepped solve" became "R1 steady solve" (§52.3: Linepack steady solve).
  - Pinned digests are now required for M4 eligibility, and the AC layout is fixed.
- **BD-211.**
  - The GATE-HYD-DLP row is now exact ("run separately for Viking and Alliance").
  - The stale "no §55 table" claim now quotes §55.6's "BD-211 children" row and its outside-acceptance list.
  - Alliance's DLP stage is a BD-217 child.
  - The year-subset property is corrected: it holds for rule 1 only, because the best-null comparison depends on
    per-year results.
  - Refusals added: 223 vs 230 for dispatch claims, 254 BoundaryCoverageBelowRule and 265 DailyLaufNotObservable.
  - Also new: boundary-coverage and DLP tests, the GATE-SYS-01 rule 1 recheck, and the KA-DATA-11 scoped-replay
    attribution.
- **BD-212.**
  - The §55.6 quotes are updated to its separate BD-212 and BD-213 rows.
  - KA-CON-01 is BD-209's fixture stage, and this bead runs only the L2 cross-check.
  - The BD-209 handoff goes through `fpline-formats` with no liquids-to-hydro edge.
  - KA-LIQ-05 linefill lots are added, with a BD-161 scope acceptance item.
  - The Courant rounding property is corrected: the error is bounded by 1/(2n) and is not monotone. Worked examples
    are recomputed.
  - NPW symmetry needs flow reversal in moving fluid.
  - Also added: REF-132, a KA-HYD-08 check valve and the 1,699 vs 1,584 psi Joukowsky case.

**WP-21 / WP-30 (gym and M3 acceptance)**
- **BD-213.**
  - The AC numbering is fixed.
  - Added a 220 NullNotBeaten negative for fuel parity and the inherited 121 PR-shortcut refusal.
  - The per-tier throughput target is frozen before measurement (§5).
- **BD-214.**
  - Added 511 IntentOutsideCatalog, the 510 passthrough with an FA-REF cause, the measured and unreachable
    KILL-FA-SCALE branches, and the remaining FA-ACC-PL-19 single-commit cases.
  - The GATE-FA-02/03 NOT-RUN rows now cite the C4 status record.
- **BD-215.**
  - The §55.6 roster is completed: the BD-208 children, KILL-SURR-AUTH, the BD-211 children and the Gasday stages
    become rows 22–26.
  - Outside-acceptance rows added: KA-DATA-08/13, GATE-GIRTH-KAT-01, the watch-child stages and KA-CAPX-01.
  - Stage keys and "stated vs proposed" classes now follow §55.6 and §52.3.
  - The `kill` closure rule is stated.
  - The firewall check now covers WP-31 and has a seeded breach.
  - Downstream text is synced to the BD-216 and BD-218 titles.

**M4 (BD-216–BD-223, BD-242)**
- **BD-216.**
  - The stale "fallback may wait on the owner" is fixed. The posted 284.13(c) `ebb.ioc` route is independent of
    OPEN-EBB-HARVEST (§52.3, §47.8), and only the archive stage needs approval.
  - The three registered M4 stages, including the optional archive child C9, are added.
  - New tests: a GATE-CAP-01 7/10 and 6/10 boundary case, and 342 AccessControlPresent.
- **BD-217.**
  - The M4 stages are registered: alliance-law, branched-feasibility, `GATE-HYD-DLP/M4/alliance` (new child C6) and
    alliance-archive (optional C7).
  - Added an `alliance_dlp` boundary test, plus 123 OutsideEosDomain and 131.
  - The KA-HOOP-04 derates are recomputed.
- **BD-218.**
  - The stale "unless the lead registers it" note on KA-CAPX-01 is fixed.
  - The ratio-of-totals property is corrected with a split counterexample.
  - KA-FA-07's seven cases are stated, and the §27.11 guard negatives are added.
  - The KILL-OSN-MULT ratio-of-totals case is added: 11.67× vs 6.25×.
  - The regime-cohort child now binds BD-319's denominator.
- **BD-219.**
  - The M3/M4 stage keys and producers come from §52.3 and §55.6–§55.7: KA-DATA-13/M3, GATE-GIRTH-KAT-01/M3, and
    KA-PIG-01/03/M4 at `pass`.
  - The AC gains the independent Deming and weld PASS.
- **BD-220.**
  - Child 2's `aqc_` links need BD-218 (§28.5), and BD-220 had no path to it. An edge was added (§3), with the
    decomposition binding to BD-218 child 7.
  - The OPEN-NAMING-PUBLIC needed-by date is 2027-11-30.
  - Added a 380 LaneDowngrade negative.
- **BD-221.**
  - `TRK-SCHED-01` is "ranked under its own budget" (§37.4).
  - Added a negative for a `PredictionQualification` substituting for an `ivq_`.
- **BD-222.**
  - The stale "plan inconsistency" is closed, because §55.7 now records the OB-UNGS-BRA clock and the 192.12-floor
    stage.
  - KA-STOR-02's full §20.5 cases are added.
  - Added 776 MarketRateWithoutMba and 779 PalWithoutTariff negatives, and the `pal_` and `mba_` objects (§20.1,
    INV-STOR-03/04).
  - KA-CON-01 is replay evidence only, not a second producer.
  - A floor, known-answer and balance acceptance item is added.
  - GATE-CRYO-01 is per leg (§51.10).
  - Added a 206 Stale superseded-edition test (§22.10).
- **BD-242.**
  - The false `action_sign_consistency` property now excludes stationary points and active limits; the fuel-optimal
    split is the counterexample.
  - The `ivq_` contents and action-region refusal are taken from §13.7.
  - The §13.7 equal-fuel maps (−0.37% and +0.81%) and the parallel-unit margins (50.0%, 15.4% and 30.4%) are added.
  - Added an annual-prediction-alone negative, and a 203 negative for a missing soil card.
  - The OPEN-HYD-8 and OPEN-GYM-17 rows are now §54's text.
- **BD-223.**
  - The stale §55.7 quotes are fixed for BD-216, BD-217 (now three rows), BD-219, BD-222 and the Blowdown child.
  - An exact M4 stage-row table is added (12 stages from §52.3). The missing KA-CON-03 M4 row is added.
  - GATE-CRYO-01 is per leg, and KA-STOR-03's `kill` effect at M4 is noted.
  - The GATE-FSIM-RECONV row is exact, with the watch-child producer, and the self-contradictory membership sentence
    is fixed.
  - The WP-31 rows with M4 legs are listed as outside every closure, and GATE-STOR-03's owner is corrected to BD-255.
  - The donation is a recorded OPEN-SUB-6 disposition, not an M4 pass stage.
  - Each M4 stage receipt is required on its own subject.
  - New tests: a `record` NOT-RUN with and without a permitted reason, Viking DLP not substituting for Alliance, and a
    seeded closure-firewall check.
  - The AC numbering is fixed.

**M5–M6 (BD-224–BD-231, BD-363)**
- **BD-224.**
  - The GEN-02 withdrawal replay is added, with 346 RealPipelineNamed.
  - The milestone acceptance script logs per §57.2.
- **BD-225.**
  - The firewall statements now cite §57.6's mechanical check.
  - Added 350, 382 and 543 negatives.
  - Private partner classification never feeds `GATE-DLV-05/M5/evidence-map`.
- **BD-226.**
  - The stale map-stage text is fixed: BD-224 produces `GATE-DLV-05/M5/evidence-map`.
  - The M5 program-lane rows are listed as outside every closure, and the WP-31 firewall breach is seeded.
  - An M5 GATE-WF-01 branch with no producer is now handled.
  - Logging follows §57.2.
- **BD-227.**
  - Added 283 MissingDoNothing, 561 StaleAnchor, 302 SessionTainted and 304 MissingToken.
  - Role-panel ambiguity is covered.
  - The Stamp renderer test ownership is stated, and so are the owning rows. Logging follows §57.2.
- **BD-228.**
  - The release prerequisites GATE-GYM-NULL-01 (rank-admission stage), KILL-GYM-MEANING and GATE-GYM-SEAL-01 are now
    named (§34.3, §52.3), with their producers.
  - Added 615 and 620 negatives, and the intersection known answer of 8 of 12 = 67%.
- **BD-229.**
  - The observer-only, private-by-default API wording is sharpened.
  - All four non-`read` verb classes are excluded.
  - 346 is added on export.
  - The D-04 stage bindings are stated.
- **BD-230.**
  - The §41.6 procedure is quoted exactly, with BD-363 as owner of the first submission after M4.
  - The `fpline-hydro` row now matches §42.
  - OPEN-SUB-6 is the current §54 text.
  - The day-89 `pending` and unopened-lane cases are added.
  - Each stage gets exactly one disposition.
  - The GATE-UPSTREAM-01 stage key is added.
- **BD-231.**
  - The M6 outside-closure rows are completed, and the firewall now covers WP-31.
  - BD-230's per-donation dispositions are required.
  - The D-04 stage bindings are stated.
- **BD-363.**
  - The plan now names this bead as owner (§41.6), and the stale import note is fixed.
  - It depends on BD-223 because submission comes after M4 acceptance.
  - The crate row and OPEN-SUB-6 are exact, and 503 is named.
  - Known answers for the 90-day expiry are added: 2029-03-15, the leap-year date 2032-03-14, and 2029-05-01.

## 2. Beads created (0)

None. Every new obligation fits an existing bead's child sketch: BD-205 child 8, BD-206 child 7, BD-209 child 15,
BD-216 C9 and BD-217 C6/C7, all registered by the plan as children. `B09-created.jsonl` is empty.

## 3. Edges added (1)

- **BD-220 (`fpl-bd-220-ukce`) → BD-218 (`fpl-bd-218-3ci8`).** §28.5 (line 12499) has SEC segment tables and 8-K
  acquisition items link to `aqc_`, and BD-218's Dealroom child produces `aqc_` (§27.9–§27.10). BD-220 had no path to
  BD-218, since §57.5 lists only BD-216, BD-214 and BD-157.
  - No cycle (`br dep cycles`).
  - Both beads are M4 and in BD-223's closure already, so the firewall is unaffected (beads_check clean).

Child-level edges are deferred to decomposition under L6-06/L7-03 and are stated in the beads:
- BD-206 child 7 → BD-205 child 1;
- BD-209/BD-212 consumption of the formats handoff;
- BD-205 child 8's wiring.

## 4. Proposals for the lead

1. **BD-205's watch child.** Decide how a standing, M4-earliest child of BD-205 (RECONV, DRIFT) avoids holding BD-205
   and the M3 critical path open, and who reruns it after M3. The bead proposes non-holding wiring (§5).
2. **`AdmittedLaw`'s first producer.** Name the M3 producer of `fpline-assay`'s §12.3 gas objects and the resolution
   check upstream of BD-362. BD-212 carries the crate but is downstream of BD-362, so a direct edge would close a cycle
   (§5, §6).
3. **Membership of BD-211's Viking children.** GATE-HYD-T6, DLP and CAL and GATE-DATA-09 are listed in §55.6's
   acceptance table, yet "stay outside hard M3 acceptance where C-29 says so". Rule whether they are GATE-DLV-03
   members with class `record`. BD-211 and BD-215 quote the plan and do not decide.
4. **KA-STOR-03's class.** BD-222 derives `pass` and BD-223 `kill`. Register one. BD-223 notes that both have the same
   effect at M4.
5. **Alliance GATE-HYD-CAL leg.** Register a stage key and producer, or state that it is outside every closure.
   BD-217 keeps recording it as a non-closure status row.

## 5. `[DESIGN, proposed at polish PR4]` items

Kept, with no plan text to cite:
- **BD-205 child 8.** The watch child's records do not hold child 4 or this epic's M3 closure, and decomposition wires
  it that way. The child itself is plan-registered ("BD-205 watch child").
- **BD-362.** At M3 decomposition, the `fpline-assay` slice holding the §12.3 gas objects and the resolution check is
  assigned upstream of this check, with a child-level edge to BD-205's `fpline-thermo` child.
- **BD-209 child 15.** The illustrative leak position (10 mi in, t₁ = 16 s, t₂ = 64 s, x = 52,800 ft). L, a and the
  one-sample-interval tolerance are §52.3's.
- **BD-361.** `ka_hyd01_pipe_looped_flows`: the looped flows on BD-209's KA-HYD-01 pipe (234.1036, then 259.7147,
  296.1203, 353.9314 and 468.2073 kg/s).
- **BD-213.** C3 freezes each tier's sim-days-per-run-hour target and its derivation before the first measurement,
  because the plan states none.

Labels proposed by reviewers but removed because the plan already backs the text:
- BD-205 child 2/3 e2e scripts (§57.7 rule 3);
- BD-206 child 7 (§52.3 "BD-206 child");
- BD-209's named refusal tests (§13.15 and the registry);
- BD-210 `halved_step_headroom_factor` (MOR P02, already in its log fields);
- BD-216 C9 and BD-217 C6/C7 (§52.3 children);
- BD-242 sign property, reworded to §13.7;
- BD-360 budget boundary (§13.10);
- BD-363 90-day dates (arithmetic).
- In BD-228, the label on the M6 per-release producers was replaced by a pointer to L6-06.

## 6. Plan defects

Checked at the cited lines unless marked "(reported)".

1. **`AdmittedLaw` home.** §12.3 (line 3771) and §12.5 put it in `fpline-assay`; §42.3 (line 16009) and WP-25/BD-212
   carry that crate at M3; but its M3 consumers (BD-362, BD-206's KA-FLU-05 child) sit upstream of BD-212.
2. **§57.5 line 21727.** BD-206's title says "the `fs-gerg` donation PR is opened" unconditionally, which contradicts
   OPEN-SUB-6's no-clock local-incubation default (§54 line 19996, §41.6, §55.6 line 20733).
3. **§55.6 line 20788 and §52.3 lines 19500–19501.** The "BD-205 watch child" is "the scheduled non-gating owner" of
   standing stages, but any child of BD-205 is inside the M3 bead closure, and the plan does not say how it avoids
   holding BD-205 open.
4. **§55.6 line 20729.** "`fpline-eos`, shipped at M1" overstates §42.3 line 16008 ("isolated, unqualified clean-room
   attempt").
5. **§57.5 line 21656.** The BD-170 row still says "outside every acceptance closure", but §55.4 line 20505 says "in no
   M0–M2 acceptance closure", and BD-170 is in the M3+ closures through BD-205.
6. **GATE-CAP-01 kill fallback.** §52.3 (line 19199) says "posted indexes of customers required", and §55.7 (lines
   20871–20872) says "ladders need parent disclosures". After C-27 the 549B scope already comes from the posted index,
   so §52.3's wording looks pre-C-27.
7. **§57.5 line 21746.** The BD-220 row lacks BD-218, although §28.5 requires `aqc_` links. Fixed in the graph (§3);
   the plan row still lacks it.
8. **FPLINE-REF-125's wording** (§12.10, REGISTRIES row 154). "Offered to another family's law" grammatically attaches
   to the wrong-order and reciprocal cases too, but INV-FLU-08 makes those binding errors under the same family.
9. **§12.8 line 4043 and §12.15 line 4178.** "At least one law goes upstream by M3" and "the first law donation" read as
   unconditional, against the OPEN-SUB-6 local-incubation default.
10. **GATE-NET-RECON-01** (§52.3 line 19140) lacks the "where the declared error model supports the bound" qualifier
    that §11.15 and §55.6 carry.
11. **"Outside hard M3 acceptance" has two senses.** §55.6 line 20753 uses it for listed acceptance-table rows (BD-211
    children). §52.3 line 19536 and §55.6 line 20790 use it for non-members. C-29 names only T6, NET-RECON-01 and
    SYS-01. (reported)
12. **Alliance GATE-HYD-CAL leg.** §52.3 line 19172 says "M3 onward, per system", but only `GATE-HYD-CAL/M3/viking` is
    registered, and no Alliance key or producer exists. (reported)
13. **`MixingCard` and `QualityParcel` crate placement.** §13.10 line 4649 and §13.3 line 4274 put them in
    `fpline-hydro`, but §42 (line 16015) gives `fpline-liquids` no hydro dependency and §13.3 forbids a liquids-to-hydro
    edge.
14. **§13.14 line 4831.** "0.02–0.06 s per sim-day … 5.5×10⁴–1.8×10⁵ sim-days/h": 3,600/0.06 = 6.0×10⁴. The error
    comes from B1 itself, and BD-210 copies it, frozen.
15. **GATE-GYM-THRU-01** (lines 13114 and 19334) requires "its stated target", but no section states per-tier targets.
16. **BD-211's KA-DATA-11 replay.** §50.10 line 18511 assigns it, but §52.3 line 19435 registers KA-DATA-11 only at M1
    (BD-123), and no BD-211 stage exists. (reported)
17. **§55.8** omits the M5 GATE-WF-01 producer-children row, which §52.3's GATE-WF-01 row and §57.5's BD-223 note
    require. (reported)
18. **§55.8** lists the operator lane (BD-225) under "Acceptance gates", although §55.10 keeps BD-225 outside every
    closure. (reported)
19. **90-day deadline instant.** §55.9 line 20940 and §56.5 line 21215 ("after 90 days") leave the deadline instant
    unassigned. §52.3 and §41.6 give it to the fallback.
20. **GATE-GYM-NULL-01's pass rule** (line 19344) says "before a task enters the leaderboard", narrower than §34.3 line
    13795 ("or any private ranked release").
21. **§55.7's BD-222 row** omits KA-CON-03's M4 LDS-environment stage, which §52.3 line 19278 and §57.5 line 21748
    assign to BD-222.
22. **GATE-MKT-03** (§52.3 line 19191) does not say its M4 `cond:OPEN-MKT-3` stage is program lane, though its
    producer BD-249 is WP-31. (reported)
23. **GATE-BLOW-01** (§52.3 line 19283) omits §24's "gas rupture booked as `released`" fixture. (reported)
24. **GATE-CMP-RESP-01's real-system scope.** §13.19 and §52.3 attribute it to different OPENs, while OPEN-HYD-8 and
    OPEN-GYM-17 split it three ways (lines 19944 and 19990). (reported)
25. **KA-STOR-02** (§52.3 line 19243) lacks §20.5's fixed terminal inventory, pre-price commitment and
    competing-holder cases (lines 8540–8543).
26. **KA-STOR-03** (§52.3 line 19249) has an ambiguous derived class (its ✖ concerns M6 rungs) and a refusal code that
    is not stated. (reported)
27. **GATE-GYM-RESPONSE-01's M4 stage.** The milestone cell says "M4 with GATE-CMP-RESP-01 (BD-242) before any
    `TRK-SCHED-01` fuel-response claim" and also "program lane … outside every GATE-DLV closure". BD-242 is inside
    BD-223's closure, and the M4 stage's producer is not named.

## 7. Verification and verdict

- 300 edits were applied to 32 beads with `--if-unchanged`, each re-read and verified.
- Each `old` matched exactly once in order, on a dry run and then live.
- `beads_check.py` passes 32/32, and `br dep cycles` finds none.
- Nothing was thinned or dropped. Every change replaces a stale or wrong statement with plan text, or adds tests,
  children rows, receipts or citations.

**Verdict: material.** The main reasons:
- correctness fixes to stale membership and producer claims in most beads;
- two false properties (BD-210, BD-242) and one false invariant fixed (BD-212's rounding);
- an exactness fix in BD-205's RECONV row;
- the KILL-SURR-AUTH class/membership correction;
- missing registered child rows (BD-205 child 8, BD-206 child 7, BD-209 child 15, BD-216 C9, BD-217 C6/C7);
- the BD-223 M4 stage roster;
- one dependency edge.
