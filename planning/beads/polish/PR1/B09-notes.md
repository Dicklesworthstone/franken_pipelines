# Polish PR1 · B09 notes (the M3–M6 epics: BD-205..BD-231, BD-242)

Inputs: POLISH_BRIEF.md; `planning/beads/enrich/B09-proposals.md` (B09R-01..08); `planning/beads/enrich/B09-proposals-partial/proposals.md` (A-01..A-13); `beads_check.py`; the plan's §51.10, §52.3, §55.6–§55.10, §57.1–§57.7 and the §0.8 binding files.

Method: the batch was split across five forks:
- F1: BD-205..208;
- F2: BD-209..212;
- F3: BD-213..217;
- F4: BD-218..222 and BD-242;
- F5: BD-223..231.

Each fork worked to one standard for its beads:
- exact §52.3 rows;
- a milestone acceptance table with the producer and the §51.10 class of each row;
- a table of register rows outside every closure;
- a `### Children` decomposition sketch;
- the five test subsections.

I created the four child beads, added every edge, then read all 28 rebuilt bodies against the originals with a token and id comparison. Ids and facts that were lost (mostly in downstream lines and in BD-219's section column) were restored.

Final check: `beads_check.py` on the 28 batch ids plus BD-360..363 is clean (32/32), with no cycles. Graph totals are 328 beads and 1,217 edges. No edge was removed. No status, title, label or priority changed on a batch bead. Every body file in `B09/` equals the br description.

## 1. Beads changed

All 28 bodies were rebuilt in the ten-section form, and acceptance criteria and notes were refreshed. The 23 Codex bodies were compressed paraphrases, now expanded. Every original fact, id, number, fixture and refusal is kept, which was checked by script.

- **BD-205** (F1):
  - The register table gained §51.10 class and producer columns: LEAF-01 and KILL-LEAF are `kill`; LEAF-02, LEAF-03, the GATE-DET-01 solver stage and KA-HOOP-05 are `pass`; KA-BLOW-01 and INT-TOOLCHAIN-01 are `record`.
  - Non-closure rows added: KA-FLU-04, GATE-FSIM-RECONV and GATE-FSIM-DRIFT.
  - Corrected a wrong rationale: KA-BLOW-01 uses stated Z values and needs no GERG and no solver.
  - Named BD-360 as the consumer of the rung registry.
  - A-01 adopted as seven children, with BD-042 on every test child. A-02's alternatives are recorded (see §4). A-03 is kept as [DESIGN].
  - Tests added for KA-FLU-04, the rung registry, the LU order and the RECONV watch.
- **BD-206** (F1):
  - BD-362 named as upstream and as integrated child for KA-FLU-08 and the GATE-MEAS-05 M3 stage (A-04 item 4).
  - KA-FLU-05 kept as `cond:OPEN-FLU-3` and KA-BLOW-03 as `pass`.
  - The fs-gerg PR and its 90-day clock record are kept.
  - A-05: KA-FLU-06 is produced by a BD-207 child, and this bead's oracle manifest supplies the points.
  - GATE-EOS-NIST split into one stage per model (design).
  - Heating-value, purge and manifest-permutation tests added.
- **BD-207** (F1):
  - New upstream BD-169 named: the GERG port and its NIST oracle for KA-FLU-06 (A-07).
  - INT-FSIM-PACK-00/01 were shifted by one column and are realigned to §52.4.
  - Non-closure rows: GATE-PACK-01 (`kill`), GATE-UPSTREAM-01 (`cond:OPEN-SUB-6`) and KILL-DONATE (`kill`).
  - A-06 adopted as eight children. A-08 default: T1 soil cards are consumed by BD-242.
  - Two-host pack, upstream-probe and departure-model tests added.
- **BD-208** (F1):
  - KA-NET-03 had been copied from §11.15 with shifted cells and no fallback. It now uses the §52.3 text and is listed as non-closure.
  - Also non-closure, each with exact text, producer and tests: KA-SUB-07, KA-DATA-06, GATE-DATA-06 and GATE-DATA-05 (`cond:OPEN-EBB-HARVEST`).
  - A-10: the §52.3 scope governs and SYS-LIQ-1 is a diagnostic.
  - A-09 adopted, plus child 8 (stations and interconnects) and child 9 (a conditional M3 harvest).
  - The §54.2 defaults for OPEN-NET-1 and OPEN-EBB-HARVEST added.
- **BD-209** (F2):
  - Integrated BD-360 (KILL-EXPLICIT-WORLD, a hard stop, class `pass`) as upstream and as child.
  - KILL-SURR-AUTH added as a non-closure row.
  - Also added: the rung registry; the branched-feasibility floor (4.934 → 2.952 MPa); EventWindow and single-pipe MoC equations; the Δlinepack posterior handed to BD-211; the §13.16 verbs; the refusal list with §7.6 names.
  - The children sketch has 14 items (A-11's nine plus five).
  - The header uses the full §57.5 title, because the br title is cut mid-id and trips check R.
- **BD-210** (F2):
  - B09R-01 applied as six children: harness, SYS-HYD-1 and scale workloads, a fast-inaccurate/accurate-slow fault child, a single [meta] combiner, and the LONGSTEP [KA] child.
  - B09R-02 applied: a versioned config block; solver-only and end-to-end time in one record; hardware kept out of the trajectory digest.
  - Added the §51.2 kind-F conjunction rule and the 16.4 ms per gas-day figure (FINAL D-19, §13.14).
- **BD-211** (F2):
  - Six non-closure rows added: GATE-HYD-T6, GATE-HYD-DLP and GATE-HYD-CAL (Viking leg), GATE-DATA-09, KA-DATA-05 and KA-DATA-09.
  - GATE-HYD-T6 is shown to be live: C-07 retargets it to Viking, and §13.19 says it counts only with KILL-PHYS-NULL.
  - REF-122 inheritance stated, and an 11-item children sketch added (A-13).
  - Polish restored the upstream fixture facts (the 26-node Y-network and D-19's scale fixture) and the downstream gym gate ids.
- **BD-212** (F2):
  - New upstream BD-209 named, because the BatchParcel, QualityParcel, MixingCard and EventWindow types live in fpline-hydro (§13.3).
  - GATE-LIQ cites BD-209's KA-HYD-03/-04 records instead of re-running them (A-12).
  - KA-CON-01 added as a non-closure row, with the NPW formula.
  - Refusals now carry number and name; 137 was missing and is added.
  - GATE-EOS-TABLE-01 attributed to BD-213, as §52.3 says. A 14-item sketch added.
  - Polish restored the downstream gym gate ids.
- **BD-213** (F3):
  - Header carries the full title.
  - Refusal names added: 560 KeyConflict, 561 StaleAnchor, 605 MidEpisodeEngineChange, 607 UnmodelledChannel and 630 SealedWorldQuery.
  - The bead now inherits KILL-EXPLICIT-WORLD and REF-122.
  - Four gate rows with classes; children C1–C8.
  - Polish restored the BD-242 downstream ids (KA-HYD-06, GATE-CMP-RESP-01, KA-HYD-09).
- **BD-214** (F3 + polish):
  - GATE-FA-02/03 are class `record`, with the NOT-RUN rule.
  - INT-FA-PL-001 and FA-ACC-PL-14..19 written out.
  - GATE-FA-01, KILL-FA-SCALE and KILL-FA-FIT listed outside every closure.
  - The 2,500-entry cap marked [HYP].
  - Refusal 511 corrected to IntentOutsideCatalog. Children C1–C4.
  - Polish added edge BD-214 → BD-204 (§57.7 rule 7) and named it upstream.
- **BD-215** (F3):
  - The full 16-row §55.6 M3 table, each row with producer and class (stated or proposed).
  - Five proposed required stages that §55.6 omits.
  - 26 M3 register rows outside §55.6, each with its host.
  - Exact GATE-DLV-03 and GATE-GATE-01 rows, the §51.10 eligibility rules and the firewall result.
  - Children C1–C5 (B09R-03).
  - Polish restored the downstream lines, with their gate ids and the 192.933(a), §20.2 and §39.7 facts.
- **BD-216** (F3):
  - GATE-CAP-01 and GATE-CAP-03 are `kill`, with GATE-MKT-02 and KA-DATA-12 as consumer.
  - Under the OPEN-DATA-KEY default, key-only inputs are `refused`. The EBB Index of Customers enters only with approval (F-B5-08). OPEN-CAP-3 added.
  - Children C1–C8.
  - Polish restored the BD-218 and BD-220 downstream ids.
- **BD-217** (F3):
  - GATE-MEAS-05's M4 Alliance stage reruns BD-362's check.
  - Inlined the D-15 fixture (300 kg/s, 4.50 MPa floor, 4.934 → 2.952 MPa), the Alliance exclusion and the 192.933(a) derates (720, 852 and 1,075 psig).
  - GATE-HYD-CAL's Alliance leg added as a non-closure row.
  - Refusal 230 corrected to EvidenceCeilingExceeded. Children C1–C5.
  - Polish restored the BD-222 downstream ids.
- **BD-218** (F4):
  - Rewritten from a compressed body under the full §57.5 title.
  - 13 M4 rows with classes: 11 `pass`, GATE-CAPX-01 `record` and KILL-OSN-MULT `kill`.
  - Held-but-not-produced rows: KILL-HOOP-1, GATE-MKT-03 and the GATE-WF-01 M4 cases.
  - Also: the WF-03 chain, the CVaR formula, and the verbs and refusals (REF-288..291 and 790..794). 13 children.
  - B09R-04 is resolved by BD-361.
  - Polish restored the full X-08 gate ids.
- **BD-219** (F4):
  - GEN-01/-02 are `kill`; HAZ-01, PIG and HOOP rows are `pass`.
  - Added the compatible-τ procedure, the first-passage increment and the segment-union law.
  - Non-closure rows: KA-PIG-01, KA-PIG-03, GATE-GIRTH-KAT-01, KA-DATA-08 and the KA-DATA-13 M3 AER fit. 12 children.
  - Polish restored the dropped § column (§21.14, §22, §22.6, §22.13, §33) into the id cells.
- **BD-220** (F4):
  - GATE-WALL-01 is `pass`; KA-FA-06 is `cond:OPEN-DATA-7`.
  - Added Part 358, `metrics@1`, the Reg G renderer (REF-796, REF-520), the AccessEvent and the OPEN table.
  - Refusal corrected to 303 ShipperConfidential (the old body had 301/302). Six children.
- **BD-221** (F4):
  - VALIDITY is `kill`; EPOCH is `record`.
  - Added ρ_Q, the roster rules, `obo_`, the T4 vote rule and a release-time `ivq_` check.
  - Consumed rows: GATE-RQ-01 and GATE-GYM-RESPONSE-01 (program lane).
  - No edge to BD-246 or BD-242. Seven children.
- **BD-222** (F4):
  - Seven rows `pass`; GATE-CRYO-01 is evaluated per leg.
  - Added the storage, ratchet, plant-balance and profit equations, `mkc_`, the joint Clopper–Pearson LDS rule and the 192.12 dates.
  - Non-closure rows: KA-STOR-01/02, KA-CRYO-01, GATE-BLOW-01 and the KA-CON-01 LDS run.
  - B09R-05 adopted as child 5 (OB-UNGS-BRA replay across an epoch with a stable occurrence id). 11 children.
- **BD-242** (F4):
  - Three rows `pass`.
  - Added the R2T energy equation, U_o/R_ext, the Kusuda–Achenbach soil wave, `ivq_`, the `ctl` grammar and refusals 490, 135, 122, 408 and 230.
  - A-08: child 2 consumes BD-207's T1 soil cards. Eight children.
- **BD-223** (F5):
  - The full §55.7 map with producer and class.
  - Non-closure rows: KA-PIG-01/03, GATE-BLOW-01, KA-CRYO-01, KA-STOR-01/02 and GATE-FSIM-RECONV.
  - Children C1–C5 (B09R-03):
    - C1: the GATE-WF-01 M4 branches with separate selected, authorized/applied and effective evidence;
    - C2: GATE-ROBOT-02;
    - C3: CEO-PLAY-01 (`record`);
    - C4: WORK-01 (`record`);
    - C5: the meta suite.
- **BD-224** (F5):
  - Header fixed. Added the §21.13 source detail.
  - Gate map: GATE-REG-01/02 order, with GEN-01/02 and the baseline required before any rank, and no "safe" label.
  - Proposed an M5 map stage key. Children C1–C6.
- **BD-225** (F5):
  - Kept outside every closure. GATE-OT-01 must pass before any byte; the ten D-02 flags are false; D-35 refusals 480–483.
  - GATE-TEL-01 and GATE-MULTINODE-01 added as standing trigger rows (§39.10).
  - Partner intake and release producer added (B09R-06).
- **BD-226** (F5):
  - M5 map added.
  - A base disposition producer with six partner states that never depends on BD-225 (B09R-06).
  - An M5 GATE-WF-01 child and firewall negatives (B09R-03).
- **BD-227** (F5):
  - Header fixed.
  - Added the full GATE-CEO-E2E-01 pass rule (`pass`), GATE-CORE-05 and `org check` at company scale.
  - GATE-GYM-HUMAN-01 is NOT-RUN under the default. The ShadowPublic replay is a separate witness. Children C1–C6.
- **BD-228** (F5):
  - Publication lane only; D-21 frozen.
  - Added §30.5, §33.6 and §34.5, OPEN-LEADERBOARD and OPEN-GYM-LONG-CONFIRM.
  - GATE-GYM-REPLAY-01 and KILL-GYM-HACK are release prerequisites.
- **BD-229** (F5):
  - Header fixed.
  - The API read is its own `pass` stage with three witnesses: the OPEN-SUB-12 ADR, an approved client/transport and KILL-LIVE-CR PASS (B09R-07).
  - No write path; the OPEN-ADVISORY-LIABILITY default applies.
- **BD-230** (F5 + polish):
  - Header fixed. Added the §41.6 donation table, one `kill`-class adoption stage per donation, FD-FSIM-00 per merge and the owner-approval rule.
  - Added the 90-day clock and M6-cut rule.
  - Polish integrated BD-363 as child C2 and upstream (B09R-08).
- **BD-231** (F5):
  - M6 map added; BD-228 and BD-225 are outside the closure.
  - GATE-CEO-E2E-01 and the API stage are `pass`.
  - An M6 GATE-WF-01 child produces the Sim matrix and the ShadowPublic replay (B09R-03).

## 2. Beads created (4; recorded in B09-created.jsonl)

- **BD-360 · fpl-bd-360-o6ho** · test `[fault]`, M3, wp-24.
  - What: the KILL-EXPLICIT-WORLD build gate. A static `xtask check-explicit-world` check, the runtime REF-139 refusal and seeded mutations. A hard stop, class `pass`.
  - Serves BD-209.
  - Why: a §51.10 hard stop with no producer in §55.6 or §57.5. It must exist before the first world-advance code merges.
- **BD-361 · fpl-bd-361-0e8q** · test `[KA]`, register M3 (label m4, copied from BD-218), wp-27.
  - What: KA-CAPX-01, the §27.2 looping ratios (1.109, 1.265, 1.512, 2.0) checked against the R1 steady solve within 1%.
  - Serves BD-218.
  - Why: an M3 row hidden in an M4 epic (B09R-04). It needs only BD-209.
- **BD-362 · fpl-bd-362-k277** · test `[fault]`, M3, wp-22.
  - What: the GATE-MEAS-05 M3 stage plus the KA-FLU-08 law-admission matrix (REF-121, REF-122, REF-125). The liquid leg is `cond:OPEN-FLU-3`.
  - Serves BD-206.
  - Why: an M3 register row hosted only by the M4 epic BD-217 (A-04 item 4). The §55.6 kill rule relies on its REF-122.
- **BD-363 · fpl-bd-363-onaq** · task, M6 label (runs in M5), wp-23.
  - What: open the `fs-gasnet` upstream PR from `fpline-hydro`, with UA-FSIM-02 receipts and GATE-PHYS-VER evidence, and register the KILL-DONATE due date.
  - Serves BD-230.
  - Why: no bead opened this PR (B09R-08, F5). As a BD-230 child it could not open before M5 acceptance, which would squeeze the 90-day clock into M6.

## 3. Edges added (16)

| # | From → to | Reason |
|---|---|---|
| 1 | BD-360 → BD-042 | Test bead logging harness |
| 2 | BD-360 → BD-205 | Leaf admission and rung registry |
| 3 | BD-209 → BD-360 | The engine epic integrates the build gate |
| 4 | BD-361 → BD-209 | The R1 steady solve |
| 5 | BD-361 → BD-042 | Test bead logging harness |
| 6 | BD-218 → BD-361 | The M4 epic consumes the M3 record |
| 7 | BD-362 → BD-169 | The GERG port and its NIST oracle |
| 8 | BD-362 → BD-204 | M3 ordering (§57.7 rule 7) |
| 9 | BD-362 → BD-042 | Test bead logging harness |
| 10 | BD-206 → BD-362 | The EOS epic integrates the admission test |
| 11 | BD-207 → BD-169 | KA-FLU-06 needs the GERG port and its oracle (A-07) |
| 12 | BD-212 → BD-209 | The liquid types live in fpline-hydro; KA-HYD-03/-04 reuse (A-12, §13.3) |
| 13 | BD-214 → BD-204 | M3 work starts after GATE-DLV-02 and GATE-PROG-01 (§57.7 rule 7). WP-18 stays BD-145, BD-196 and BD-214 |
| 14 | BD-363 → BD-223 | §41.6 "donation after M4". BD-209 is reached through it |
| 15 | BD-363 → BD-042 | §57.2 logging for the packaging run |
| 16 | BD-230 → BD-363 | The adoption stage reads the PR-open record |

## 4. Proposals for the lead

**Registry decisions (plan edits, not made):**
- Register KILL-EXPLICIT-WORLD (BD-360) and the GATE-MEAS-05 M3 stage (BD-362) as required GATE-DLV-03 stages in §55.6.
- Register GATE-WF-01 M3 (BD-215 C1), GATE-COUP-03 M3 (C2) and the GATE-GATE-01 recheck (C4). §52.3 requires them per milestone.
- Decide whether KA-CAPX-01 (BD-361) is a required M3 stage. By default it sits outside GATE-DLV-03 and inside the M4 closure.
- Decide non-closure membership for the 26 M3 rows listed in BD-215 §4.6 and the M4 rows in BD-223. The strongest candidates are GATE-MEAS-05 M3, KA-FLU-04 and GATE-PACK-01.

**Placement decisions:**
- GATE-GIRTH-KAT-01 is an M3 row hosted by M4's BD-219. Move its producer to BD-167, the M1 burst cards? Under the OPEN-SAFE-2 default it closes as `record`.
- KA-DATA-05 (GTN Kingsgate) may belong with the XPress hindcast rather than BD-211.
- KA-BLOW-01 (A-02): it stays in BD-205 per §55.6. Moving it beside KA-BLOW-03 in BD-206, or into a §24 Blowdown bead, needs a §55.6 edit.
- If the M3 geo.context/NPMS harvest goes to a Survey bead, add BD-208 → that bead and drop BD-208's child 9. This is cross-batch: B03's BD-288 holds the M0 NPMS pins.
- GATE-FILE-03 and GATE-SCHED-03 (M3) have no host anywhere. They are outside this batch and need an owner.

**Edges to add at decomposition (all inside the batch, none now):**
- BD-360 → BD-209's EventWindow and world-advance children (4 and 5).
- BD-207's KA-FLU-06 child → BD-206's oracle-manifest child.
- BD-242's R2T child → BD-207's soil child.
- BD-215 C1 → the action and record producers its case list uses.

**Redundant edges (record only, all plan-mandated, none removed):**
- BD-206 → BD-169 and BD-206 → BD-204 (now implied via BD-362).
- BD-208 → BD-072.
- BD-209 → BD-205.
- BD-211 → BD-123.
- BD-212 → BD-161 and BD-212 → BD-205.
- BD-214 → BD-145.
- BD-215 → BD-206, BD-210, BD-211 and BD-212.
- BD-216 → BD-164 and BD-216 → BD-141.
- BD-217 → BD-206.
- BD-218 → BD-215.
- BD-219 → BD-167.
- BD-220 → BD-214 and BD-220 → BD-157.
- BD-221 → BD-193.
- BD-222 → BD-215.
- BD-242 → BD-209 and BD-242 → BD-213.
- BD-223 → BD-216 and BD-223 → BD-217.
- BD-224 → BD-219, BD-224 → BD-165 and BD-224 → BD-199.
- BD-227 → BD-157.
- BD-230 → BD-206, BD-230 → BD-207 and BD-230 → BD-219.
- BD-231 → BD-227.

**Re-prioritisation:** none proposed.

**Firewall (§55.10 / §57.6):** it holds.
- BD-215's closure is now 262 beads. It contains no WP-06 or WP-28 bead and neither BD-056 nor BD-067; WP-18 is exactly BD-145, BD-196 and BD-214.
- BD-226 and BD-231 do not reach BD-225, and BD-231 does not reach BD-228.
- BD-361 is in the M4 closure only. BD-363 is in the M6 closure only.

**Stray files in the project root (not B09's; nothing deleted):** fifteen 260-byte files named by number (009, 165, 185, 206, 209, 212, 213, 216, 218, 219, 222, 242, 243, 249, 258), all created at 22:41:10. The B10 worker's first `reach.py` call passed `NNN>MMM` pairs unquoted, and zsh MULTIOS wrote its stdout ("244>042 True" …) to each target. The lead may remove them.

**Titles:** the br titles of BD-209, BD-213, BD-218, BD-219, BD-222, BD-225 and BD-227 are cut at br's length limit. Most body headers carry the full §57.5 title; BD-225's and BD-227's keep the truncated title and give the full one in the field table. The lead may want to shorten the br titles so they never cut mid-id (check R).

## 5. `[DESIGN, proposed at polish PR1]` items

- **Child sketches.** Every child sketch in the 28 epics (named children, the stages each produces, and upstream edges). Nothing is created before each milestone's planning round (§57.1), except BD-360..363.
- **Derived §51.10 classes.** Wherever §52.3 and §55 give no class, the bodies mark the class as "proposed" or "derived; gates.toml governs". Main cases:
  - `kill`: LEAF-01, GEN-01/02, VALIDITY, KILL-OSN-MULT, GATE-PACK-01 and GATE-HYD-T6;
  - `record`: KA-BLOW-01, INT-TOOLCHAIN-01, INT-FSIM-PACK-00, GATE-CAPX-01, EPOCH-01 and CEO-PLAY-01;
  - kill-type closes for GATE-GYM-MEMO-01 and GATE-EOS-TABLE-01;
  - GATE-CRYO-01 is evaluated per leg.
- **Stage keys and witnesses.**
  - One GATE-EOS-NIST stage per model.
  - An M5 map stage key (an M5 stage of GATE-GIRTH-PUB-01).
  - Partner intake and release, and base disposition stages.
  - The API read stage with three witnesses.
  - One adoption stage per donation.
  - The KILL-DONATE clock rule: the PR-open record starts the clock. A donation still inside its window at the M6 cut is reported pending, and the local crate stays selected.
  - BD-363 opens by 2029-08-31.
- **Mechanisms.**
  - `xtask check-explicit-world` (BD-360).
  - The KA-CAPX-01 fixture and the ≤1% comparison (BD-361).
  - The law-admission matrix (BD-362).
  - The rung registry split: BD-205 builds the surface, BD-209 registers the gas rungs.
  - A-03's LU elimination order, recorded with the graph digest.
- **Rules and refusals.**
  - 616 RankBelowRule.
  - BD-242: a segment with no admitted soil card refuses thermal claims with REF-203.
  - BD-221's release-time `ivq_` check on TRK-SCHED-01.
  - BD-222 child 5's clock replay.
  - Refusal 230 for a daily parity claim that has no daily holdout.
  - A WF-10 scheduling-handoff M3 branch.
  - A GATE-GYM-THRU-01 target change is re-registered as a pass-rule change.
- **Field spellings and treatments.**
  - B09R-02's config and timing field spellings.
  - GATE-HYD-T6 treated as a hindcast, by analogy with N2.
  - KA-CON-01's sample-interval card. Its 80.0 s travel time is derived arithmetic.
- **Test fixtures.** Partner-state fixtures are seeded as synthetic `gtr_` records and never taken from BD-225.

## 6. Plan defects

1. **Hard stops and stages missing from §55.6.**
   - KILL-EXPLICIT-WORLD is a §51.10 hard stop at every build from M3, but no §55.6 row or §57.5 bead produces it. It is now BD-360.
   - GATE-MEAS-05 is M3 in §52.3 and §14.16, but only §55.7 (BD-217, M4) names it. It is now BD-362.
   - §55.6 also omits the M3 stages of GATE-WF-01 and GATE-COUP-03, which §52.3 registers per milestone.
2. **M3 rows with no producer, or a producer at the wrong milestone.**
   - With no §55.6 or §57.5 producer:
     - KILL-SURR-AUTH;
     - GATE-HYD-T6, GATE-HYD-DLP and GATE-HYD-CAL;
     - GATE-PACK-01, GATE-UPSTREAM-01, KILL-DONATE, KA-FLU-04, GATE-FSIM-RECONV and GATE-FSIM-DRIFT;
     - KA-SUB-07 and KA-NET-03;
     - GATE-DATA-05, -06 and -09, and KA-DATA-05, -06 and -09;
     - KA-CON-01.
   - Hosted by M4 epics: KA-CAPX-01 (§52.3 and §27.13 say M3, but §55.7 and §57.5 place it in BD-218), KA-DATA-08, KA-DATA-13's M3 AER fit, and GATE-GIRTH-KAT-01.
   - With no host at all: GATE-FILE-03 and GATE-SCHED-03.
3. **M4 rows in no §55.7 row:** KA-STOR-01/02 and KA-CRYO-01 (their own §52.3 rows say "M4 (BD-222)"), GATE-BLOW-01, KA-PIG-01 and KA-PIG-03.
4. **The fpline-liquids dependency conflict.** §42 gives fpline-liquids the dependencies "numerics, assay". But §13.3 puts BatchParcel and EventWindow in fpline-hydro, and §41.6 says fpline-hydro covers "liquids steady and batch hydraulics". §57.5's BD-212 dependency list also omits BD-209, although WP-25 lists WP-24 upstream.
5. **One producer per stage is broken (GATE-GATE-01).** §55.6 assigns KA-FLU-05, -06 and -08 and KA-BLOW-03 jointly to "BD-206, BD-207". It lists GATE-EOS-TABLE-01 under "BD-212, BD-213", but §52.3 names BD-213 only.
6. **KA-BLOW-01** is a §24 Blowdown row placed in WP-24's BD-205 with no rationale.
7. **GATE-NET-RECON-01 scope.** §11.15 adds SYS-LIQ-1 and "and the error model supports that bound". §52.3 and §55.6 scope it to Alliance and Viking only.
8. **Unowned work.**
   - §12.15 puts "Soil cards for R2T" at M4, and no gate row or bead names them.
   - No bead harvests the M3 geo.context or NPMS reconstruction inputs, and none collects the ebb.archive.
9. **The GATE-HYD-T6 note conflicts.** §57.5's BD-211 note "replaces B5 T-6 on GTN" reads as a retirement. That conflicts with §52.5 C-07, which retargets T6 to Viking, and with §13.19, which says it counts only with KILL-PHYS-NULL.
10. **The Alliance stage of GATE-HYD-DLP has no host.** §13.20 lists GATE-HYD-DLP on SYS-GAS-1 and SYS-GAS-2, but only BD-211 (Viking) hosts it.
11. **Missing §51.10 classes.** §51.10 requires a class on every required stage, but most §52.3, §55.6 and §55.7 rows give none. Examples: GATE-GYM-THRU-01 and -MEMO-01, GATE-EOS-TABLE-01, GATE-FSIM-LEAF-01..03, the GATE-PHYS rows and GATE-MKT-02.
12. **Checks with no §52.3 id.** BD-217's branched-feasibility check has none, so `gate check` cannot compute it. GATE-MEAS-05's M4 Alliance stage is not in §52.3 either.
13. **No cond class under OPEN-EBB-HARVEST.** Under its default, BD-217's Alliance composition (EBB quality postings, §50) and GATE-CAP-01's fallback (posted indexes) can be empty, and neither has a `cond:OPEN-EBB-HARVEST` class.
14. **M5 and M6 gaps.**
    - The §55.8 and §57.5 M5 map has conditions but no §52.3 stage key.
    - §55.9 "Read-only API" has no §52.3 row.
    - §55.9 "Donations" has no per-donation key.
    - Nothing says how GATE-DLV-06 treats a donation still inside its 90-day window at the M6 cut.
15. **fs-gasnet timing and owner.** No bead opened the fs-gasnet PR (now BD-363). The timing is self-contradictory:
    - §41.6: "M3 (local), donation after M4";
    - §13.20 M4: "upstream donation of the network solver (FD-FSIM-P05) and MoC lane (FD-FSIM-P04) at maturity";
    - Appendix F FD-FSIM-P04/P05: "Accept the `fs-gasnet` donation after M3".
16. **WP-29 renderers have no owner.** §56.4 lists "Stamp's Subpart W drafts … and EIA renderers (L2-03)", but none of BD-227, BD-228 or BD-229 owns them.
17. **GATE-GYM-HUMAN-01's fallback** describes a failed run, not the default (NOT-RUN), and it has no class.
18. **REF-490 has two meanings.** The §7.6 range table names it SurgeAllowanceExceeded, but §13.15 and KA-HYD-09 also use it for leaving the OperatingEnvelope (over MAOP).
19. **OB-UNGS-BRA and the 192.12 rows.** §55.7's BD-222 row leaves out the OB-UNGS-BRA clock that the §57.5 title commits. §20.2 says the 192.12 rows join §22.10's floor when Cushion ships at M4, but no gate row covers them.
20. **Stale firewall counts.** The §56.3 and §57.6 closure counts (BD-215 218, BD-223 227, BD-226 229, BD-231 233) no longer hold. BD-215's closure is now 262 beads.
21. **An unstated oracle.** GATE-FSIM-RECONV's oracle, "Mining's four conditions" (§52.3), is never stated anywhere in the plan.
22. **KILL-EXPLICIT-WORLD wording.** It says "explicit-Euler" in places, while D-15 and G-HYD-5 say explicit HLLC is allowed only inside event windows. BD-360 tests the D-15 reading.

## 7. Verdict

**material.** The batch gained four beads for M3–M6 deliverables that had no producer and 16 edges, including three missing ordering and data edges (BD-212 → BD-209, BD-207 → BD-169 and BD-214 → BD-204). Every epic now carries its exact milestone acceptance and gate rows with §51.10 classes, the register rows outside its closure, a named decomposition sketch and a five-part test strategy. Wrong refusal codes were corrected in BD-214, BD-217 and BD-220, and shifted register cells in BD-207 and BD-208.
