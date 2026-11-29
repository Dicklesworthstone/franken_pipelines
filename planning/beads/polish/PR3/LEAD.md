# PR3 lead integration · Part B

Part B changed **7 beads**: six bodies and one priority. It added **5 prerequisite edges**, removed none and created
no beads. Before applying anything, it re-verified each of the Gemini graph review's findings GR3-01 to GR3-06 against
the live bodies, the live graph and the plan. Every `br` call ran through a subprocess argument list with
`--lock-timeout 60000`. No status was changed. Part A, the plan-defect register and the class-M draft fixes, is a
separate integrator's work, and this file does not cover it.
[Mutation receipt](LEAD/applied.jsonl) · [Apply script](LEAD/apply_fixes.py) · [Graph review](GRAPH-REVIEW.md)

## Fixes applied

An arrow points from the consumer to its prerequisite. Each new upstream is now named in the child's body by plan id
and br id, with a note of what it provides. The full body files are kept in [LEAD/](LEAD/).

| Change | Verification | Body edit |
| --- | --- | --- |
| **Add BD-183 → BD-564** (GR3-01) | §44.3's registry row places `firm renewal-value run` in the M1 bounded roster. The §52.3 GATE-VERBS-01 row has BD-183 write "one transport-stage record spanning the full registered M1 handler set", and BD-183's §57.4 row says to derive handler dependencies from the M1 roster. B07 asked for this edge once B06 allocated the producer. BD-564 was an unconsumed leaf. | [BD-183](LEAD/BD-183.md): the design names BD-564, and the prerequisite list says what it supplies. [BD-564](LEAD/BD-564.md): the downstream list names BD-183. |
| **Add BD-185 → BD-564** (GR3-02) | §15.1's Q-MKT-02 row and §16.6 say that Q-MKT-02 composes "this same handler" at M2. R7 actions for B08, and both B06 and B08, ask for the edge. M2 to M1; the edge adds no new slice edge. | [BD-185](LEAD/BD-185.md): Round-7 paragraph and §8 upstream. |
| **Add BD-216 → BD-564** (GR3-03) | §16.6 says that BD-216 "uses the handler with the later full ladder on qualified inputs", and B06 proposed the edge. B09 deferred only the C5 child's binding to M4 decomposition. After GR3-01 and GR3-02 the edge is implied transitively. It is kept as a direct producer edge, the graph's convention (graph review RC-06) and the same pattern as the live BD-216 → BD-141 edge. | [BD-216](LEAD/BD-216.md): §8 upstream. |
| **Add BD-110 → BD-025** (GR3-04) | BD-110 runs both contexts' projections on `fpline-projection` (§39.5): fsqlite, high-water marks, 540/541, rebuild from log and CAS. Its body claimed BD-025 was reached "transitively via BD-026", but the live edge runs BD-025 → BD-026, so BD-110 never reached BD-025. Both beads are WP-02, so no cross-package edge is added. | [BD-110](LEAD/BD-110.md): the false transitive claim is replaced by a direct entry for BD-025. |
| **Add BD-185 → BD-140** (GR3-05) | BD-185's §7.2 rights-conservation test reuses BD-140's GATE-CAP-02 harness over 10⁴ random operation sequences, and its §8 listed BD-140 as "inherited". Neither BD-177 nor BD-171 reaches BD-140. Bead bodies govern test decomposition (README, Precedence). BD-140 was already in the BD-184/BD-204 closures, so no delivery membership changes. | [BD-185](LEAD/BD-185.md): BD-140 moves from the "inherited" line to a direct entry. |
| **BD-396 P1 → P0** (GR3-06) | It was the only `m0` bead not at P0 (138 of 139 were). The importer maps M0 to P0 (`beads_import.py`, `PRIO`), and §26.13 makes the header-schema child M0. It has no inversions before or after; its consumers BD-131 and BD-132 are P1. | none |
| **BD-096 body** (B01 handoff) | The §6.5 GATE-WORD-01 row says that "BD-096 reuses the applicable pairs in render tests" and reports counts and denominators overall and by flag (BDF-009). BD-096 already reaches BD-264 through BD-019, so no edge is needed. | [BD-096](LEAD/BD-096.md): it cites the BD-264 corpus and manifest digests and the scoped denominators. Stamp's GATE-FILE-05 subset stays with BD-091. |

