# Round 1 dispositions: P3b (§15–§20, markets, capacity rights, scheduling, liquids, tariff, storage)

Part file: `planning/draft/P3b_commercial_scheduling_tariff.md`. Bundle: `planning/review/R1_bundle_P3b.md` (28 items),
plus R1-cc2-04 by lead routing (29 in all). Lead decisions are recorded as `(lead)`. The regulatory claims were checked
against eCFR text fetched on 2026-11-28: 18 CFR 284.8, 284.10, 284.12, 284.13, 284.221, 341.2, 342.3 and 342.4. They
were also checked against NGA §4(d)–(e), CER Act s. 239 (Justice Laws), the CER Enbridge Mainline pipeline profile
and PG&E Pipe Ranger's "Elapsed Pro Rata Scheduled Quantity" page. No cargo was run.

| Item | Verdict | What changed (§, lines) | Reason |
|---|---|---|---|
| R1-cc1-04 Reality-lane start | somewhat | §15.8 GATE-MKT-01 (l. 179–186): "counted" resolutions; §52.3 governs a shortfall. §15.9 M1 row (l. 197): forecasters frozen by digest, first counted registrations (BD-136), first EIA weekly commitment before the storage week starting Sat 2027-05-22 [HYP: Thursday release]. M2 row (l. 198): "continuing from M1" | M0 row left unchanged; did not write "from M0", because M0 builds no forecaster. The date arithmetic was checked: 26 weekly resolutions from the week ending 2027-05-28 run to the week ending 2027-11-19, released before Tue 2027-11-30 |
| R1-cc2-03 D-21 stated once | agree (lead) | §19.7.4 (l. 1576–1579): the ranking, conduct and pilot bullets (~27 lines) become one pointer to §33.5–§33.6, §34.5 and §30.5. The tariff-specific ΔR_t and K text stays | Lead: the canonical copies stay, others become pointers, and their substance is not edited. Merged with cod2-29 |
| R1-cc2-04 RecoveryLink (lead routing) | agree (lead) | §19.7.3 after the CaptureAttribution table (l. 1532–1555): `RecoveryLink` (`rcl_`) definition, ending "GATE-TRF-05 (M4) tests it." §19.9 gates bullet (l. 1968) points to GATE-TRF-05 in §52.3. §19.11 M4 row (l. 2002) | Applied as written, with three accuracy edits. (1) The base-rate path also names the oil cost-of-service filing, 342.4(a) [V-eCFR], since §19 covers both lanes. (2) The tracker leg is limited to gas tariffs and named as FERC's PL15-1 modernisation cost-recovery policy (J.5 lists it). PL15-1 applies to interstate gas pipelines. (3) The bare "402" became FPLINE-REF-402 |
| R1-cc2-09 Stale notes | agree (lead) | none | No P3b hunk: the bundle match was a table separator. The GTN residue in GATE-SCHED-03 is kept for the lead's ruling (see cod2-31) |
| R1-cc2-12 One CompanyBrief | agree (lead) | §19.8.8 (l. 1851–1853): 14 lines become 3. B2 and B3 are owned here, §16.4 supplies B4, the brief is defined in §44.3, and GATE-CBR-01..03 are §52.3's | Lead: §44.3 is canonical. Its row already carries the digest, BeliefWorld, privacy and companion verbs |
| R1-cod1-01 Frankensim lifts | somewhat (lead) | none | Spurious separator match. The applied part, closure inspection, is P5's |
| R1-cod2-01 Grouped rights | agree | §17.3.2 (l. 677–698): Σ_n a_g,n q_n ≤ X_g per right group replaces the per-nomination q_n ≤ X_r. Group scope covers packages, protected schedules, release and recall slices and flex nominations; stacking follows OPEN-CAP-2; one checker runs on prepared and committed schedules. New KA-SCHED-06 (l. 923) | Two 80 Dth/d packages under one 100 Dth/d right would clear 160 under the old per-nomination bound. Condensed |
| R1-cod2-02 Total capability, not posted OAC | agree | §17.3.2 (l. 699–720): cap_k is total feasible capability from Linepack Claims and derates, with protected schedules reserved once; a final joint check against Linepack where D-15 requires it; posted OAC is derived output and never fed back. The tariff allocation rule constrains the programme, and throughput only breaks an underdetermined result. KA-SCHED-06 fixtures | 284.13(d)(1) [V-eCFR] lists design capacity, scheduled quantities and available capacity as separate posted quantities, "whenever capacity is scheduled". A posting of 30 beside 70 scheduled is not a cap of 30 |
| R1-cod2-03 Pre-rollover movement inventory | agree | §19.8.5 movement binding (l. 1660–1668): July-vintage inventory of indexed movements, joined in both directions, with classes, upper and lower deltas, grandfathering, next dated event, a conditional dollar exposure only with a same-scope determinant, and the M2 audit fixture [TARGET] | Consistent with 342.3(e) (the required decrease) and D-11. The packet dispositions and wording rules are unchanged |
| R1-cod2-04 Tracker sign | somewhat | §19.4 (l. 1315–1334): positive B is over-recovery; F_next = (cost − B_open)/determinant; B_close roll-forward; the 10 Dth fixture [TARGET]; the full true-up returns principal, and timing and interest follow the clause, with open amounts under D-24. GATE-TRF-03 (l. 1340–1345): panel frozen; a cash-capture claim also replays signed true-ups. §19.7.3 tracker row (l. 1527) | The sign error was real: the old F_{t+1} added an over-recovery to next period's charge. Kept the NBPL ±$1.2M and $0.8M [HYP] numbers, the D-38 sentence, and GATE-TRF-03's 70% and 60% thresholds |
| R1-cod2-05 Unit-safe billing | somewhat | §19.3 (l. 1290–1310): charge lines from a rate record, agreement and versioned determinant; in-kind fuel and LAUF as Dth title quantities; 284.8(f) release credits and reservation-charge credits fed by the §17.3.2 curtailment record; only money summaries reach the FA bridge (D-30); revenue is the sum of money lines less credits, LMDI-decomposed, with fixtures [TARGET] | The old invoice formula added in-kind Dth to dollars. Kept the FA key example and the `extsub` note. Fixtures are written inline rather than given new ids |
| R1-cod2-06 EPSQ from schedule history | agree | §17.3.3 (l. 724–743): E_next = E_j + (S_j − E_j)·Δh/T_j, computed from schedule history, never telemetry, with zoned and UTC instants persisted. Known answers: footnote 132 plus CGT's 2,500 → 4,500 → 7,300 Dth [FACT, read 2026-11-28]. KA-SCHED-02 (l. 919) adds the CGT chain, clock-change days and a flow-differs case | The CGT arithmetic was re-derived. CGT is intrastate on a Pacific gas day, so it fixes the arithmetic only. The reviewer's Transco §28(e) citation was not used because it was unchecked |
| R1-cod2-07 Allocation single owner | agree | §17.3.4 (l. 745–754): the table and identity become a pointer to Prover §14.6–§14.7. The PDA weights (confirmed or scheduled), the OBA operator account and a PPA booking a signed delta are named. The LAUF sentence is kept, with its pointer fixed from §11 to §14.9. §17.2 Allocation (l. 626) gains the OBA account. INV-SCHED-01 (l. 825); KA-SCHED-04 (l. 921) | P3a §14.6 already holds the identity, methods and integer rule. The two copies disagreed on pro rata to confirmed vs scheduled. 284.12(b)(2)(i) OBAs stay cited at §14.6 |
| R1-cod2-09 Release rules | somewhat | §16.3.4 (l. 321–355): rate cap reworded to 284.8(b)(2) with the (h)(3) asset-manager condition; 28-day hiatus limited to reuse of the 31-day exemption, (h)(2); scheduling hooks per 284.12(b)(1)(ii)(A)–(B); the automaton has bidding and exempt branches, with (h)(1)(v) posting by first nomination; lint pointer fixed to §17.3.2. FPLINE-REF-723 (l. 503), OB-RELEASE-CONTRACT (l. 855), KA-CAP-01 (l. 567) with (h)(3), (d)(2)(i)–(ii) and boundary cases; `rofr` op cites (d)(2)(ii) (l. 297) | Each rewording was checked against the eCFR text. The old "contract within one hour of the release notice" misdated the trigger (it is the pipeline's notification, and only if a contract is required). Kept the original recall sentence and the NAESB v4.0 bid-timeline bullet; the reviewer's versions dropped content |
| R1-cod2-12 Canadian lane | somewhat | §18.1 (l. 969–975): Canadian lane via `JurisdictionalBasis`, CER Act s. 239(1)–(2) [FACT, Justice Laws]. INV-LIQ-06 (l. 1137); §18.3.6 ICA lane qualifier (l. 1049); KA-LIQ-01 (l. 1190): freeze a CER system with matched nominations, first candidate Enbridge Mainline [FACT, CER profile], matching key point, class, direction and calendar | Kept the original §18.1 paragraph and added the lane. s. 239 was verified: the oil common-carrier duty is subject to regulations; other commodities need an order. Keystone volume reconciliation stays KA-RB-03 |
| R1-cod2-13 Curtailment | agree | §17.3.2 Curtailment paragraph (l. 706–711); INV-SCHED-03 (l. 826): "Elective bumps"; KA-SCHED-03 (l. 920) fixture | A station loss below protected firm is a curtailment under the tariff, not a bump. It feeds the reservation-charge credit inputs (§19.3). Condensed |
| R1-cod2-14 Movement-grain RateBasis | somewhat | §19.8.2 RateBasis row (l. 1611) keyed per movement and interval; INV-RB-05 (l. 1637) binds at the screen's grain; Revenue/COS (l. 1687–1699): carrier-year scope, distinct outputs, mixed-basis fixture [TARGET]; PCT status (l. 1709): per filed indexed increase, the movement's rate change against the carrier's Page 700 line 9 cost change | Kept the B5 Q3 numbers and the Keystone "negotiated, not flagged" fixture. The PCT form stays D-11's (§19.6) |
| R1-cod2-15 ROFR and continuation | somewhat | §16.3.5 (l. 357–388): 284.221(d)(2)(i) contractual continuation and (d)(2)(ii) ROFR as separate routes with their own evidence; renewal choice set replaces the r_ren formula. INV-CAP-06 (l. 486); `firm renewal-value run` output (l. 526); §16.9 M2 row (l. 579) | Kept the verified FACT text (eligibility; match capped at the 284.10 maximum; (d)(1) pregranted abandonment; R_min is average variable cost, 284.10(c)(4)(ii)). The old single clipped price conflated the ROFR cap, discount band and negotiated rates |
| R1-cod2-16 Transmix conservation | agree | INV-LIQ-01 (l. 1132): one compatible basis; each transmix cut in exactly one destination leg; the loss allowance applies only in settlement | The old row subtracted V_tmx after it had already landed in tank or delivery, and mixed a tariff allowance into physical closure |
| R1-cod2-17 Apportionment beyond one bottleneck | somewhat | §18.3.1 (l. 1028–1045): separate submitted, verified, accepted and shipped records; joint path and terminal awards; key-point % is aggregate; history accrual from its own inputs. KA-LIQ-04 (l. 1193) extended. GATE-LIQ-01 (l. 1194): every comparable month within tolerance for the claim; > 3 misses kept as the encoding diagnostic | Kept the φ/κ formula, which KA-LIQ-04 depends on. The Mainline three-way verification was confirmed in the CER profile. The GATE-LIQ-01 tightening needs P7's register row to agree |
| R1-cod2-18 Policy value vs benchmark | somewhat | §15.3.1 (l. 47–61): v_hk is a benchmark strip × deliverable entitlement; policy value is priced on decision-time information; both are reported. The owner-value sentence (l. 68–70) now reads "evidenced WTP under the applicable rate instrument". §15.3.4 Renew and Release rows (l. 109–110) | Kept the basis and scarcity-rent text and the calibration sources. The Release row now states the 284.8(f) fact that the reservation charge stays with the releaser |
| R1-cod2-19 Hazard covariate and gate | somewhat | §19.7.2 (l. 1498–1513): cause-specific processes; moratorium scoped by cause, party and interval; x_excess only on a KA-RB-GAS staff-equity estimate, total-capital ROR separate or `unknown`; "until GATE-TRF-02 and its calibration leg pass". GATE-TRF-02 (l. 1960–1966) | Kept GATE-TRF-02's thresholds as the historical ranking challenge and added the calibration leg inside it, with no new gate id |
| R1-cod2-22 Dual cutoff, actual timestamps | somewhat | GATE-MKT-01 (l. 179–186): both cutoffs, each tested on its own evidence; daily and weekly families scored separately. §19.8.7 EBB paragraph (l. 1797–1805): actual posting timestamps, candidate disclosures, "never restart the clock" kept. Table rows (l. 1812–1813) | Rejected replacing ≥ 26 with "≥ 35 for a qualified claim". D-26's 35 is a per-family yearly floor (B2 T7), which the text now states beside the 26, and GATE-MKT-01's count is P7's. Kept the concrete dates, with status "counted if D-26 passes". The ceiling-filing row's 2027-06-01 "before the filing window opens" was wrong: 341.2(b) [V-eCFR] allows posting 30–60 days ahead, so the date is now 2027-05-01 |
| R1-cod2-23 Chargeability chronology | somewhat | §19.6 (l. 1406–1413): a chargeability-by-date record; the resolver picks NGA §4(d)–(e) notice, 342.3(a) filing and notice, or an order; fixtures [TARGET]. §19.9 flag rule (l. 1927–1930): the status is set by the governing route and attributed, never asserted | "Only FERC orders establish" was wrong: under NGA §4(d)–(e) a rate can take effect after notice or suspension without an order, and 342.3(a) ties oil changes to filing and notice. Kept the D-07 lattice, "settled", and "among the ten D-02 flags" |
| R1-cod2-27 Quality-bank conserved basis | agree | §18.3.5 (l. 1100–1118): conserved-basis weights (density by volume, sulfur by mass); API derived from blended density; a nonlinear residual needs a cited key (FPLINE-REF-155); quantity and money checks separate. `qbe_` row (l. 997). KA-LIQ-02 (l. 1191) | Arithmetic re-derived: 20/1,800 = 1.11% vs 1%. Condensed |
| R1-cod2-29 Cash convention once | somewhat | §19.7.4 (l. 1561–1575): CF_t is booked cash under D-24's one preregistered convention, and ΔR_t counts only what CF_t lacks, once (100/10 → 90, not 80); Tariff's input lines; K governed by D-24; the null manager becomes a baseline candidate, with D-21 selecting the strongest eligible null. §19.11 M2 row (l. 2001) | Kept the J formula, INV-TRF-02's excess-over-COS line, the shipper column and the KPIs. Restates D-24 and D-21; changes neither |
| R1-cod2-30 Daily series pointer | somewhat | §19.8.7 daily throughput (l. 1816–1825): the fallback procedure becomes a pointer to §11, §13.19 and §50.10 (D-14) | Kept the headroom thresholds, Viking's 8.81% and 60.40%, the Trellis move, the 0.82% heat margin, the Alliance exclusion and the GTN XPress line. P3a §11 and §13.19 and P6 §50.10 already hold the trigger, roster and station-fuel contract |
| R1-cod2-31 Scheduler replay lanes | agree | GATE-SCHED-03 (l. 926): observation parity and allocator replay as separate lanes, the replay only from complete pre-cycle inputs with results withheld; unavailable without archival inputs. §17.9 M3 row (l. 934) | Replaying from posted outputs is circular. GTN kept pending the lead's cc2-09 ruling |
| R1-cod3-16 Executable storage policy | agree | §20.2 Value (l. 2047–2055): rolling executable policy; perfect-foresight upper bound labelled; terminal inventory; PAL and title at one horizon. The "Cushion requires…" sentence (l. 2043–2045) and INV-STOR-02 (l. 2106) cover the per-schedule and aggregate field envelope. KA-STOR-02 (l. 2135): fixed terminal inventory and two fixtures [TARGET] | Hindsight re-optimisation overstates extrinsic value, and a free ending inventory books inherited gas as profit |

Counts: agree 10, somewhat 14, disagree 0, LEAD 0; lead-decided 5 (agree (lead) 4, somewhat (lead) 1).

## Registry requests

- **KA-SCHED-06** (R1-cod2-01, R1-cod2-02): the scheduling feasibility known answer, §17.8. It covers a shared right, capability with protected schedules, and a three-path, two-cut network.
- **`rcl_`** (`RecoveryLink`, R1-cc2-04): a new id prefix, §19.7.3. It does not collide with `rcd_` (RecontractDecision).
- **GATE-TRF-05** (R1-cc2-04): integrity spend to rate recovery, M4. It is referenced from §19.7.3 and §19.9; its row belongs in §52.3 (P7).
- No new refusal codes or verbs. FPLINE-REF-402 and FPLINE-REF-155 are reused.

## Cross-Part notes

- **P7 (§52):**
  - GATE-MKT-01: counted resolutions, dual cutoffs, daily and weekly families scored separately. ≥ 26 is kept, and the ≥ 35 reinterpretation was rejected.
  - GATE-SCHED-03: two lanes. GTN's status is the lead's under cc2-09.
  - KA-LIQ-01 and GATE-LIQ-01: P7's "Keystone deliveries and receipts only" now conflicts with P3b's CER-system fixture (Enbridge Mainline first candidate) and its every-month tolerance.
  - GATE-TRF-02 gains its calibration leg; GATE-TRF-03 adds the panel freeze and the true-up replay.
  - New rows: GATE-TRF-05 (cc2-04 hunk) and KA-SCHED-06.
  - cod1-01's OPEN-001 conditional alternative.
- **P8:** BD-136 and §55.2: the M1 first counted EIA registration precedes the storage week starting 2027-05-22 (cc1-04).
- **P3a:**
  - §14.6–§14.7 is the single allocation owner and must carry the PDA weight choice and the OBA operator account (cod2-07). §14.9 holds the LAUF posterior.
  - §14.10: fuel tracker sign (cod2-04).
  - §11.8: the Canadian `JurisdictionalBasis` lane (cod2-12).
  - §13.10: transmix in one leg (cod2-16).
  - §11 and §13.19: D-14 receipt consumed by §19.8.7 (cod2-30).
  - Linepack total-capability Claims and the D-15 joint check (cod2-02).
- **P3d:**
  - The `igp_` row already points to `rcl_` §19.7.3 (cc2-04).
  - D-24 cash convention in the value ledger (cod2-29).
  - §25.6 `extsub` slot kind (unchanged).
  - cc2-03 pointers.
- **P4:** §30.5, §33.5–§33.6 and §34.5 are the canonical D-21 copies that P3b now points to (cc2-03). They are left for the statistics track.
- **P5:** §44.3 is the canonical CompanyBrief (cc2-12). cod1-01's closure inspection is P5's.
- **P6:** §50.10, the SYS-GAS-2 fallback roster procedure cited from §19.8.7 (cod2-30).
- **P9:** D.7 already cites `RecoveryLink` (cc2-04). J.5 lists PL15-1.
- **P1, P2:** cc2-03 pointers, as their items name them.

## Lines before → after

2008 → 2146 (+138, +6.9%), within the +8% limit (about 161 lines), so nothing was deferred for size.

The cuts are pointer substitutions to canonical copies:
- §19.7.4 ranking, conduct and pilot;
- the §17.3.4 allocation table and identity;
- the §19.8.7 fallback procedure;
- the §19.8.8 CompanyBrief.

The growth is mainly:
- §17.3.2 scheduling, capability and curtailment;
- the §16.3.4–§16.3.5 regulatory corrections;
- §18 apportionment and the quality bank;
- the `RecoveryLink` definition.

Lint: `python3 planning/tools/plan_lint.py planning/draft/P3b_commercial_scheduling_tariff.md` reports 0 errors, with 119 warnings (XREF-NOT-IN-SET and the NUM-UNLABELLED heuristic).
