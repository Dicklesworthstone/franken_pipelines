# PR5 B04 read-only review (unapplied)

From a reviewer subagent whose parent worker was stopped to save tokens. Proposals only; verify before applying.

I found 27 issues across 13 of the 14 beads. BD-303 has only a unit question that starts as a plan defect. Five issues are correctness defects: the stale BD-086 CLI sentence, BD-089's missing KA-RB-02 `stage`, BD-095's Epping year, BD-302's stale quote and BD-302's invalid `seed` value. The rest are self-containment gaps (mostly incomplete downstream lists), test-concreteness gaps and wording. I modified nothing; my only scratch file is `/Volumes/SANDISK_SSD/tmp/claude-501/-Users-jemanuel-projects-franken-pipelines/5c9fdd00-2fd9-405c-b900-e7fcdbe94fbf/scratchpad/zz_pr5_b04_claude/agentA/graph.py`, a read-only reachability helper over `.beads/issues.jsonl`.

What I checked: every number I could recompute was right, including the AFUDC, LMDI, HalfEven, CRPS, heat-margin, Kahn-multiplier and p.518 cases, the weekday dates and the reference values. Every refusal code and name I checked matches REGISTRIES §1.3. I found no drift on rulings (b) BDF9-20, (c) Group D, (d) ADR-LEAD-08 or (e) BDF9-29. For "uses `stage` key X" findings, BD-042 rule V-07 fails a log that leaves `stage` out where `gates.toml` declares stages.

**BD-086**
1. (i) "The CLI paths (`fpline ratebase` / `known-answer run KA-RB-GAS`, `fpline gate run KA-RB-GAS`) run on the same fixture in BD-102 and BD-105." (line break after `fpline ratebase`).
   (ii) PR4 missed this sentence. At M0 KA-RB-GAS has no `known-answer run` handler, so that call is a usage error. Neither BD-102 nor BD-105 runs it; BD-092 says it "ships no KA-RB-GAS handler at M0".
   (iii) Plan line 16697: "Keep the runner and CLI receipts distinct."
   (iv) "At M0 `fpline ratebase known-answer run KA-RB-GAS` has no handler (a usage error, BD-092), so neither BD-102 nor BD-105 runs it. BD-420 records that path as `non_shipped` on the candidate cut, agents read the status with `fpline gate show KA-RB-GAS`, and the lab lane runs `fpline gate run KA-RB-GAS` through BD-097."
   (v) correctness.
2. (i) "- BD-097 (fpl-bd-097-en2): registers the `gtr_` from this bead's stage command."
   (ii) BD-097 is not a dependent. The json has only BD-106, BD-107, BD-119, BD-240 and BD-420, and BD-097 does not reach BD-086.
   (iv) "- BD-097 (fpl-bd-097-en2) is not a graph dependent: it registers this bead's `gtr_` at run time, and BD-107 reaches both."
   (v) self-containment.
3. (i) "is refused by the wording lint (INV-RB-02 row)"
   (ii) The refusal code is not named. Under BDF9-03 a non-flag banned phrase is 618 in every context class.
   (iii) Plan line 7914: "Any other banned-phrase hit … is FPLINE-REF-618 `BannedWording`".
   (iv) "is refused by the unified wording lint with FPLINE-REF-618 BannedWording (a non-flag phrase, so 618 in every context class; INV-RB-07)".
   (v) test-concreteness. Uncertain whether "staff-comparable" is a registry row or a type guard.

**BD-087**
1. (i) "- BD-123 (fpl-bd-123-3w2): the SYS-GAS-2 fallback roster"
   (ii) The downstream list leaves out the actual dependent BD-684.
   (iv) After the BD-123 bullet, add: "- BD-684 (fpl-bd-684-2sak, M1): the daily CER Viking Emerson I forecasters for SYS-GAS-2 (provisional), which read the slot record."
   (v) self-containment.