None of the five edges changes BD-107, BD-240 or BD-135. BD-564 joins the M1–M6 closures, BD-025 joins BD-110's
and BD-147's, and BD-140 and BD-048 join BD-185's. `br` refused no edge.

## Proposals declined or deferred

| Proposal | Disposition |
| --- | --- |
| GR3-07, split BD-171 into gas, liquids and books/regulator children | **Not applied** (ruling 1 below). The plan lists BD-171 as one M1 task (§57.1: "M0 and M1 are listed at task granularity") with one integrated acceptance: a 10-year two-system episode with shared symbol identity for `RegScreen`. The three proposed children overlap: BD-138 sits in both corridors, BD-164's synthesis card and BD-149's worlds serve both, the D-24 projection and dated transitions span both systems, and the bead's crate placement puts both systems' world wiring in `fpline-gym-world`. The parent would keep BD-144 for the regulator persona, so the 66-bead longest chain (… BD-144 → BD-171 → BD-172 …) would not get shorter. |
| B06 optional BD-184 → BD-564 | Declined as redundant. BD-184 reaches BD-564 through BD-183 after GR3-01. |
| B01, BD-100 citing the BD-004 declaration through BD-238's admission | Already live. BD-100's profile contract (BDF-008) binds `k`/`f` receipts to BD-004's declared profile on each BD-238 build, and its record lists BD-238's admission as a prerequisite witness. |
| B01, BD-036's proposed `owner`, `cause` and `status` columns against the §44.2 row shape | Not mechanical. It is a registry-schema choice (ruling 3). |
| B01/B02, formal refusal-table rows for 625 and 711 | A plan surface (REGISTRIES.md, parsed as 266 rows), routed to Part A. BD-009 keeps the 266-row receipt, and BD-018/036 keep the 268-code target. |
| B04/B07, the BD-205 → BD-170 edge | **Kept.** §57.5's BD-205 row lists BD-170. §57.6 excludes BD-170 only from the M0–M2 closures, and the live check confirms that. The edge is neither proven wrong nor redundant (§57.7 rule 2). The general "outside every acceptance closure" wording is ruling 2. The BD-170 retitle waits for it. |
| B04, remaining fault test labels into BD-043 | No specific bead change was named. They stay with BD-043's controlled library. |
| B08, BD-148 to cite BD-588 | Already done by B06 in PR3, in three passages of BD-148 (scope, AM-23 and board-writer placement). |
| B03/B05/B09/B10 milestone handoffs (Survey/hindcast, the BD-225 input, M4 roster, M5–M6 test children) | Deferred to their decomposition rounds under L7-03 and L6-06. |
| `bv --robot-suggest`: 20 dependency and 30 label suggestions | Declined. All 20 links are WP-00 keyword co-occurrences among BD-001 to BD-009 ("282–356 shared keywords"). Twelve are already reachable, and the other eight name no artifact; §57.3's depends-on columns for BD-004 to BD-007 do not list them. The label suggestions would add milestone labels such as `m1` to M0 roots. |
| `bv --robot-priority`: 10 downgrades at confidence 0.8–0.9 | Declined, as in PR2. Moving BD-042 to P1 and BD-001/004/008/012/013/022/033/041/050 to P2 would put M0 foundation beads below their P0 and P1 consumers. |
| Graph review RC-01 to RC-12 | Confirmed. In particular, the 726 transitively redundant edges stay because they are delivery witnesses, rule-9 edges or direct producer edges (§57.7 rule 2 needs a proven reason for each). |

## Graph health

The live export has **357 beads and 1,428 blocking or parent-child edges**. It has **zero cyclic nodes**: `br dep
cycles` reports 0, and bv reports `Cycles: []`. There is one root, BD-001, no isolated bead and **17 leaves**.
BD-564 is no longer a leaf. The two task leaves are the intentional owner-gated BD-056 and BD-070. bv's `Orphans`
lists only the root, BD-001. `beads_check` is clean on 357/357.
[Graph before](LEAD/graph-before.json) · [Graph after](LEAD/graph-after.json) · [Check script](LEAD/graph_check.py) · [Cycles](LEAD/br-cycles.json)

