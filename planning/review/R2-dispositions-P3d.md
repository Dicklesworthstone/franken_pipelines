# Round 2 dispositions: P3d (§25–§28, Ledger, Manifold, Openseason/Dealroom, Stamp)

Integrator: Claude subagent (P3c + P3d). Bundle: `planning/review/R2_bundle_P3d.md` (9 items, all from R2-cc2).
Binding sources applied: §0.8 order (R1_STATS, FINAL, ADRs, PLAN_SPINE §D), R2_LEAD_DECISIONS L2-03, L2-04, L2-06,
R1 rulings. Every rule changed here was grepped across P3d and P3c before editing (R2 addition 3); copies changed are
listed per row.

**New FACT.** The two new §28.2 rows were checked against the primary source: the eCFR versioner, T49@2026-11-12
(current to 2026-11-25), fetched 2026-11-28. Quotes relied on:
- 191.5(a): "no later than one hour after confirmed discovery".
- 191.5(c): "Within 48 hours after the confirmed discovery of an incident, to the extent practicable … revise or
  confirm".
- 191.15(a)(1): "as soon as practicable but not more than 30 days after detection of an incident".
- 191.15(d): a supplemental report "as soon as practicable".
- 195.52(a) and (d): one hour, and 48 hours to the extent practicable.
- 195.54(a): "not later than 30 days after discovery of the accident".
- 195.54(b): a supplemental report "within 30 days".

