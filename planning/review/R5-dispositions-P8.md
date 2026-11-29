# Round 5 dispositions: P8 (G10)

Integrator: G10. Part VIII, §55–§57: milestones, work packages and beads. All 85 R5-ext1 items route to P8
(`R5_ROUTING.md`: "Every item also routes to P7+P8"). P8 is primary for A-06 and owns the delivery side of C-20 and
of every program (L5-06). Line numbers are those of `planning/draft/P8_delivery_milestones_beads.md` on 2026-11-28
after integration. A bare X-, E-, P-, C- or A- id in P8 names a review item, and a gate conflict is written
"P7 §52.5 C-nn" (Sources paragraph).

**Verdicts:** 76 agree, 9 somewhat agree, 0 disagree, the same as P7's, because each item is judged once.

**Rules applied.**
- Programs sit in WP-31, outside every GATE-DLV closure. Each gets an epic in §57.5's program-lane tables and a row
  in §55.12, with owning section, qualification gate, dependencies, earliest milestone, kill or retirement rule,
  OPENs and beads.
- No M0–M2 acceptance gains a program condition or loses a check.
- Hydrogen, CO₂, operator-hosted packs and rare-event severity each have their own gate and bead.

| Item | Verdict | What changed (§, lines) | Reason |
|---|---|---|---|
| X-01 | somewhat | §55.12 row (780); BD-244 first slice, M3 (1497); BD-245 generation, M4 (1505); BD-243 bundle (1268) | GATE-SPEC-01 on four families at M3. Generation follows the bundle, and KILL-SPEC retires the program to validators (P5 timing). |
| X-02 | agree | §55.12 row (781); BD-246, M3 synthetic stage (1498); BD-221 acceptance requires an `InterventionQualification` from BD-242 and BD-246 (1470) | Response claims carry their own record. The planner is M4–M5, and real scope is frontier. |
| X-03 | somewhat | §55.12 row (782); BD-247, M3 stage 1 (1499); BD-254, M5 stage 2 (1517) | Registered finite world sets until the M5 search stage (OPEN-CORE-17). |
| X-04 | agree | §55.12 row (783); BD-249, M4, `cond:OPEN-MKT-3` (1507) | Refining, LNG and gas–electric coupling are frontier; the fallback is price-taker. |
| X-05 | agree | §55.12 row (784); BD-251, M4 synthetic (1509) | A partner run no earlier than M5 under OPEN-OPERATOR-SHADOW; multi-operator families post-M6. |
| X-06 | agree | §55.12 row (785); BD-252, engine, M4 (1510); BD-253, severity, M6 gym (1524) | Severity is gated separately, after STATREV (OPEN-SAFE-14), and enters no score. |
| X-07 | somewhat | §55.12 row (786); BD-256, L1 and L2, M6 (1526), depending also on BD-222 | L0 stays inside BD-218 at M4, and L3 is frontier. `ModelConditional` until OPEN-CAPX-8 closes. |
| X-08 | somewhat | §55.12 row (787); BD-257, liquid, M5 (1518); BD-259, H₂, frontier (1532); BD-260, CO₂, frontier (1533) | One gate and one bead per medium. No M0–M6 acceptance depends on any pack. |
| E-01 | agree | §55.4 BD-176 acceptance (323); §55.4 KILL-GYM-HACK pointer (238–239) and the BD-176 pointer (1412), both now AM-R5:E-01; BD-176 bead (1394); BD-234 STATREV scope (1441) | `DefenseContract` acceptance supersedes the per-column rule (AM-R5:E-01). |
| E-02 | agree | §55.3 BD-040/BD-101 row (187); BD-032 (1106): NL-1…NL-23, the `ClaimState` axes and `transforms.toml` (P2's note) | Operation-dependent support. |
| E-03 | agree | §55.3 row (187) | Exact transformations keep calibration. |
| E-04 | agree | §55.3 row (187); BD-112 (1279) | Freshness is factored from finality. |
| E-05 | agree | §55.5 BD-193 row (449); BD-193 bead (1429) | Incumbent-action forecasts are not effects. |
| E-06 | agree | §55.6 BD-211 row (581) and the KILL-PHYS-NULL fallback (595–597): fuel-level and energy-level claims only; BD-211 (1455); BD-221 (1470) | Annual fuel accuracy licenses no response claim (AM-R5:E-06). |
| E-07 | agree | BD-234 STATREV scope (1441) | Harm predicates are reviewed under L5-03. |
| E-08 | agree | No P8 change | No P8 row restates AUD-RPT. GATE-GYM-AUDIT-01's producer is homed at M2 decomposition (§57.8 OPEN-DLV-12), citing §52.3. |
| E-09 | agree | §55.5 BD-193 row (449); BD-193 (1429); BD-234 (1441) | GATE-CORE-17 to -19 at M2. |
| E-10 | agree | §55.5 (449); BD-193 (1429) | `AmbiguityContract`. |
| E-11 | agree | §55.5 (449); BD-193 (1429) | PIT score contract. |
| E-12 | agree | §55.3 BD-095/BD-039 row (189) | Typed scores (AM-R5:E-12). |
| E-13 | agree | §55.9 BD-227 (718), now a pointer to §52.3; BD-234 (1441) | Paired decisions per effect class; the rule is not restated. |
| E-14 | agree | BD-155 (1358): assurance contract named, `N-ADV` budgets, small-key and repeated-key fixtures, no Philox secrecy claim | AM-R5:E-14; OPEN-GYM-18. |
| E-15 | somewhat | §55.3 BD-098/BD-016/BD-030 row (188); §55.7 BD-221 (645); BD-221 bead (1470) | One `ObservationOperator` per matched family, narrowed as P4 narrows it. |
| E-16 | agree | BD-234 scope (1441) | Under STATREV review. |
| E-17 | somewhat | §55.12 X-03 row (782); BD-247 (1499) | Gym and Shadow only; certificates are not rewarded before M3. |
| E-18 | agree | §55.12 row (788); BD-250, M4 synthetic reviewers (1508) | Human trials wait for OPEN-GYM-15 and OPEN-005; operator outcomes are frontier. |
| E-19 | agree | §55.12 X-03 row (782); BD-254 (1517) | WorldChallenge at M5. |
| P-01 | agree | §55.7 BD-242 row (647); BD-242, new M4 epic (1472) | R2T had no producer; BD-242 is inside BD-223. |
| P-02 | somewhat | §55.4 BD-164 row (316), now the mechanical and compliance split; §55.4 (336); §55.6 BD-209 (586); §55.7 BD-242 (647); BD-164 (1372); BD-209 (1453); BD-242 (1472) | The envelope is split across M3 records and M4 gym fault families, with P3a's replacement example. |
| P-03 | agree | §55.5 (450); §55.6 (586); BD-198 (1434); BD-209 (1453) | KA-MEAS-07 and the signed-dissipation clause. |
| P-04 | agree | §55.6 BD-212/BD-213 row (587); BD-212 (1456) | KA-HYD-08. |
| P-05 | agree | §55.6 (587); BD-212 (1456) | GATE-LIQ-EVENT-01 and the Courant bound. |
| P-06 | agree | §55.6 (587); BD-213 (1457) | GATE-EOS-TABLE-01 before any tabulated-world episode scores. |
| P-07 | agree | §55.7 (647); BD-242 (1472) | GATE-CMP-RESP-01 at M4. |
| P-08 | agree | §55.6 BD-206/BD-207 row (585); BD-206 (1450) | KA-FLU-08 (AM-R5:P-08). |
| P-09 | agree | §55.6 (585); BD-207 (1451) | KA-FLU-06. |
| P-10 | agree | §55.6 (585); BD-206 (1450) | KA-FLU-05 by the component method only (AM-R5:P-10). |
| P-11 | agree | §55.6 (585); §55.6 KA-BLOW-01 row (574), with 17.34 MMscf at Z_b = 0.998; BD-206 (1450) | KA-BLOW-03 needs GERG, so BD-206 is its producer. |
| P-12 | agree | §55.6 (587); BD-212 (1456) | KA-BLOW-04. |
| P-13 | agree | §55.4 (337); BD-168 (1381) | KA-CON-03 at M1. |
| P-14 | agree | §55.7 BD-222 (646); BD-222 (1471) | The count-aware LDS rule replaces "±10 points" (AM-R5:P-14). |
| P-15 | agree | §55.7 (648); BD-219 (1468) | KA-PIG-06. GATE-PIG-01 and KA-PIG-02 (M4) had no producer; BD-219 now carries them (P3c's note). |
| P-16 | agree | §55.7 (648); BD-219 (1468) | KA-HOOP-07. |
| P-17 | agree | §55.7 (648); BD-219 (1468) | KA-HOOP-08. |
| P-18 | agree | §55.7 BD-219 (643); BD-219 (1468) | The compatible set, with two combinations (AM-R5:P-18). |
| P-19 | agree | §55.7 BD-222 (646); BD-222 (1471) | GATE-STOR-01 and -02 at M4; GATE-STOR-03 is an M6 trigger outside acceptance. |
| P-20 | agree | BD-208 (1452) | The fit changes only `ReconstructedGeometry` (OPEN-NET-5). |
| P-21 | agree | §56.4 NBPL bullet (916) | Three-year retention is a minimum; older history is probed, never assumed gone. |
| P-22 | agree | §55.4 (336); BD-164 (1372) | KA-DATA-13. |
| P-23 | somewhat | §55.12 row (789); BD-248, M4 gym (1506) | Gym-only. A failing question class retires (OPEN-MEAS-5). |
| P-24 | agree | §55.7 (646); §55.12 row (790); BD-222 (1471); BD-255, S2 and R2 at M6 (1525) | Lower rungs in M4 acceptance; S3 and R3 frontier. |
| C-01 | agree | §55.5 BD-189 (451); BD-189 (1425); BD-218 (1467); BD-222 (1471) | Basis-linked rates restored (AM-R5:C-01). |
| C-02 | agree | §55.5 (451) | KA-TRF-03's reservation branches. |
| C-03 | agree | §55.4 BD-139/BD-140/BD-143 row (335); BD-139 (1332) | KA-CAP-03. |
| C-04 | agree | §55.4 (335); BD-140 (1333) | KA-CAP-04. |
| C-05 | somewhat | §55.5 (450); BD-185 (1421) | KA-CAP-05 at M2. OPEN-CAP-6 has no default (P3b). |
| C-06 | agree | §55.5 (450); BD-188 (1424) | KA-SCHED-05. |
| C-07 | agree | §55.4 (336); BD-161 (1369) | KA-LIQ-02. |
| C-08 | agree | §55.4 (336); BD-161 (1369) | KA-LIQ-05. |
| C-09 | agree | §55.7 BD-222 row (646); BD-222 (1471); BD-185 (1421) now defers KA-CAP-06; BD-256 gains BD-222 (1526) | KA-CAP-06 at M4 with the G&P module, where P3b §16 places it. This pass corrects an earlier M2 placement in BD-185. |
| C-10 | agree | §55.7 (648) | KA-FA-07 at M4 (BD-218). |
| C-11 | agree | §55.4 (337); §55.5 (451); BD-142 (1340) | KA-FA-08; KA-TRF-04. |
| C-12 | agree | §55.5 (450); BD-185 (1421); BD-218 (1467) | KA-CAP-07; value components. |
| C-13 | agree | §55.7 (648) | KA-CAPX-04; KILL-OSN-MULT. |
| C-14 | agree | §55.7 (648); BD-132 (1315): GATE-OSN-REGIME's denominator registered at M1 | KA-CAPX-07. The M1 collection stage had no producer (P3d's note). |
| C-15 | agree | §55.4 (336); §55.7 (648); BD-164 (1372); BD-216, dependencies BD-215, BD-141, BD-164, title now "from the `RightSpellPanel`" (1465) | Right spells feed the full ladder. |
| C-16 | agree | §55.5 (451); BD-189 (1425) | Owner filings are actions. |
| C-17 | agree | §55.7 (648) | KA-CAPX-05. |
| C-18 | agree | §55.4 (337); BD-133 (1316) | KA-DEC-02. |
| C-19 | agree | §55.7 (648) | KA-CAPX-06. |
| C-20 | agree | §55.3 BD-240 row (194) and the BD-090 paragraph (206); §55.4 BD-090 row (332); BD-090 (1230); BD-240, new (1267); BD-107 dependencies (−BD-090, +BD-238, -239, -240); BD-184 (+BD-090, +BD-241); §57.6 closures (1570); §57.8 (1622, 1657) | GATE-RB-05's closure (68 beads) holds no Ledger, shadow-executor, FA or gym bead. KA-FA moves to M1, as FINAL D-30 allows. |
| C-21 | agree | §55.4 BD-165 (338); §55.5 (451); §55.12 row (791); BD-165 (1378), whose watch now covers each `lpr_`'s non-CFR authority chain (P6's note); BD-258, M4 (1511) | GATE-TRF-06's M1, M2 and M4 stages. |
| C-22 | agree | BD-218 (1467); BD-163 (1371): `MarketDraw` declares its price mode | With X-04 (BD-249). |
| A-01 | agree | §55.4 (335); §55.4 BD-143 row (311); BD-143 (1341): a physical discrepancy opens a case and blocks only a required `ClosePolicy` component | KA-MEAS-06 `ClosePolicy`. The old "out-of-band residual refuses" wording contradicted A-01 and is gone from P7 and P8. |
| A-02 | agree | §55.6 (586); BD-209 (1453) | KA-HYD-07. |
| A-03 | agree | §55.6 (586); BD-209 (1453) | KA-SUB-17. |
| A-04 | agree | §55.3 BD-238 row (192); BD-022 (1091); BD-238, new (1265); BD-107 dependency | One cargo invocation per profile. Cargo's feature unification makes a workspace check meaningless [FACT, Cargo Book, read 2026-11-28]. |
| A-05 | agree | §55.4 BD-109 (310); BD-023 (1092), persistence ordering; BD-031 (1100), PO-TRENCH-9, pointing to §39.11 F2 and §44.6; BD-109 (1276) | The persistence-fault model is rehearsed at M0 and gated at M1. |
| A-06 (primary) | agree | BD-023 (1092): the verifier never mutates; three §39.11 F2 dispositions and three seeded fixtures; §55.4 BD-109 (310); BD-109 (1276) | "Verification truncates to the last verified record" could erase a possibly committed range. No binding clause, so no fragment (R5-amend-P8.md). |
| A-07 | agree | §55.3 BD-239 row (193); §55.4 BD-241 row (333); BD-239, M0 (1266); BD-241, M1 (1408) | GATE-RESTORE-01 at both stages. |
| A-08 | agree | §55.3 (192); BD-238 (1265); BD-114 (1281) | Feature closure; `asupersync-executor` off. |
| A-09 | agree | §55.3 paragraph (208); BD-243 (1268); BD-245 (1505) | The bundle before the first baseline is frozen. It is not an M0 acceptance row. |
| A-10 | agree | §55.3 BD-100 row (191); BD-097 (1252) | GATE-STORE-01 "K ∧ F"; a composite PASS names its child kinds. |
| A-11 | agree | BD-003 note (1062) | Budgets are no proof of completion (§42.4). |
| A-12 | agree | §55.4 BD-183 (334); BD-183 (1406) | KA-SUB-18 and the AccessEvent policy. |