- **Articulation points.** In the full graph, as in bv, these are BD-050, BD-067 and BD-227. They cut off only the
  optional or publication leaves BD-056, BD-070 and BD-228.
- **Bottlenecks.** These are bv's exact betweenness over all 357 nodes, highest first: BD-204, BD-184, BD-206, BD-042,
  BD-205, BD-215, BD-212, BD-050, BD-171 and BD-214. The M3+ epics decompose at their milestones. BD-042's fan-in
  comes from rule 9. BD-171 is ruling 1.
- **Longest chain.** It is **66 beads**, unchanged by Part B, running from prerequisite to consumer: BD-001 → 002 →
  003 → 007 → 008 → 011 → 013 → 017 → 018 → 036 → 041 → 265 → 016 → 023 → 033 → 037 → 042 → 043 → 046 → 050 → 284
  → 051 → 055 → 074 → 079 → 089 → 320 → 126 → 162 → 327 → 144 → 171 → 172 → 177 → 348 → 475 → 185 → 468 → 186 →
  349 → 187 → 190 → 351 → 477 → 191 → 479 → 202 → 469 → 588 → 470 → 203 → 204 → 362 → 206 → 209 → 210 → 213 → 215
  → 216 → 218 → 223 → 224 → 226 → 227 → 229 → 231.
- **Priority.** There are no priority inversions. After GR3-06, every `m0` bead is P0, every `m1` bead P1 and every
  `m2` bead P2. M3 to M6 keep the intended lane split.
- **bv.** The data hash is `1a970eba…`. Alerts: no critical alert, one warning and one info. Both concern BD-001
  unblocking BD-002, BD-004 and BD-232. Plan: one track, one actionable bead (BD-001), 356 blocked.
  [Insights](LEAD/bv-insights.json) · [Plan](LEAD/bv-plan.json) · [Alerts](LEAD/bv-alerts.json) · [Priority](LEAD/bv-priority.json) · [Suggest](LEAD/bv-suggest.json)

### §57.6 firewalls

The script walks `.beads/issues.jsonl` over both prerequisite edge types and the exported WP and milestone labels.
Closures exclude the delivery bead, and depth includes it. **Every check passes.**

| Gate | Bead | Prerequisites before → after | Depth | Violations |
| --- | --- | ---: | ---: | ---: |
| GATE-DLV-00 | BD-107 | 124 → 124 | 31 | 0 |
| GATE-DLV-01 | BD-184 | 231 → 232 (+BD-564) | 36 | 0 |
| GATE-DLV-02 | BD-204 | 279 → 280 (+BD-564) | 52 | 0 |
| GATE-DLV-03 | BD-215 | 296 → 297 | 58 | 0 |
| GATE-DLV-04 | BD-223 | 306 → 307 | 61 | 0 |
| GATE-DLV-05 | BD-226 | 308 → 309 | 63 | 0 |
| GATE-DLV-06 | BD-231 | 313 → 314 | 66 | 0 |

- **M0–M2.** The BD-107, BD-184 and BD-204 closures hold no WP-06, WP-18 or WP-28 bead, none of BD-056, BD-067 and
  BD-170, and no bead labelled M3 or later. The added BD-564 is M1 WP-15.
- **WP-31.** No WP-31 bead lies in any of the seven GATE-DLV closures.
- **Carried checks.**
  - M3–M6 hold no WP-06 or WP-28 bead and neither BD-056 nor BD-067, and their only WP-18 members are BD-145,
    BD-196 and BD-214.
  - BD-240's Ratebase closure (92) excludes WP-17/18/19, BD-090 and BD-142.
  - BD-090 is outside BD-107 and inside BD-184.
  - BD-135's April filing path still excludes BD-152 and BD-432.
- **Package projection.** It has 60 slices and 226 cross-package edges, unchanged. Its three coordination groups
  match L7-02's: M0 WP-09/11/12/15; M1 WP-02/04/12/14/15/16/17/19/20; and M2 WP-20/21. No slice depends on WP-31.

## Round diff

