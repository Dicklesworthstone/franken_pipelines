# PR4 lead integration · Part B

Part B changed **30 bead bodies**. It added **18 prerequisite edges**, removed none and created **no beads**
([LEAD-created.jsonl](LEAD-created.jsonl) is empty, so plan ids BD-744 to BD-755 stay unused). It first fixed the one
checker failure the batch round left (`BD-097 | X upstream not named BD-047`). Then it applied the mechanical,
plan-supported proposals in §4 of the ten batch notes and verified each one against the live bodies, the live graph and
the plan. Every `br` call ran through a subprocess argument list with `--lock-timeout 60000`. Every body write carried
`--if-unchanged` and was checked against the live text. No status, priority, label or title was changed. Part A covers
the plan drafts and the plan-defect register; that is a separate integrator's work, and this file does not cover it.
[Mutation receipt](LEAD/applied.jsonl) · [Apply script](LEAD/apply_fixes.py) · [Graph check](LEAD/graph_check.py)

## Fixes applied

An arrow points from the consumer to its prerequisite. Each new upstream is named in the child's body by plan id and
br id, with what it provides. All 30 bodies are kept in [LEAD/](LEAD/) and equal the live descriptions.

| Change | Verification | Body edit |
| --- | --- | --- |
| **BD-097 names BD-047** (checker X; B02 proposal 2) | The batch round added BD-097 → BD-047, but BD-097's body did not name BD-047. §54.5 rules 5 and 6: once an `odr_` lists a gate in `gates_rerun[]`, every earlier PASS of that gate is ineligible. | [BD-097](LEAD/BD-097.md): a BD-047 upstream bullet, the unit test `gates_rerun_voids_pass`, the e2e step `exec.gates_rerun_visible` over BD-047's `odr_` fixture, and a downstream sentence that names the 15 writers below. |
| **Add BD-103 → BD-288** (B03 proposal 1) | §52.3 GATE-SEC-01 fuzzes every parser linked into the M0 profile. BD-288 registers three reader fuzz targets (OPID-list XLSX, NPMS county-mileage XLSX, NGQS EIA-176), and its body says they run under BD-103. BD-103 did not reach BD-288. | [BD-103](LEAD/BD-103.md): the parser list, the scope sentence and an upstream bullet. B01's BD-011 handoff is also added: verify the populated BD-232 bootstrap-client row on each M0 candidate cut (BD-232 is reached). [BD-288](LEAD/BD-288.md): its downstream lines. |
| **Add BD-099 → BD-288** (B03 proposal 2) | GATE-DATA-02 checks "every fact in a release vs its raw bytes" (§52.3, §47.10). BD-288's OPID, NPMS and EIA-176 rows are M0 facts with `ProvenanceRecord`s. BD-099 neither reached BD-288 nor named it. | [BD-099](LEAD/BD-099.md): its input list and an upstream bullet. |
| **Add 15 edges to BD-097** (B07 proposal 1) | §39.2: only the CI gate-runner principal appends a `gtr_`, and it does so through BD-097's `fpline gate register`, after `testlog validate` (rule 9). In the pre-lead export, 255 beads mention gate records and 119 do not reach BD-097. 36 of those are BD-097's own ancestors, whose evidence is staged under rules 3 and 9, so an edge would close a cycle. Of the rest, an edge went only to a bead whose own acceptance writes a `gtr_` and has no path to BD-097. M0: BD-090, 091, 098, 099, 103 and 104. M1: BD-140, 150, 151, 152, 153, 154, 158 and 328. M2: BD-192. | Each of the 15 bodies gains a BD-097 bullet naming the record it writes, for example [BD-090](LEAD/BD-090.md), [BD-154](LEAD/BD-154.md) and [BD-192](LEAD/BD-192.md). |
| **Add BD-076 → BD-035** (B02 proposal 5) | BD-076 (KA-RB-01) replays BD-035's `AsUsedBy(order)` selection on BD-060's pinned workpapers. BD-035 said BD-060 is downstream of it, which is false, and BD-076 did not reach BD-035. | [BD-076](LEAD/BD-076.md): a BD-035 bullet, and BD-041's KA-runner handoff with both RM26-6 values (−1.423294048624 pp and −0.547985307557 pp, each within 1×10⁻⁹ pp). [BD-035](LEAD/BD-035.md): the dependent sentence corrected. |
| **`WorldId` text grammar: BD-012 owns it** (B02 proposal 1) | The §42.3 crate table reads "`fpline-core` \| S0 \| … (shared `WorldId` and `EffectDigest` value types)". §42.2 lets the U-layer `fpline-verbs` (BD-044) depend on S0 but not on the K-layer `fpline-authz` (BD-034), so BD-034 cannot own a parser that BD-044 calls. BD-012 is already upstream of both beads, so no BD-044 → BD-034 edge is needed. | [BD-012](LEAD/BD-012.md): its scope, test 9 `world_text_round_trip`, acceptance 5 and a consumer note. [BD-034](LEAD/BD-034.md): its purpose, the ruling that replaces "the lead decides", and its notes. |
| **L8-07: the registry target is 272** (B01, B02, B10) | Rerun on the drafts: REGISTRIES.md (SHA-256 `9b9ac3eb…`) has 272 §1.3 rows: 1xx 51, 2xx 52, 3xx 25, 4xx 31, 5xx 31, 6xx 29 and 7xx 53. They include 125, 159, 542, 543 and 344 `GrantConditionsExceeded`. `plan_lint` over the 13 Parts reports 272 codes, 0 errors and 22 warnings. P2 §7.6 and P8 §57.3 state 272. | [BD-009](LEAD/BD-009.md): target 272, re-pinned to `9b9ac3eb…` with a dated receipt. The `86c7a047…` pin stays as the five-finding negative fixture. The 266-row (PR1, PR3) and 268-row (L8-02) receipts are kept as provenance. [BD-018](LEAD/BD-018.md) and [BD-036](LEAD/BD-036.md): 268 → 272 in the body, acceptance and notes (`count_268` → `count_272`). |
| **Handoffs named in their receivers** (B01 proposals 2 and 3, B02 proposals 3 and 4, B03 proposal 3, B06 proposal 1) | Until now only the sending bead named each handoff. Every receiver already reaches its sender (checked), so no edge is needed. | [BD-046](LEAD/BD-046.md): BD-022's `operations_survive_writer` and BD-025's `rebuild_mismatch` through doctor. [BD-100](LEAD/BD-100.md): the `fixtures/ratebase/2020-2025` build. [BD-102](LEAD/BD-102.md): BD-045's 221 round trip and the BD-055/057 vintage reads. [BD-096](LEAD/BD-096.md): the four Ratebase rows through BD-048's executor. [BD-326](LEAD/BD-326.md): cross-checks BD-063's eTariff filer token, with CIDs from eCollection and PUDL (§47.9), since BD-063 has no CID registry. [BD-193](LEAD/BD-193.md): BD-325's Q4-2027 `q4_only` and BD-684's daily Viking registration. |

