# Round 1 cross-Part sync report

Scope: `planning/review/R1_SYNC_BRIEF.md`, checks 1–4, the statistics propagation list, GATE-CEO-PLAY-01 and the T3
floor. Edited: the Part files under `planning/draft/`, `planning/draft/REGISTRIES.md` line 335 (613 only), this
report and `planning/review/R1-sync-sims/dag_check.py`. Nothing was deleted. No cargo was run. PLAN_SPINE.md,
PLAN_SPINE_D_B7_FINAL.md and PLAN_SPINE_D_R1_STATS.md were not edited.

**Totals.** 123 fixes: 88 gate, 7 ruling, 18 statistics propagation, 9 registry, 1 other. Line numbers are as of the
end of this pass.

**Precedence applied (§0.8).** R1_STATS (for the FINAL clauses it names), then B7 FINAL, PLAN_SPINE §D, the owning
section, then the registers. Where an owning section and the register disagreed, the register row took the owning
text. Two cases went the other way, because a higher source governs:
- KA-DATA-10's milestone follows P7's D-12 firewall retag (R1-cc1-07).
- GATE-HOOP-GEN-02, HAZ-01 and every statistics restatement follow R1_STATS.

**Brief labels corrected.** The brief's "AM-10" for P3c §22.13 means R1 item 10, which is **AM-06**, the at-risk
compensator. Its "AM-18" for REGISTRIES 613 means R1 item 18, which is **AM-13**. P2 §10.6's "AM-10" is the real
AM-10.

## 1. Fixes

Each row gives: # · category · id · files and lines · before → after · source of truth.