## Registry requests

- **Bead ids BD-238 to BD-260** (S5's BD-001–999 range; next free BD-261):
  - BD-238 to BD-240 and BD-243 in M0 (WP-30);
  - BD-241 in M1 (WP-30);
  - BD-242 in M4 (WP-24);
  - BD-244 to BD-260, the program lane (WP-31).
- **Work package WP-31**, the program lane and post-M6 frontier lane (§55.12, §56.2). It carries no size budget
  until each program's decomposition round (OPEN-DLV-13).
- **OPEN-DLV-13** (new; §57.8 and P7 §54.3).
- **Heading convention for the tracker importer:** "#### M3 · Program lane …" to "#### M6 · Program lane …" and
  "#### Post-M6 frontier lane …". `dag_check.py` assigns the frontier heading to M6.

## Cross-Part notes

- **P5.** Every bead its notes ask for exists:
  - the persistence contract and fault harness: BD-023 and BD-031 (M0), and BD-109 (M1);
  - backup, ERB and restore: BD-239 (M0) and BD-241 (M1);
  - the BuildProfile inventory: BD-238;
  - scope variance: the BD-003 note;
  - KA-SUB-18: BD-183;
  - the AccessEvent policy and CELL-AUD: BD-183 (M1);
  - the X-01 first slice: BD-244 (M3).

  BD-109 and BD-031 cite §39.11 F2 and §44.6 and do not restate them. BD-143 cites §39.6's `ClosePolicy`.
- **P0.** The A-09 beads are BD-243 (bundle, offline resolution, the `historical report only` status, GATE-SPEC-02)
  and BD-245 (Appendix G.1's generated map, after X-01's first slice). BD-243 is not an M0 acceptance row unless the
  lead rules otherwise (§55.3).
- **P3d.** C-20: P3d §25.15 owns the "M0 optional, M1 required" milestone, and P8 applies it to BD-107 and BD-184.
  On M5, P3d reads FINAL D-12's M5 as reserved for D-33. P8's M5 program beads, BD-254 and BD-257, sit outside every
  GATE-DLV closure, so the readings agree.
- **P3a.** R2T and compressor response had no bead; BD-242 now produces them (M4, WP-24, inside BD-223).
  GATE-CMP-RESP-01 (BD-242) and GATE-GYM-RESPONSE-01 (BD-246) stay distinct (see P7's note).
- **P6.** BD-123 freezes the KA-DATA-11 roster in M1, while P6 says "M0 (freeze)" (see P7's note).
- **P1.** P1 §1.10's X-07 milestone should cite L0 at M4, L1 and L2 at M6 (BD-256) and L3 in the frontier lane.
- **P4.** BD-227's GATE-GYM-HUMAN-01 acceptance now points to §52.3 (E-13). BD-176 and BD-221 cite AM-R5:E-01 and
  AM-R5:E-15.
- **Alignment pass against the other integrators' notes (2026-11-28).** These were applied:
  - P2: BD-032 to NL-1…NL-23, `ClaimState` and `transforms.toml`.
  - P4: both KILL-GYM-HACK pointers, and BD-211 with the KILL-PHYS-NULL fallback as level claims only.
  - P3b: KA-CAP-06 moved from BD-185 (M2) to BD-222 (M4); BD-163's price mode.
  - P3c: KA-BLOW-01's 17.34 MMscf row; GATE-PIG-01 and KA-PIG-02 homed in BD-219.
  - P3d: GATE-OSN-REGIME's M1 denominator in BD-132; BD-256 now depends on BD-222.
  - P5: the §44.6 pointers.
  - P6: BD-164's split, BD-216's `RightSpellPanel` and BD-165's non-CFR watch.

  These were not applied, and each gives its reason:
  - P2 asked for separate beads for calibration transport, GATE-CORE-17, -18 and -19. They are merged into BD-040/BD-101
    (M0) and BD-193 (M2), since "P8 numbers and merges".
  - P3c asked for KA-BLOW-03 and -04 in BD-205. They stay in BD-206 (GERG) and BD-212 (GATE-LIQ), their producers'
    prerequisites.
  - P1 asked for an X-08 parent epic. The three pack beads stand alone. Each already has GATE-EOS-NIST, GATE-LIQ,
    KA-FLU-08 and BD-218 in its closure, and the repurposing comparison sits in BD-257.
  - P9 asked for three beads: for E and J generation, for the D.5 statuses and for the J lineage watch. These are
    BD-245, BD-133 and BD-165/BD-258.
- **Bead-number clashes.** No Part text cites a bead from BD-238 up. Only the proposals in the other dispositions
  files clash, and every one of them leaves the numbering to P8:
  - P3d proposed BD-238 for GATE-RB-05. GATE-RB-05 is BD-240, and BD-238 is the BuildProfile inventory.
  - P3a proposed BD-238 to BD-251 with other scopes. P8's numbers stand, and P3a's scopes live in BD-198, BD-206,
    BD-207, BD-209, BD-212, BD-213, BD-242, BD-248 and BD-143.
  - P4's dispositions cite BD-242 and BD-246 exactly as P8 assigns them.
  - Every other Part proposed only "from BD-238".

## Amendment fragments written

None. `planning/review/R5-amend-P8.md` records the grep evidence:
- **A-06:** no binding clause on log truncation; the four binding-file matches are unrelated.
- **C-20:** FINAL D-12's M0 list names no FA check, and FINAL D-30 makes the early adapter optional, superseding
  PLAN_SPINE §D D-30.
- **Programs:** no binding clause names a program lane or a frontier.

## Checks

- `python3 -I planning/review/R1-sync-sims/dag_check.py planning/draft/P8_delivery_milestones_beads.md`, saved as
  `planning/review/R5-sims/P7/dag_check_P8.out`:
  - 260 beads: M0 114, M1 78, M2 23, M3 14, M4 16, M5 5, M6 10 (2 frontier beads counted at M6); 58 tests.
  - Edges: 688 row edges, plus 57 rule-9 import edges, 745 in total.
  - Kahn consumes 260 of 260 both ways: 0 cycles; the only root is BD-001.
  - The longest chain is 44 beads, and BD-107's depth is 22.
  - Closures: BD-107 104, BD-184 181, BD-204 203, BD-215 218, BD-223 227, BD-226 229, BD-231 233. None contains a
    firewall bead, and BD-215 onwards contain only BD-145, BD-196 and BD-214 from WP-18.

  §57.6 matches this output.
- `python3 -I planning/review/R5-sims/P7/closure_checks.py planning/draft/P8_delivery_milestones_beads.md`: all
  round-5 closure checks pass.
- `python3 -I planning/review/R5-sims/P7/package_graph.py planning/draft/P8_delivery_milestones_beads.md`: 58
  slices and 165 edges, acyclic; nothing depends on WP-31.
- `python3 planning/tools/plan_lint.py planning/draft/P8_delivery_milestones_beads.md`: 0 errors (355 warnings,
  almost all XREF-NOT-IN-SET, plus the pre-existing deliberate `fpipe` mention in BD-003's notes).

## Lines before → after

`planning/draft/P8_delivery_milestones_beads.md`: 1538 → 1666.