2. (i) "`stage` (the M0 coverage stage key)" (line break after "the M0").
   (ii) This is a placeholder, not a key, so the log fails V-07. The plan names the stage only as "M0 coverage stage" (line 19483).
   (iv) "`stage` (`m0-coverage` [DESIGN, proposed at polish PR5; BD-097 registers the key in `gates.toml`])".
   (v) test-concreteness, uncertain.

**BD-089**
1. (i) "The `gate` is KA-RB-02 on the fixture steps."
   (ii) No `stage` is given. KA-RB-02 has stages (BD-107: "KA-RB-02 multiplier and movement"), so the log fails V-07.
   (iv) "The `gate` is KA-RB-02 with `stage` = its `movement` stage on the fixture steps (V-07). `seed` is kind `none`."
   (v) correctness: the log would not validate.
2. (i) "- BD-107 (fpl-bd-107-tuvw): GATE-DLV-00."
   (ii) The downstream list leaves out three actual M1 dependents: BD-161, BD-320 and BD-338.
   (iv) Append: "- BD-161 (fpl-bd-161-vp9), BD-320 (fpl-bd-320-q345) and BD-338 (fpl-bd-338-zltm), all M1: batch apportionment, rate chargeability by date, and Prover's point-day allocation, which consume the ceiling or `RateBasis` contract."
   (v) self-containment.

**BD-090**
1. (i) "| Depends on | BD-015" (the header row).
   (ii) BD-097 is missing from the header. The edge was added at PR4 and the Upstream list has it.
   (iv) Append to that row: ", BD-097 (fpl-bd-097-en2, added at PR4 lead integration; `gate register` for the KA-FA `gtr_` records)".
   (v) self-containment.
2. (i) "- BD-196 (fpl-bd-196-jpy): the INT-FA-PL-001 harness"
   (ii) The downstream list leaves out BD-197, BD-327 and BD-474.
   (iv) Add: "- BD-327 (fpl-bd-327-lo3d, M1), BD-197 (fpl-bd-197-d3ga, M2) and BD-474 (fpl-bd-474-jiev, M2): the Stamp Form 2 renderers, RegCo books with KA-FA-05, and the corrected-books Form 2 oracle." This keeps "only M1 and M2 consumers" true.
   (v) self-containment.

**BD-091**
1. (i) "| Depends on | BD-074" (the header row).
   (ii) BD-097 is missing from the header; the edge was added at PR4.
   (iv) Append: ", BD-097 (fpl-bd-097-en2, added at PR4 lead integration)".
   (v) self-containment.
2. (i) "- BD-107 (fpl-bd-107-tuvw): GATE-DLV-00."
   (ii) The downstream list leaves out BD-106 (the M0 live-dependency proof) and BD-354.
   (iv) Add: "- BD-106 (fpl-bd-106-em8): the M0 claim-scoped live-dependency fault proof, which checks this bead's scored-artifact edges. - BD-354 (fpl-bd-354-1i1t, M2): the private M2 filing workload trial."
   (v) self-containment.
3. (i) "5. Refusals 797, 798, 795 and 107 fire on their seeded cases."
   (ii) The description's AC 5 is narrower than the AC field's AC 5, which also has 346 and the G-FILE-2 wall.
   (iv) "5. Refusals 797, 798, 795, 107 and 346 (public audience) and the G-FILE-2 wall refusal fire on their seeded cases."
   (v) wording.

**BD-093**
1. (i) "and the three GTN XPress registrations: BD-095."
   (ii) This is stale. BD-095 holds the three items out of registration under BDF-070.
   (iii) Plan line 21045: "The three GTN XPress forecasts stay out of T-1 and every count…".
   (iv) "and the explicit exclusions of the three undefined GTN XPress items, with the separately labelled HC-XPRESS-2024 hindcast counts (BDF-070): BD-095."
   (v) correctness/wording.