**Writers that got no edge.**
- BD-155 and BD-196 now reach BD-097 through BD-154 and BD-090.
- These producers are staged, and a later bead registers their record: BD-021, 030, 031, 038, 039, 040, 050, 051,
  052, 074, 082, 083, 084, 086, 238 and 243.
- These cite or read records rather than write them: BD-087, 113, 147, 149, 157, 163, 169, 314, 315, 316 and 330.
- BD-112's mention concerns BD-143's records.
- The remaining hits are boilerplate ("BD-097 validates early logs…").

**Effect on the graph.**
- **Closures.** None of the 18 edges changes any GATE-DLV closure, BD-240's or BD-135's.
- **Redundancy.** No new edge is redundant (each was checked with itself excluded).
- **Existing direct edges.** Six existing direct edges to BD-097 are now also implied: BD-100, 129, 130, 133, 162 and
  432. They are kept, because each is a named direct dependency, and §57.7 rule 2 permits removal but does not require
  it. The graph already carries 784 such edges.
- **Refusals.** `br` refused no edge.

## Proposals declined or deferred

| Proposal | Disposition |
| --- | --- |
| B07, BD-162 → BD-160 | **Declined on the merits.** Chain length is not the reason (the chain would have become 68). §17.3.4: "BD-160 and BD-162 test the composition … without a Gasday–Prover dependency". §42.3: "BD-160/162 exercise independent inputs and reconcile the receipt at composition level without a crate edge between the kernels". BD-162 reads the neutral `fpline-formats` records from pinned fixtures, and BD-456 integrates both. |
| B02, BD-044 → BD-034 | Not added. BD-012 owns the grammar (above). |
| B07 proposal 5, the owner of the `fpline-formats` allocation types | No bead is named in §42.3 or §39: the §39 row says FMT-CURTAIL-1 is "Defined in §17.2–§17.3.2". BD-160 cannot own them, because BD-338 is upstream of BD-160 and already returns `alc_` (that would be a cycle). This is ruling 1. |
| B03, BD-099 → BD-072 | It is not mechanical: BD-099's input list names no link facts. This is ruling 2. |
| B05, BD-181 → BD-308, BD-183 → BD-120 and BD-120 → BD-131/173; B06, BD-211 → BD-684 and BD-193 → BD-684; B07, BD-187 → BD-174 | Moot or redundant. B05 and B07 added the first three edges in the batch round, and the rest are already reached. BD-193's link got its text only. The BD-187 cross-reference is left to the M2 owner (ruling 6). |
| B06, retitling BD-325 | Declined. BD-136 and BD-324 quote the title, and the scope already names the Q4 instance. |
| B08, `signed_adjustment` cross-check | Consistent as it stands: BD-061 still uses `NoticeBasis.signed_adjustment`. |
| B04, BD-102 → BD-239; BD-097 → BD-087 | Declined, as B04 recommends. BD-239 is a separate failure domain (BDF-077). BD-097 validates the slot binding on BD-304's seeded cases, and BD-107 reaches both BD-097 and BD-087. |
| B04, BD-396 outside BD-107's closure | Noted only. No §55.3 acceptance row needs it. |
| B05, the redundant BD-109 → BD-312 | Kept. It is a named direct producer, and rule 2 permits removal but does not require it. |
| B02 proposal 7 (BD-052 e2e extras); B02 proposal 6 (the R5 e12 label) | Declined: the negatives are already concrete. The R5 label is a review-file matter for Part A. |
| B07 proposal 6, B09 §6, B10 §6 (§57.4 rows, the stale count of 268 in the assembled plan, the stale "Count: 267" line in REGISTRIES §1.3) | Plan surfaces, routed to Part A. The assembled plan predates L8-07, so BD-009 does not re-pin it. |

