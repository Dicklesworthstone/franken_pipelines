# Round 2 dispositions: Part VIII (P8_delivery_milestones_beads.md)

Integrator: P7+P8 (owner of the gate register and the beads, L2-06). Line numbers are those of the file after this
pass. Shared items carry the same verdict in `R2-dispositions-P7.md`.

| Item | Verdict | What changed (§, lines) | Reason |
|---|---|---|---|
| R2-cc1-03 | agree | §55.4 new row BD-126 KA-TRF-01, KA-TRF-02 (l. 300); BD-126 (l. 1227): scope adds billing, the two KAs, `bil_` and `tup_` and their prepare verbs (`tariff bill prepare`, `tariff true-up prepare`, P3b's names); acceptance adds both KAs on hand-built determinant vintages. | Billing had no record, verb or acceptance. No new edge; the critical path is unchanged. |
| R2-cc2-03 | agree | BD-165 (l. 1302): polls the derived `reg_citations.toml` set that `reg.ecfr` pins (P6 §47.9, checked); a citation outside the watched set fails GATE-REG-01. Other copy changed: BD-063 (l. 1097), whose hand-written `reg.ecfr` list is replaced by the derived set. P7 copies: GATE-REG-01, GATE-REG-02. | Three hand-kept part lists drifted: BD-165 polled parts that `reg.ecfr` never pinned and missed 260 and 388, which it did pin. |
| R2-cod1-01 | somewhat | §55.1 Acceptance (l. 54–60): each `gates.toml` row states its class; hard stops are class `pass` and never close on their response. §55.3 GATE-RB-01 kill bullet (l. 214–216). §57.7 rule 6 (l. 1466–1469): freeze only the work that needs the killed capability; only the shipment receipt satisfies `kill`; a hard stop stays open. | Same reasoning as P7. I kept §55.1's list of `record` rows rather than "§55 displays the registered class alongside the evidence producer". |
| R2-cod1-02 | somewhat | §55.1 (l. 56–60): "A gate that passes earlier than listed counts from then on" is replaced by §51.10's eligibility rules (one candidate commit and evidence cut; no older PASS over a newer FAIL; replay or an equivalence check). | Same as P7; the rule text lives once in P7 §51.10. |
| R2-cod1-03 | somewhat | §55.3 new row (l. 203); §55.4 new row (l. 306). Beads, keeping their original text and appending the stage: BD-063 (+KA-SUB-09, edge to BD-017), BD-084 (+KA-MEAS-05 M0 stage, edge to BD-058), BD-091 (+GATE-FILE-05, edge to BD-019), BD-131 (+KA-MEAS-05 M1 stage, edge to BD-121), BD-166 (+KA-BLOW-02, GATE-BLOW-02), BD-167 (+KA-HOOP-06), BD-168 (+KA-CON-02). §55.4 BD-160/161 row adds -06 (l. 305). §57.8 OPEN-DLV-12 (l. 1505–1514). | The seven early ids had no producer, which would fail GATE-GATE-01's first strict run. I kept each bead's acceptance text instead of the proposal's shorter rewrites, which dropped tested figures. |
| R2-cod1-04 | agree | BD-026 (l. 1024): CELL-DEC joins the M0 context set and replays the roster and an M0 decision. BD-110 (l. 1201): CELL-DEC removed. BD-108 (l. 1192): records continue against BD-107's receipt; a hard stop is recorded at once without waiting for BD-107, and the bead stays open until the spine passes. §55.3 kill bullet (l. 214–216). | BD-108 and the roster wrote to a context created only in M1. P5 §39.12 must match (cross-Part). |
| R2-cod1-06 | somewhat | §55.4 new row BD-118, BD-144 for GATE-TRF-01's M1 attempt and KA-FILE-01, both class `record` (l. 298). BD-118 (l. 1214) receipts the attempt. BD-144 (l. 1266) produces KA-FILE-01 and depends on BD-118. BD-091 note now points to BD-144 (l. 1160). BD-183 (l. 1330): packets on inputs independent of CosShadow, a `screen-only` CosShadow attempt, and an edge to BD-118. | The fix is right (D-12's `screen-only` M1). Neither gate had an M1 producer before, so I homed both. I kept BD-183's original framing and did not adopt the shorter rewrite. |
| R2-cod1-07 | somewhat | New BD-234 (l. 1362): the GATE-GYM-STATREV-01 review, a task in WP-21 that depends on BD-097, class `pass`, needing no RegCo. BD-202 (l. 1359): calibration only, depends on BD-187, BD-191 and BD-234, class `record`, closing on a calibration record qualified or not. BD-203 (l. 1360): draws no confirmation seed and closes on a typed withheld result if BD-202 has not qualified. BD-204 (l. 1361) depends on BD-234; BD-234 `pass`, BD-202 and BD-203 `record`. §55.5 rows (l. 420–421). §56.2 WP-21 list and total (l. 782, 792). | Process and dependency fix allowed by L2-04. The proposal moved calibration into BD-203, but PLAN_SPINE §D binds "OPEN-GYM-STAT-1 closes (BD-202)", so calibration stays in BD-202. BD-204 keeps BD-203 as a dependency, since BD-203 can now always close. No statistics rule changed. |
| R2-cod1-08 | somewhat | §55.5 GATE-PROG-01 (l. 441–462): condition 2 lists every D-12 demonstration (BD-190, BD-193, BD-191, BD-194); the CI runner records the gate at the month-12 evidence cut, even while BD-204 cannot close; the owner's decision and the scope M3 may spend on are a separate CELL-DEC record, and a reduced decision marks nothing complete. Continue bullet (l. 480–481). BD-204 notes. | Matches P7's canonical row, which already required RegCo and the scored record. I kept the owner's three options and condition 1 text that the proposal deleted. |
| R2-cod1-09 | somewhat | §55.5 BD-193 GATE-MKT-01 row (l. 411): the count branch. BD-193 (l. 1350): the same branch. BD-136 (l. 1248): dates kept; adds a receipted standing weekly registration obligation and replays of a missed registration and an unavailable outcome. BD-204: GATE-MKT-01 takes its §52.3 class. | BD-204 had made GATE-MKT-01 class `kill` unconditionally, contradicting §52.3's count branch. I rejected the BD-136 rewrite, which dropped the 2027-04-01 and 2027-05-22 cutoffs and the 3-Q due dates. |
| R2-cod1-10 | somewhat | §55.5 new row: BD-201 decomposed at M2 for GATE-AGENDA-01, GATE-WF-01 and GATE-CEO-PLAY-01 (l. 426); BD-201 notes (l. 1358). | Each gate gets its own producer at decomposition. I made no "BD-201 child" pseudo-row; GATE-ROBOT-01's row is unchanged. |
| R2-cod1-11 | somewhat | §55.9: BD-228 is the publication lane, outside M6 acceptance (l. 682); BD-229 read-only API script (l. 683); GATE-CEO-E2E-01 row with continuous state, a resumed checkpoint and an epoch-crossing obligation, class `pass` (l. 686). BD-227 (l. 1405): the gate passes; rank approval is separate. BD-228 (l. 1406): no milestone closure contains it. BD-229 (l. 1407). BD-231 (l. 1409): BD-228 dropped from its dependencies. | D-12 keeps leaderboards outside acceptance. I kept BD-228's full release-rule text rather than "Publication only. Apply the canonical rule", because a pointer-only row there is a statistics edit for the stats integrator. Paging and resume were left out as ceremony. |
| R2-cod1-12 | somewhat | §55.1 Owner decisions (l. 63–68): a denial keeps the default; an approval adds a scope that needs its own PASS. | Same as P7. FINAL's "empty for M0–M5" stays. |
| R2-cod1-13 | somewhat (L2-02) | BD-001 (l. 989): the roster records each runner's operator and model family and, for covered work, the id of the owner's decision on question (b); no covered bead goes to a runner without that id; if the decision excludes the planned runners, BD-001 waits. §55.1 (l. 66–69). | Applied as the lead ruled. The proposal's "evidence of eligibility", "permitted activities" and "staffing blocker" wording would have the plan interpret the rider (NONGOAL-012). I kept the original title and notes. |
| R2-cod1-14 | agree | §55.5 firewall (l. 469–470): the three FA rows are triggers under BD-196, in no M2 acceptance. §55.6 BD-214 row (l. 555) and BD-214 (l. 1377): unreachable FA is recorded as unavailable, not a measured failure. BD-197 (l. 1354): the core closure uses shadow workpapers. | The old BD-214 fired GATE-FA-02 and -03 when FA was merely unreachable, against D-30. |
| R2-cod1-17 | LEAD-STATS | None. | A statistics rule (see P7). Copies still to change: §55.5 BD-193 GATE-CORE-13 row and BD-193's "E-WIDE exploits score worse in 100% of seeds". |
| R2-cod1-19 | agree | BD-106 (l. 1190): a claim-scoped proof. Edges are registered with their dispositions first; on isolated copies, a withheld required leaf refuses or receipts its alternate source; an active perturbation moves value, evidence and state root where an independent expectation predicts it; excluded rows and rounded-away changes move nothing. | "A one-unit perturbation of each cited leaf moves its value" is false for excluded cohort rows and rounding, so the old test could not pass honestly. Compacted from the proposal. |

