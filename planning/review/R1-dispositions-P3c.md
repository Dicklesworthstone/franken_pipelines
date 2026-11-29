# R1 dispositions: P3c (integrity, risk, control room, emissions: §20–§24)

Part file: `planning/draft/P3c_integrity_risk_controlroom_emissions.md`. Line numbers below are in the integrated
file. Regulatory text was checked against the eCFR versioner XML, T49 edition 2026-11-12 (sections 191.3, .5, .15,
.23, .25; 192.712, 192.933; 195.50, .52, .54, .55, .56). The PHMSA 2026 threshold was checked against the April 2026
PHMSA PDF through a Wayback capture, because phmsa.dot.gov returns 403. The cod3-07 control case was checked by a
10⁶-draw pure-Python simulation in the integrator's scratchpad (true 0.5004, plug-in 0.4399, increments 0.4998).

| Item | Verdict | What changed (§, lines) | Reason |
|---|---|---|---|
| R1-cc2-09 | agree (lead) | Nothing in P3c | The only P3c match is a generic table separator. The hunks belong to other Parts |
| R1-cc2-15 | agree (lead) | Nothing in P3c | The match is P1 §1.9's flag list, which also appears in INV-SAFE-01 (§20, l.345). Per the lead, §6.5 is canonical. INV-SAFE-01 already says "these ten" and stays as written |
| R1-cod1-01 | somewhat (lead) | Nothing in P3c | Lead: keep the lift rows and the hash and det plans. Only the closure inspection applies, and that is P5's and P7's. KA-HOOP-05 (Paris lift) is unchanged |
| R1-cod2-07 | agree | Nothing in P3c | The only P3c match is a table separator. The OBA closure argument (95 measured, 100 scheduled, −5 Dth leg) is sound under D-08. P3a and P3b own it |
| R1-cod3-01 | agree | §22.2 l.592–600; §22.9 plan object l.859–865; §22.10 floor l.869–873, 876–877; KILL-HOOP-1 l.917–923 and row l.1064 | Verified: 192.933(d)(1)(iii) is strict ("greater than 80 percent of nominal wall"), so the 0.80 row is not immediate on depth alone. A missing procedure choice is a missing D-03 input, so the class is `indeterminate` and every known action is kept. Before this change the Part defaulted to the more severe branch. The floor is now an action set with stable IDs. Class and date are projections. KILL-HOOP-1 compares action IDs and must fail headline-preserving mutations. Kept INV-SAFE-03's side-by-side check-calcs and the existing tolerance rule |
| R1-cod3-02 | somewhat | §23.9 l.1318–1359; verb row l.1425; KA-TAIL-01 l.1458; OPEN-SAFE-12 l.1474–1476 | Applied: per-action clocks; the liquids written report (195.50) and phone notice (195.52(a)) as separate predicates; the four-condition maintenance exception; the LNG/UNGSF actual-emergency clause; ≥ versus > interval rules; the PHMSA amounts ($149,700 to 2026-06-30, $153,600 from 2026-07-01 to 2027-06-30); 48-hour follow-ups "to the extent practicable"; supplements; OPEN-SAFE-12 narrowed. The 6-gallon example was checked: written report, no phone notice. **Left out:** the reviewer's compression of the criteria lists. The verbatim-checked lists stay as FACT text, and Reportable/NotReportable aggregation, OB-NRC-1H, the MOR C035 trigger sentence and the 17.6 MMscf note are kept |
| R1-cod3-07 | somewhat | §22.13 l.1002–1011, 1013–1019; GATE-HOOP-HAZ-01 l.1066 | The bias is real: the fixed-threshold two-epoch case gives 0.5 true versus 0.44 plug-in, and conditional increments recover 0.5, checked by simulation. Var(H) ≤ Var(N) no longer holds under feedback and is withdrawn; the B2 sample estimate is relabelled [HYP]. The change stays within D-25 FINAL ("integrate … conditional on the relevant sealed state"; "preserve observed-event consequences"). **Left out:** the reviewer drops the pass criterion on adaptive tests. Means within 2 SE stays on adaptive tests, variance ratio ≤ 0.2 stays on the pinned benchmark and T_f = min(repair, horizon) stays, which keeps P7 C-14 intact |
| R1-cod3-09 | somewhat | §22.9 l.802–805, 810–816; §22.10 l.890–893, 902–905, gate bullet l.913–914; GATE-REG-02 l.1068 | Verified: 192.933(b) defines discovery by adequate information, and the 180-day limit is an information deadline. Applied: no deemed discovery in the gym; a missed information deadline is a requirement verdict and the class is held `indeterminate`; the rule version is chosen per action and trigger with effective, compliance and transition dates; future rules are shown as upcoming; receipts are append-only; fixtures cover staged effective dates. **Left out:** replacing `stale` with "flagged for review" (kept as a gloss on `stale`, the state REF-206 reads), and dropping "pending rule never changes the floor" and "none edited" |
| R1-cod3-13 | agree | §23.8 l.1294–1300; verb row l.1424; §23.12 l.1439–1441 | Interval reservation, concurrent supervisor span, and recheck on change or resumption. REF-413 now names the blocked task and interval and lists substitutions |
| R1-cod3-15 | somewhat | §23.6 l.1258–1259; §24.3 l.1536–1540; §24.5 l.1572–1574; §24.6 l.1586–1592; GATE-BLOW-01 l.1636 | Applied: the release comes from one inventory ledger with the achieved isolation event, not the OB-RMV30 deadline; post-isolation release is counted; dispositions are vented, flared, recovered or retained, one per mass slice; an unknown final inventory is an open balance; a component survey supports only its own components and interval. **Left out:** dropping the `kind` enum, `t_start`, `t_end`, `p_begin`, `p_end` and `method` from `ReleaseEvent`, because KA-BLOW-01 and §24.3 use them. The ledger identity is stated explicitly |
| R1-cod3-22 | agree | §21.2 l.80–84; §21.4 l.177–182; §21.5 l.207–210; verb row l.397 | Four observation states. POD needs a sampling frame, and dig labels alone do not supply one. Match ambiguity widens or withholds growth. The `girth unity run` refusal text is aligned to match |
| R1-cod3-23 | agree | §23.9 heading l.1318; SRC FACT l.1360–1369; workflow l.1371–1375; KA-TAIL-01 l.1458 | Verified 191.23(a) (11 conditions) and (b); 191.25(a) (5 working days after determination, ≤10 after discovery, for (a)(1)–(9)); 191.25(b) (an (a)(10) exceedance within 5 calendar days); 195.55(a) (6) and (b); 195.56(a). New finding: 191.25 states no clock for 191.23(a)(11), so that row holds `Indeterminate`. The F-form calendar row (§28.5) is P3d's |
| R1-cod3-30 | agree | §23.4 l.1178–1181; GATE-HOOP-TARP-01 l.1453 | Acknowledgement is not resolution, and escalation follows D-03's state machine. A late clear cannot erase an expiry. One escalation per overdue occurrence |
| Integrator (not in bundle) | correction | §21.7 l.277–279 | 192.933(d)(1)(iv) lists DC, LF-ERW and EFW seams and joint factor < 1.0. HF-ERW appears only in the one-year row (d)(2)(vi). The Part had put "HF" in (d)(1)(iv) |