## Graph health

The live export has **358 beads and 1,514 edges** and **zero cyclic nodes**: `br dep cycles` reports 0, and bv
reports `Cycles: []`. There is one root, BD-001, no isolated bead and **17 leaves**. The two task leaves are the
intentional owner-gated BD-056 and BD-070. `beads_check` is clean on 358/358.
[Graph before](LEAD/graph-before.json) · [Graph after](LEAD/graph-after.json) · [Cycles](LEAD/br-cycles.json) · [Batch stats](LEAD/batch-stats.json)

- **Articulation points.** They are BD-050, BD-067 and BD-227, the same as in bv. They cut off only BD-056, BD-070 and
  BD-228.
- **Bottlenecks.** These are bv's exact betweenness scores, highest first: BD-204, BD-184, BD-206, BD-042, BD-205,
  BD-215, BD-097, BD-212, BD-171 and BD-050. BD-097 is new to the top ten; its centrality comes from rule 9 and the
  writer edges, as §39.2 intends.
- **Longest chain.** It has **67 beads**, the same before and after Part B. B09's BD-220 → BD-218 took it from 66 to
  67: BD-001 → 002 → 003 → 007 → 008 → 011 → 013 → 017 → 018 → 036 → 041 → 265 → 016 → 023 → 033 → 037 → 042 → 043 →
  046 → 050 → 284 → 051 → 055 → 074 → 079 → 089 → 320 → 126 → 162 → 327 → 144 → 171 → 172 → 177 → 348 → 475 → 185 →
  468 → 186 → 349 → 187 → 190 → 351 → 477 → 191 → 479 → 202 → 469 → 588 → 470 → 203 → 204 → 362 → 206 → 209 → 210 →
  213 → 215 → 216 → 218 → 220 → 223 → 224 → 226 → 227 → 229 → 231.
- **Priority.** There are no priority inversions:
  - M0 is all P0 (139 beads), M1 all P1 (107) and M2 all P2 (48).
  - bv's ten `--robot-priority` recommendations all lower M0 P0 beads by centrality, which contradicts the importer's
    milestone mapping, so they are declined.
