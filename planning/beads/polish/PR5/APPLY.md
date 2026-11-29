# PR5 APPLY: R9 bead actions B01–B10 and L9-06/L9-07

Bodies of every bead edited are in `APPLY/<plan-id>.md`. New beads are recorded in `APPLY-created.jsonl`.

| Action | Bead | Status | Reason |
|---|---|---|---|
| B01 groups A and E | BD-003 | applied | ADR-LEAD-08 lane-scoped anchors (§0.8) and the resolved-closure deny row (§6.11) |
| B01 ADR range | BD-004, -005, -006, -009, -010, -011, -012 | applied | ADR set ranges aligned to §0.8 and BD-008's set note |
| B01 deny-by-default | BD-007 | applied | §38.11 deny-by-default and the ADR range |
| B01 ADR set | BD-008 | applied | Title and body match the §0.8 ADR set |
| B01 rows | BD-019, BD-026, BD-027 | applied | Plan rows cited per R9 table |
| B01 staged `gtr_` | BD-276 (with BD-030, BD-031) | applied | L9-06: BD-276 registers BD-030/031 staged records, as for BD-039/040 |
| B01 180 vs 103 | BD-244 | applied | §7.6 contract wording |
| B01 180 vs 103 | BD-139 | already applied | Text already matched |
| B01 check/retain (2 rows) | BD-018 | already applied | Verified against plan |
| B02 rows | BD-044, BD-033 (2 rows) | already applied | Earlier PR5 worker |
| B02 check/retain | BD-036, BD-039, BD-032 | already applied | Verified |
| B03 rows | BD-066, BD-073 | already applied | Earlier PR5 worker |
| B03 / L9-06 GATE-SEC-01 owner | BD-408 | already applied | §52.3 names BD-103 "for each M0 candidate" only, so the registry check carries forward |
| B03 / L9-06 edge BD-099 → BD-072 | BD-099 | applied | Covered: GATE-DATA-02's §52.3 row, §46 and §39.2; body names BD-072 |
| B04 rows | BD-092, BD-310, BD-108, BD-083/084/085, BD-088 (2 rows), BD-098 | applied | Plan rows cited per R9 table |
| B04 / L9-07 group D edge BD-105 → BD-310 | BD-105 | applied | M0 stop record goes through BD-310; body names it |
| B04 check/retain | BD-102 (2 rows), BD-243 | already applied | Verified |
| B05 rows | BD-126, BD-131 (2, incl. edge to BD-792), BD-122, BD-116, BD-113 (2), BD-129, BD-233 | already applied | Earlier PR5 worker |
| B05 create FIX-RETAINED-USED | BD-792 | already applied | Created by earlier worker |
| B05 rows | BD-432, BD-132 (2 rows), BD-109 AC4 | applied | Plan rows cited per R9 table |
| B05 group F / L9-07 refusal recovery | BD-181 | applied | IW-10's governed metric named "refusal recovery" (§7.7) |
| B05 edge BD-132 → BD-048 | BD-132 | applied | §26 BD-048 Q-DEC rows; body names BD-048 |
| B05 edge BD-318 → BD-396 | BD-318 | applied | Plan basis per R9 row; body names BD-396 |
| B05 edge BD-165 → BD-126 | BD-165 | declined | Registered refusal lists reach BD-165 through BD-018/BD-044; no direct consumption |
| B05 edge BD-111 → BD-052 | BD-111 | declined | BD-135 is the eCollection consumer, not BD-111 |
| B05 edge BD-109 → BD-107 | BD-109 | declined | §57 row gives BD-109 only BD-031 as dependency |
| B05 check/retain | BD-112, BD-133, BD-119, BD-315, BD-433, BD-134 | already applied | Verified |
| B05 record-only | BD-135 schedule, BD-055 lines, e2e path normalisation, KA-TRF-01 code | already applied | Record-only; KA-TRF-01 resolved by group B |
| B06 group E TrackCard | BD-146, BD-159 | applied | `TrackCard` schema in `fpline-gym-contract` (P4 §37.3; §29 crate table) |
| B06 group E closure scope | BD-153 | applied | Resolved-closure check incl. transitive path via `fpline-gym-world` (§6.11; GATE-CORE-14) |
| B06 rows | BD-149, BD-328, BD-147 | applied | Plan rows cited per R9 table |
| L9-06 BD-139 AC5 clause | BD-139, BD-151 | applied | Live-advisory clause moved to BD-151 (GATE-CORE-04); no BD-139 → BD-330 edge |
| B06 check/retain | BD-141 | already applied | Verified |
| B06 edges BD-444 → BD-055/057/093 | BD-444 | declined | §19.8.7 deadline inversion: Q1/2027 registrations due before 2027-01-01, BD-093's series due 2027-02-26 |
| L9-06 BD-331 engine edge → BD-139 | BD-331 | applied | §30 "gym adds no domain verbs … live verb registry"; toy fires `106` from `fpline-firm` |
| L9-06 BD-331 engine edge → BD-088 | BD-331 | applied | Same basis; toy's dated contract-expiry `pev_` (D-38) |
| L9-06 BD-331 engine edge → BD-167 | BD-331 | applied | Same basis; toy fires `402 FloorRemoval` from `fpline-integrity` (§22; D-03) |
| L9-06 carried edge BD-564 → BD-165 | BD-564 | declined | BD-564 is the shared renewal-value handler; no plan text ties it to OB-REGWATCH |
| L9-06 carried item CELL-DEC record verb | BD-145 | already applied | Ownership question only; recorded, no body change |
| B07 group C KA-MEAS-03 scope | BD-162 | applied | NBPL/GTN 2021–2025, Alliance 2022–2025, Alliance 2021 non-comparable (§52.3) |
| B07 group C KA-MEAS-03 scope; KA-MEAS-05/M1/retained-used | BD-184 | applied | Gate table per §55.4; retained-used `pass` by BD-131 against BD-792's census |
| B07 group H explicit M1 memberships | BD-184 | applied | Paragraph replaced by §55.4's seven explicit members; GATE-CAP-01 pilot outside M1 |
| B07 group H KA-SUB-13 `pass` | BD-160 | applied | §55.4: `pass`, fallback commit blocked |
| B07 group H GATE-CBR-01 M1 `record` | BD-173 | applied | §55.4: brief not published on failure; M2 stages BD-195's |
| B07 group H GATE-QST-02 M1 `record` | BD-183 | applied | §55.4: non-empty list at review is a recorded defect |
| B07 / L9-07 GATE-CORE-13 M1 toy producer | BD-817 (new), BD-176, BD-184 | applied | New [KA] child: §55.4 stage is analytic fixtures and planted controls, not BD-176's exploit battery; BD-184 → BD-817 |
| B07 BDF9-03 307/618 | BD-173 | applied | §6.5 item 6: flag assertion 307, other banned phrase 618 in every context |
| B07 BDF9-28 covered mismatch | BD-184 | applied | KA-RB-GAS: covered mismatch is a failure, never `undecidable` (§52.3; §55.4) |
| B07 BDF9-29 | BD-184 | already applied | Already uses the two bounds |
| B07 BDF9-51 EPSQ | BD-160 | applied | "the EPSQ that `gasday nomination prepare` returns (P3b §17.5) is refused" |
| B07 BDF9-66 | BD-164 | applied | "outside M3 acceptance" (§52.3) |
| B07 BDF9-74 | BD-169 | applied | "at its 90-day deadline" |
| B07 group F C-28 quote | BD-181 | already applied | Appendix C fold row stays as history |
| L9-06 neutral allocation types | BD-816 (new); BD-338, BD-160, BD-126, BD-162 | applied | §42.3 neutral contract in `fpline-formats`; four children now depend on BD-816; BD-338 keeps returning `alc_` |
| L9-06 BD-171 → BD-156 | BD-171 | already applied | Edge exists under `[DESIGN, proposed at polish PR4]` |
| L9-06 T1 arms cross-reference | BD-187 | applied | Out-of-scope pointer to BD-174's T1 arms; no re-ownership, no edge |
| B08 group E | BD-186 | applied | Fills track cards from M2 on the contract's `TrackCard` |
| B08 BDF9-11 closed forms | BD-193 | already applied | 4.12543/4.96405/6.01529 already sit beside the MC means (PR4 B08) |
| B08 check/retain | BD-201, BD-235, BD-237, BD-187 ("private ranked release") | already applied | Verified; BD-237 M2 edges set at M2 decomposition |
| B09 group B 510 | BD-214 | applied | FA-REF-nnn in `evidence[]`, not `cause` (P5 §44.2) — table row, C4 fixture and §6 text |
| B09 group I gas slice + edge BD-362 → BD-205 | BD-362 | applied | WP-22 owns `-assay` gas objects and law resolution (§42.3; §56.3); assay depends on thermo; cycle note replaced; 125 gloss extended |
| B09 group I KA-FLU-05 / 125 / 90-day | BD-206 | applied | KA-FLU-05 child consumes BD-362's gas slice; §12.10 ordering/reciprocal case; deadline wording |
| B09 group I liquids only, MixingCard | BD-212 | applied | §13.10 `fpline-liquids` carries `MixingCard`; neutral `BatchParcel` (§13.3); no edge |
| B09 group I MixingCard removal | BD-209 | applied | `QualityParcel` stays in `fpline-hydro` as gas-quality parcel |
| B09 group J GATE-CAP-01 ✖ | BD-216 | applied | §52.3 ✖ text (table and kill criteria); thresholds unchanged |
| B09 group J GATE-CAP-01 ✖; KA-STOR-03 M4 `pass` | BD-223 | applied | §52.3 KA-STOR-03 "M4, class `pass` for its mandatory synthetic scope"; ✖ is the M6 S2/R2 stage's |
| B09 BDF9-72 M4 GATE-COUP-03 producer | BD-223 | applied | §55.7 lists GATE-COUP-03 among M4 producer children; child C1b added to table, sketch and AC |
| B09 BDF9-80 KA-STOR-02 three cases | BD-223, BD-222 | applied | §20.5's three cases |
| B09 group J aggregate_ratchet | BD-222 | applied | 131 `InfeasibleBoundary` with S1 0.244 Bcf/d certificate; single-request 775 kept |
| B09 BDF9-76 | BD-222 | already applied | KA-CON-03 LDS-environment leg retained |
| B09 group K frozen target | BD-213 | applied | P4 §30.10 / P7 §52.3 freeze per-tier target before first measurement |
| B09 group K frozen target check; BDF9-66 | BD-215 | applied | Target record checked before BD-213's first measurement; GIRTH-KAT row "outside M3 acceptance"; viking row uses §55.6's sentence (literal "outside M3" would contradict §55.6's class `record` membership) |
| B09 BDF9-67 Alliance leg | BD-215, BD-217 | applied | Only `GATE-HYD-CAL/M3/viking` is registered; Alliance note non-gating, fallback holds |
| B09 group K | BD-221 | already applied | No edge to BD-246's M4 child |
| B09 BDF9-79 | BD-242 | applied | Three triggers (OPEN-GYM-17, OPEN-HYD-8, OPEN-OPERATOR-SHADOW) |
| B09 BDF9-12 | BD-224 | applied | `ws-collapse-v1` normalisation (GATE-REG-01) |
| B09 BDF9-63/74 | BD-207 | applied | §12.10 ordering/reciprocal case; 90-day deadline in three places |
| B09 BDF9-65 | BD-208 | applied | "and the error model supports that bound" (GATE-NET-RECON-01) |
| B09 BDF9-66 | BD-211 | applied | §55.6 viking sentence replaces the stale quote |
| B09 BDF9-69 | BD-210 | applied | 6.0×10⁴–1.8×10⁵, B1's 5.5×10⁴ named separately (§13.14) |
| B09 BDF9-72 M5 producers | BD-226 | applied | Stale "§55.8 does not list" dropped; GATE-WF-01 and GATE-COUP-03 children named (§55.8) |
| B09 BDF9-72 M6 producers | BD-231 | applied | GATE-COUP-03 child C1b beside C1 (§55.9) |
| B09 BDF9-72 | BD-216 | already applied | Already feeds BD-223's M4 producer |
| B09 BDF9-74 | BD-219, BD-230 | applied | "at its 90-day deadline" (BD-230 owning-rows cell; §57.5 quote left verbatim) |
| B09 BDF9-59 watch child | BD-205 | already applied | Deferred to M3 decomposition (L7-03); no bead now |
| B09 BDF9-59 check/retain | BD-215, BD-223 | already applied | Both name "the BD-205 watch child" |
| B10 group J aggregate 131 | BD-255, BD-379 | applied | 131 `InfeasibleBoundary` with S1 certificate; 775–779 lists kept |
| B10 group K GATE-GYM-RESPONSE-01 child | BD-246 | already applied | Deferred to M4 decomposition (L7-03) |
| B10 BDF9-03 | BD-254 | already applied | Shares the wording table only |

Edges added: BD-099→BD-072, BD-105→BD-310, BD-132→BD-048, BD-318→BD-396, BD-331→BD-139/BD-088/BD-167,
BD-816→BD-013/012/016/042, BD-338/160/126/162→BD-816, BD-817→BD-331/039/038/097/042, BD-184→BD-817, BD-362→BD-205.