**Copies of P7-bundle items changed here.**

- R2-cod1-15 (P7 item): §55.4 BD-125 row (l. 296), BD-125 (l. 1226), the GATE-TRF-03 kill bullet (l. 341–342);
  §55.5 BD-189 row (l. 415), BD-189, the GATE-TRF-02 kill bullet (l. 475–476).
- R2-cod1-18: the §55.6 null rule (l. 557, 565–566): label FACT → DESIGN (FINAL D-14 states it as design), plus the
  one-year and unavailable-comparator clauses. The SYS-GAS-2 text (l. 511–514) already matched.
- R2-cc2-15: WP-26 (l. 824) "OPEN-SAFE-4 closed".
- R2-cc1-01: BD-160 (l. 1292) adds both class cases and the infeasible-floor case.

**Lead rulings applied (not bundle items).**

- L2-01 (R2-agy1-11):
  - BD-012 (l. 1005): crates.io `blake3` (portable) and a rider-free `det` (pinned `libm` or in-house), picked by an
    ADR-SUB in that bead; `deny.toml`; no `lifts.toml` row; at M3, switching to `fs-blake3` needs a 10⁴-input golden
    test and switching to `fs-math::det` needs an ADR and a re-baseline [DESIGN].
  - WP-01 (l. 799); the §55.3 firewall line (l. 209–210); §55.10's frankensim M0 cell (l. 700).
  - Grep: the remaining "lift" mentions are M3+ donations (BD-205, BD-207, BD-230) and the `check-lifts` xtask, all
    unchanged.
