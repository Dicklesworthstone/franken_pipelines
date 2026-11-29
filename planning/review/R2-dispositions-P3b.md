# Round 2 dispositions: P3b (§15–§20, Hub, Firm, Gasday, Batch, Tariff/Ratebase, Cushion/Cryo)

Integrator: Claude subagent (P3a + P3b). Bundle: `planning/review/R2_bundle_P3b.md` (12 items: R2-cc1-01, -02,
-03, -05, -06, -09 and -10; R2-cc2-04, -08, -09 and -18; R2-cod1-21).

Binding sources applied: the §0.8 order (R1_STATS, FINAL, ADRs, PLAN_SPINE §D), R2_LEAD_DECISIONS L2-04 and L2-06,
and the round-1 rulings. Before each change I grepped P3b for every other statement of the same rule (round-2
addition 3). Each copy I changed is listed in its row.

Primary sources re-read on 2026-11-28:
- **eCFR versioner, Title 18, edition 2026-11-24:**
  - 284.10(c)(5)(iii);
  - 154.303(a) and (c);
  - 342.3(d);
  - 342.4(a), (b) and (c), verbatim.
- **eCFR, Title 49, edition 2026-11-12:** 192.12(d)(2), "No later than March 13, 2027, an operator must complete
  baseline risk assessments on all its wells".