**BD-094**
1. (i) "BD-136 (`fpl-bd-136-a77`) reuses the builder."
   (ii) BD-136 has no edge to this bead and does not reach it; its own body cites BD-094 only as a "precedent". The plan's BD-136 row depends only on BD-038, BD-045 and BD-058.
   (iv) "BD-136 (`fpl-bd-136-a77`) follows this builder's discipline but is not a graph dependent. Reusing the code would first need the edge BD-136 → BD-094."
   (v) self-containment. I am not proposing the edge.

**BD-095**
1. (i) "141.84¢ effective 1 August 2026" and "Epping's 2026 ceiling 141.84¢"
   (ii) The year is wrong. IS25-634 is the 2025 Epping index filing (plan line 24119: "IS25-634 | 2025 | Epping index filing"). Also, 139.06 × 1.014290 = 141.05, not 141.84, so 141.84¢ cannot come from the July 2026 index. The July 2027 nowcast has to chain from Epping's index-year-2026 ceiling.
   (iv) First span → "141.84¢ effective 1 August 2025". Test → "`ceiling_from_multiplier`: Epping's index-year-2026 ceiling, chained by BD-089 from 141.84¢ (1 August 2025) × 1.014290 = 143.8668936 → 143.87¢, × a draw I = 1.050000 = 151.0635 → 151.06¢, computed per draw; a 342.3(d)(5) reset on BD-079's record replaces the chained base [DESIGN]."
   (v) correctness.
2. (i) "or the ceiling-nowcast row"
   (ii) This is not a gate id. BD-042 needs a `gates.toml` id or null, and the §55.3 row (line 20366) names none.
   (iv) "or the ceiling-nowcast `record` stage (key `ceiling-nowcast` [DESIGN, proposed at polish PR5; registered by BD-097])".
   (v) test-concreteness, uncertain.
3. (i) "for example `fpline1:shp.<dep>:fc:SYS-LIQ-1:p700.line9:FY2026:g0` (§19.8.8)."
   (ii) Most of the more than 90 T-1 filers have no SYS- slot, and the key scope for them is not stated.
   (iv) Append: "A filer with no SYS- slot uses its §28 respondent scope, as in §44.4's `pkt` row [DESIGN]."
   (v) self-containment, uncertain.

**BD-096**
1. (i) "(`fpl-bd-201-gr9q`) adds independently authored held-out tasks at M2."
   (ii) The downstream list leaves out BD-472.
   (iv) Append: " BD-472 freezes the independent held-out workbench corpus against this registry."
   (v) self-containment.
2. (i) "a public export of a named answer refuses"
   (ii) No negative test exercises the BDF9-03 split on the Q-RATES-02 or Q-REGR-01 render text.
   (iv) Before the span, insert: "a seeded "over-earning" in a Q-RATES-02 render refuses 618 BannedWording and "the rate is in effect" refuses 307 FlagAssertion (§19.8.4);".
   (v) test-concreteness.

**BD-300**
1. (i) "stations 100, 200 and a row of 300"
   (ii) The test does not give the p.520 value, and r_A = +1.00 only holds if p.520 fuel is 300.
   (iv) "stations 100, 200 and a row of 300 against p.520 fuel 300".
   (v) test-concreteness.

**BD-302**
1. (i) `blocks scripts (E049), so manual pulls"`
   (ii) This is quoted as the plan's words, but the phrase is not in the plan.
   (iii) Plan line 11377: "M0 uses only §47.9's named workpaper and required-notice accessions, with docket scope, digest and compliant capture receipt or authorized manual registration where scripts block (E049)".
   (iv) Replace the whole quote with that §25 text.
   (v) correctness (quote fidelity).
2. (i) "`seed` is `{kind: fixture, value: <manifest digest>}`"
   (ii) A digest is not a seed. Kind `fixture` takes a u64 decimal string, and the capture is deterministic.
   (iv) "`seed` is `{kind: none, value: null}`; the manifest digest goes in `inputs`."
   (v) correctness: the log would fail validation (V-02).
