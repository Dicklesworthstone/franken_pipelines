# PR4 B07 bead polish (cross-model round, Claude)

Batch B07 has 32 beads: 26 original beads (BD-160 to BD-184 and BD-241), the PR1 children BD-336 to BD-339, and the
PR2 children BD-456 and BD-457. PR3 created none. Codex and Gemini did PR2 and PR3. This pass worked from four sources:
the `## B07` rows of `planning/review/R8-bead-actions.md`, the rulings L8-01 to L8-07 in `R8_LEAD_DECISIONS.md` (with
L6-02..L6-06 and L7-01..L7-05 kept), PR3's `B07-notes.md` and `LEAD.md`, and a fresh review against the plan and the
§0.8 binding files. Four read-only reviewers covered WP-20 kernels, regulation and EOS, the synthetic company and gym,
and workbench and M1 acceptance. An integrator checked every proposed edit against the plan text before applying it.

Every `br` call used `--lock-timeout 60000`, and long text went through a Python subprocess argument list. Each saved
body in `PR4/B07/` equals the live description. 24 of 32 beads changed. No statistic, threshold, priority, label or
status changed, and no edge was removed. The only title change is BD-170's, which L8-05 / BDF8-10 directs.

## 1. Beads changed

### R8 actions

- **BD-170** (BDF8-10, L8-05). Retitled and rewrote the body to say "outside every M0–M2 acceptance closure" and "in no
  M0–M2 acceptance closure". The body says the spike's recorded result, pass or fail, informs BD-205 and the M3 design
  freeze (§§55.2, 55.4, 55.10; App. F.1 UA-FSIM-02; D-12, D-28). It states that membership in the BD-215/223/226/231
  closures through BD-205 is expected and earns no admission credit. It narrows the Placement §57.6 sentence to M0–M2
  and adds acceptance item 5 (the disposition is the `gtr_` digest BD-205 cites, never admission evidence). The
  `BD-205 → BD-170` edge and the §57.6 firewall check are kept. Also added the BD-097 upstream line for that `gtr_`.