| Item | Verdict | What changed (§, lines) | Reason |
|---|---|---|---|
| R2-cc2-01 | somewhat (L2-03) | §26.13 milestones (l. 957–959): `igp_` (after GATE-HOOP-GEN-01/-02, for WF-03) and `abn_` (for WF-09) move to M4. §27.13 table (l. 1306): GATE-CAPX-01 goes from M4–M5 to M4. §27.13 milestones (l. 1311–1314): `abn_`, its ARO layers and REFCLASS-GP-01 (scoped, D-42; §27.6) move to M4, and the text states that nothing in §27 is at M5. §28.10 (l. 1563–1564): Subpart W drafts and EIA renderers move to M6. | L2-03 accepts the move. FINAL D-12 M5 is only D-33's map plus a partner lane that does not start. WF-03, WF-07 and WF-09 (P1 §5.3) are M4. Grep of P3d for other copies: §25.1 doctrine 6, §25.15 and §25.16 put only the partner book at M5, which matches FINAL. §27.6 already says REFCLASS-GP-01 is "M4, scoped (D-42)". §27.12 ("Capital actions enter gym v2 at M4") and §28.2 (NGA rows for WF-09 "from M4") agree. `aqc_` was already M4. **Left out:** "(re-run at M6)" on GATE-CAPX-01. No M6 decision depends on a re-run, so it is ceremony. The §42.3 `fpline-dealroom` hunk is P5's. |
| R2-cc2-02 | somewhat | §27.8 candidate row (l. 1167): "fund or defer elective lines; floor lines are fixed by action ID (below)". §27.8 optimization (l. 1173–1180): every `AssessmentPlan.floor_actions[]` ID is a constraint at its scope and original deadline. An infeasible floor returns `infeasible{floor}` with the dated shortfall and the financing candidates, keeps every action and emits the D-03 discrepancy (§22.10). A candidate that drops or defers a floor action is refused with FPLINE-REF-402. §27.8 fallback (l. 1184–1185): the fallback never relaxes or prices a floor constraint (FPLINE-REF-280). §27.13 KA-CAPX-03 (l. 1304): adds the infeasible-floor case and its pass clause. | D-03 forbids dropping, deferring, downranking or reclassifying a floor action. The capital program is where a cash-tight solver would defer one. **Changed:** the reviewer cited FPLINE-REF-284 ("as an `igp_` alternative below the floor is"). REGISTRIES gives 284 the meaning "An `igp_` alternative below the regulatory floor" (§26). 402 FloorRemoval ("would declassify, defer or remove a floor condition") is the code §19.7.3 already uses for an alternative that gains by deferring floor work, so I used 402. I added 280 PricedHardConstraint for Lagrangian pricing, matching G-DEC-1. No new code. P3c §22.10's KILL-HOOP-1 trigger is applied in P3c. |
| R2-cc2-04 | agree | §28.2 register (l. 1362–1364): the SRC row gains `OB-SRC-5WD` and `OB-SRC-MAOP-5CD`. Two new rows: "PHMSA telephonic notice and 48-hour follow-up" (191.5; 195.52; `OB-NRC-1H`, `OB-NRC-48H`), and "PHMSA incident report (gas, F 7100.2) or accident report (liquids, F 7000-1), with supplements" (191.15; 195.50, 195.54; `OB-INCIDENT-RPT`, `OB-INCIDENT-SUPP`). | §23.9 routed clocks to "the §28 calendar", but §28.2 had no incident or accident rows. I checked each row's text against the eCFR (above) and wrote out the paragraph-level clocks (191.15(a), (d); 195.54(a), (b)) where the reviewer had written "supplements as §23.9 states". The §23.9 and §23.11 sides are in P3c, and the §20.2 side is P3b's. |
| R2-cc2-05 | agree | §25.1 (l. 16–18): recipes stop "at the first `prepare` or `record` step and return it as a typed `next_action` (§44.3)". | This is the round-1 lead run-semantics ruling, owned by §44.3 (P5 l. 1409–1411), and sync row 56 missed P3d. I cited §44.3 only, not "lead ruling, H.3": Appendix H is history (L2-05), and §44.3 owns the rule. Grep found no other stop rule in P3d; Q-FILE-03 already "stops at `stamp draft prepare`". |
| R2-cc2-06 | agree | §25.12 Scored (l. 576–580): D-24's three reset fixtures as amended by R1 AM-09 (during (T, U], after U, and one that triggers a policy action), with a pointer to §33.4 and AM-09's sentence that gross-minus-reset is an accounting view of the same events, never a reset-suppressed replay. | AM-09 replaced FINAL D-24's two-fixture sentence. L2-04 allows bringing a stale restatement into line with the AM-nn. The wording follows P4 §33.4's row, which owns the rule, and changes no number. Grep found no other reset-fixture statement in P3d or P3c. |
| R2-cc2-16 | agree | §28.2 (l. 1373–1375): the [FACT V-S] Subpart W status paragraph is replaced by a pointer to §24.2's regime rows and J.7. The renderer is gated by reporting year and reads those rows, OB-REGWATCH (GATE-BLOW-02) carries the proposal, and D-34 is kept. Copy: the EPA row's Due cell "below" (l. 1366) becomes "per reporting year (§24.2)". | §24.2 (P3c, FR-cited, [FACT, EPA]) and J.7 carry the same facts with stronger sourcing. The §28.2 copy would go stale without detection when OB-REGWATCH re-versions §24.2. This removes a duplicate and adds no FACT. |
| R2-cc2-18 | agree | §25.10 (l. 546): two "(§7.6." made "(§7.6)." **Same class, found by a paren-balance scan of P3d:** §25.5.1 (l. 270–271) "(§44.4, family …" closed as "(§44.4; family …, with the book in the scope):"; §25.6 slot table (l. 385) "§44.4" closed with ")"; §27.12 (l. 1278) and §28.9 (l. 1528) "Verbs (§44.3:" made "Verbs (§44.3):". **"lead decision n" → ADR-LEAD-0n (§0.8):** l. 7 and 550 (03), l. 562 and 658 (01), l. 825 (06). | The assembly defect is mechanical. R2-cc1-09 lists these P3d lines (plan l. 8142, 8680, 8684, 8696, 8789, 8956, 9402, 9651) as outside cc1's range. §0.8: "The plan cites them by id, never as 'lead decision n'". The mapping is checked against §0.8's ADR-LEAD list: 01 = ten flags with `tariff_effectiveness_claim`, 03 = `books`, 06 = one `packet prepare --kind` verb. The §47.11 and §47.12 hunks are P6's, and the two §16–§17 hunks are P3b's. |
| R2-cc2-19 | somewhat | §26.3 `igp_` row (l. 713): floor actions are bound "by `AssessmentPlan.floor_actions[]` ID (§22.9)". `rcl_` per spend line carries "all five of §19.7.3's fields (accounting class, recovery path, recovery date, lag PV, prudence interval)". | The dropped date field is the one that ties integrity spend to the rate calendar. **Changed:** I named field 3 "recovery date" and pointed to §19.7.3, rather than restating "expected reset date from `rhz_`". R2-cc1-05 (P3b) proposes taking field 3 from the owner's own §4 filing (`red_`) instead of RegHazard, so a restated source would drift (R2 addition 3). The neutral name holds under either outcome. |