- **Federal Register:**
  - PL15-1, 80 FR 22366 (22 April 2015): p. 22371 (eligible costs "must generally be limited to one-time capital
    costs"), p. 22372 (¶34, O&M "at risk between rate cases"; n. 40, "certain limited non-capital maintenance
    costs") and p. 22377 (¶65, a capital-or-non-capital determination "must be consistent with the Commission's
    accounting regulations and precedent", which supports field 1);
  - AD22-7: 87 FR 10355, issued 2022-02-17 and published 2022-02-24; terminated at 89 FR 99249, 2024-12-10.

No AGA or API FACT was added.

| Item | Verdict | What changed (§, lines) | Reason |
|---|---|---|---|
| R2-cc1-01 | somewhat | **§17.3.2 programme (l. 688; new l. 691–705).** The constraint is now L_n(ℓ) ≤ q_n ≤ q_c,n. A new "Protection floors [DESIGN]" paragraph sets the floors: new nominations 0; firm survivors q_s,n at every stage; IT survivors q_s,n in a "no" cycle and EPSQ_n at firm stages in a "yes" cycle, with a second solve that minimises the IT reduction and the cited bump rule dividing it; AOT by the overrun rule, else as IT; a renominated survivor at min(q_s,n, q_c,n). Floors that are jointly infeasible against cap_k trigger curtailment.<br>**Copies changed in §17.3.2:**<br>(a) The within-class rule (l. 715–720) now divides only the quantity above the floors: q_n = L_n + α·(q_c,n − L_n). The old q_n = α·q_c,n contradicted the floors.<br>(b) The bump sentence (l. 722–723): firm is never reduced by a new nomination "of any class", and only curtailment reduces it.<br>(c) Curtailment (l. 725–731): it is now triggered by infeasible firm floors, and the cited curtailment rule sets the reduced floors.<br>(d) cap_k (l. 733–741): protected schedules enter only as members of N and are never also reserved in cap_k.<br>**Copies changed elsewhere:**<br>(e) INV-SCHED-02 (l. 847) is now enforced as the §17.3.2 floors.<br>(f) KA-SCHED-06 (l. 944) uses the reviewer's text: same-class and lower-class cases, and infeasible floors open a curtailment record.<br>**Checked, unchanged:** the automaton (l. 670, `Scheduled(q′ ≥ EPSQ)`), INV-SCHED-03, FPLINE-REF-741/742 and KA-SCHED-03. | The defect is real. The plan's own case gives 69.31 and 30.69 against "never reduced by a new nomination of the same … class". I did not adopt the reviewer's firm exception ("except at the stage of a higher class that the cited tariff lets reduce it … floor EPSQ_n"). It contradicts INV-SCHED-03 ("Elective bumps only of IT") and FPLINE-REF-741 ("a bump of firm"), so it would have been a fix-induced defect. A firm floor therefore holds at every stage, and only curtailment lowers it. I also dropped "n/a" from the IT rule, because Timely has no survivors. |
| R2-cc1-02 | somewhat | **§19.7.3 RecoveryLink field 2 (l. 1534–1539 → 1561–1578).** Each path now cites its legal source:<br>- **Gas base rates:** capitalized spend enters through the first §4 rate whose test period (154.303) admits it; expensed spend enters only as the test-period level. What falls before the effective date is unrecovered (284.10(c)(5)(iii); FPLINE-REF-705) unless an `rga_` defers it (§25.4.3).<br>- **PL15-1 tracker:** eligible costs are generally one-time capital, and O&M stays at risk unless the tracker names it [FACT, V-P, 80 FR 22371–22372, n. 40].<br>- **Oil:** the index ceiling (342.3), which moves "without regard to" the carrier's own costs; 342.4(a) only with the divergence showing (quoted); 342.4(c) settlement.<br>- **Market-based:** 342.4(b) for oil, only once lack of significant market power is established and under the ceiling until then; an `mba_` for gas storage (§20.2). A negotiated or committed rate counts as far as its terms allow.<br>- **At risk:** the default.<br>- **Canada:** the path comes from `JurisdictionalBasis` (§11.8).<br>The GATE-TRF-05 sentence (l. 1555 → 1602–1604) now names a fixture line per path and the two field-4 cases.<br>Grep, consistent and unchanged: §19.3's 284.10(c)(5)(iii) bullet, REF-705, §19.6 "Alternatives to indexing", and §20.2's D-39 item 7 link. | The defect is real and was verified against the eCFR and FR text above. I made five corrections to the reviewer's text. (1) "(342.4(b))" was attached to settlement, negotiated and committed rates. 342.4(b) covers market-based rates only, and oil settlement is 342.4(c). (2) For capitalized spend, the capital is not lost. What goes unrecovered is the depreciation and return before the reset. (3) "Recovers nothing carrier-specific" was reworded to 342.3(d)'s own words. (4) I added the gas-storage market-based path that §20.2 already has. (5) Tracker eligibility does not depend on shipper support in this field, so I left that out; PL15-1's five standards are in the J.5 row (P9). |
| R2-cc1-03 | somewhat | **New records and verbs:**<br>- §19.2 gains `Bill` (`bil_`) and `TrackerTrueUp` (`tup_`) rows (l. 1279–1280).<br>- The §19.3 Billing opening names `bil_` (l. 1313).<br>- §19.4 says each period's roll-forward is a `tup_` prepared by `tariff true-up prepare` (l. 1360–1362).<br>- §19.9 gains KA-TRF-01 and KA-TRF-02 (l. 2018–2023).<br>- §19.10 gains `fpline tariff bill prepare` (prepare → bill; gym commit, Shadow replay, Live prepared and unminted; key `fpline1:sim.<scenario>.<seal8>:bill:SYS-A:<sa_>:PM2027-01:g0`) and `fpline tariff true-up prepare` (prepare → trueup; FPLINE-REF-710 if a period closes without one) (l. 2037–2038).<br>- The §19.11 M1 row names KA-TRF-01 and -02 (l. 2056).<br>**Copies changed:** the §19.3 revenue-identity fixtures now point to KA-TRF-01 (l. 1327), and the §19.4 roll-forward fixtures point to KA-TRF-02 (l. 1352). | The gap is real. Grep found no record, verb or id, and P2 l. 889 and 914 already describe a bill and a billing act. I renamed the reviewer's `tariff tracker true-up prepare` to `tariff true-up prepare`: the grammar allows one sub-noun, and hyphenated subs such as `ratebase known-answer run` exist. I added an idempotency key under the §3.1 grammar (tcoord `PM`). P7 §52.3 already carries the KA-TRF rows (P7 l. 526–527). BD-126 is P8's (see Cross-Part notes). |
| R2-cc1-05 | agree | **§19.7.3 RecoveryLink:**<br>- **Field 1 (l. 1559–1560):** the class is set by §25.4's capitalize-versus-expense rules and never chosen for its RecoveryLink value. Alternatives that differ only in class are one alternative.<br>- **Field 3 (l. 1579–1581):** the recovery date is the effective date of the owner's own §4 filing (`red_`), no earlier than the `rhz_` moratorium. A §5 reduction is never a recovery date.<br>- **Field 4 (l. 1582–1591):** capitalized spend is reported as lag minus return spread, and the spread is its own COS-embedded `cat_`; the total is unchanged. A worked case follows [FACT, arithmetic in this draft; inputs HYP], with the AM-03 *Why*. | I reran the arithmetic with Python 3 (numpy-free): 100 of plant, 20-year straight line, 10% allowed, 7% rate, annual and untaxed. Recovery at once gives −20.16 (lag 0.00, spread 20.16). Recovery from year 3 gives +6.53 (lag 25.62, spread 19.09). **Not LEAD-STATS:** D-24's provisional rate and three-rate sign check are kept verbatim, and AM-03's text is untouched. The decomposition is a report inside the existing total, and it makes visible the failure mode AM-03 names. PL15-1 ¶65 supports field 1. RegHazard is the reduction hazard (§19.7.2), so dating recovery from it was a category error. |
| R2-cc1-06 (P3b side) | agree | **Pointers changed:**<br>- §17.1 (l. 602–603): "Linepack, §13" and "Prover, §14".<br>- Q-SCHED-03 (l. 615): "Console, §23".<br>- Q-SCHED-04 (l. 616): "Ledger, §25".<br>- §18.3.2 (l. 1086): "§13.10".<br>- §18.3.6 DRA (l. 1146): "§13.10".<br>**Related copy:** the §18.3.1 AD22-7 sentence (l. 1035–1036) now matches the J.5 row as the P9 integrator revised it: issued 17 February 2022; 87 FR 10355, published 24 February 2022; terminated 10 December 2024 (89 FR 99249) [FACT, V-P].<br>**Grep:** the remaining §21/§11 pointers are correct. "§21–§23" at l. 513 is the safety envelope, and "§11's" at l. 1866 is P3a §11's roster text. | I checked each target against the headings (P3a §13.10, §13.12, §14; P3c §23; P3d §25). The FR search API and the text show the publication date differs from the issue date. |
| R2-cc1-09 | agree | **Closing parentheses added:**<br>- l. 493: "(§7.6)." (shared with cc2-18);<br>- l. 855 (was 834): "(§7.6)." (shared with cc2-18);<br>- l. 1659: "(§0.3) \|";<br>- l. 1880: "Verb (§44.3) \|";<br>- l. 1997: "(§7.6):".<br>**Wording:** l. 1888 now reads "ADR-LEAD-06" instead of "lead decision 6" (P0 l. 291: "ADR-LEAD-06 keeps one `packet prepare --kind` verb").<br>**Scan:** a paren-balance scan and cc2-18's regex find no other instance in P3b or P3a. | These fixes are mechanical, and §0.8 forbids "lead decision n". The lint-rule suggestion is out of scope (see the lead note below). |
| R2-cc1-10 | agree | §17.3.2 rights-group paragraph (l. 707–713). The holder's own quantity counts before an intraday release takes effect or after a recall. A replacement shipper's nominations draw on the child's group only, because X_r nets out active children (§16.3.1, l. 265). | §16.3.1's X_r = E_r − Σ E_c confirms the double-count reading. KA-SCHED-06's intraday-recall case depends on it. |
| R2-cc2-04 (P3b side) | agree | **§20.2 storage integrity (l. 2130–2133):** the 192.12 dates become `pev_` records and the durable obligation `OB-UNGS-BRA` (§39.7 row schema). §22 holds no 192.12 rows yet. They belong in §22.10's floor as add-only actions when Cushion ships (M4). Until then the deadlines are obligations and position events only.<br>**Copy changed:** INV-STOR-08 (l. 2170) now names `OB-UNGS-BRA`. | P3c §22 has no 192.12, RP 1170 or RP 1171 text; I grepped it. The 13 March 2027 all-wells deadline was verified at 192.12(d)(2) and is less than four months away, so it needs a crash-safe clock. The §23.9, §23.11 and §28.2 hunks are P3c's and P3d's, and both are already applied (P3c l. 1366–1367 and 1441; P3d l. 1363–1364). |
| R2-cc2-08 | agree | **§20.5 (l. 2196–2197):**<br>- GATE-STOR-01 is M4.<br>- GATE-CRYO-01 is M4 ("no M1 bead builds Cryo, OPEN-DLV-12").<br>- KA-STOR-01, -02 and KA-CRYO-01 are M4 (BD-222).<br>**Copy changed:** the Milestones line (l. 2199–2200) now reads "M1, a synthetic storage `cr_` in Firm's rights ledger (§16), without Cushion's checks". That stops it reading as an M1 Cushion deliverable. | This matches OPEN-DLV-12's resolution and P7 §52.3 (P7 l. 514–518). |
| R2-cc2-09 | agree | **§20.2 pointers:**<br>- l. 2099–2101: "The reservoir model is Cushion's own, and the line-side coupling is Linepack's `StorageLink` (§13.12)".<br>- PAL (l. 2115): "a Claim from Linepack (§13) or Cushion's field model (§20.2)".<br>The "safety content is §22's" sentence is replaced under cc2-04. | P3a §13.12 says "Reservoir dynamics are Cushion's … Linepack never models the reservoir"; I checked it. |
| R2-cc2-18 (P3b side) | agree | l. 493 and l. 855: applied once, under R2-cc1-09. | These are the same two lines as cc1-09. The §25.10, §47.11 and §47.12 hunks belong to other Parts. |
| R2-cod1-21 (P3b side) | agree | **§19.8.6 (l. 1809 and 1815):** two stale P7 references removed:<br>- "so P7's 'D̄ ≥ 0.80' is superseded (F43)": P7's GATE-RB-04 row (l. 521) now says the macro-average never binds;<br>- "P7's row, which leaves KA-RB-03 and -04 out of M0 acceptance, is narrower than D-12 and F20": P7's GATE-RB-01 row (l. 518) now includes them.<br>**Clarification:** §19.8.5 (l. 1725–1726) now reads "For each eligible pipeline i, not only those the trim retains", which matches FINAL D-11's full-cohort median.<br>§19.8.6's own GATE-RB-04 class list stays as the owning statement. | The item's other hunks (P7 §51.6, P9 E.11 and K.3) belong to other Parts. P7 §51.6 already says "P3b §19.8 states it once in full". The eligible-cohort wording removes the K.3 ambiguity that the reviewer found ("retained" only, which cannot give the full-cohort median). |

Counts: agree 9, somewhat 3, disagree 0, LEAD 0, LEAD-STATS 0.

## Registry requests

- **Prefixes** (REGISTRIES §1, Tariff block):
  - `bil_` is `Bill` (§19.2);
  - `tup_` is `TrackerTrueUp` (§19.2).
  - I grepped every draft, and neither prefix is used elsewhere.
- **Verbs** (closed verb list; noun `tariff`, one sub):
  - `fpline tariff bill prepare`: id `tariff.bill.prepare`; class prepare; effect → `bill`; modes GSL.
  - `fpline tariff true-up prepare`: id `tariff.true-up.prepare`; class prepare; effect → `trueup`; modes GSL.
- **Effect families** (`registries/effects.toml`; REGISTRIES §3.3):
  - `bill`, proposed EFFECT-TRF-BILL;
  - `trueup`, proposed EFFECT-TRF-TRUEUP.
- **Known-answer ids:**
  - KA-TRF-01 is billing (§19.9; M1);
  - KA-TRF-02 is the tracker true-up (§19.9; M1).
  - P7 §52.3 already lists both (l. 526–527). Please register them.
- **Obligation id `OB-UNGS-BRA`** (owner §20, Cushion; §39.7 row schema):
  - reserved when a `stf_` carrying a UNGSF id (192.12) enters a world;
  - resolved by evidenced completion of the baseline risk assessments on all wells by 13 March 2027 [V-eCFR
    192.12(d)(2), T49@2026-11-12], or recorded missed with its evidence;
  - reassessment intervals become later rows when §22.10 adds the 192.12 floor.
- **None of the following:** refusal code, gate, OPEN or bead. The next free bead stays BD-234.

## Cross-Part notes

- **P8 (beads; L2-06, not edited here):**
  - **BD-126** (P8 l. 1204) has not been updated yet. Apply cc1-03's text.
    - Scope: "Trackers, true-ups, billing and refunds under 154.501; KA-CORE-03 (GATE-CORE-07); KA-TRF-01 and
      KA-TRF-02; the `bil_` and `tup_` records and their prepare verbs".
    - Acceptance adds: "KA-TRF-01 and KA-TRF-02 exact on hand-built determinant vintages".
    - Note: "Billing is the revenue source record for every episode".
    - The verb name is `tariff true-up prepare`. No new edge is needed, and the critical path is unchanged.
  - **`OB-UNGS-BRA`** needs a bead home: BD-222 (Cushion, M4), or the bead that writes
    `registries/obligations.toml`.
- **P7 §52.3 (sync pass):**
  - KA-SCHED-06 (l. 501) and GATE-TRF-05 (l. 525) already match, as do KA-TRF-01 and -02 (l. 526–527). No action.
  - Optional: GATE-TRF-05 could add a market-based oil line held at the ceiling until the 342.4(b) finding, to cover
    the corrected path.
  - §51.6 already points to P3b §19.8. No action.
- **P2:**
  - §6.6 `RoleRegistry`: add a releasing role for each new effect family, `bill` (the billing issuer, as P2 l. 914
    describes) and `trueup` (the tracker filer). Every prepare family has one.
  - §6.4's family list should add `bill` and `trueup`.
- **P3d** (other integrator):
  - §26.3 `igp_` row (P3d l. 713). The RecoveryLink copy "(accounting class, recovery path, lag PV, prudence
    interval; §19.7.3)" now leaves out field 3 and the field-4 split. Change it to "(accounting class per §25.4;
    cited recovery path or at risk; recovery date; lag PV and return spread; prudence interval; §19.7.3)".
  - §25.4.3 `rga_` is now RecoveryLink's deferral route. A back-pointer to §19.7.3 is optional.