3. (i) "- Through BD-088: BD-127"
   (ii) The actual M0 dependent BD-410 is missing.
   (iv) First add: "- BD-410 (fpl-bd-410-3j8d): recorded named-notice verification on the M0 candidate."
   (v) self-containment.

**BD-303**
1. (i) "MDQ 2.0 → 1.9 MDth/d"
   (ii) The arithmetic needs 2.0 → 1.9 million Dth/d. In the plan's own usage MDth means thousands of Dth, which would give R₀ = $292,000. I recomputed with 2.0e6 Dth/d and got exactly $292.00M, +$14.229M and −$14.959M. The bead copies plan line 11224, so this is a plan defect for the lead.
   (iv) "MDQ 2,000,000 → 1,900,000 Dth/d (the §25.7 example's "MDth/d" must mean millions of Dth/d for R₀ = $292.00M; reported to the lead)".
   (v) correctness. A literal oracle author would fail AC 5.

**BD-420**
1. (i) "For BD-086 retain record-class runner evidence without"
   (ii) The expected CLI outcome for the BD-086 case is not stated.
   (iv) Before the span, insert: "For the BD-086 case, `cli.replay` logs `decision` = `non_shipped`, because `known-answer run KA-RB-GAS` has no M0 handler. `gate.read` reads the record `gtr_` with `fpline gate show KA-RB-GAS`."
   (v) test-concreteness.

**BD-421**
1. (i) "checks the corpus from the frozen inputs in isolation"
   (ii) The e2e lists no bead-specific log values. PR4 made the same fix in BD-420.
   (iv) After the span, add: "Values: `bead` = BD-421; `gate` = GATE-SPEC-02 (class `record`, assembly), else null; steps `fixture.freeze`, `owner.resolve.<req_id>`, `transform.status.<req_id>`, `fault.<class>`; `seed` kind `none`; `expected.src` = `fixture:<manifest digest>`; `cmp` `eq`/`set_eq`; `decision` ∈ {`accepted`, `refused`, `withheld`}."
   (v) test-concreteness.
2. (i) "Preserve BD-243's existing three" and "- BD-009 plan lint and precedence fixtures, BD-042 validated JSONL contract."
   (ii) The three regressions are not named, "fnx" is never defined, and the dependencies have no br ids.
   (iii) Plan line 19443 names the regressions: "the 2003 basis-rate ban; the retracted s(ṁ) regularization or the Re < 2,000 laminar bound; an unconditional fnx-presence gate".
   (iv) Name the three regressions inline with that quote, and add the br ids: fpl-bd-009-w8h, fpl-bd-042-c2s, fpl-bd-243-2u82, fpl-bd-244-xu8x and fpl-bd-245-0b8p.
   (v) self-containment.

**Missing dependency edges:** none needed. I do not recommend BD-136 → BD-094 (see BD-094 #1).

## Disposition (lead, 2026-11-29)

Applied by the lead after checking each cited plan line: BD-086 #1 #2; BD-087 #1; BD-089 #2; BD-090 #1 #2;
BD-091 #1 #2 #3; BD-093 #1; BD-094 #1; BD-095 #1 (year and chained ceiling); BD-096 #1 #2; BD-300 #1;
BD-302 #1 #2 #3; BD-303 #1; BD-420 #1; BD-421 #1 #2 and the br ids.

Plan fix (class M, round 10): P3d §25.7's example now reads "MDQ 2.0 → 1.9 MMDth/d".

Not applied, for the next plan round:
- BD-089 #1, BD-087 #2 and BD-095 #2 would introduce stage keys (`movement`, `m0-coverage`, `ceiling-nowcast`)
  that §52.3 does not define. §52.3 has no KA-RB-02 M0 or M1 stage. Stage keys are a §52.3 allocation, so they
  are lead questions, not bead edits.
- BD-095 #3: the scope of forecast keys for T-1 filers with no SYS- slot is a §44.4 question.
- BD-086 #3: the reviewer was unsure which INV-RB row applies.