- **bv.** The data hash is `2dbb99ca…`.
  - **Plan.** One track, one actionable bead (BD-001), 357 blocked.
  - **Alerts.** No critical alert. The BD-001 warning and info are as in PR3.
  - **Possible duplicate.** A new info alert pairs BD-168 with BD-337 (71% keyword overlap). It is not a duplicate:
    BD-337 builds the automata and the `KILL-LIVE-CR/M1/first-build` guard, and BD-168 is the independent M1 gate
    suite that depends on it.
  - **Suggest.** The 50 suggestions are identical to PR3's. All are keyword overlaps among BD-001 to BD-010: 20
    dependencies, 13 of them already reached and the rest absent from the §57.5 rows; and 30 labels that contradict
    the milestones. None was applied.
  - [Insights](LEAD/bv-insights.json) · [Plan](LEAD/bv-plan.json) · [Alerts](LEAD/bv-alerts.json) · [Priority](LEAD/bv-priority.json) · [Suggest](LEAD/bv-suggest.json)

### §57.6 firewalls

[graph_check.py](LEAD/graph_check.py) is PR3's script, re-run over `.beads/issues.jsonl` on both prerequisite edge
types and the exported WP and milestone labels. Closures exclude the delivery bead, and depth includes it. The
"before" column is the `pr4` snapshot, taken after the batches and before the lead. **Every check passes.**

| Gate | Bead | Prerequisites before → after | Depth | Violations |
| --- | --- | ---: | ---: | ---: |
| GATE-DLV-00 | BD-107 | 124 → 124 | 31 | 0 |
| GATE-DLV-01 | BD-184 | 233 → 233 | 36 | 0 |
| GATE-DLV-02 | BD-204 | 281 → 281 | 52 | 0 |
| GATE-DLV-03 | BD-215 | 298 → 298 | 58 | 0 |
| GATE-DLV-04 | BD-223 | 308 → 308 | 62 | 0 |
| GATE-DLV-05 | BD-226 | 310 → 310 | 64 | 0 |
| GATE-DLV-06 | BD-231 | 315 → 315 | 67 | 0 |

- **M0–M2.** The BD-107, BD-184 and BD-204 closures hold no WP-06, WP-18 or WP-28 bead, none of BD-056, BD-067 and
  BD-170, and no bead labelled M3 or later. All 18 edges have M0–M2 children and M0 parents. BD-097 and BD-288
  were already in all seven closures.
- **WP-31.** No WP-31 bead lies in any of the seven GATE-DLV closures, and no package slice depends on WP-31.
- **Carried checks.**
  - The only WP-18 members of the M3–M6 closures are BD-145, BD-196 and BD-214.
  - BD-240's Ratebase closure (93) excludes WP-17/18/19, BD-090 and BD-142.
  - BD-090 is outside BD-107 and inside BD-184.
  - BD-135's April path (95) excludes BD-152 and BD-432.
- **Package projection.** It has 60 slices and 243 cross-package edges. The one new slice edge is WP-11/M0 →
  WP-03/M0, from BD-076 → BD-035. The three coordination groups are unchanged from PR3.

## Round diff

`python3 planning/tools/beads_diff.py diff pre-pr4 live` ([full output](LEAD/beads-diff.txt)):

```text
{"beads_a": 357, "beads_b": 358, "new_beads": ["BD-684"], "removed_beads": [], "edges_added": 86,
 "edges_removed": 0, "changed_beads": 269, "changed_over_10pct": 6, "median_change": 0.0199, "mean_change": 0.0251,
 "words_a": 953782, "words_b": 999135}
  0.206 BD-009 2281->3342 words
  0.169 BD-066 1333->1611 words
  0.131 BD-065 1501->1946 words
  0.122 BD-471 632->800 words
  0.115 BD-325 2221->2769 words
  0.101 BD-362 1803->2161 words
```

- **Split.**
  - The batches account for +1 bead, +68 edges and 265 changed beads (`diff pre-pr4 pr4`: median 1.86%).
  - Part B accounts for +18 edges and 30 bodies (`diff pr4 live`: mean 0.12%, none over 10%;
    [output](LEAD/beads-diff-lead.txt)). Only four of those 30 beads were otherwise untouched this round: BD-090,
    BD-096, BD-098 and BD-158.