- **P3c:**
  - §22.10 has no 192.12 rows. When Cushion ships (M4), add them as add-only floor actions (and INV-SAFE-05 if it
    applies). Until then `OB-UNGS-BRA` and the `pev_` carry the deadline. R2-dispositions-P3c already records this.
  - The §23.9, §23.11 and §28.2 clock ids are already applied. No action.
- **P9:**
  - The J.5 rows for PL15-1 (l. 1591) and AD22-7 (l. 1594) are already updated and agree with P3b §19.7.3 and
    §18.3.1.
  - The l. 681 path list already includes the `rga_` deferral and the oil paths. No action.
- **Lead:**
  - **Lint rules (R2-cc1-09).** Add two checks to `plan_lint.py`: a `§` or `D-` reference whose "(" closes with "."
    or ":" (cc2-18's regex), and the literal "lead decision n".
  - **The dropped firm exception (R2-cc1-01).** If a named system's tariff lets a higher firm class displace a
    scheduled lower-class firm quantity, INV-SCHED-03 and FPLINE-REF-741 must change before §17.3.2's floors can
    allow it. The NAESB text is copyrighted and was not checked (OPEN-SCHED-2).

## Lines before → after

2,146 → 2,204 (+58, +2.7%; the +8% limit is 2,317). Bytes 183,159 → 190,847 (+4.2%).

Lint: `python3 planning/tools/plan_lint.py planning/draft/P3b_commercial_scheduling_tariff.md` gives 0 errors and
128 warnings: 127 XREF-NOT-IN-SET, which single-file linting expects, plus the NUM-UNLABELLED summary.
