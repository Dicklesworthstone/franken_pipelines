# Round 2 dispositions: Part VII (P7_verification_gates_risks_opens.md)

Integrator: P7+P8 (owner of the gate register and the beads, L2-06). Line numbers are those of the file after this
pass. Every item applied here was applied to its P8 copy in the same pass (see `R2-dispositions-P8.md`).

| Item | Verdict | What changed (§, lines) | Reason |
|---|---|---|---|
| R2-cc1-01 | agree | §52.3 KA-SCHED-06 (l. 501): shared-right, protected-capability (both class cases), infeasible-floor and two-cut cases, each with its exact outcome. Copy changed: P8 BD-160 acceptance. | The round-1 programme had no protection floors; the fixture now tests them. P3b reports §17.3.2 already matches. |
| R2-cc1-02 | agree | §52.3 GATE-TRF-05 (l. 525): adds the expensed pre-§4 line, the PL15-1 tracker refusal, the oil-index line, the 342.4(a) refusal and §19.7.3 field 4's two capitalized cases. | The recovery-path fixture contradicted the plan's own retroactivity refusal. |
| R2-cc1-03 | agree | §52.3 new rows KA-TRF-01 and KA-TRF-02 (l. 526–527), M1 (BD-126), before KILL-TRF-ORDER. Copies changed: P8 BD-126, §55.4 row. | Billing and true-ups had no known-answer id; both reuse §19.3–§19.4's fixtures. Ids requested below. |
| R2-cc1-08 | agree | §52.3 GATE-HYD-T6 (l. 474): heat rate × HP × hours converted to p.508's HHV Dth basis, conversion recorded per station. | An LHV heat rate compared with HHV fuel biases the gate by the HHV/LHV ratio. |
| R2-cc2-15 | agree | §54.4: the OPEN-SAFE-4 row moves to the closed list (l. 1109–1110; P5 §42.3 l. 1106–1108 checked: M1, Girth's profile M2); §54.4 counts (l. 1120–1126): 115 rows, 78 section rows (72 open), 32 closed, 174 in all. Copy changed: P8 WP-26 ("OPEN-SAFE-4 closed"). | §42.3 already resolves it. |
| R2-cod1-01 | somewhat | §51.10 "Milestones are computed" (l. 278–309): explicit class per row; `pass` names the hard stops (GATE-RB-01, GATE-RB-04, KILL-HOOP-1, KILL-LIVE-CR, KILL-GYM-HACK, KILL-EXPLICIT-WORLD), which stay open until their own pass rule is met; `record` allows NOT-RUN only with a permitted reason; `kill` needs the shipment cited and allows a middle outcome only where the row defines it; "a ✖ alone grants no acceptance credit". §52.1 (l. 367–369) "✖ Kill responses". §52.3 KILL-GYM-MEANING (l. 612) M1 class `record`; GATE-COUP-03 (l. 700) exercises stop, withheld and fallback outcomes. Copies changed: P8 §55.1 Acceptance, §55.3 GATE-RB-01 kill bullet, §57.7 rule 6. | The fix is right: a hard stop must not close on its response. I kept the KILL- bullet and §55.1's list of `record` rows rather than an abstract "profile" vocabulary, and named the hard stops instead of a generic rule. |
| R2-cod1-02 | somewhat | §51.10 GateRecord (l. 269–274): gate id and stage, denominators, threshold-row and class digests, fixture and oracle manifests, `odr_` witness, supersession within gate and stage. New "Milestone receipts" bullet: one candidate commit, registry revision and evidence cut; no older PASS over a newer FAIL; earlier-commit records need replay or an equivalence check; observations keep their dates (D-26); the previous GATE-DLV record is an input, the new one an output. §51.11 `gate check` verb (l. 334–335). §52.3 GATE-DLV row (l. 697). Copy changed: P8 §55.1 ("A gate that passes earlier than listed counts from then on" replaced). | "At one commit" could not hold for dated observations and was bypassable by an old PASS. Kept the single-writer CELL-GATE and `gate register` wording that the proposal dropped. |
| R2-cod1-04 | agree | §52.3 KA-HOOP-03 (l. 545) M1 (BD-167); C-23 (l. 751) one record at M1 in BD-167, precision kept; GATE-COUP-01 (l. 698) static check from commit 1, full M0 record with BD-041 and BD-097. Copies changed: P8 BD-026 (CELL-DEC into the M0 set), BD-108, BD-110. | Each tag named a producer that did not exist at that point. C-23 was an assembly ruling, not a round-1 ruling, so correcting its milestone is open to me. |
| R2-cod1-05 | somewhat | §52.3 GATE-GATE-01 (l. 639): one producer per (milestone, gate, stage) in a `gates.toml` `producer` field inside the GATE-DLV closure; M0–M1 checked at import, epic milestones at decomposition; seeded `gate check` cases. Producers added to six milestone cells: KA-HOOP-06 (l. 548), KA-CON-02 (l. 558), KA-BLOW-02 (l. 561), GATE-BLOW-02 (l. 564), GATE-FILE-05 (l. 596), KA-SUB-09 (l. 631). §54.3 OPEN-DLV-12 (l. 1013). | Prose mentions are not producers. The proposal's claim that GATE-SCHED-03 is mislisted at M2 does not hold in P7 or P8 (P8 lists KA-SCHED-03, correctly M2), so that hunk is dropped; I used a compact rule instead of the proposed phase taxonomy. |
| R2-cod1-06 | somewhat | §52.3 GATE-TRF-01 (l. 516) milestone "M0 reported; M1, class `record`: a receipted qualification attempt; PASS required before any dependent assurance or packet"; KA-FILE-01 (l. 597) class `record` while its oracle has not passed, with a passing `screen-only` guard. Copies changed: P8 §55.4 new row (BD-118, BD-144), BD-118, BD-144, BD-183. | D-12 lets M1 ship `screen-only` CosShadow, so a PASS class deadlocks M1. Only the milestone and fallback cells changed; the FINAL pass-rule detail stays. The check also found that neither gate had an M1 producer. |
| R2-cod1-07 | somewhat | §52.3 GATE-GYM-STATREV-01 (l. 606) class `pass`, recorded by new BD-234, which needs no RegCo or confirmation run; RISK-61 (l. 859); OPEN-GYM-STAT-1 (l. 1014) needed-by "before any published rank or G, even inside the generator family". Copies changed: P8 §55.5 rows, BD-202–BD-204, new BD-234. | Process fix allowed by L2-04. I did not move calibration out of BD-202, because PLAN_SPINE §D binds "OPEN-GYM-STAT-1 closes (BD-202)". BD-202 instead closes on a calibration record, qualified or not, and BD-203 records a typed withheld result. No statistics rule changed. |
| R2-cod1-09 | somewhat | §52.3 GATE-MKT-01 (l. 489): AM-11 pointer; shortfall recorded; milestone "M2: class `kill` once 26 resolutions are counted, `record` below that; M3 records the status on a shortfall". Copies changed: P8 §55.5 BD-193 row, BD-193, BD-136, BD-204. | Pointing to AM-11 is allowed (L2-04). I kept BD-136's dated runway, which the proposal dropped. |
| R2-cod1-10 | somewhat | §52.3 GATE-WF-01 (l. 666): success, refused handoff and lost-acknowledgement resume on one run; handoff to the eligible principal; class `pass`. GATE-CEO-PLAY-01 (l. 623): class `record`, records episodes, failures, coverage and tokens. GATE-AGENDA-01 (l. 664), GATE-WF-01 and GATE-CEO-PLAY-01 homed in BD-201 at decomposition. Copy changed: P8 §55.5 row, BD-201 notes. | Real handoffs are what the cards promise. I did not add a "BD-201 child" pseudo-row id; children get ids at M2's decomposition. |
| R2-cod1-11 | agree | §52.3 GATE-CEO-E2E-01 (l. 618): continuous company state, a resumed checkpoint and an epoch-crossing obligation; class `pass`; no ✖ (count 42 → 41); fallback "M6 stays open". KILL-RLPIPE (l. 613) milestone: publication lane, outside M6 acceptance (D-12). Copies changed: P8 §55.9 rows, BD-227–BD-229, BD-231. | D-12 keeps leaderboards outside acceptance and makes the company gym the M6 deliverable, so the old ✖ (narrowing the M6 claim) contradicted FINAL. |
| R2-cod1-12 | somewhat | §51.10 `cond` (l. 278–309): denial, expiry or narrower approval keep the default; approval adds a scope that needs its own PASS; KA-MEAS-04 judged per leg. §52.1 Milestones bullet (l. 373–376). §54.5 rule 4 (l. 1155–1158). Copy changed: P8 §55.1 Owner decisions. | Authorization and evidence are separate questions. I kept FINAL's "No M0–M5 acceptance waits on an owner decision" and dropped the proposal's runner-eligibility wording (L2-02). |
| R2-cod1-14 | agree | §52.3 GATE-FA-01 (l. 571), KILL-FA-SCALE (l. 575), KILL-FA-FIT (l. 576): triggers from M2 (BD-196) outside every M0–M2 closure; measured failure and FA unavailable get separate fallbacks. Copies changed: P8 §55.5 firewall, §55.6 BD-214 row, BD-197, BD-214. | An unreachable FA is not a measured failure (D-30). |
| R2-cod1-15 | agree | §52.3 GATE-TRF-02 (l. 522): separate historical and calibration stages; a hindcast that neither passes nor fires promotes nothing. GATE-TRF-03 (l. 523): 60–70% band leaves the model unqualified with clause-by-clause capture; the retention ledger ships. Copies changed: P8 §55.4 BD-125 row and kill bullet, §55.5 BD-189 row and kill bullet. | Thresholds unchanged; only the undefined middle outcome is defined. |
| R2-cod1-16 | somewhat | §52.3 GATE-WORK-01 (l. 592): matched cases, one rubric, blind reviewer where practicable, full denominator, total human minutes, undefined ratio at zero releases, class `record`, BD-197 at decomposition. §54.1 ReaderTrial (l. 959–961). Copy changed: P8 §55.5 BD-197 row. | Agreed in substance; the ReaderTrial addition is compact, without the edit-class and typed-view vocabulary. |
| R2-cod1-17 | LEAD-STATS | None. | It changes §51.8's 1.25× width control and GATE-CORE-13's "100% of seeds" against AM-14/KILL-GYM-HACK, which are statistics rules (L2-04). I checked the Winkler counterexample (α = 0.1, y = 3: [−1, 1] scores 42, [−1.25, 1.25] scores 37.5, so the inflated interval wins) and it holds. Copies the statistics integrator must change: P7 §51.8 and §52.3 GATE-CORE-13; P8 §55.5 GATE-CORE-13 row and BD-193. |
| R2-cod1-18 | agree | §51.7 (l. 173–176): ≥ 2 of 3 frozen years, which may differ by null; a single-year pass can still meet the rule; two passes, or an unavailable comparator, leave the battery unpassed. GATE-SYS-01 (l. 692): the first roster candidate that passes advances, no reordering; M3 stages class `record`. Copies changed: P8 §55.6 null rule (label FACT → DESIGN, the unavailable-comparator clause). Checked unchanged: OPEN-024 (l. 1001), P8 l. 511–514. | The old text ("if any null passes") and "only the first candidate … and only if it passes" both misstated FINAL D-14. |
| R2-cod1-21 | agree | §51.6 (l. 126–136): FINAL D-11 is the acceptance text, stated once in P3b §19.8; Coupon adds pre-registration, records and reassessment. | One canonical statement in place of a copy that could drift. The E.11 and K.3 hunks are P9's. |

**Other changes found by the checks.**

- §52.6 (l. 771–778) was stale from round 1 (it said 265 records and K 182). Recounted by script in round 2: 269 records,
  303 ids (GATE 186, KA 99, KILL 18), ✖ 41, K 186 R 52 D 13 P 10 F 5 mixed 3, first milestone M0 53 M1 73 M2 41 M3 51
  M4 28 M5 3 M6 2 other 18.
- GATE-REG-01 (l. 693) and GATE-REG-02 (l. 694) now use the derived `reg_citations.toml` set (R2-cc2-03, a P8 item;
  P6 §47.9 checked).
- GATE-PROG-01 (l. 695) is recorded at the month-12 evidence cut, and the owner decision is a separate CELL-DEC record
  (R2-cod1-08, a P8 item).

**Lead rulings applied (not bundle items).**

- L2-01: §52.1 GATE-FSIM-LEAF sentence (l. 373–376); C-30 (l. 758); RISK-01 (l. 799); OPEN-001 OPEN-FSIM-LICENSE
  (l. 979), which keeps "(b) before BD-001".
- L2-02: RISK-01 mitigation and the OPEN-001 default column. Both now use the roster wording: operator, model family
  and owner decision id; no eligibility rule; the contingency. No vendor classification was added; the licence's own
  defined term stays as quoted [FACT].

**Registry requests**

- Gate ids KA-TRF-01 (billing, M1, BD-126) and KA-TRF-02 (tracker true-up, M1, BD-126). P3b requests the same ids
  with the same meaning; one registration.
- Bead BD-234 (GATE-GYM-STATREV-01 review, M2 table, WP-21, depends on BD-097). The next free bead becomes BD-235.
- `registries/gates.toml` schema: an explicit acceptance class per row and stage, and a `producer` field naming the
  bead that writes each (milestone, gate, stage) record (GATE-GATE-01).
- `GateRecord` (`gtr_`) fields: gate id and stage; denominators; threshold-row and acceptance-class digests; fixture
  and oracle manifests; authorization witness (`odr_`); registry revision and evidence cut on GATE-DLV records.
- No new OPEN, code or verb. OPEN-SAFE-4 is tombstoned (closed by §42.3).

**Cross-Part notes**

- **P3b:**
  - §19.9's GATE-TRF-02 and -03 text should carry the middle outcomes: a hindcast that neither passes nor fires
    promotes nothing, and at 60–70% the model is unqualified with clause-by-clause capture.
  - §19.8 is now the single full statement of D-11 that §51.6 points to.
  - P3b's `OB-UNGS-BRA` needs a bead home (BD-222 suggested). That is for the sync pass, since M4 is not decomposed.
- **P3a:** the KA-NET-02 alias (§11) now sits at M1 in BD-167 (C-23). §13.7's HHV conversion matches GATE-HYD-T6.
- **P3c:**
  - §22 milestone tables: KA-HOOP-03 moves to M1 (BD-167).
  - KA-HOOP-06 (BD-167), KA-CON-02 (BD-168), KA-BLOW-02 and GATE-BLOW-02 (BD-166) have producers.
  - OPEN-SAFE-4 is closed here as P3c l. 534 already says.
- **P3d:** GATE-WORK-01 and KA-FILE-01 are class `record` (§28.10 should match). The L2-03 milestones match P8
  WP-27 and WP-29.
- **P4:**
  - §33.6/§34: the review (BD-234, class `pass`) is split from calibration (BD-202, class `record`).
  - §37: GATE-CEO-E2E-01 is class `pass` with no ✖; GATE-CEO-PLAY-01 is class `record`; KILL-RLPIPE sits outside
    M6 acceptance.
- **P5:**
  - §39.8 and §45.7 should point to §51.10's GateRecord fields.
  - §41.7 lift rows become "not lifted" (L2-01).
- **P1 §5.3:** GATE-WF-01 now runs each card from its trigger through real handoffs. Cards need a trigger and an
  eligible principal per `prepare` or `record` step.
- **P9:** cod1-05's H.5 hunk and cod1-21's E.11 and K.3 hunks are P9's. Appendix H is not rewritten (L2-05).
- **Statistics integrator:** R2-cod1-17 (LEAD-STATS) with the copies listed above. The cod3-stats items are not in
  this bundle.

**Lines before → after**

1,160 → 1,183 (+23, +2.0%; limit +8% = 1,252). Lint: `python3 planning/tools/plan_lint.py
planning/draft/P7_verification_gates_risks_opens.md` → 0 errors, 577 warnings (576 XREF-NOT-IN-SET, which
single-file linting expects, plus 1 NUM-UNLABELLED summary; the pre-pass file gave 0 errors and 569).