**Registry requests:**
- No new refusal codes, verbs, gates or OPEN ids.
- §44.3 verb registry: `fpline tailboard reportability check` now takes "event or condition" and returns per-action
  clocks. The registry row's description needs the same wording.
- OB ids, optional: the gas and liquid 48-hour follow-up, written-report, supplement and safety-related-condition
  clocks are described without ids. If the lead wants them in the obligation set, allocate them, for example
  OB-NRC-48H, OB-INCIDENT-RPT, OB-SRC-5WD. No id was minted here.

**Cross-Part notes.**
- **P7 §52.3.** These rows should mirror P3c's new pass text: GATE-HOOP-HAZ-01, GATE-REG-02 (staged effective dates;
  `stale` kept), GATE-HOOP-TARP-01, KA-TAIL-01 (P7 still says "40 hand cases … Exact"), GATE-BLOW-01 and
  KILL-HOOP-1 (action-ID and mutation checks). P7's OPEN register should show OPEN-SAFE-12 as narrowed.
- **P4 §33.9 and R1-agy1-stats-10.** agy1-stats-10 (RE-OPEN D-25, lead track) finds the same feedback bias.
  §22.13 now uses conditional increments inside D-25 FINAL. The lead should reconcile §33.9 and Appendix E.12 when
  deciding agy1-stats-10. P7 C-14 stays valid, since ≤ 0.2 is kept on the pinned benchmark.
- **P3d.** cod3-23's §28.5 calendar row and §28.2 duty are P3d's. P3d's §28 calendar should receive the
  safety-related condition clocks. cod3-09 names §23.3 and §28.2, but all its hunks are in §22, so neither section
  was changed.
- **P3a §13.** The event-window receipt now carries the achieved isolation event and its evidence (cod3-15). §13's
  event window should emit it.
- **P3a and P3b** own cod2-07. **P5 and P7** own cod1-01's closure inspection. cc2-09's residue is in P7 and P8.

**Lines before → after.** 1552 → 1648 (+96, +6.2%; cap +124). Nothing deferred for size. Lint: 0 errors and 64
warnings (63 before; the one added is another XREF-NOT-IN-SET to §28, which is in P3d).
