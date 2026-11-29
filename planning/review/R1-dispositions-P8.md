# Round 1 dispositions: P8 (Part VIII, delivery: §55 milestones, §56 work packages, §57 beads)

Integrator: round-1 P8/P9 integrator. Bundle: `planning/review/R1_bundle_P8.md` (20 items). Lead decisions applied as
binding (`R1_LEAD_DECISIONS.md`). The statistics items (agy1-stats) are not in this bundle.

| Item | Verdict | What changed (§, lines) | Reason |
|---|---|---|---|
| R1-cc1-01 | agree | §55.1 Acceptance (L50–57) now accepts a row when it meets its acceptance class (`pass`, `record`, `kill`, `cond:<OPEN-id>`) and names the `record` rows ("(reported)", kind-D, BD-202, BD-203); BD-097, BD-107, BD-184 and BD-204 rewritten as given; the follow-on applied to BD-215, BD-223 and BD-231 ("meets its acceptance class"). The §51.2, §51.10 and §52.3 hunks are P7's | As written, M0–M2 could not be accepted: GATE-TRF-01 "(reported)" is expected to fail, KA-RB-04 and GATE-DLV are kind D, and BD-203 is expected to stay unranked (D-21). No threshold changes |
| R1-cc1-02 | agree (lead) | §55.1 Owner decisions: the asupersync/fsqlite rider sentence and the BD-001 roster (L59–63); BD-001 row adds `docs/delivery/roster.toml` and its acceptance. RISK-01 and OPEN-001 are P7's; A.6 is in P9 | Lead decision. The text says what the owner decides and what it blocks, never what the rider permits (NONGOAL-012) |
| R1-cc1-03 | agree | §56.4 (week-1 paragraph, +2 lines); BD-050 gains the BD-232 edge and the import acceptance; new BD-232 (deps BD-001; WP-05); WP-05 bead list and §56.3 direct dependencies (WP-00 to WP-04); §57.6 acyclicity text; counts updated (intro, §56.2 total, §57.1 Ids, §57.3 heading, §57.6 beads and M0 tally 109 = 85/23/1, check step 2) | BD-050 is at depth 13 (checked), so "week 1" harvests could not start before about week 7–8 [HYP]. DAG check below |
| R1-cc1-04 | agree | BD-136 rewritten (builds and freezes the forecasters; deps BD-038, BD-045, BD-058 instead of BD-095, BD-058); §55.2 M1 and M2 outside-clock rows. The §15.9 rows are P3b's; the GATE-MKT-01 count-shortfall rule is P7's §52.3 | Checked: BD-136 depth falls from 20 to 15; 2027-04-01 is a Thursday and 2027-05-22 a Saturday; 26 resolutions from the week starting 2027-05-22 by 2027-11-30 under the stated Thursday-release [HYP] |
| R1-cc1-05 | agree | §55.5 BD-202 row and the BD-202 epic now record GATE-GYM-STATREV-01 before calibration. The §52.3 row and RISK-61 are P7's; B.7 is in P9 | PLAN_SPINE.md L271–281 binds an out-of-family review of D-21 and D-24 before M2, recorded as a gate record; no gate, bead or risk carried it |
| R1-cc1-06 | agree | §57.7 rule 9 added; BD-042 acceptance and note; BD-107's Depends on now lists BD-042 explicitly; §57.6 Edges: 570 row edges + 52 rule-9 import edges = 622 | Recomputed after cc1-03, -04, -09 and -17 (the reviewer's 53 counted the BD-107 edge, which is now in the row). Longest chain stays 44, BD-107 depth 22 |
| R1-cc1-08 | agree | §55.1 Owner decisions: the `cond:<OPEN-id>` sentence. §51.4, §51.11 and the §52.3 rows are P7's; the "blocking M3" text in P3a, P5 and P6 belongs to those Parts | FINAL D-12: no M0–M5 acceptance waits on an owner decision |
| R1-cc1-09 | agree | BD-226 drops the BD-225 edge and makes the lane `cond:OPEN-OPERATOR-SHADOW`; BD-214 closes on the GATE-FA-02/-03 kill record if FA is unreachable; §57.6 firewall extended to WP-28 and to WP-18 only through BD-214. The GATE-FA-02/-03 rows are P7's | Checked by script: BD-225 was in the BD-226 and BD-231 closures; it is now in none. BD-145 and BD-196 are reached only through BD-214, whose dependents are BD-215 and BD-220 |
| R1-cc1-12 | agree | §57.1 Notes column: the context-pack sentence (the four contents in one sentence, not a list); §57.6 check-after-conversion step 4 (in-repository id resolution) | It changes what the importer refuses, so it is not ceremony; it makes "implementable from its row" checkable |
| R1-cc1-13 | agree | §55.9 acceptance table: GATE-CEO-E2E-01 row; BD-227 title, acceptance and note. The §52.3 row is P7's | No M6 gate showed that an agent can run TRK-CEO-01 end to end. The gate reports and never ranks, so it adds no D-21 burden |
| R1-cc1-15 | agree | BD-123 rewritten (roster, then the Viking heat-basis attempt from keyless sources; the roster is the lead's OPEN-024, not an owner item). OPEN-016's date is P7's | The old note put a lead item in the owner queue, which would have made M1 wait on the owner |
| R1-cc1-17 | agree | BD-130: dependency BD-118 → BD-097; acceptance reads the KA-RB-05 and GATE-TRF-COS `gtr_` status; note cites D-39 | The packet needs the oracle's status, not its pass. BD-184 still depends on BD-118 directly. Removing an edge cannot create a cycle |
| R1-cc1-19 | somewhat | §56.1 rule now says per-slice reductions are used where the whole-package reduction would show an early slice waiting on a later milestone (WP-18, WP-21); WP-18 = M1: WP-00; M2: WP-17; M3: WP-21; WP-21 = M2: WP-20; M3: WP-25; M4: WP-13; WP-27 keeps the reduction WP-18 and states it runs only through BD-220 → BD-214 | Left out: the reviewer's unreduced lists ("direct; reduce after the edit"). I computed the per-slice transitive reductions instead. I found WP-18 had the same defect and fixed it; the other multi-milestone rows do not mislead, so the rule is scoped, not universal |
| R1-cc1-20 | agree | §55.3 GATE-CORE-12 pass rule (D-26 form; T-1 and ceiling registrations are nowcasts); §55.3 Continue line (M1 accepted after BD-107 and BD-108; beads start under §57.7 rule 7) | §55.3 stated the pre-B7 rule and contradicted rule 7 |
| R1-cc2-02 | agree (lead) | Sources (L7–9) replaced by a §0.8 pointer, with the P3a `plan-lint: allow XREF-BROKEN` convention until P0's §0.8 heading lands; BD-007 and BD-020 cite ADR-LEAD-01; follow-on: BD-008 creates ADR-LEAD-01 to ADR-LEAD-07, as §0.8 states | Lead decision. One statement of binding sources |
| R1-cc2-03 | agree (lead) | §55.5 confirmation-budget paragraph replaced by the §30.5 pointer; the αᵢ, OPEN-GYM-STAT-1 and truncation sentences kept; follow-on: BD-228's pass rule now says "§30.5's confirmation budget" | Lead decision; canonical substance not edited |
| R1-cc2-09 | agree (lead) | §57.8: OPEN-DLV-3, -4 and -5 merged into one bullet with the GATE-SCHED-03 residue for the lead; OPEN-DLV-9 and -11 removed. The §5.2, §11.12, §37.4 and §54.3 hunks are other Parts' | Checked: P7 §52.4 holds INT-FSIM-PACK-01 and INT-FTUI-01, GATE-TRF-02 is at M2, and 219,150 sim-days/h appears in P3a and P7. The ids still resolve where P8 cites them (§55.5, BD-228) |
| R1-cc2-17 | agree (lead) | §55.1's defaults list replaced by the §54.2 pointer; follow-on: the §55.9 rider sentence ("rights holder's written permission") is now a §54.2 pointer too. §29.2 and §45.7 are P4's and P5's | Lead decision. It removes the "rights holder" wording that disagreed with §54.2's "licensor (owner)" |
| R1-cod1-01 | somewhat (lead) | No P8 hunk (the matches were table separators). P5 applies the closure inspection; P7 adds the conditional alternative to OPEN-001 | Lead decision: keep the lift rows and the hash and det plans |
| R1-cod2-07 | agree | No P8 hunk (separator matches only); P3a and P3b apply it | Nothing in P8 restates allocation closure |

**Counts.** 18 agree (5 of them lead), 2 somewhat (1 lead), 0 disagree, 0 LEAD.

## DAG check (cc1-03, -04, -06, -09, -17)

The beads were checked with a stdlib Python script that parses every §57.3–§57.5 row (`Depends on` column):
`/Volumes/SANDISK_SSD/tmp/claude-501/-Users-jemanuel-projects-franken-pipelines/5c9fdd00-2fd9-405c-b900-e7fcdbe94fbf/scratchpad/dag.py`.
No cargo was run.

- **Baseline (before edits), reproduced:** 231 beads, 567 edges, 0 unknown references, 0 cycles, root BD-001,
  longest chain 44, closures BD-107 = 99, BD-184 = 173, BD-204 = 192. With rule 9's edges it gives the reviewer's
  53 edges, 620 total, BD-107 at depth 22.
- **After edits:**
  - 232 beads; 570 row edges; every dependency id exists (0 unknown).
  - Kahn's algorithm consumes all 232 beads, both with and without rule 9's 52 import edges (622 total), so there are
    0 cycles. The single root is BD-001, and the longest chain is still 44.
  - BD-232 depends only on BD-001, which exists. Its only dependent is BD-050. BD-050 → BD-232 is the only edge to a
    higher id.
  - The other new edges point to lower ids: BD-136 → BD-038 and BD-045, BD-130 → BD-097, BD-107 → BD-042, and rule 9's
    BD-042 edges. The removed edges cannot create a cycle: BD-136 → BD-095, BD-130 → BD-118 and BD-226 → BD-225.
  - Closures are now BD-107 = 101, BD-184 = 175 and BD-204 = 194. None of them contains a WP-06, WP-18 or WP-28 bead,
    BD-056, BD-067, BD-170 or an M3+ bead.
  - The closures of BD-215 to BD-231 contain no WP-06 or WP-28 bead, BD-056 or BD-067, and reach WP-18 only through
    BD-214.
  - The derived package graph (30 packages, WP-30 excluded) is acyclic.

## Registry requests

- **GATE-GYM-STATREV-01** (cc1-05): the out-of-family D-21/D-24 review. The gate is recorded in BD-202, at M2, before
  BD-202 freezes the release rule. P7 adds the §52.3 row.
- **GATE-CEO-E2E-01** (cc1-13): the end-to-end TRK-CEO-01 run. It is recorded in BD-227 at M6, reported and never
  ranked. P7 adds the §52.3 row.
- **Acceptance class field** (cc1-01): `gates.toml` gains a per-milestone acceptance class, one of `pass`, `record`,
  `kill` or `cond:<OPEN-id>` (§51.10, P7). It is used by BD-097, the GATE-DLV beads and §55.1.
- **BD-232** (cc1-03): a new bead id. The next free id is now BD-233.
- **ADR-LEAD-01 to ADR-LEAD-07** (cc2-02): cited in BD-007, BD-008 and BD-020.
- **Other new names to check:**
  - the `xtask capture` subcommand (BD-232);
  - `HarvestRun{kind: bootstrap}` (BD-050);
  - `docs/delivery/roster.toml` (BD-001);
  - `planning/evidence/` (§57.6 step 4).

## Cross-Part notes

- **P7:** P8 now relies on these P7 sides of the same items.
  - §51.10 acceptance classes, §51.2 rule 2, KA-RB-04 as kind K and the GATE-DLV row (cc1-01).
  - GATE-MKT-01's count-shortfall `record` rule (cc1-04). GATE-RB-03 and GATE-MKT-01 are class `kill` in BD-204.
  - GATE-GIRTH-KAT-01, KA-MEAS-04 and GATE-SCHED-03 as `cond:` (cc1-08).
  - GATE-FA-02 and -03 as ✖ kill gates (cc1-09). BD-214's new acceptance assumes this.
  - RISK-01 and OPEN-001 (cc1-02).
  - RISK-61 and the GATE-GYM-STATREV-01 row (cc1-05).
  - The GATE-CEO-E2E-01 row (cc1-13).
  - OPEN-016's date (cc1-15).
  - The OPEN-001 conditional alternative (cod1-01).
  - OPEN-019 and OPEN-THESIS-2/-3 (cc2-09).

  If P7 rejects cc1-01 or cc1-09, P8's class wording in these places must revert to the PASS wording: §55.1, BD-097,
  BD-107, BD-184, BD-204, BD-214, BD-215, BD-223, BD-226 and BD-231.
- **P0:** §0.8 (cc2-02). P8 cites it with `<!-- plan-lint: allow XREF-BROKEN -->`, the same convention as P3a, until
  the heading is in the file set.
- **P4:** §30.5 is the canonical budget (cc2-03). §55.5 and BD-228 now point to it, and the statistics track amends it.
  §29.2 is P4's side of cc2-17.
- **P3b:** P3b holds these sides:
  - the §15.9 M1/M2 rows (cc1-04);
  - the §17.8 GATE-SCHED-03 GTN replay, the residue left for the lead in §57.8 (cc2-09);
  - RecoveryLink (cc2-04, not in this bundle). If GATE-TRF-05 is registered at M4, §55.7 and an M4 epic (BD-220)
    should carry it in round 2.
- **P5:** P5 holds these sides:
  - cod1-01's closure inspection and §45.7 (cc2-17);
  - BD-232 adds an `xtask capture` subcommand to P5's xtask scope.
- **P3a, P5, P6:** these Parts hold the "owner queue, blocking M3" text for OPEN-017 (cc1-08). P6 owns the harvesters
  whose week-1 bytes BD-232 holds until BD-050 imports them.
- **P9:** P9 holds A.6 (cc1-02), B.7 (cc1-05), the preface (cc2-02) and K.6 (cc2-03). These are in
  `R1-dispositions-P9.md`.

## Lines before → after

P8: 1479 → 1467 (−12). Lint: 0 errors (warnings 104 → 109; the new ones are XREF-NOT-IN-SET to other Parts'
sections).