`python3 planning/tools/beads_diff.py diff pre-pr3 live` ([full output](LEAD/beads-diff.txt)):

```text
{"beads_a": 355, "beads_b": 357, "new_beads": ["BD-564", "BD-588"], "removed_beads": [], "edges_added": 22,
 "edges_removed": 0, "changed_beads": 104, "changed_over_10pct": 3, "median_change": 0.0, "mean_change": 0.0091,
 "words_a": 939594, "words_b": 953782}
  0.148 BD-410 942->1132 words
  0.129 BD-373 2696->3128 words
  0.101 BD-258 4238->4599 words
```

- **Split.** The batches account for +2 beads, +17 edges and 103 changed beads (`diff pre-pr3 pr3`). Part B accounts
  for +5 edges and 6 bodies (`diff pr3 live`: mean 0.02%, none over 10%), and its BD-396 priority change does not
  register in the text measure.
- **Over 10%.** All three beads above 10% carry round-7 rulings: BD-410 (BDF7-11/13) and BD-258/373 (BDF7-35/36).
- **Per batch.** The measures are in [LEAD/batch-stats.json](LEAD/batch-stats.json).

## Batch verdicts

All ten batches self-reported **material**, which the polish brief defines as structural or correctness changes;
`marginal` means wording only. The origin column separates carrying the round-7 actions
(`planning/review/R7-bead-actions.md`, L7-01 to L7-05) from fresh findings. The counts are by my reading of each
batch's §1.

| Batch | Changed / new / edges | Origin of "material" | Really marginal? |
| --- | --- | --- | --- |
| [B01](B01-notes.md) | 14 / 0 / 1 | **Mixed, mainly fresh.** R7 accounts for BD-009/018 (BDF7-02), BD-001 (L7-05 roster and scaffold) and BD-030 (L7-02). The other ten are fresh test-oracle fixes: both ends of the DST gas day, the exclusive D + 3 cutoff, DPOR replay, flag-name parity and duplicate spans. The fresh BD-027 → BD-028 edge is backed by an artifact. | No. These are small correctness fixes (median change of the changed beads 2.1%), plus one non-lead edge. |
| [B02](B02-notes.md) | 13 / 0 / 2 | **Mixed.** R7 accounts for BD-043/048 (L7-05) and BD-053 (BDF7-07); both edges arose in that R7 work. Fresh: BD-042's validator rejected the registered `missed` outcome; BD-032 lacked two TransformContract fields; the Sim key fixtures were invalid; and the SLO logs and the committed-write case were incomplete. | No. It includes a real defect in the harness validator. |
| [B03](B03-notes.md) | 8 / 0 / 0 | **R7-led.** BD-059/060/063/410 carry BDF7-11/13/17. Fresh: BD-078's signed-offset arithmetic (1.014290, not 1.025290). BD-071/076 are stale references. | Nearly. Outside R7 there is one correctness fix; the rest is wording. |
| [B04](B04-notes.md) | 14 / 0 / 0 | **R7-led.** Eight beads carry BDF7-11/13/18/19 and L7-05 (BD-084, 095, 096, 097, 098, 105, 300, 302). Fresh: BD-236/240/310 now separate an eligible FAIL from missing or ineligible evidence, and add stale-receipt and empty-claim cases. | No. It fixes the eligibility semantics. |
| [B05](B05-notes.md) | 13 / 0 / 0 | **Mixed.** R7 accounts for BD-131 (BDF7-18) and BD-111/112/115/130 (L7-05). Fresh: BD-118's scale invariant, BD-119's conversion to percent before rounding, BD-129's eligibility, and the BD-120/123 refusal distinctions. | No. It corrects test invariants. |
| [B06](B06-notes.md) | 5 / 1 / 6 | **Entirely R7.** BDF7-25 (BD-444), BDF7-26 (BD-138/139/141 and the new BD-564 with six edges), and L7-05 group 7 (BD-148). It found no plan defect, and 29 of 34 beads were untouched. | Apart from R7, **none**. |
| [B07](B07-notes.md) | 9 / 0 / 1 | **Mixed.** R7 accounts for BD-165 (BDF7-35/36, with the BD-097 receipt edge), BD-182 (L7-05) and BD-183 (BDF7-26). Fresh: BD-174's `seed_commitment` field, BD-457's refusal-248 name, BD-171's replay in custody, and the BD-176/177 digest pins. | No. The correctness fixes are small. |
| [B08](B08-notes.md) | 7 / 1 / 7 | **Entirely R7.** BDF7-25/26/32/35/36, L7-02, L7-05 groups 7–8, and the new BD-588 with seven edges. It found no plan defect, and 40 of 47 beads were untouched. | Apart from R7, **none**. |
| [B09](B09-notes.md) | 14 / 0 / 0 | **Mixed.** R7 accounts for BD-216, 219, 222, 223, 224 and 225 (BDF7-26/29/31/34). Fresh: the wrong M4 target windows in BD-218–222/242, BD-219's counterexample to the tolerance property, and the NIST stage binding. | No by definition (dates and a property), but the median change of its changed beads is 0.9%, the round's lightest. |
| [B10](B10-notes.md) | 6 / 0 / 0 | **R7-led.** BD-251/380 (BDF7-33), BD-262 (BDF7-34) and BD-258/373 (BDF7-35/36). Fresh: BD-259's lower blend bound now comes from OPEN-FLU-6. | Nearly. Outside R7 there is one correctness fix. |