- **BD-165** (BDF8-15, L8-01). Replaced the enrichment `[DESIGN]` check-3 default ("record it as not applicable before
  renders exist") with the ruled contract for `GATE-TRF-06/M1/synthetic`. Checks 1 and 2 are the stage pass rule over
  the declared M1 scope. Check 3 runs only on generated rows that already exist for that scope. Otherwise the stage
  records a typed pre-render disposition and claims no render parity. M4 keeps full zero-drift renders (BD-258,
  BD-373). A `gtr_` with neither result fails BD-097 admission, and BD-189 carries the same disposition. Extended
  description acceptance #3 and the acceptance-criteria field, and added a six-case "Round 8 `L8-01`" test block: no
  rows → `pre_render`; an existing matching row → zero drift; a drifted row → fail; a missing disposition → admission
  fail; a consumer citing parity → rejected; metamorphic rows from an unrelated scope → outcome unchanged.
- **BD-184** (L8-01, plus wording that the BDF8-10 quoter audit missed). "In no closure (D-28)" now reads "in no M0–M2
  acceptance closure (D-12, D-28)", and the spike's result informs BD-205. The BD-165 stage-map row and the
  acceptance-criteria field carry the L8-01 scoped check 3 and the pre-render disposition. A Round 8 test makes the
  disposition and its rejection testable.

### WP-20 commercial kernels

- **BD-160.** Added §17.3.4's mismatched-input-vintage controls at composition level ("BD-160 and BD-162 test the
  composition, including correction and mismatched input vintages"): 186 across a gas-day boundary, 103 for a different
  point or support, and 561 for a superseded measurement vintage. No `alc_` is written. Named the top-layer
  `fpline-service` coordinator from §42.3. Added the BD-097 upstream for its KA-SCHED, KA-SUB-13 and GATE-CORE-08
  `gtr_` records.
- **BD-161.** Added a 154 `SegmentMonthUnbalanced` test (INV-LIQ-01) with an in-band control, plus the BD-097 upstream
  for its KA-LIQ-02..05 records.
- **BD-162.** Added description criterion 7, a candidate-bound KA-MEAS-01 `gtr_` through BD-097 with the
  "adjustment verb refuses" fallback recorded as the typed result. Added criterion 8, the ledger-side vintage-mismatch
  control. The bead now says it reads only the cited `curt_` id and originating-receipt digest from pinned M1 fixtures,
  BD-160 builds the record, and BD-456 replays it. Added BD-338 (whose `alc_` receipts the ledger composes over) and
  BD-097 as upstreams.
- **BD-163.** Named BD-038 (`fpline-forecast`) and `fpline-formats` as the §42.3 crate dependencies, and added the
  BD-038 edge. Fixed the logging rule: the moment tests and golden draw log the reproducible lab `seed`, and
  `seed_commitment` is only for sealed episode roots. The old "seed_commitment only" wording would have made those
  tests impossible to reproduce.
- **BD-164.** Inlined §52.3's fixture rosters for KA-DATA-12 (eight cases) and KA-DATA-13 (five cases). Added one
  candidate-bound `gtr_` each for GATE-DATA-07, KA-DATA-07, -12 and -13 through BD-097 (already reached), with every
  fallback recorded as a typed result.
- **BD-336.** The E2E line now says the pure fixture entry points emit diagnostics that BD-164's independent gate
  runner consumes. The old wording had this implementation bead running the gates.
- **BD-338.** It carries `curt_` as an opaque id plus originating-receipt digest and never decodes or supersedes it.
  BD-089's role is now the tariff contract shapes that the caller resolves into the neutral PDA LegalFact input:
  `fpline-prover` takes no `fpline-tariff` dependency, and §42.3 lists only claim and eos. Added the 186/103/561
  input-identity negative. Replaced "the parent bead's random-split denominator" (in both the description and the
  acceptance criteria) with KA-SCHED-04's 10³ point-days per method and KA-SUB-13's 10⁶ random splits.
- **BD-456.** Corrected the `OPEN-SUB-2` usage. §38.5 binds holiday calendars to each jurisdiction. `OPEN-SUB-2`
  covers Canadian and non-NAESB gas-day start and base conditions as per-tariff rows, with no default, verified before
  use. Named the `fpline-service` coordinator that the harness drives.

### Regulation, safety and EOS

- **BD-166.** Added the §23.8 maintenance-clock rows 192.745(a), 192.739(a) and 195.420(b) (§23.14: "M1: CRM and
  maintenance regime rows"). Before this, GATE-CONSOLE-01's twice-yearly cadence had no source row. Added them to
  GATE-REG-01 in the description and the acceptance criteria. Inlined the `CloseIntervalSurvey` and `CoatingSurvey`
  fields (§21.3). Added the 192.607(e) boundary test (exactly 2 years apart is one population) and a cadence unit test
  that keeps the thresholds as row data (INV-SAFE-05).
- **BD-167.** The KA-HOOP-02 description now names the 12-in, 24-point RSTRENG profile at 30% wt, and records Modified
  B31G's 1.352 as a shape-credit control, not a tolerance. Acceptance items 1 and 2 now state each KA's precision and
  KILL-HOOP-1's ≥ 10⁶ realisations, compared by action ID, scope, deadline, restrictions and discharge predicate.
- **BD-168.** The twice-yearly rule is now 195.420(b): twice each calendar year at ≤ 7½ months. The old "≤ 7½ months"
  alone accepted one inspection a year. Listed the other §23.8 clocks with their plan cadences. Added negatives for 404,
  411 and 305, and §23.9 reportability tests: after 2027-06-30 with no posted amount → `Indeterminate`; (a)(11) has no
  clock; the (a)(10) 5-calendar-day clock; the (a)(1)–(9) 5/10-working-day clocks; the four-condition 5-bbl exemption.
  KA-CON-03 now names its (α, 1 − β) pairs.
- **BD-337.** Made the same cadence, negative and reportability additions as BD-168. Replaced "original-clock Fold"
  with the six obligation ids and the never-reset-on-replay rule. Replaced "Gym-only registered commands" with the three
  M1 verbs and their world classes, in the description and the acceptance criteria.
- **BD-169.** The e2e runs the isolated std-only parity harness. `fpline assay gas-props run` lives in the M3 crate
  `fpline-assay` and is exercised at BD-206. The boundary is plain SI under BD-014's conventions, with no
  `fpline-units` link at M1 (§42.3, §43.4). A missing attempt is `NOT-RUN` (§12.15).
- **BD-339.** Added notices and "one covered segment dropped" to the mutation set (§22.10). Split 206 (superseded
  edition) from a missing or late duty, which is a KILL-HOOP-1 violation. Added the "class without `class_floor` fails
  the build" check (B6 P2) and the `class_final`/`due_final` projection checks. Listed the CI selectors.

### Synthetic company and gym

- **BD-171.** Added one seeded case for each refusal its table lists that no test exercised: 101, 102, 142, 301, 706,
  709, 740, 760 and 765. Names were checked against REGISTRIES §1.3. Replaced the dangling "see the proposal" with a
  rule: the run binds BD-156's `N-SCRIPT` code and digest and parameterizes it only for company v0. Added BD-156 as an
  upstream.
- **BD-173.** The e2e log fields gain `ts`, and `seed` becomes `seed_commitment` for sealed roots, with the lab `seed`
  only for unsealed fixtures (§57.2, BDF-023).
- **BD-174.** BD-156 ships only `N-SCRIPT`, `N-TARIFFMAX` and `N-POS`. `N-HOLD` and `N-LP` arrive with BD-187 at M2,
  which is not upstream. The bead now builds T1-scoped hold and LP-planner arms on BD-331's toy model, with code,
  digests and known-answer tests, and adds unit tests for them. It fixes the out-of-scope line that credited BD-156
  with all null arms, and adds the BD-097 upstream.
- **BD-175.** The fit statement now uses c̄_pre (before retries) and exact rational comparisons:
  C_pre × 41,472 ≤ 500,000,000 × N_calls, and the same with 27,648. These are B7 FINAL's `500,000,000 / 41,472 =
  12,056.33` and `/ 27,648 = 18,084.49`. The old rounded thresholds 12,056 and 18,084 misclassify the boundary interval.
  Defined the binding statement as the lower of the point and upper-bound statements, with "fits, not robustly" as a
  label only. Added the BD-097 upstream.
- **BD-176.** The e2e `seed` field becomes `seed_commitment` for sealed seeds, with the lab `seed` for violator
  fixtures. Added the BD-097 upstream.

### Workbench and M1 acceptance

- **BD-181.** Added BD-308 as an upstream. It ships the M0 `replay bundle prepare` handler, whose `check` twin is in
  this bead's fuzzed roster (§44.3).
- **BD-183.** Added BD-120 (`GATE-RB-07/M1/t4`) and BD-133 (`GATE-DEC-02/M1/calibration-status`) as upstreams. GATE-COUP-03
  freezes their exact `gtr_` ids before replay, and neither was reachable. The bare "`B07-notes.md`" reference became
  the explicit PR3 path, described as a lower bound.
- **BD-184.** Beyond the R8 items above:
  - The BD-174 row now carries class `record` and the frozen KILL-GYM-MEANING pass, kill and unqualified rule from
    §52.3 verbatim, with the matching criterion-3 bullet.
  - Added stage-map rows for GATE-GYM-RESUME-01 (BD-328), the GATE-CBR-01 M1 gym-company stage (BD-173) and
    GATE-QST-02 M1 (in the BD-183 row), and KA-SUB-13 in the BD-160 row.
  - Added a paragraph on §52.3 rows that name M1 but have no §55.4 row: KILL-MCP, GATE-OSN-REGIME, GATE-CAP-01's pilot
    and GATE-CORE-13. A required stage without a producer leaves GATE-DLV-01 unwritten (GATE-GATE-01).

### Unchanged (verdict none)

BD-172, BD-177, BD-178, BD-179, BD-180, BD-182, BD-241 and BD-457. Their codes, verbs, fixtures, logging and edges
match the plan.

## 2. Beads created

None. BD-696..BD-707 are unused. `B07-created.jsonl` is empty.

## 3. Edges added (child → parent, `br dep add`)

| Child | Parent | Reason |
|---|---|---|
| BD-162 (fpl-bd-162-im07) | BD-338 (fpl-bd-338-zltm) | Composes over BD-338's `alc_` receipts (§17.3.4, BDF-107) |
| BD-162 (fpl-bd-162-im07) | BD-097 (fpl-bd-097-en2) | KA-MEAS-01 `gtr_` |
| BD-160 (fpl-bd-160-fm1) | BD-097 (fpl-bd-097-en2) | KA-SCHED, KA-SUB-13, GATE-CORE-08 `gtr_` |
| BD-161 (fpl-bd-161-vp9) | BD-097 (fpl-bd-097-en2) | KA-LIQ-02..05 `gtr_` |
| BD-170 (fpl-bd-170-gbt) | BD-097 (fpl-bd-097-en2) | Spike-disposition `gtr_` that BD-205 cites |
| BD-174 (fpl-bd-174-h55) | BD-097 (fpl-bd-097-en2) | KILL-GYM-MEANING `gtr_` |
| BD-175 (fpl-bd-175-bw3) | BD-097 (fpl-bd-097-en2) | KILL-RLPIPE token-envelope `gtr_` |
| BD-176 (fpl-bd-176-5k8) | BD-097 (fpl-bd-097-en2) | KILL-GYM-HACK `gtr_` |
| BD-163 (fpl-bd-163-l6u) | BD-038 (fpl-bd-038-o2f) | `fpline-hub` depends on `fpline-forecast` (§42.3) |
| BD-181 (fpl-bd-181-9w3t) | BD-308 (fpl-bd-308-xz5n) | M0 `replay bundle prepare` in the fuzzed roster |
| BD-183 (fpl-bd-183-66z8) | BD-120 (fpl-bd-120-j15) | Manifest pins the `GATE-RB-07/M1/t4` `gtr_` |
| BD-183 (fpl-bd-183-66z8) | BD-133 (fpl-bd-133-zcd) | Manifest pins the `GATE-DEC-02/M1/calibration-status` `gtr_` |
| BD-171 (fpl-bd-171-1nj7) | BD-156 (fpl-bd-156-3sm) | Binds the `N-SCRIPT` controller roster (`[DESIGN]`) |

Every new upstream is named in its child's body by plan id and br id, with what it supplies. Before each add,
`reach.py` showed the parent could not reach the child. `br dep cycles` reports none. The longest chain stays at 66
(depth.py). BD-170's depth rises from 18 to 22, so its through-length is 36, and it enters no M0–M2 closure. The
BD-097 edges add prerequisites only.

## 4. Proposals for the lead

1. **The `gtr_` writer convention.** About 89 beads write a `gtr_` without reaching BD-097. B07 fixed its own seven
   (BD-164 already reaches it through BD-336 → BD-166 → BD-165). BD-169 was skipped because its mention is generic.
   Proposal: either a graph-wide rule that every bead whose acceptance writes a `gtr_` depends on BD-097, or a written
   exemption saying `gate register` is reached through the acceptance epic.
2. **BD-162 → BD-160 was held back.** BD-162 consumes BD-160's `sch_` and `curt_` records, but the edge would make the
   longest chain 67. BD-162 now reads the curtailment identity from pinned M1 fixtures, and BD-456 does the
   cross-consumer replay. The lead decides whether a chain of 67 is acceptable.
3. **BD-171 → BD-156 was added under `[DESIGN]`.** It prevents a second scripted-controller implementation. If the plan
   means company v0's controllers to be independent of the toy battery, the lead may reverse it, along with the BD-171
   mitigation text.
4. **The owner of the T1 arms.** BD-174 now builds T1-scoped hold and LP-planner arms. BD-187 (another batch, M2) may
   adopt them only through its own registration. Its owner should confirm or add a cross-reference.
5. **The owner of the neutral `fpline-formats` allocation contract.** No bead is assigned to author the S0 `sch_`,
   `ms_`, `alc_` and FMT-CURTAIL-1 types: §39 at plan line 15409 and §42.3 at 16078 name no producer. BD-033 defines
   `ScheduledQuantity`, BD-160 defines the `sch_` record and BD-338 returns `alc_`. I did not assign ownership inside
   BD-338, because that would conflict with BD-033 and BD-160. A lead ruling is needed.
6. **The §57.4 plan rows.** These need plan edits: the BD-170 title, the BD-169 "GATE-EOS-NIST may pass here" wording,
   listing BD-166's maintenance rows, and the GATE-CORE-13 M1 producer (see §6).

## 5. `[DESIGN, proposed at polish PR4]` items

- **BD-165.** The record spelling `check3 = pre_render{scope, registry_version, absent_render_kinds}`.
- **BD-160, BD-162, BD-338.** The input-identity refusal mapping: 186 for a gas-day mismatch, 103 for a point or
  support mismatch, and 561 for a superseded vintage. §17.3.4 requires the test but names no codes.
- **BD-166.** The §23.8 maintenance rows 192.745(a), 192.739(a) and 195.420(b) as BD-166 regime rows. §23.14 places
  them at M1, but §57.4 lists no producer. BD-168 and BD-337 consume them.
- **BD-171.** Binding the run to BD-156's `N-SCRIPT` code and digest, and the BD-156 edge.
- **BD-174.** The T1-scoped hold and LP-planner arms built in this bead.
- **BD-175.** The exact rational fit classifier (C_pre × design calls ≤ cap × N_calls).

## 6. Plan defects (the plan was not edited)

1. **§57.4 BD-170 row** (line 21656). It still says "outside every acceptance closure", which contradicts L8-05 and
   §55.4 line 20505 ("in no M0–M2 acceptance closure").
2. **§57.4 BD-169 row.** It says "GATE-EOS-NIST may pass here", but §12.15 (line 4172), §43.4 and §42.3 make M1 an
   isolated record attempt and leave qualification to BD-206 at M3.
3. **§23.8 / §23.14 vs §57.4.** The maintenance rows 192.745(a), 192.739(a) and 195.420(b) are assigned to M1 but have
   no §57 producer, and 195.420(b) is the only source of GATE-CONSOLE-01's twice-yearly cadence.
4. **§52.3 KA-SCHED-02 and KA-LIQ-03 fallbacks** (lines 19203, 19213). They name an "EPSQ verb" and an "Arrival verb"
   that §17.5 and §18.5 never register. EPSQ comes from `gasday nomination prepare`, and the ETA comes from
   `batch position show`.
5. **No owner for the neutral formats.** §39 FMT-CURTAIL-1 (15409) and §42.3's "`fpline-formats` holds the neutral,
   typed allocation contract" (16078) name no producing bead.
6. **§55.4 omits M1 §52.3 rows:** GATE-GYM-RESUME-01 (19332), GATE-CBR-01 M1 (19404), KILL-MCP (19410), KA-SUB-13
   (19369), GATE-QST-02 M1 (19403), GATE-OSN-REGIME M1 (19313) and GATE-CAP-01 M1 pilot (19199). GATE-GATE-01 (19378)
   requires a producer for every required stage, but the plan does not say which of these rows are required at M1.
7. **GATE-CORE-13 has no M1 producer.** Its row (19123) and C-24 say "M1 toy", but its only producer, BD-193, is M2
   and is not reachable from BD-184.
8. **GATE-CBR-01's M1 stage is inconsistent.** §52.3 (19404) says "M1 gym company", but lines 1261 and 8153 say
   GATE-CBR-01 gates M2.
9. **No §57.4 owner for T1's null and LP-planner arms.** §57.4 gives BD-156 only three arms and BD-187 the rest at M2,
   while T1 (M1) needs a null and an LP planner.
10. **The refusal count.** §7.6 (line 2303) and line 21326 still say 268 codes, but L8-07 rules 272. This is assembly
    lag.
11. **The R8 BDF8-10 quoter audit missed BD-184's "in no closure (D-28)" wording.** It is fixed here.

## 7. Verification and verdict

- `python3 planning/tools/beads_check.py` on all 32 batch ids: 32/32 clean, with no failures by check (357 beads,
  1,463 edges, 0 nodes in cycles).
- `br dep cycles`: none. Longest chain: 66 before and after.
- `bv --robot-alerts` and `--robot-suggest` showed nothing for B07 before the edits.
- Every saved body in `PR4/B07/` was verified against the live description after its write.

**Verdict: material.** There are 13 new edges, correctness fixes (BD-168's cadence, BD-175's classifier, BD-163's
logging rule, BD-174's arm ownership, BD-456's OPEN-SUB-2) and the R8 L8-01 and L8-05 contracts.