- **Over 10%.**
  - BD-009 is above 10% because of B01's parity receipts and Part B's L8-07 re-pin.
  - BD-065 and BD-066 are B03's fresh fixes: BD-065's BLS release-vintage and route rules, and BD-066's quote rule
    restored against §22.10.
  - BD-471 is B08's BDF8-09 sign rule.
  - BD-325 is B06's Q4 `q4_only` and cutoff test.
  - BD-362 is B09's GATE-MEAS-05 fixes: its direct dependent, the gas and liquid outcomes, and the refusal codes.

## Batch verdicts

All ten batches self-reported **material**, which the polish brief defines as structural or correctness changes;
`marginal` means wording only. The origin column separates carrying the round-8 actions
(`planning/review/R8-bead-actions.md`, L8-01 to L8-07) from fresh findings, by my reading of each batch's §1 and §7.
Edges are counted under the batch that holds the child bead. B02's BD-097 → BD-047 therefore appears under B04.

| Batch | Changed / new / edges | Origin of "material" | Really marginal? |
| --- | --- | --- | --- |
| [B01](B01-notes.md) | 32 / 0 / 2 | **Fresh.** R8 touched BD-004, 005 and 009. Fresh: the five-code registry parity gap, nine drifted crate rows, tests that needed downstream binaries (BD-022, 025, 026 and 028), unwritable gate records (BD-030, 031) and unimplementable checks. Both edges are fresh. | No. |
| [B02](B02-notes.md) | 20 / 0 / 0 (+1 in B04) | **Fresh.** R8 is L8-06 on BD-036; BDF8-11 needed no churn. Fresh: BD-039's expectation, BD-042's `vt_ns` encoding, BD-285 log fields that would fail validation, ten staging repairs, and BD-097 → BD-047. | No. |
| [B03](B03-notes.md) | 21 / 0 / 1 | **Fresh.** R8 is BD-061 and BD-078. Fresh: a quote rule inverted against §22.10, Epping's ceiling arithmetic, an unpinned quantile type, and GATE-SEC-01 targets missing from four parsers. | No. |
| [B04](B04-notes.md) | 31 / 0 / 2 | **Mixed, mainly fresh.** R8: BD-105's sign rule, BD-236's mode split, BD-097's retained rows, and BD-102/240. Fresh: ten correctness fixes (among them BD-105's Kahn median, BD-107's §55.3 rows and BD-086/092's unreachable handoff) and BD-088 → BD-047. | No. |
| [B05](B05-notes.md) | 39 / 0 / 16 | **Entirely fresh.** BDF8-14 was checked and retained with no edit. The fixes include GATE-CORE-11's kill class, the restored frozen D-24 `K`, BD-233's three-outcome rule, the refund B + A rule, and 16 edges. | No. |
| [B06](B06-notes.md) | 33 / 1 / 32 | **Entirely fresh.** B06 had no R8 actions. It created BD-684 for a D-26 registration that no bead owned, added the Q4-2027 `q4_only`, fixed BD-325's cutoff test and BD-135's conflict with §50.7, and added 32 edges (seven from the new BD-684, plus BD-136 → BD-684). | No. |
| [B07](B07-notes.md) | 24 / 0 / 13 | **Mixed.** R8: BD-165, BD-170 and BD-184 (L8-01, L8-05/BDF8-10). Fresh: BD-168's cadence, BD-175's classifier, BD-163's logging rule, BD-174's arm ownership, BD-456's OPEN-SUB-2, and all 13 edges (7 to BD-097). | No. |
| [B08](B08-notes.md) | 25 / 0 / 1 | **Mixed.** R8: BD-189 (BDF8-15) and BD-192 and BD-471 (BDF8-09). Fresh: in about 20 beads that still called a producer unassigned, the producer is now named; BD-202's AM-38 tie rule; BD-186's acceptance aligned to GATE-GYM-ENS-01; and BD-187 → BD-189. | **Nearly.** Most of the fresh work refreshes the named producer; the correctness content is BD-202, BD-186 and one edge. 23 of its 48 beads were untouched. |
| [B09](B09-notes.md) | 32 / 0 / 1 | **Mixed, mainly fresh.** R8 is BDF8-10 on BD-205; BDF8-11 was retained. Fresh: two false properties (BD-210, 242), BD-212's rounding invariant, BD-205's RECONV exactness, the KILL-SURR-AUTH class, missing child rows, BD-223's M4 roster, and BD-220 → BD-218. | No. |
| [B10](B10-notes.md) | 8 / 0 / 0 | **Half R8.** Four beads carry BDF8-04, two of them with fresh fixes too. Four fresh correctness fixes: BD-248, 252, 253 and 259. | **Nearly.** Four small correctness fixes, no edges, median change 0.0%. |