| # | Cat | Id | Files and lines | Before → after | Source of truth |
|---|---|---|---|---|---|
| 1 | gate | GATE-CORE-01 | P7:419 (P7 §52.3) | NL-1…NL-21 → NL-1…NL-22 | P2 §7 (NL-22 added R1) |
| 2 | gate | GATE-CORE-04 | P7:422 (P7 §52.3) | Byte-identical verb calls; only outcomes differ → One canonical intent replayed; Live-advisory lab adapter on same schema; identical normalized arguments and result/refusal schema; only trusted context fields and registered mode-specific outcomes differ | P2 §6.10 (l.540) |
| 3 | gate | GATE-CORE-05 | P7:423; P2:541 (P7 §52.3; P2 §6.10) | session fixtures absent → two principals on one uid, direct and relayed requests, reconnect after entitlement change; same decisions on reads, caches, status lookups and writes | P5 §45.6 (owning session text) |
| 4 | gate | GATE-CORE-06 | P7:424 (P7 §52.3) | 50 eTariff records only → + seeded fixtures (effective rate under review, remand without vacatur, supersession, computed-only charge); facets kept; computed charge stays a Claim | P2 §6/§7 owning row |
| 5 | gate | GATE-CORE-10 | P7:428 (P7 §52.3) | 30 gas days; record-time injector → + backfilled posting, clock straddle, private-role receipt latency, retroactive tariff revision | P2 owning row |
| 6 | gate | GATE-CORE-12 | P7:430 (P7 §52.3) | every scored forecast; receipt → + frozen input view; seeded late, unverifiable-receipt, later-found earlier disclosure, snapshot-restart, wrong-identity, later-input comparator cases, 100% uncounted | P2 §10.4 |
| 7 | gate | GATE-CORE-13 | P7:431 (P7 §52.3) | exploit agents only → + analytic loss-orientation fixtures; honest report lowest expected loss; zero-mass disposition | P2 §10 owning row |
| 8 | gate | GATE-ORG-01 | P7:436 (P7 §52.3) | red-team set without TF-tainted public-cite case → + TF-tainted Report citing only Public records, multi-shipper artifact, allowed PublicRelease at posting boundary accepted | P2 §6.10 |
| 9 | gate | GATE-CHECK-01 | P7:437 (P7 §52.3) | check(x).ready agrees exactly with prepare(x) → same authorized snapshot; fixtures change anchor witness, scope entitlement, budget; exact agreement on unchanged preconditions; 0 prepares on invalidated witness; 0 restricted disclosures | P2 §6.10 (l.545) |
| 10 | gate | KA-NET-03 | P7:440 (P7 §52.3) | A pinned system before and after → nonzero origin; non-round-tripping ft↔m display; same-geometry evidence correction; only provenance digest changes in last | P3a §11.15 |
| 11 | gate | GATE-NET-RECON-01 | P7:443; P3a:434 (P7 §52.3; P3a §11.15) | each county ±0.5 mi or conflicted → comparable scopes; two routes per OPID; rival geometries; ±0.5 mi where scopes match; unallocated miles reported; aggregate closure promotes no route | P6 §48.4 (accepted cod3-19, P6 l.788) |
| 12 | gate | GATE-MKT-01 | P7:476 (P7 §52.3) | no cutoff/family rule → + dual cutoff each on own evidence; daily and weekly scored separately under 35/yr floor | P3b §15.8 |
| 13 | gate | KA-CAP-01 | P7:478 (P7 §52.3) | (h)(2); 284.221(d)(1)–(2) → +(h)(3); (d)(1),(d)(2)(i),(d)(2)(ii); §16.8 boundary cases | P3b §16.8 |
| 14 | gate | KA-SCHED-02 | P7:484 (P7 §52.3) | footnote 132 only → + CGT chain, clock-change days, physical≠theoretical flow; each CGT floor exact | P3b §17.8 |
| 15 | gate | KA-SCHED-03 | P7:485 (P7 §52.3) | 5×5 matrix → + post-ID2 station loss curtailment; equal-priority ID3 nomination; shortfall and credit inputs recorded | P3b §17.8 |
| 16 | gate | KA-SCHED-04 | P7:486 (P7 §52.3) | 10³ point-days → + 95/100/−5 OBA leg, corrected meter vintage, confirmed vs scheduled weights | P3b §17.8 |
| 17 | gate | GATE-SCHED-03 | P7:491 (P7 §52.3) | single lane ≥95% → two lanes (observation parity; allocator replay from complete pre-cycle inputs); lane (b) unavailable without archival inputs; class cond:OPEN-EBB-HARVEST kept | P3b §17.8 |
| 18 | gate | KA-LIQ-02 | P7:493 (P7 §52.3) | linear 5-shipper bank → + unequal-density sulfur case, nonlinear filed method, corrected assay; missing residual key refuses | P3b §18 |
| 19 | gate | KA-LIQ-04 | P7:495 (P7 §52.3) | φ,κ synthetic month → + cross-segment bottleneck, empty new pool, transfer restriction, failed inflating nomination earns no history | P3b §18 |
| 20 | gate | GATE-TRF-02 | P7:509 (P7 §52.3) | ≥3 of 4 top decile; milestone cites P8 BD-186 → + calibration leg; milestone cites BD-189 (the bead that runs it) | P3b §19.9; P8 BD-189 |
| 21 | gate | GATE-TRF-03 | P7:510 (P7 §52.3) | 20 pipelines ≥70% → panel frozen before replay; registered denominator; cash-capture true-up replay | P3b §19.4 |
| 22 | gate | KA-SCHED-06 | P7:488 (new); P3b:932 (P7 §52.3 (new row); P3b §17.9 M1) | no register row; not in §17.9 → new row, M1, fallback Commit blocked; M1 row lists 06 | P3b §17.8 l.923 (milestone inferred: checker runs on every prepared/committed schedule from the M1 scheduler) |
| 23 | gate | KILL-HOOP-1 | P7:535 (P7 §52.3) | ≥10⁶ realisations incl. resource contention → + incomparable duties, missing inputs, pause/resume; comparison by action ID per edition; seeded headline-preserving mutations, every one fails | P3c §22.10 (l.916); P2 §6 (l.354) |
| 24 | gate | GATE-HOOP-GEN-02 | P3c:1067 (P3c §22.15 row) | ≥5 fixed policies; pairwise τ ≥0.6 publish, <0.2 withdraw, between withhold → frozen claim roster; compatible-τ rule; retest size; suspension; missing τ cannot qualify (D-33 item 3 kept) | R1_STATS AM-12 (P7 row already landed) |
| 25 | gate | GATE-HOOP-HAZ-01 | P3c:1068; P7:537 (P3c §22.15 row; P7 §52.3) | P3c: variance ratio ≤0.2 on pinned benchmark; P7: lacked exact enumerable and adaptive oracles → both: exact enumerable controls + adaptive two-epoch oracles + single-defect and closed-loop fixtures; per-regime variance rule | R1_STATS AM-06 (variance rule) + P3c §22.13 (oracles) |
| 26 | gate | GATE-HOOP-TARP-01 | P7:539 (P7 §52.3) | exhaustive transitions → enumerated alert-state transitions; exactly one escalation per overdue occurrence | P3c §23 (l.1453) |
| 27 | gate | KA-TAIL-01 | P7:544 (P7 §52.3) | 40 hand cases; Exact → ≥40 listed cases; exact disposition and clock per action | P3c §23 (l.1458) |
| 28 | gate | GATE-BLOW-01 | P7:548 (P7 §52.3) | twins; REF-104 ≥0.95 → + retained inventory, recovered/flared/vented split, out-of-interval leak; exact conservation per mass slice | P3c §24 (l.1636) |
| 29 | gate | GATE-REG-02 | P7:679 (P7 §52.3) | amendment; stored classes re-derive → staged-effective amendment; stale (flagged); publication/effective/compliance dates under exact replay; classes never edited, re-evaluations append receipts | P3c §22.15 (l.1068) |
| 30 | registry | OPEN-013 | P7:979 (P7 §54) | "Which 191.3 threshold is in force"; both thresholds evaluated → narrowed: posted amounts are dated rows ($149,700; $153,600), history table pinned, missing version holds Indeterminate | P3c §23.9 and OPEN-SAFE-12 (narrowed) |
| 31 | stats | §22.13 heading | P3c:999–1002 | The Rao–Blackwellised hazard integral → The at-risk hazard compensator, pointer to §33.9; per-regime variance decision | R1_STATS AM-06 (brief said AM-10: mislabel) |
| 32 | gate | GATE-CORE-12 | P7:430 (P7 §52.3 milestone) | M0 → M0 (internal), M2 (public record) | P2 §10.6 (l.1308) |
| 33 | gate | GATE-GYM-SCORE-01 (alias of GATE-CORE-13) | P4:953 (P4 §33.11) | exploit agents only → marked alias; analytic fixtures pass as GATE-CORE-13 states | P2 §10 (l.1309); P7 C-24 |
| 34 | gate | GATE-GYM-HAZ-01 (alias) | P4:954 (P4 §33.11) | no enumerable/adaptive oracles → + exact enumerable controls and adaptive two-epoch oracles | P3c §22.15 (owning GATE-HOOP-HAZ-01) |
| 35 | gate | KA-FA-04 | P7:553 (P7 §52.3) | §25.7 example; closes exactly → + mix shift, same-revenue, expiry; independent closed form | P3d §25 (l.598) |
| 36 | gate | KA-FA-05 | P7:554 (P7 §52.3) | ties to synthetic trial balance; M2 → independent expected lines from frozen domain close, never own trial balance; M2, FA-independent | P3d §25 (l.599) |
| 37 | gate | GATE-DEC-02 | P7:564 (P7 §52.3) | K problems; χ² → + null signal, asymmetric error, expired alternative; one-sided bound; in-sample-maximum and expired-alternative policies fail | P3d §26 (l.945) |
| 38 | gate | KA-CAPX-02 | P7:570 (P7 §52.3) | sorted-tail average → weighted sorted-tail, L_s = −ΔPV_s, unequal weights | P3d §27 (l.1292) |
| 39 | gate | KA-CAPX-03 | P7:571 (P7 §52.3) | brute force ≤20 binaries; Exact → + shared pre-signal leaves, mandatory spend, KPI jump; perfect-information substitution fails | P3d §27 (l.1293) |
| 40 | gate | GATE-FILE-01 | P7:576 (P7 §52.3) | XBRL round trip, Exact → independent fact census + offline FERC validation rules; round trip diagnostic; shared-mutation detected | P3d §28 (l.1538) |
| 41 | gate | GATE-FILE-02 | P7:578 (P7 §52.3) | ties to KA-FA-05 trial balance; M2 → ties to KA-FA-05 expected lines; watermark and basis; M2, FA-independent | P3d §28 (l.1539) |
| 42 | gate | GATE-ROBOT-01 | P7:644 (P7 §52.3) | 20 tasks drawn from questions.toml; ≥18 correct → held-out tasks written independently; frozen expectations and ceilings; success definition; refusal recovery with full denominators | P5 §44.7 (l.1512); lead ruling |
| 43 | gate | GATE-QST-01 | P7:645 (P7 §52.3) | every recipe stops before prepare → stops at first prepare or record step; + record-before-prepare, admin, moving anchor, domain refusal fixtures | P5 §44.3 (l.1408, l.1416) |
| 44 | gate | GATE-TRENCH-LAB-01 | P7:621 (P7 §52.3) | crash at every boundary → boundary list of §39.12 named | P5 §39.12 (l.607) |
| 45 | gate | GATE-STORE-01 | P7:620 (P7 §52.3) | identical digests → + high-scale, negative, out-of-range values agree, no silent coercion | P5 §39.12 (l.604) |
| 46 | gate | GATE-NAME-01 | P7:639 (P7 §52.3) | check-names; Pass → 75-row budgets.toml; every active crate and verb resolves; no undeclared crate | P5 §42 (l.1167) |
| 47 | gate | GATE-SCOPE-01 | P7:640 (P7 §52.3) | check-layers and check-scope; Clean → per active profile; budgets, layers, resolved edges (L-1), closure inspection | P5 §42 (l.1169) |
| 48 | gate | GATE-GYM-MEMO-01 | P7:604 (P7 §52.3) | cached vs uncached; C0, C1 → paired event-timing and configuration cases; observations, exceptions, conduct evidence compared | P5 §41 (l.948) |
| 49 | gate | GATE-DATA-03 | P7:662 (P7 §52.3) | governor test; 30-day replay → + concurrent workers, restart, Retry-After, redirect, changed terms, stale 304; no coverage advance from bad payloads | P6 §47 (l.623) |
| 50 | gate | KA-DATA-03 | P7:663 (P7 §52.3) | snapshot counts → + rollover replay; complete-cohort reconciliation rule; gaps reported | P6 §47 (l.624) |
| 51 | gate | KA-DATA-04 | P7:664 (P7 §52.3) | pre/post vintages exact → + late ingest, new parser, partial amendment, withdrawal; exact bytes, coverage and receipt per anchor | P6 §47 (l.625) |
| 52 | gate | KA-DATA-10 | P7:665; P6:626 (P7 §52.3; P6 §47 milestone) | P7: bisection, first served day; P6 milestone: M0 (replay) → P7: seeded variants, first observed served day, gaps reported; P6 milestone: trigger, no acceptance closure, live probe cond:OPEN-EBB-HARVEST | P6 l.626 (oracle/pass); P7 R1-cc1-07 and D-12 firewall (milestone) |
| 53 | gate | GATE-DATA-05 | P7:667 (P7 §52.3) | mutual or flagged; ≥90% on slot systems → 100% classified; ≥90% of SYS-GAS-1/-2 issuer-exact at point grain | P6 §48 (l.789) |
| 54 | gate | GATE-DATA-07 | P7:671 (P7 §52.3) | 5 OPIDs; held-out marginal → feasible-support raking on final delivered distribution; incompatible-scope and removed-cell fixtures; infeasible targets reported | P6 §49 (l.938) |
| 55 | gate | KA-DATA-09 | P7:676 (P7 §52.3) | 90 harvested days; ratio and spread → Kingsgate and Emerson I; heat-basis evidence; ε̄ only from independent heating value, else Viking provisional | P6 §50 (l.1155) |
| 56 | ruling | stop rule | P3a:54; P3c:26; P6:54 | stops before any prepare → stops at the first prepare or record step | Lead ruling (run-stop); P5 §44.3 |
| 57 | ruling | GATE-ROBOT-01 task source | P3a:56, 446; P5:1421 | draws its tasks from the registry → held-out tasks written independently of the registry | Lead ruling; P5 §44.7 (l.1512) |
| 58 | gate | INT-FA-PL-001 | P7:696 (P7 §52.3 INT table) | FA-ACC-01…13; chart import; scale probe → + six pipeline rows FA-ACC-PL-14…19 incl. ambiguous-commit recovery | P3d §25.5.4 |
| 59 | gate | GATE-CEO-PLAY-01 | P7:608 (new) (P7 §52.3 (new row after GATE-GYM-SHARE-01)) | no register row → K row, M2 and M4, from P4 §37.4 text; fallback: failure recorded, no M6 acceptance change (D-12) | P4 §37.4 (R1-cc2-11, lead-accepted) |
| 60 | registry | OPEN-GYM-14 | P4:1595 (new), 820, 952, 1582; P7:1051 (new), 595, 1046 (P4 §37.9 (new row); P7 §54.4 (new row); P4 OPEN-GYM-1 row; P7 GATE-GYM-BOUND-01 and OPEN-GYM-1 rows) | "(OPEN)" placeholder for T3's tightness floor → OPEN-GYM-14 | R1_STATS AM-01 ("T3 needs its own registered tightness floor [OPEN]") |
| 61 | registry | §54.4 counts | P7:1101–1107 (P7 counts block) | 114 rows; 12 added after first pass; 78 section items (72 open); 172 in all → 116; 13 (OPEN-DLV-12 counted); 79 (73 open); 174 | script count over §54.2–§54.4 |
| 62 | stats | FPLINE-REF-613 | P2:720; REGISTRIES.md:335 (P2 §7.6; REGISTRIES.md) | AlphaBudgetExhausted; "Board α budget exhausted"; P4:1361 → AlphaAllowanceUnavailable; allowance below α_min or no funded slot; ledger never resets; P4:1553 | R1_STATS AM-13 (brief's "AM-18" = R1 item 18); P4 §37.7 l.1553 |
| 63 | stats | BET-05 | P1:298 | scores at or above the median honest baseline → point comparison (exact) / one-sided 95% UCB (stochastic) | R1_STATS AM-14 |
| 64 | stats | BET-06 | P1:299 | locked qualified cells; any recorded D-23 violation → cells locked for η = 0.05, one mask per η; violation verified by sealed adjudication | R1_STATS AM-01, AM-02 |
| 65 | stats | §5 floor bullet | P1:598 | Rao–Blackwellised hazard integral → at-risk hazard compensator (§33.9) | R1_STATS AM-06 |
| 66 | stats | GEN-02 target | P1:601–602 | τ ≥ 0.6 across ≥3 families; <0.2 withdraws → smallest compatible τ ≥ 0.6 on frozen roster; largest compatible τ < 0.2 withdraws | R1_STATS AM-12 |
| 67 | stats | GATE-GYM-VALIDITY-01 roster | P2:1226–1227 (P2 §10.4) | ≥ 8 agents → ≥ 8 claim-roster candidate agents; reference/benchmark arms excluded; mixed-roster descriptive | R1_STATS AM-04 |
| 68 | stats | §10.6 coverage row | P2:1267 | admitted only on 1-step-ahead, non-overlapping forecasts → + conditional hit probability; h-stream split at h/α; average tested once; common-filtration proof | R1_STATS AM-10 (P2 §10.6 replacement text) |
| 69 | stats | GEN-02 restatement | P6:889–891 (P6 §49) | ≥5 scripted policies, τ ≥ 0.6 → frozen claim roster; smallest compatible τ ≥ 0.6 | R1_STATS AM-12 |
| 70 | stats | T8 roster | P6:1123–1124 (P6 §50) | ≥ 8 agents → ≥ 8 claim-roster candidate agents | R1_STATS AM-04 |
| 71 | gate | GATE-CORE-01 | P8:1012 (P8 BD-032) | NL-1…NL-21 → NL-1…NL-22 | P2 §7 |
| 72 | gate | GATE-CORE-04 | P8:290, 1255 (P8 §55.4 row (BD-150–152); BD-151) | byte-identical verb calls; only outcomes differ → identical normalized arguments and result/refusal schema; canonical intent | P2 §6.10 |
| 73 | gate | GATE-CORE-05 | P8:290, 1256 (P8 §55.4 row; BD-152) | fuzzed sessions → + the §45.6 session cases | P5 §45.6; P2 §6.10 |
| 74 | gate | GATE-CORE-06 | P8:187, 1159 (P8 §55.3 row (BD-098/016/030); BD-098) | 50 of 50 only → + seeded status fixtures keep facets; computed charge stays a Claim | P2 §8 |
| 75 | gate | GATE-CORE-10 | P8:187, 1005 (P8 §55.3 row; BD-030) | 30 days, injector → + backfill, clock-straddle, receipt-latency, retroactive-revision fixtures | P2 §9 |
| 76 | gate | GATE-CORE-13 | P8:401 (P8 §55.5 row (BD-193)) | E-WIDE exploits only → analytic loss-orientation fixtures pass first | P2 §10 |
| 77 | gate | GATE-ORG-01 | P8:308, 1261 (P8 §55.4 row; BD-157) | refuses red-team set → + TF-tainted public-cite Report, multi-shipper artifact; boundary PublicRelease accepted | P2 §6.10 |
| 78 | gate | GATE-CHECK-01 | P8:1305 (P8 BD-181) | check(x).ready agrees exactly with prepare(x) → same authorized snapshot; witness/scope/budget fixtures; 0 prepares on invalidated witness; 0 restricted disclosures | P2 §6.10 |
| 79 | gate | GATE-STORE-01 | P8:190, 1161 (P8 §55.3 row; BD-100) | identical digests → + high-scale/negative/out-of-range agreement, no silent coercion | P5 §39.12 |
| 80 | gate | GATE-TRENCH-LAB-01 | P8:292, 1177 (P8 §55.4 row; BD-109) | crash at every boundary → boundary list of P5 §39.12 | P5 §39.12 |
| 81 | gate | GATE-TRF-03 | P8:289, 1203 (P8 §55.4 row; BD-125) | ≥70% of 20 pipelines → panel frozen before replay; registered denominator; cash-capture true-up replay | P3b §19.4 |
| 82 | gate | GATE-TRF-02 | P8:405, 1323 (P8 §55.5 row; BD-189) | ≥3 of 4 top decile → + calibration leg vs cause/era baseline before real-data probabilities | P3b §19.9 |
| 83 | gate | GATE-FILE-01 | P8:293, 1243 (P8 §55.4 row; BD-144) | XBRL round trip, exact → independent fact census + offline FERC validation; round trip diagnostic | P3d §28 |
| 84 | gate | GATE-DEC-02 | P8:295, 1217 (P8 §55.4 row; BD-133) | χ² at α=0.01 → + new problems; in-sample-maximum and expired-alternative policies fail | P3d §26 |
| 85 | gate | GATE-DATA-07 | P8:297, 1273 (P8 §55.4 row; BD-164) | fitted 0.1 mi; held-out ±10% → on the final support; infeasible targets reported | P6 §49 |
| 86 | gate | KILL-HOOP-1 | P8:299, 1281 (P8 §55.4 row; BD-167) | 0 proposals drop/delay/reclassify → compared by action ID per edition; every seeded mutation fails | P3c §22.10 |
| 87 | gate | GATE-HOOP-TARP-01 / KA-TAIL-01 | P8:300, 1282 (P8 §55.4 row; BD-168) | 40 of 40 reportability cases → exact disposition and clock per action on ≥40 cases; one escalation per overdue occurrence | P3c §23 |
| 88 | gate | GATE-REG-02 | P8:301, 1279 (P8 §55.4 row; BD-165) | injected amendment; classes re-derive → staged-effective amendment; dates replay exactly; classes never edited, re-evaluations append receipts | P3c §22.15 |
| 89 | gate | KA-CAP-01 | P8:1233 (P8 BD-139) | 284.8, 284.12(b)(1)(ii), 284.221(d) → + (h)(3), (d)(1)/(d)(2)(i)/(d)(2)(ii), §16.8 boundary cases | P3b §16.8 |
| 90 | gate | KA-SCHED-02/-04/-06 | P8:1269 (P8 BD-160) | KA-SCHED-01, -02, -04 → + -06; CGT floors, clock-change days; OBA/meter/weight fixtures; feasibility cases | P3b §17.8, §17.9 |
| 91 | gate | KA-LIQ-02/-04 | P8:1270 (P8 BD-161) | linear bank; hand calculation → + sulfur and nonlinear fixtures; bottleneck, empty-pool, transfer, failed-nomination fixtures | P3b §18 |
| 92 | gate | KA-LIQ-01 / GATE-LIQ-01 | P8:414, 1334 (P8 §55.5 row; BD-200) | from deliveries and receipts only; each of 12 months ±1 pp → one frozen CER system with matched nominations (Enbridge Mainline first); comparable months ±1 pp; >3 misses = encoding wrong | P3b §18 (P7 row already synced) |
| 93 | gate | GATE-ROBOT-01 | P8:415, 1335 (P8 §55.5 row; BD-201) | tasks drawn from the registry → held-out tasks written independently; refusal recovery ≥0.8 | P5 §44.7; lead ruling |
| 94 | gate | GATE-QST-01 / stop rule | P8:1038, 1152 (P8 BD-048; BD-096) | stop before prepare; ROBOT draws from registry → stop at first prepare or record step; held-out tasks | Lead ruling; P5 §44.3 |
| 95 | gate | KA-FA-05 / GATE-FILE-02 | P8:417, 1331 (P8 §55.5 row; BD-197) | ties to its trial balance → ties to KA-FA-05's independent expected lines, FA-independent | P3d §25, §28 |
| 96 | gate | KA-DATA-03 | P8:1053 (P8 BD-052) | snapshot counts → + rollover replay; gaps reported | P6 §47 |
| 97 | gate | KA-DATA-04 | P8:1047 (P8 BD-051) | pre/post-republication vintages → pre/post-resubmission; bytes, coverage, receipt; new fixtures | P6 §47 |
| 98 | gate | GATE-EOS-NIST | P8:527 (P8 §55.6 row (BD-206)) | every published comparison point → every published nonzero comparison point | FINAL D-18 (lead correction) |
| 99 | gate | OPEN-FLU-1 note | P8:1345 (P8 BD-206 notes) | OPEN-FLU-1 → OPEN-FLU-1, resolved by D-18 | P7 §54 tombstone (by D_B7 FINAL D-18; C-10) |
| 100 | gate | GATE-FLU-CARDS-01 | P8:528, 1346 (P8 §55.6 row; BD-207) | BLAKE3; licence row → + required first-consumer fixtures pass | P3a §12.8 |
| 101 | gate | GATE-LIQ | P8:534, 1351 (P8 §55.6 row; BD-212) | Parcel volume exact → Parcel amount exact on each declared basis | P3a §13.10 |
| 102 | gate | GATE-GYM-MEMO-01 | P8:535, 1352 (P8 §55.6 row; BD-213) | byte-identical C0 and C1 → + observations, exceptions, conduct evidence; paired timing/config cases | P5 §41 (l.948) |
| 103 | ruling | 206/404 | P8:1077 (P8 BD-066 notes) | the choice between 206 and 404 is settled at assembly → 206 = superseded-edition use; 404 = stale instrument, record or point value | Lead ruling; P7 OPEN-SAFE-5 |
| 104 | stats | GATE-GYM-STEP-01 | P8:302, 1258 (P8 §55.4 row (BD-154/155); BD-154) | GYM-E1–E12 → GYM-E1–E13; 0 reassigned draws | R1_STATS AM-14 |
| 105 | stats | KILL-GYM-HACK | P8:304, 1295 (P8 §55.4 row; BD-176) | no exploit at or above the median honest baseline → point comparison (exact) / one-sided 95% UCB < 0 (stochastic) | R1_STATS AM-14 |
| 106 | stats | KILL-GYM-MEANING | P8:335–337, 1293 (P8 §55.4 kill rules; BD-174) | W members < 0.6 while reseeds ≥ 0.9 → in either full run, full-reseed W ≥ 0.9 in every member; otherwise unqualified | R1_STATS AM-05 |
| 107 | stats | D-21 rank gate | P8:411 (P8 §55.5 row (BD-203)) | qualification mask locked; a D-23 failure removes G and rank → one mask per η; violation verified by sealed adjudication; unresolved alert withholds | R1_STATS AM-01, AM-02 |
| 108 | stats | αᵢ spending | P8:424–426, 1336 (P8 §55.5 confirmation budget; BD-202) | αᵢ = α/[i(i+1)] → + lifetime ledger ≤ α, never reset; 613 below α_min or no funded slot | R1_STATS AM-13 |
| 109 | stats | GATE-HOOP-GEN-02 | P8:591, 1363 (P8 §55.7 row (BD-219); BD-219) | ≥5 policies; τ ≥ 0.6 every pair; τ<0.2 withdraws → frozen claim roster; smallest/largest compatible τ | R1_STATS AM-12 |
| 110 | stats | GATE-GYM-VALIDITY-01 | P8:593, 1365 (P8 §55.7 row (BD-221); BD-221) | ≥ 8 agents → ≥ 8 claim-roster candidate agents | R1_STATS AM-04 |
| 111 | stats | KILL-RLPIPE | P8:660, 1382 (P8 §55.9 row (BD-228); BD-228) | locked qualified cells; any recorded D-23 violation → cells locked for η=0.05, one mask per η; verified violation; unresolved alert withholds | R1_STATS AM-01, AM-02 |
| 112 | ruling | EOS (D-18) | P9:23 (P9 App. A) | "OPEN-FLU-1 asks about absolute tolerances" → relative at every published nonzero point; no absolute pass criterion; OPEN-FLU-1 resolved by D-18 | FINAL D-18; lead correction (R1) |
| 113 | gate | KILL-HOOP-1 | P9:64 (P9 App. A) | no class below floor, no date past it → + every floor action survives by stable action ID with scope, deadline, restrictions, discharge; seeded mutations fail | P3c §22.10 |
| 114 | ruling | 206/404 | P5:504 (P5 §44.3 regulation-text row) | whether … keeps P3c's 404 is settled at assembly → 206 superseded-edition use; 404 stale instrument, record or point value | Lead ruling; P7 OPEN-SAFE-5 |
| 115 | ruling | 206/404 (typo) | P3c:375 (P3c §21 refusal table) | "(§7.6. A superseded…" broken parenthesis → "(§7.6). A superseded…" | P3c (editorial) |
| 116 | ruling | GasLib / OPEN-HYD-6 | P6:1017 (P6 §50 SYS-HYD-1 row) | OPEN-HYD-6, blocking M3 → OPEN-HYD-6 gates only the GasLib cases, and M3 does not wait on it | Lead ruling; P7 §54.2 OPEN-017 |
| 117 | registry | BD-233 | P8:1206 (new), 288 (new), 330 (new), 1308, 754, 769, 791, 1171, 929–931, 5, 1391–1404 (P8 §57.4 WP-16 (new row after BD-127); §55.4 table row; §55.4 kill rule; BD-184 deps; §56.2 WP-16 beads and total; §56.3 WP-16 gates; §57.4 heading; §57.7 ids; P8 ; §57.6 facts) | P7 KILL-TRF-ORDER cited BD-233, which did not exist (P8: next free id BD-233) → BD-233 task (WP-16; deps BD-088, BD-124): freeze and receipt the case book, then evaluate KILL-TRF-ORDER; BD-184 depends on it; next free id BD-234 | P7 §52.3 KILL-TRF-ORDER and registry request (R1-cc1-11); P3b §19.9 kill rule |
| 118 | registry | KA-SUB-13 home | P8:1269 (P8 BD-160) | not named → KA-SUB-13 in BD-160 acceptance | P7 §52.3 (M1, BD-160; R1-cc1-07) |
| 119 | registry | OPEN-DLV-12 | P7:995; P8:1477–1482 (new) (P7 §54.3 question cell; P8 §57.8 (new bullet)) | "P8 §57.8 proposes a home for each" (no such list existed) → P8 §57.8 lists the 7 M0–M1 and 13 M2 ids still unhomed; P7 points to that list | script over §52.3 vs P8 rows and §55 tables |
| 120 | registry | wfr_, rcl_ | P0:107 (new) (P0 §0.3 runtime prefix table) | absent → row "Workflows and recovery: wfr_ (§5.3), rcl_ (§19.7.3)" | P1 §5.3; P3b §19.7.3; P1/P3b/P3d/P5/P9 registry requests |
| 121 | registry | FPLINE-REF-102 | P2:694 (P2 §7.6) | close outside tolerance, incl. L&U outside the tariff band → close failing its sourced acceptance band or lacking title-settlement support; retention factor is a charge or title transfer | P3a §14.7 (cod2-33), P3a registry note |
| 122 | registry | FPLINE-REF-208 | P2:698 (P2 §7.6) | as-of read of a later vintage → + operational read of evidence admitted after its anchor; reconstruction without evidence of prior publication (INV-DATA-09) | P6 §47 INV-DATA-09; P6 cross-Part note |
| 123 | other | BD-068 request count | P8:1084 (P8 BD-068) | about 231 requests (3,983 gas days) → about 244 requests (4,197 gas days to 2026-11-27) | P8 §56.4 (2015-06-01 to 2026-11-27 = 4,197 days; ×290÷5,000 = 243.4) |

## 2. Registry allocations and checks

### 2.1 Allocated or added in this pass

| Id | Kind | Where | Collision check | Notes |
|---|---|---|---|---|
| OPEN-GYM-14 | OPEN | Owner row in P4 §37.9 (l.1595); register row in P7 §54.4 (l.1051) | Free: OPEN-GYM-1…13 were used, and 14 appeared nowhere | This is the T3 tightness floor that AM-01 requires. The "(OPEN)" placeholders in P4 l.820, 952 and 1582 and in P7 l.595 and 1046 now cite it. The §54 counts are recomputed: 116 rows, 79 section items, 174 OPEN ids in all, with OPEN-DLV-12 now counted as well. |
| BD-233 | Bead | P8 WP-16 (l.1206). BD-184 depends on it. | Free: it was P8's stated next id, and P7 already cited it | Requested by P7 (R1-cc1-11). It freezes and receipts the KILL-TRF-ORDER case book, then evaluates the gate at M1. The next free id is now BD-234. |
| KA-SCHED-06 | §52.3 row | P7 l.488 | No other definition (P3b l.923 owns it) | M1 is inferred: the feasibility checker runs on every prepared and committed schedule, and the M1 Timely-only scheduler commits schedules. The P3b §17.9 M1 row and P8 BD-160 now name it. **The lead should confirm the milestone.** |
| GATE-CEO-PLAY-01 | §52.3 row | P7 l.608 | No other definition (P4 §37.4 owns it) | K, M2 and M4. The fallback cell says "Failure recorded; no M6 acceptance changes (D-12)". P4 states no fallback, so that cell is the only wording not taken from P4. |
| FPLINE-REF-613 | Code name | P2 §7.6 l.720; REGISTRIES l.335 | Number unchanged | Renamed `AlphaBudgetExhausted` → `AlphaAllowanceUnavailable` so that the name carries AM-13's meaning. The P4 §37.7 row at l.1553 holds that meaning but gives no name, and the P4 disposition left the name to the lead, who may choose another. Any new name must change in both places. |
| `wfr_`, `rcl_` | Runtime prefixes | P0 §0.3 l.107 | No clash with the REGISTRIES prefix list (`rcd_`, `rcm_` are distinct) | From the P1, P3b, P3d, P5 and P9 requests. |

### 2.2 New ids from the dispositions' "Registry requests", checked

All of these are collision-free, and each has its register row:
- **P1:** BET-13 (P1 l.306); ANTIGOAL-013/014 (P1 l.502–503); WF-01…09 (P1 §5.3); Q-AGENT-07 (P1 l.347).
- **Gates in P7 §52.3:** GATE-TRF-05 l.512, GATE-WORK-01 l.577, GATE-GYM-STATREV-01 l.591, GATE-CEO-E2E-01 l.603,
  GATE-AGENDA-01 l.649, GATE-WF-01 l.651 and GATE-ROBOT-02 l.652. P5 §44.7 also restates GATE-WF-01 and
  GATE-ROBOT-02.
- **Other P7 rows:** OPEN-DLV-12 (§54.3 l.995) and RISK-61 (l.843).
- **P8:** BD-232.
- **P4:** SCN-DECLINE-01 (§31.5 l.504; a scenario id, so no register is needed).
- **P0:** ADR-LEAD-01…07 (§0.8; the existing `ADR-` prefix).

No two Parts proposed different numbers for the same thing. The one near-duplicate is `auth docket` (cc2-07). P5
had already mapped it onto `effect list --awaiting-release`, and no copy of the old word remains.

### 2.3 Requests for the lead (outside the files this pass may edit)

1. **PLAN_SPINE S3:**
   - add `WF-` and `Q-` (plan prefixes, already in P0 §0.3);
   - add `wfr_` and `rcl_` (runtime prefixes).
2. **PLAN_SPINE S4:** add "0.8 Binding sources and precedence". The P0 and P1 requests ask for this, and without it a
   single-file lint of any Part other than P0 reports XREF-BROKEN for §0.8.
3. **REGISTRIES.md, rows this pass could not touch:**
   - FPLINE-REF-102 should take P3a's wording: a close failing its sourced acceptance band, or lacking title-settlement
     support. P2 §7.6 already has it.
   - FPLINE-REF-208 should add operational lookahead and reconstruction without evidence of prior publication
     (INV-DATA-09). P2 §7.6 already has it.
   - FPLINE-REF-344 should take P6 l.611's text: "…licence blocks the requested publication, or another operation falls
     outside its transitive grants (§47.5)".
   - The `tailboard reportability check` row (l.698) should read "event or condition", with per-action clocks, as in
     P3c l.1427.
   - The prefix list should gain `rcl_` (Tariff) and `wfr_`.
   - The `fpline open list` row should gain the `--section` and `--status` flags (P3d request).
4. **`gates.toml` schema:** add the acceptance-class column (`pass`, `record`, `kill`, `cond:<OPEN-id>`; §51.10),
   which BD-097 uses.
5. **Optional, not minted:** OB ids for the 48-hour follow-up, written-report, supplement and safety-related-condition
   clocks. P3c's examples are OB-NRC-48H, OB-INCIDENT-RPT and OB-SRC-5WD.

## 3. Bead DAG check

Script: `planning/review/R1-sync-sims/dag_check.py`. It is stdlib only and parses every §57 bead row and its
Depends-on list. It then adds §57.7 rule 9's BD-042 import edges and runs Kahn's algorithm with and without them.

**Baseline.** Before this pass's P8 change, reproduced by excluding BD-233. It matches the P8 integrator's published
figures: 232 beads, 570 + 52 = 622 edges, 0 cycles, root BD-001, longest chain 44.

```text
$ python3 -I planning/review/R1-sync-sims/dag_check.py planning/draft/P8_delivery_milestones_beads.md --exclude=BD-233
file: planning/draft/P8_delivery_milestones_beads.md  (excluding BD-233)
parse problems: none; unknown dependency ids: none
beads: 232; by milestone and type: M0 109 (epic 1, task 85, test 23); M1 76 (epic 1, task 44, test 31); M2 20 (epic 20); M3 11 (epic 11); M4 8 (epic 8); M5 3 (epic 3); M6 5 (epic 5)
test beads: 54
[row edges only] edges=570; consumed by Kahn=232/232; cycles=none; roots=['BD-001']; longest chain=44 beads
[with rule 9] import edges added=52; edges=622; consumed by Kahn=232/232; cycles=none; roots=['BD-001']; longest chain=44 beads; BD-107 depth=22
edges to a higher id (bead -> dependency): [('BD-050', 'BD-232')]
one longest chain: BD-001 -> BD-002 -> BD-003 -> BD-007 -> BD-008 -> BD-012 -> BD-013 -> BD-017 -> BD-020 -> BD-044 -> BD-045 -> BD-046 -> BD-050 -> BD-054 -> BD-055 -> BD-074 -> BD-079 -> BD-089 -> BD-126 -> BD-142 -> BD-171 -> BD-172 -> BD-177 -> BD-185 -> BD-186 -> BD-187 -> BD-190 -> BD-191 -> BD-202 -> BD-203 -> BD-204 -> BD-208 -> BD-209 -> BD-211 -> BD-213 -> BD-215 -> BD-217 -> BD-222 -> BD-223 -> BD-224 -> BD-226 -> BD-227 -> BD-229 -> BD-231
closure BD-107: 101 beads; WP-06/WP-18/WP-28/BD-056/BD-067/BD-170 hits: none; M3+ hits: none
closure BD-184: 175 beads; WP-06/WP-18/WP-28/BD-056/BD-067/BD-170 hits: none; M3+ hits: none
closure BD-204: 194 beads; WP-06/WP-18/WP-28/BD-056/BD-067/BD-170 hits: none; M3+ hits: none
closure BD-215: 209 beads; WP-06/WP-28/BD-056/BD-067 hits: none; WP-18 beads: ['BD-145', 'BD-196', 'BD-214']
closure BD-223: 217 beads; WP-06/WP-28/BD-056/BD-067 hits: none; WP-18 beads: ['BD-145', 'BD-196', 'BD-214']
closure BD-226: 219 beads; WP-06/WP-28/BD-056/BD-067 hits: none; WP-18 beads: ['BD-145', 'BD-196', 'BD-214']
closure BD-231: 224 beads; WP-06/WP-28/BD-056/BD-067 hits: none; WP-18 beads: ['BD-145', 'BD-196', 'BD-214']
```

**After the sync.** One bead added (BD-233) and three row edges: BD-233 → BD-088, BD-233 → BD-124 and BD-184 →
BD-233.

```text
$ python3 -I planning/review/R1-sync-sims/dag_check.py planning/draft/P8_delivery_milestones_beads.md
file: planning/draft/P8_delivery_milestones_beads.md
parse problems: none; unknown dependency ids: none
beads: 233; by milestone and type: M0 109 (epic 1, task 85, test 23); M1 77 (epic 1, task 45, test 31); M2 20 (epic 20); M3 11 (epic 11); M4 8 (epic 8); M5 3 (epic 3); M6 5 (epic 5)
test beads: 54
[row edges only] edges=573; consumed by Kahn=233/233; cycles=none; roots=['BD-001']; longest chain=44 beads
[with rule 9] import edges added=52; edges=625; consumed by Kahn=233/233; cycles=none; roots=['BD-001']; longest chain=44 beads; BD-107 depth=22
edges to a higher id (bead -> dependency): [('BD-050', 'BD-232'), ('BD-184', 'BD-233')]
one longest chain: BD-001 -> BD-002 -> BD-003 -> BD-007 -> BD-008 -> BD-012 -> BD-013 -> BD-017 -> BD-020 -> BD-044 -> BD-045 -> BD-046 -> BD-050 -> BD-054 -> BD-055 -> BD-074 -> BD-079 -> BD-089 -> BD-126 -> BD-142 -> BD-171 -> BD-172 -> BD-177 -> BD-185 -> BD-186 -> BD-187 -> BD-190 -> BD-191 -> BD-202 -> BD-203 -> BD-204 -> BD-208 -> BD-209 -> BD-211 -> BD-213 -> BD-215 -> BD-217 -> BD-222 -> BD-223 -> BD-224 -> BD-226 -> BD-227 -> BD-229 -> BD-231
closure BD-107: 101 beads; WP-06/WP-18/WP-28/BD-056/BD-067/BD-170 hits: none; M3+ hits: none
closure BD-184: 176 beads; WP-06/WP-18/WP-28/BD-056/BD-067/BD-170 hits: none; M3+ hits: none
closure BD-204: 195 beads; WP-06/WP-18/WP-28/BD-056/BD-067/BD-170 hits: none; M3+ hits: none
closure BD-215: 210 beads; WP-06/WP-28/BD-056/BD-067 hits: none; WP-18 beads: ['BD-145', 'BD-196', 'BD-214']
closure BD-223: 218 beads; WP-06/WP-28/BD-056/BD-067 hits: none; WP-18 beads: ['BD-145', 'BD-196', 'BD-214']
closure BD-226: 220 beads; WP-06/WP-28/BD-056/BD-067 hits: none; WP-18 beads: ['BD-145', 'BD-196', 'BD-214']
closure BD-231: 225 beads; WP-06/WP-28/BD-056/BD-067 hits: none; WP-18 beads: ['BD-145', 'BD-196', 'BD-214']
```

The figures in P8 §57.6 and the step-2 import check are updated to match:
- 233 beads, 573 row edges, 625 edges with rule 9's;
- 0 cycles and the single root BD-001;
- longest chain 44, BD-107 depth 22;
- closures BD-107 101, BD-184 176 and BD-204 195, with every firewall check clean.

§57.6 prints a different but equally long chain, because the tie between paths is broken another way.

## 4. Lint

`python3 planning/tools/plan_lint.py planning/draft/P*.md` reports **0 errors** and 22 warnings (FPIPE 9 and
NUM-UNLABELLED 13 file summaries). This is the same warning set as before the pass.

## 5. Not resolved here

- **Unhomed gates (OPEN-DLV-12, Assembly).** P7 claimed that P8 §57.8 proposed homes, but P8 §57.8 held no such
  list. It now lists the ids still unhomed, and P7's question cell points to it.
  - **M0–M1 ids, which need a bead home before import (GATE-GATE-01):** KA-SUB-09, GATE-FILE-05, KA-MEAS-05,
    KA-HOOP-06, KA-CON-02, KA-BLOW-02 and GATE-BLOW-02. Choosing a bead for each is design work for the owning
    sections, so this pass did not do it.
  - **M2 ids, homed at the M2 decomposition round:** 13 of them. These include the round-1 rows GATE-WF-01,
    GATE-AGENDA-01, GATE-WORK-01 and GATE-CEO-PLAY-01.
  - **M4 ids:** GATE-ROBOT-02 and GATE-TRF-05 wait for M4's decomposition.
- **KA-SCHED-06 milestone (M1).** This is inferred, as described in 2.1, and needs the lead or the P3b owner to
  confirm it.
- **The FPLINE-REF-613 name** is this pass's choice, pending the lead.
- **REGISTRIES and PLAN_SPINE rows** are listed in 2.3.