- **R7's share.** By my count, carrying R7 accounts for both new beads and about half of the changed beads (51 of
  103). Thirteen of the batches' 17 edges belong to R7's two new beads. Three more (BD-046 → BD-043, BD-053 → BD-285
  and BD-165 → BD-097) arose while applying R7 items, and only BD-027 → BD-028 comes from an unrelated fresh finding.
- **Steady state.** PR3 meets the median criterion (0.0%, under 2%). It fails the other two: all ten verdicts are
  material, and there are 2 new beads and 17 non-lead edges.
- **Origin of the fails.** Both fails come almost entirely from the finite R7 backlog, which PR3 has now discharged.
  Without it, two batches would be `none`, two would rest on a single correctness fix, and the rest found only small
  test-oracle and eligibility corrections.
- **Next round.** PR4 is therefore the first round that can count toward steady state. It should report fresh
  findings apart from any round-8 carry.

## Rulings for the lead

1. **BD-171 split (GR3-07).** Recommend **no split now**. The plan's M1 task granularity and its integrated acceptance
   give no clean partition, and the critical chain would not get shorter. If M1 kickoff shows the 13-way fan-in
   binding, split along crate seams that the plan would first have to name, keeping BD-171 as the integrating
   10-year episode with every current check and fixture.
2. **BD-170 closure wording (B04, B07; graph review RC-12).** §55.2 and §55.4 say "in no acceptance closure", and
   §55.10's frankensim row and BD-170's §57.4 import title say "outside every closure". The §57.5 BD-205 row and the live graph put BD-170 in the M3–M6 closures, and §57.6
   excludes it from M0–M2 only. Recommend narrowing the wording to M0–M2 and keeping BD-205 → BD-170 as D-28's later
   admission path. Then retitle BD-170.
3. **BD-036 registry columns (B01).** Decide whether the proposed `owner`, `cause` and `status` columns join §44.2's
   `refusals.toml` row shape, or whether BD-036 keeps those relations outside the row. Its round-6 acceptance
   validates §44.2's shape exactly.
4. **Formal mirror for 625 and 711 (B01, B02).** The REGISTRIES table that `plan_lint` parses still returns 266 rows.
   This belongs to Part A's register. The beads already hold the 266-row receipt and the 268-code target.
5. **Carried registry and decomposition items.** These stay with their owners or milestones and are not invented here
   (L7-05):
   - B05: the check-twin spelling, BD-125's pre-freeze code, BD-126's mismatch code, the standalone RateBasis and
     packet reads, and the chargeability type;
   - B06: `OB-FCREG`, GYM-E11 and G-FA-3/8;
   - B02: BD-232's private capture sidecar;
   - B07: its proposed design choices for BD-161, 163, 165, 166, 171 and 172.

Final checker: `python3 planning/tools/beads_check.py --quiet` → **357/357 clean**, zero failures, zero cyclic nodes,
1,428 edges. [Checker output](LEAD/beads-check.json)