- L2-03 (R2-cc2-01):
  - §55.7 (l. 598–602): `igp_`, `abn_` with ARO and REFCLASS-GP-01 at M4; 7 M4 crates with `fpline-dealroom`.
  - WP-27 (l. 788, 825): scope and crates gain the above; size 37 · 10.5 → 43 · 12.2.
  - WP-29 (l. 790, 827): Subpart W drafts and EIA renderers at M6; Dealroom's multi-system campaigns; no new crate;
    0 · —. The total stays 653 · 184.5.
  - Crate counts (§56.1 l. 735; §57.8 OPEN-DLV-1 l. 1482–1484): 31/24/3/10/7/0/0.
  - No new beads (M4 is not decomposed).

**DAG check** (`python3 -I planning/review/R1-sync-sims/dag_check.py planning/draft/P8_delivery_milestones_beads.md`;
the script needed no change, so nothing was copied to `R2-integration-sims/`):

- 234 beads (M0 109, M1 77, M2 21 = 20 epics + BD-234, M3 11, M4 8, M5 3, M6 5); 54 tests.
- 581 row edges (+9 added, 1 removed); rule 9 adds 52, for 633 in all.
- 0 cycles; single root BD-001; longest chain 44; BD-107 depth 22.
- Edges to a higher id: BD-050 → BD-232, BD-184 → BD-233, BD-202 → BD-234 and BD-204 → BD-234.
- Closures: BD-107 101, BD-184 176, BD-204 196, BD-215 211, BD-223 219, BD-226 221, BD-231 225. There are no firewall
  hits, and the closures reach WP-18 only through BD-214.
- §57.6 (l. 1415–1445), the intro (l. 5) and §57.1 Ids (l. 952–954) are updated to match.

**Registry requests**

- Bead BD-234 (GATE-GYM-STATREV-01 review; §57.5 M2 table; WP-21; depends on BD-097). The next free bead becomes
  BD-235.
- Gate ids KA-TRF-01 and KA-TRF-02 (with P3b; listed once in the P7 file).
- `registries/gates.toml`: an explicit class per row and stage, and the `producer` field (see the P7 file).
- No new OPEN, code, verb, OB id or prefix from this Part. `bil_`, `tup_` and the two verbs are P3b's requests.

**Cross-Part notes**

- **P5:**
  - §39.12: CELL-DEC moves into the M0 context set (BD-026).
  - §42.3: `fpline-dealroom`'s first milestone is M4. This Part now says 31/24/3/10/7/0/0, and P5's recount must
    match (no R2 P5 disposition existed at this pass).
  - §41.7 and §45.7 follow L2-01.
  - The `fpline-fa-bridge` → `fpline-books` residue (OPEN-DLV-1) is unchanged.
- **P3b:**
  - BD-126 now carries cc1-03's scope as P3b asked.
  - `OB-UNGS-BRA` still needs a bead home (BD-222 suggested) at the sync pass or M4's decomposition.
  - P2's RoleRegistry needs releasing roles for the bill and true-up prepare families.
- **P6:** BD-063 and BD-165 now point to §47.9's derived `reg.ecfr` set.
- **P3c:** BD-166–BD-168 produce KA-BLOW-02, GATE-BLOW-02, KA-HOOP-06 and KA-CON-02, and BD-167 produces KA-HOOP-03
  at M1.
- **P4:** BD-234 and BD-202 split the review from the calibration. §33.6 and §34.x should say BD-202 closes on a
  qualified or not-qualified record.
- **Statistics integrator:** R2-cod1-17's P8 copies (§55.5 GATE-CORE-13 row, BD-193).

**Lines before → after**

1,482 → 1,514 (+32, +2.2%; limit +8% = 1,600). Lint: `python3 planning/tools/plan_lint.py
planning/draft/P8_delivery_milestones_beads.md` → 0 errors, 135 warnings (133 XREF-NOT-IN-SET, which single-file
linting expects, 1 pre-existing FPIPE on BD-001's note about the unrelated `fpipe` tool, and 1 NUM-UNLABELLED summary).