Counts: agree 5 (04, 05, 06, 16, 18); somewhat 3 (01, 02, 19); disagree 0; LEAD 0; LEAD-STATS 0.

## Registry requests

- **None new from P3d.**
  - The OB ids in the §28.2 rows (`OB-NRC-48H`, `OB-INCIDENT-RPT`, `OB-INCIDENT-SUPP`, `OB-SRC-5WD`,
    `OB-SRC-MAOP-5CD`) are requested once, in `R2-dispositions-P3c.md`, by their owner §23.9.
  - `infeasible{floor}` is a result state of `openseason program run`, not a registry id.
- **REGISTRIES usage note.** The FPLINE-REF-402 row (FloorRemoval, §22) now has users in §19.7.3 and §27.8.
  FPLINE-REF-280 (PricedHardConstraint, §26) now has a user in §27.8. Meanings are unchanged.

## Cross-Part notes

- **P5 §42.3 (L2-03):**
  - `fpline-dealroom` first milestone M6 → M4 (`aqc_`, `dgp_`, the diligence twin; GATE-CAPX-02), with
    multi-system campaigns at M6.
  - Recompute the crate map's first-ship counts if they change. "M5 is empty" stays true.
- **P7 (sync pass; L2-06, not edited here):**
  - §52.3 GATE-CAPX-01 milestone M4–M5 → M4.
  - §52.3 KA-CAPX-03 row: add "a floor action that the liquidity floor makes infeasible" to the fixture and "the
    infeasible case returns `infeasible{floor}` with every floor action ID kept" to the pass clause.
  - §52.3 GATE-TRF-05 and KILL-HOOP-1 need no change from this Part.
- **P8 (L2-06):**
  - WP rows: `igp_`, `abn_`, REFCLASS-GP-01 and `aqc_` at M4, and Subpart W drafts and EIA renderers at M6. M4 is not
    broken into beads yet, so there are no new beads (L2-03).
- **P3b:**
  - R2-cc1-05's field-3 change to §19.7.3 is compatible with §26.3's new neutral "recovery date" pointer.
  - R2-cc2-18's §16.5 and §17.4 hunks are P3b's.
  - R2-cc2-04's §20.2 hunk is P3b's.
- **P6:** R2-cc2-18's §47.11 and §47.12 hunks.
- **P9:**
  - §28.2 now points to J.7 for Subpart W status. J.7 l. 1632 carries the citations, so no change is needed.
  - R2-cc2-14 (H.2 "penalty amounts") is P9's under L2-05.
- **P1 §5.3:** WF-03, WF-07 and WF-09 at M4 now match §26.13 and §27.13. No change.

## Lines before → after

1,556 → 1,568 (+12, +0.8%; limit +8% = 1,680). Lint: `python3 planning/tools/plan_lint.py
planning/draft/P3d_ledger_decisions_capital_filings.md` → 0 errors, 98 warnings (97 XREF-NOT-IN-SET, which
single-file linting expects, plus 1 NUM-UNLABELLED summary).