- **R8's share.** It is small, the reverse of PR3. By my count, carrying R8 accounts for about 22 of the 265 changed
  beads, no new bead and none of the 68 edges. PR4's material verdicts come from fresh findings: correctness defects
  in known answers, gate classes, statistics wording and closure staging, which earlier same-model rounds shared as
  blind spots.
- **Steady state.** PR4 meets the median criterion, but only just: 1.86% for the batch round, and 1.99% with Part B
  included, against an under-2% threshold. It fails the other two: all ten verdicts are material, and there is 1 new
  bead and 68 non-lead edges.
- **Why the fails count.** Unlike PR3, these fails do not come from a finite backlog. No batch was `marginal` by the
  README's definition. B08 and B10 came closest, and each still holds correctness fixes.
- **Next round.** PR4 does not count toward steady state. PR5 can be at most the first of the two consecutive rounds.

## Rulings for the lead

1. **Owner of the `fpline-formats` allocation types (`sch_`, `ms_`, `alc_`, FMT-CURTAIL-1; B07 proposal 5).** Neither
   §42.3 nor §39 names one. Recommend a new M1 S0 bead upstream of BD-338, BD-160, BD-126 and BD-162. The fallback is
   BD-338, which already returns `alc_`.
2. **BD-099 → BD-072 (B03).** Decide whether GATE-DATA-02 covers BD-072's link facts. If it does, add the edge and the
   input.
3. **GATE-SEC-01 owner at M1 (B03 proposal 4).** Confirm the owner, or record that BD-103's registry check carries
   forward to BD-408's targets.
4. **Staged `gtr_` registration for BD-030 and BD-031 (B01).** Recommend BD-276, as for BD-039 and BD-040.
5. **Carried edge and ownership questions.** For each, the batch's §4 gives the evidence:
   - from B01: aligning BD-244 and BD-139 with the 180-versus-103 ruling;
   - from B04: BD-105 → BD-310, which applies only if the isolated-log stop uses `gate decision register`;
   - from B05:
     - edges BD-165 → BD-126 (and any other M1 verb owners), BD-132 → BD-048, BD-111 → BD-052, BD-318 → BD-396 and
       BD-109 → BD-107;
     - the BD-135 April-path schedule;
     - BD-055's p.520 fuel concept-map lines;
     - normalising `e2e/` to `tests/e2e/`;
     - KA-TRF-01's mismatch code;
   - from B06:
     - edges BD-564 → BD-165 and BD-444 → BD-055/057/093 (BDF-120 timing);
     - BD-145's CELL-DEC record verb;
     - BD-159's TrackCard host.
6. **Declined on chain length, to be judged on the merits.**
   - **B06's BD-331 domain-engine edges (106, 402, `pev_`).**
   - **B06's BD-139 → BD-330.** The §57.5 BD-139 row requires no Live-advisory case, and BD-151 owns the
     Live-advisory lab adapter (GATE-CORE-04). Recommend staging BD-139's AC 5 Live-advisory clause to BD-151 rather
     than adding the edge.
7. **B07 design items.**
   - BD-171 → BD-156, kept under `[DESIGN]`.
   - The T1 arms: BD-187's M2 owner should adopt or cross-reference BD-174's.
8. **B08: BD-237's M2 domain edges.** Decide at M2 decomposition.
9. **B09 rulings.**
   - BD-205's watch child.
   - The first producer of `AdmittedLaw`.
   - Whether BD-211's Viking children are GATE-DLV-03 members.
   - KA-STOR-03's class, `pass` or `kill`.
   - The Alliance GATE-HYD-CAL leg.
10. **Stray root files.** There are 15 files of 260 bytes at the project root: `009`, `165`, `185`, `206`, `209`,
    `212`, `213`, `216`, `218`, `219`, `222`, `242`, `243`, `249` and `258`. They appear to come from bare `>` redirects
    in an earlier round. They are not deleted (AGENTS.md rule 1); deleting them is the owner's call.

Final checker: `python3 planning/tools/beads_check.py --quiet` → **358/358 clean**, zero failures, zero cyclic nodes,
1,514 edges. [Checker output](LEAD/beads-check.json)
