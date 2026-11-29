# Round 5 dispositions: P7 (G10)

Integrator: G10. Part VII, §51–§54: verification doctrine, the gate register, risks and OPENs. All 85 R5-ext1 items
route to P7 (`R5_ROUTING.md`). P7 is primary for P-10, A-04 and A-10, and owns the P7 side of C-20. For every other
item, the owning Part's design is applied as §52.3 and §54 rows and is not restated (L5-02, L5-10). Line numbers are
those of `planning/draft/P7_verification_gates_risks_opens.md` on 2026-11-28 after integration.

**Verdicts:** 76 agree, 9 somewhat agree, 0 disagree. "Somewhat" marks an item applied in narrowed form (L5-01). No
item rests on a demonstrated error, so none is "disagree".

**Notation.** The review's C-01 to C-22 share a prefix with §52.5's conflicts C-01 to C-41. In this Part, a review
item is therefore written "R5 C-nn", and a bare C-nn is always a §52.5 conflict (§52.2 round-5 paragraph, lines 449–451).
In the table below, Item names the review item.

| Item | Verdict | What changed (§, lines) | Reason |
|---|---|---|---|
| X-01 | somewhat | §52.3 GATE-SPEC-01 (759) and KILL-SPEC (760), program lane; §54.4 OPEN-SUB-16 (1235); RISK-62 (986); §52.2 round-5 paragraph (452) | Typed contracts and seeded semantic errors are right. Timing is narrowed to P5's: a first slice of four families at M3, generation at M4–M6, and hand registries plus `plan_lint` remain the checks until GATE-SPEC-01 qualifies. KILL-SPEC measures upkeep over two epochs. |
| X-02 | agree | §52.3 GATE-GYM-RESPONSE-01 (710), program lane; §54.4 OPEN-HYD-8 (1174), OPEN-GYM-17 (1220); §54.2 OPEN-006 (1116) now names the real-scope stage | Intervention qualification is a separate record from annual fuel accuracy (P4 §34.9). The synthetic stage is M3. Real scope waits on its OPENs, which are defaults rather than narrowings. |
| X-03 | somewhat | §52.3 GATE-CORE-20 (492), GATE-CORE-21 (493), GATE-GYM-CHALLENGE-01 (709); §54.4 OPEN-CORE-17 (1159) | Until M5, certificates range over registered finite world sets only. Search-expanded sets do not certify (OPEN-CORE-17 default), so the "worlds that reverse it" come from the registered set first. |
| X-04 | agree | §52.3 GATE-MKT-03 (553), class `cond:OPEN-MKT-3`; §54.4 OPEN-MKT-3 (1182) | The coupled tier is gated on the two-node fixture. On failure, claims stay price-taker with a sensitivity. |
| X-05 | agree | §52.3 GATE-DATA-10 (796), program lane; §54.4 OPEN-DATA-11 (1238) | Synthetic qualification first. A partner run follows D-12's OPEN-OPERATOR-SHADOW default, a default rather than a narrowing. |
| X-06 | agree | §52.3 GATE-BLOW-03 (646, M4) and GATE-HOOP-SEV-01 (647, M6 earliest, else frontier), gated separately; §54.4 OPEN-SAFE-14 (1206), OPEN-EMIS-5 (1211) | One release trajectory for four consumers. Severity has its own gate and STATREV review, as the brief requires. |
| X-07 | somewhat | §52.3 GATE-CAPX-03 (681), GATE-CAPX-04 (682), KILL-CAPX-LAB (683); §54.4 OPEN-CAPX-8 (1253) | Lab outputs stay `ModelConditional` on synthetic populations until OPEN-CAPX-8 closes. L3 is frontier (P3d). |
| X-08 | somewhat | §52.3 GATE-MEDIUM-LIQ-01 (509), -H2-01 (510), -CO2-01 (511), KILL-MEDIUM (512), KA-FLU-08 (513); §54.3 OPEN-THESIS-4 (1137); §54.4 OPEN-FLU-6 (1170) | One gate per medium. The liquid lane comes first. Hydrogen is M6 gym-only or frontier, and CO₂ is frontier, because no admitted law or range exists yet (OPEN-FLU-6). |
| E-01 | agree | §52.3 KILL-GYM-HACK (707) and GATE-GYM-STATREV-01 scope (699); GATE-CORE-13 (485) now points to the exploit's `DefenseContract`; §52.5 C-34 (877); RISK-61 (985) | A copy of an honest policy ties on every economic column, so the per-column median rule blocks a defended exploit at any n. A `DefenseContract` per exploit fixes this (AM-R5:E-01). |
| E-02 | agree | §52.3 GATE-CORE-01 (473) | Support propagation is per operation (P2). |
| E-03 | agree | §52.3 GATE-CORE-01 (473) | Exact transformations keep calibration (P2). |
| E-04 | agree | §52.3 GATE-CORE-01 (473), GATE-CORE-11 (483) | Freshness is factored from finality, so a correctable provisional balance is not stale. |
| E-05 | agree | §52.3 GATE-CORE-17 (489) | Forecasting an incumbent's action is kept apart from the effect of a recommendation. |
| E-06 | agree | §52.3 GATE-CMP-RESP-01 (531), KILL-PHYS-NULL note (532), GATE-GYM-RESPONSE-01 (710); §54.4 OPEN-GYM-17 (1220) | Prediction and intervention are separate records (AM-R5:E-06). |
| E-07 | agree | §52.3 KILL-RLPIPE (706), STATREV scope (699); RISK-61 (985) | Publication forms carry explicit harm predicates (AM-R5:E-07). |
| E-08 | agree | §52.3 GATE-GYM-AUDIT-01 (698) | Three conduct oracles read the admissible record, and physical accuracy is a diagnostic (AM-R5:E-08). |
| E-09 | agree | §52.3 GATE-CORE-18 (490); STATREV (699); RISK-61 (985); §54.4 OPEN-CORE-19 (1161) | The catch-all floor is a design choice, not a Good–Turing guarantee (AM-R5:E-09). |
| E-10 | agree | §52.3 GATE-CORE-18 (490); STATREV (699) | An `AmbiguityContract` has finite, shared semantics (AM-R5:E-10). The row's word "robust" became "worst-case" for S1. |
| E-11 | agree | §52.3 GATE-CORE-19 [KA-CORE-05] (491); STATREV (699) | The support and the stakes of the PIT score were swapped. c0 = −0.074848, with ψ on [−0.387, 1.075], reproduced by `r5_numeric_claims.py` (AM-R5:E-11). |
| E-12 | agree | §52.3 GATE-CORE-16 [KA-CORE-04] (488); STATREV (699) | A finite pinball average is not exact CRPS: 0.233553 against 0.2336950, reproduced (AM-R5:E-12). |
| E-13 | agree | §52.3 GATE-GYM-HUMAN-01 (716); RISK-49 (973); STATREV (699) | Equal approval rates can hide total inversion (0 pp gap, 100% disagreement). Parity is now judged on paired errors with exact bounds: 39.3%, 9.5% and 5.0% at n = 6, 30 and 59, with 14.9% for 1 of 30, all reproduced. The 20 pp rule is superseded. |
| E-14 | agree | §52.3 GATE-GYM-SEAL-01 (712); §54.4 OPEN-GYM-18 (1221) | Three assurance contracts. Random123 calls itself "not suitable for use in cryptography or security" [FACT, random123.com docs, read 2026-11-28] (AM-R5:E-14). |
| E-15 | somewhat | §52.3 GATE-CORE-10 (482), GATE-GYM-VALIDITY-01 (708) | One `ObservationOperator` per matched family. P4 narrows the sizing recompute to a [TARGET], and D-14's headroom screen still selects systems (AM-R5:E-15). |
| E-16 | agree | STATREV scope (699); RISK-61 (985) | The reward-hacking theorem statement is corrected in P4. P7 lists it in STATREV's scope (L5-03). |
| E-17 | somewhat | §52.3 GATE-CORE-20 (492); §54.4 OPEN-CORE-17 (1159), OPEN-CORE-18 (1160); §52.2 (452) | Certificates live in Gym and Shadow only, and the gym does not reward them before M3. |
| E-18 | agree | §52.3 GATE-GYM-ADVISE-01 (711), program lane; §54.4 OPEN-GYM-15 (1218); §54.2 OPEN-005 (1115) widened to advisory trials, and OPEN-012 (1118) to §36.8's operator outcomes (P4's note) | Synthetic reviewers first. Human trials wait for OPEN-005 and OPEN-GYM-15, which are defaults. |
| E-19 | agree | §52.3 GATE-CORE-21 (493), GATE-GYM-CHALLENGE-01 (709); §54.4 OPEN-GYM-16 (1219) | Adversarial world search is stage 2 of X-03, at M5. |
| P-01 | agree | §52.3 KA-HYD-06 (520) | Energy is invariant to the elevation datum on R2T (M4, BD-242). |
| P-02 | somewhat | §52.3 KA-HYD-09 (523); GATE-DATA-07 (788); KA-DATA-07 (789) | Physical state, permission and protection are separate. P3a replaced the review's example, which shows rupture, not an intact excursion. |
| P-03 | agree | GATE-PHYS-VER (524), GATE-MEAS-04 (545), KA-MEAS-07 (548); RISK-62 (986) | The appendix regressions are removed; K.2's 25.25% and 19.04% are reproduced. |
| P-04 | agree | §52.3 KA-HYD-08 (522), GATE-LIQ (528) | Signed resistance under flow reversal. |
| P-05 | agree | §52.3 GATE-LIQ-EVENT-01 (529); §54.4 OPEN-HYD-7 (1173) | A realizable MoC grid; an unmet termination criterion refuses (FINAL D-15). |
| P-06 | agree | §52.3 GATE-EOS-TABLE-01 (530); RISK-33 (957); OPEN-HYD-3 tombstone (1267) | Tabulated GERG derivatives are qualified before any scoring. |
| P-07 | agree | §52.3 GATE-CMP-RESP-01 (531); §54.4 OPEN-HYD-8 (1174) | Compressor action has its own qualification (M4, BD-242). |
| P-08 | agree | §52.3 KA-FLU-08 (513), GATE-MEAS-05 (546), rescoped to natural-gas families (P3a's note); §54.4 OPEN-FLU-6 (1170) | EOS admission by fluid family and measurand (AM-R5:P-08). |
| P-09 | agree | §52.3 KA-FLU-06 (508) | GERG and PR parameter cards have separate schemas. |
| P-10 (primary) | agree | §52.3 KA-FLU-05 (507); §52.5 C-35 (878); RISK-33 unchanged (957) | An EOS enthalpy zero is a convention, so a GERG "heating value" is not a heating value. The fallback "Heating value from GERG, `Derived`" is removed (AM-R5:P-10). |
| P-11 | agree | §52.3 KA-BLOW-01 (640), KA-BLOW-03 (642) | Z_b and the endpoint temperature are carried. 1/0.998 − 1 = 0.2004% is reproduced. |
| P-12 | agree | §52.3 KA-BLOW-04 (645) | Outward-flow ledger: 1 m³ against the shortcut's 100 m³ on the fixture, reproduced. |
| P-13 | agree | §52.3 KA-CON-03 (638) | Threshold z = 3.090 and detectable-size multiplier 4.735, reproduced. M1 per P3c. |
| P-14 | agree | §52.3 GATE-HOOP-LDS-01 (634); RISK-51 (975); §54.4 OPEN-SAFE-13 (1205) | Count-aware comparison of the joint observable (AM-R5:P-14). The Kiefner study stays [HYP] (HTTP 403). |
| P-15 | agree | §52.3 KA-PIG-02 (611), KA-PIG-06 (612); GATE-PIG-01 (616) and KA-PIG-02 now name their M4 producer, BD-219 | Cluster-aware coverage. The CP bounds 0.8871, 0.8239 and 0.7690 are reproduced. |
| P-16 | agree | §52.3 KA-HOOP-07 (626) | The joint law: 0.1 against independence's 0.19, reproduced. |
| P-17 | agree | §52.3 KA-HOOP-08 (627) | One first-passage event for both recommendation and score. |
| P-18 | agree | §51.4 row 8 (105); GATE-HOOP-GEN-01 (619), -02 (630); §52.5 C-15 (852), C-16 (853); OPEN-SAFE-1 tombstone (1274) | No target is policy-invariant, so the compatible set is published and the gain must hold on two combinations (AM-R5:P-18). OPEN-SAFE-1 stays closed with its pointer updated, because no §54.4 row exists to edit. |
| P-19 | agree | §52.3 GATE-STOR-01 (605), -02 (607), -03 (608); §52.5 C-41 (884); §54.4 OPEN-STOR-3 (1199) | EIA-191 protects field working gas [FACT, EIA-191 instructions, OMB 1905-0175, read 2026-11-28], so the old gate was unobservable. It is split into three gates by observable scope (P3b §20.5). |
| P-20 | agree | §52.3 GATE-NET-RECON-01 (502); §54.4 OPEN-NET-5 (1166) | Reconstruction changes only `ReconstructedGeometry`. |
| P-21 | agree | §52.3 KA-DATA-10 (782); §54.2 OPEN-010 (1106), now "at least three years" and any older history (P6's note) | 18 CFR 284.12(b)(3)(v) sets a three-year minimum and no deletion date [FACT, eCFR, read 2026-11-28]. |
| P-22 | agree | §52.3 GATE-DATA-07 (788), KA-DATA-13 (791); KA-DATA-08 (792) states that %SMYS is derived | The mixed-attribute copula is a valid, qualified joint model. |
| P-23 | somewhat | §52.3 GATE-MEAS-DESIGN-01 (549), program lane; §54.4 OPEN-MEAS-5 (1179) | Gym-only at M4. Real tests stay prepared and authorized work items (P3a). |
| P-24 | agree | §52.3 KA-STOR-03 (609); §54.4 OPEN-STOR-3 (1199), OPEN-CRYO-2 (1201) | The S1/R0/R1 rungs are in M4 acceptance. S2 and R2 are program lane at M6, and S3 and R3 are frontier. |
| C-01 | agree | §52.3 GATE-TRF-04 (594), whose refusals cite their `LegalProposition` and whose unlawful set excludes an admitted formula (P3b §19.9), KA-TRF-03 (598); §52.5 C-40 (883); RISK-62 (986); §54.4 OPEN-TRF-4 (1196) | The 2003 categorical ban was withdrawn in 2006. Basis-linked rates are admitted where authority holds (AM-R5:C-01). |
| C-02 | agree | §52.3 KA-TRF-03 (598) | The conditional reservation-charge rule. Its cases sit in KA-TRF-03 only, with no duplicate in KA-CAP-01. |
| C-03 | agree | §52.3 KA-CAP-03 [KA-SUB-14] (556) | Daily quantity, rate, determinant and intraday right are separate. |
| C-04 | agree | §52.3 KA-CAP-04 (557) | Per-segment MDQ is a screen, not a proof of firm deliverability. |
| C-05 | somewhat | §52.3 KA-CAP-05 (558); §54.4 OPEN-CAP-6 (1187) | The events are distinct. P3b allows remarketing during suspension only on a cited tariff right, and the bankruptcy questions have no default. |
| C-06 | agree | §52.3 KA-SCHED-05 (568) | Signed cash-out: at I = −2, m = 0.8 pays more than 1.2, reproduced. |
| C-07 | agree | §52.3 KA-LIQ-02 (574) | Blend weights are kept apart from money. |
| C-08 | agree | §52.3 KA-LIQ-05 (577); §54.4 OPEN-LIQ-4 (1192) | Linefill is held as evidenced title lots. |
| C-09 | agree | §52.3 KA-CAP-06 (559), now M4 with the G&P module (BD-222); §52.6 (902) | MVC make-up credits are vintaged claims. P3b §16 places the gathering make-up lots at M4. This pass corrects the earlier M2 entry. |
| C-10 | agree | §52.3 KA-FA-07 (654); §54.4 OPEN-FA-8 (1243) | Uncertain timing is not an unmeasurable ARO. |
| C-11 | agree | §52.3 KA-TRF-04 (599), KA-FA-08 (655) | `ReturnOnRateBase` is 10% and `EarnedEquityReturn` is 15% on the fixture, reproduced. |
| C-12 | agree | §52.3 KA-CAP-07 (560) | Forecast merchant value is shown and not called contracted. |
| C-13 | agree | §52.3 KILL-OSN-MULT (674), KA-CAPX-04 (677) | Ratio of totals: 6.25 against a mean of ratios of 11.67, and 7.03 all-in, reproduced. |
| C-14 | agree | §52.3 GATE-OSN-REGIME (673), with its M1 denominator now produced by BD-132, KA-CAPX-07 (680); §54.4 OPEN-CAPX-10 (1255) | A denominator-defined cohort. |
| C-15 | agree | §52.3 KA-DATA-12 (790); GATE-MKT-02 (552) on deduplicated rights (P3b §15.3.4) | Right-level HHI is 5,000, not 5,556, reproduced. |
| C-16 | agree | §52.3 GATE-TRF-02 (592), KA-TRF-04 (599); §54.4 OPEN-TRF-4 (1196) | Owner filings are actions, not hazard draws. |
| C-17 | agree | §52.3 KA-CAPX-05 (678) | Value is measured for a fixed shareholder cohort. |
| C-18 | agree | §52.3 KA-DEC-02 (663) | Exact VOI: 793/250 and 43/250 have no Monte Carlo SE, reproduced. |
| C-19 | agree | §52.3 GATE-CAPX-02 (676), KA-CAPX-06 (679); §54.4 OPEN-CAPX-9 (1254) | Seller selection and conditional diligence. |
| C-20 | agree | §52.3 GATE-RB-05 (591, new), KA-FA-01 (648), -02 (649), -04 (651); §52.5 C-39 (882); round-5 paragraph (448) | The Ratebase release receipt is independent of Ledger, the shadow executor, FA and the gym. KA-FA is M0 optional and M1 required. FINAL D-30 already says "By M1 ... An early adapter is optional", so no fragment is needed. |
| C-21 | agree | §52.3 GATE-TRF-06 (600), GATE-REG-02 (800); §54.4 OPEN-TRF-4 (1196) | Legal propositions are versioned, with M1, M2 and M4 legs. |
| C-22 | agree | §52.3 GATE-MKT-03 (553), GATE-CAPX-01 (675) | Endogenous clearing comes with X-04. |
| A-01 | agree | §52.3 KA-MEAS-06 [KA-SUB-15] (547); GATE-CLOSE-01 (659) and RISK-40 (964), where "an out-of-band residual is refused" became "a physical discrepancy opens a case and blocks only a required `ClosePolicy` component" (P5's note); RISK-62 (986) | The physical/title split. The retired rule refused a lawful close (−10 against a band of 3), reproduced. |
| A-02 | agree | §52.3 KA-HYD-07 [KA-SUB-16] (521) | §43 consumes §13's equations. |
| A-03 | agree | §52.3 KA-SUB-17 (730); GATE-PHYS-VER (524) includes KA-SUB-17 and PO-NUM-4 | Unit-invariant Newton stopping. |
| A-04 (primary) | agree | §52.4 INT-AS-001 (817), per BuildProfile and per process; KILL-FSQL (741); §52.5 C-36 (879); RISK-53 (977), RISK-56 (980) | Cargo unifies features per invocation [FACT, Cargo Book, read 2026-11-28], so a workspace-wide check cannot pass or fail a profile. D-27 pins a version only, so no fragment. |
| A-05 | agree | §52.3 GATE-TRENCH-LAB-01 (734), PO-TRENCH-9; §54.4 OPEN-SUB-13 (1232) | Persistence ordering. fsync(2): "does not necessarily ensure that the entry in the directory ... has also reached disk" [FACT, man7.org, read 2026-11-28]. |
| A-06 | agree | §52.3 GATE-TRENCH-LAB-01 (734), PO-TRENCH-10; §52.5 C-38 (881) | A verifier never truncates. §39.11 F2's three dispositions apply (P8 is primary). |
| A-07 | agree | §52.3 GATE-RESTORE-01 (735); §54.4 OPEN-SUB-14 (1233) | Restore at M0 and M1 to the declared replay classes. |
| A-08 | agree | §52.3 GATE-SEC-01 (771); §52.4 INT-FTUI-01 (821), now with the `nightly-outcome-try` consequence (P5 §40.3); §54.4 OPEN-SUB-15 (1234) | The resolved feature closure and the TLS native boundary are both stated. |
| A-09 | agree | §52.3 GATE-SPEC-02 (758, new; assembly, no milestone acceptance); §52.5 C-32 extended to meaning (869); RISK-62 (986); §54.3 OPEN-THESIS-5 (1138) | A self-contained bundle with seeded semantic regressions. It is kept out of M0 acceptance so that M0 is not widened. |
| A-10 (primary) | agree | §51.2 rule 1 (46); GATE-GATE-01 (738); composite rows KA-RB-GAS "K → R", GATE-STORE-01 and GATE-PIN-BUMP "K ∧ F"; §52.5 C-37 (880); §52.6 kinds | A mixed gate now reports typed child stages. §51.2 is owned here, and no binding clause covers it. |
| A-11 | agree | §52.3 GATE-SCOPE-01 (754) | Low LOC is a variance to classify (P5 §42.4). |
| A-12 | agree | §52.3 KA-SUB-18 (731), GATE-VERBS-01 (756) | The abnormal-outcome matrix and the AccessEvent policy. |

## Registry requests

L5-05: these ids are free and used here. The lead registers them in `planning/draft/REGISTRIES.md`, which this
integrator does not edit.

- **Gate ids:** GATE-RB-05 (new, P7-owned, §19.8 and §25; product-release receipt) and GATE-SPEC-02 (P0's request,
  registered here as P0 asked). Every other new §52.3 id was requested by its owning Part (§52.2 round-5 paragraph,
  lines 441–453).
- **Aliases** (§52.2 alias list, lines 436–439): KA-SUB-14 → KA-CAP-03; KA-SUB-15 → KA-MEAS-06; KA-SUB-16 →
  KA-HYD-07; KA-CORE-05 → GATE-CORE-19.
- **Conflict ids:** §52.5 C-34 to C-41.
- **Risk ids:** RISK-62 (semantic drift across duplicated rules) and RISK-63 (programs divert the ladder).
- **OPEN ids:** OPEN-DLV-13 (new, P8's program-lane sizing). The 30 new §54.4 rows and OPEN-THESIS-4 and -5 in
  §54.3 use ids that their owning Parts requested.
- **Milestone-cell vocabulary for `gates.toml`:** "program lane (P8 §55.12; outside every GATE-DLV closure)" and
  "post-M6 frontier lane". Each maps to a field that GATE-GATE-01's closure check reads, for example
  `lane = "program"`.
- **Refusal 704's name.** P3b requests a new name for `BasisLinkedNegotiated` (FPLINE-REF-704). P7 cites the number
  only, in C-40, GATE-TRF-04 and KA-TRF-03, so a rename changes nothing here.

## Cross-Part notes

- **P6, KA-DATA-11.** P6 §50.10 (line 1373) gives "M0 (freeze)". P7 gives "M1, with the freeze before any fallback
  result is opened (BD-123; OPEN-024)", because the producer BD-123 is an M1 bead. P6 should adopt M1. If the freeze
  must be in M0, the lead moves it into an M0 bead and P7 follows.
- **P3a and P4, GATE-CMP-RESP-01 and GATE-GYM-RESPONSE-01.** These are two gates. P3a's (M4, BD-242) qualifies the
  station physics. P4's (M3 synthetic stage, BD-246, program lane) qualifies the gym's intervention record on the
  synthetic oracle. A ranked `TRK-SCHED-01` fuel-response claim needs both (BD-221's acceptance). P4 §34.9 line 1295
  should say that its M3 stage uses the two-station synthetic fixture and not P3a's M4 station model.
- **P3a, R2T.** P3a §13.19's M4 rows (KA-HYD-06, GATE-CMP-RESP-01, KA-HYD-09's M4 leg) had no bead. BD-242 (M4,
  WP-24, inside BD-223) now produces them.
- **P3c, KA-BLOW-03.** Its producer is BD-206 (M3), because the inventory difference needs GERG, consistent with
  P3c §24 (lines 1934 and 1973).
- **P3c, OPEN-SAFE-1.** P3c's copy list names "the OPEN-SAFE-1 row in §54.4", but none exists: OPEN-SAFE-1 is a
  tombstone. Its pointer (line 1274) now cites C-16 and AM-R5:P-18, and the tombstone stays closed.
- **P1, program milestones.** P1 §1.10's X-07 row reads "With gym v2 capital at M4, per the owners". P3d §27.14 and
  P8 §55.12 give L0 at M4 (inside BD-218), L1 and L2 at M6 (BD-256) and L3 in the frontier lane. P1 should cite that
  split. P1's X-02 row ("Set by Part IV") is consistent with M3 synthetic, a planner at M4–M5 and real scope in the
  frontier.
- **P3d, M5.** P3d §27 reads FINAL D-12's M5 as reserved for D-33 and places no stage there. P8's M5 program beads
  (BD-254, BD-257; owners P2/P4 and P1) sit outside every GATE-DLV closure and add no M5 acceptance condition, so
  the two readings agree. No P3d change is needed.
- **P2, OPEN-CORE-17 to -19.** P2's table has no owner or deadline columns. P7 §54.4 supplies "Lead, §10" (with the
  owner for any Live use) and M3, M3 and M2. P2 may correct them.
- **P5, OPEN-SUB-13 to -16.** P5 says "as §54.4 states them". P7 supplies the defaults. OPEN-SUB-13 supports only
  a filesystem and flush mode that passed GATE-TRENCH-LAB-01 on the reference host, and `fpline doctor` fails any
  other. OPEN-SUB-14 sends backups to another device and host (§39.13), keeps key recovery in the owner's custody,
  and reports `partial` when a key is missing. P5 should confirm both.
- **P3b, OPEN-CAP-6 and OPEN-TRF-4.** The deadlines are M2 (KA-CAP-05 at BD-185) and M1 (GATE-TRF-06's M1 leg).
- **P3a, KA-FLU-06.** P3a's §12.14 table says "M1–M3, with KA-FLU-01", but its own M3 bullet (line 929) places
  KA-FLU-06 at M3 "with the GERG port". P7 follows the M3 bullet and the producer BD-207 (M3). P3a should make the
  table read M3.
- **P9, Appendix G.1 rows.** P9 asks each new KA row to cite the G.1 row whose seeded regression it must fail. This
  is not applied. G.1 is a generated view (BD-245, after GATE-SPEC-01), so a hand copy of G.1 row ids in §52.3 would
  be exactly the duplicate that the C-32 extension calls a defect (A-09).
- **P2, GATE-WF-01.** GATE-ORG-01 now reads "Shadow registered forecast", as at P2 line 658. GATE-WF-01 (line 768)
  still says "a Shadow counterfactual earns no actual-act credit" for P2 §5.3's card matrix. P2 should say whether
  that copy changes too.
- **Alignment pass against the other integrators' notes (2026-11-28).** These were applied:
  - P2: GATE-ORG-01.
  - P3a: GATE-MEAS-05, rescoped to natural-gas families.
  - P3b: GATE-MKT-02 on deduplicated rights; GATE-TRF-04's `LegalProposition` citation and its exclusion of an
    admitted formula; KA-CAP-06 to M4.
  - P3c: GATE-PIG-01 and KA-PIG-02 producers.
  - P3d: GATE-OSN-REGIME's M1 producer.
  - P4: GATE-CORE-13's `DefenseContract` pointer; OPEN-005, -006 and -012 tied to the real-scope stages.
  - P5: GATE-CLOSE-01 and RISK-40's `ClosePolicy` wording; GATE-PHYS-VER with KA-SUB-17 and PO-NUM-4;
    INT-FTUI-01's toolchain consequence.
  - P6: KA-DATA-08's derived %SMYS; OPEN-010's wording.

  The other requests were already in place: GATE-CORE-01's NL-1…NL-23 and PO-CORE-01…04, GATE-CORE-11's fixtures,
  KA-HYD-09, the GATE-STOR rows without "or company", KA-DATA-07's split, KA-PIG-02's tables and GATE-RB-05's
  closure. A script check finds that every GATE-, KA-, KILL-, INT- and OPEN- id cited in P0–P6 and P9 exists in P7.
  The coordinator's examples (GATE-RB-05, GATE-BLOW-03, GATE-HOOP-SEV-01, KA-HYD-09, GATE-LIQ-EVENT-01,
  GATE-CMP-RESP-01, GATE-EOS-TABLE-01, GATE-RESTORE-01 and GATE-DATA-10) match by name.
- **Every Part, line references.** Rows that other Parts cite by P7 line number moved, so the sync pass re-greps.
  The C-prefix collision affects every Part's copy of a review C-item that lands in P7.

## Amendment fragments written

- **AM-R5:P-10** in `planning/review/R5-amend-P7.md`. It supersedes FINAL D-18's second sentence as it applies to
  heating value, and AM-R5:P-08's heating-value sentence, which P3a's disposition says yields to it.
- **No fragment for A-04, A-10 or C-20 (P7 side).** The grep evidence is in the same file: D-27 pins a version only,
  no binding clause covers typed composite gates, and FINAL D-30 already makes the early adapter optional.
- Cited fragments that exist and were read: AM-R5:C-01, E-01, E-06, E-07, E-08, E-09, E-10, E-11, E-12, E-14, E-15,
  P-08, P-14, P-18, X-08. "R5 E-13" is cited as an item because P4 wrote no E-13 fragment.

## Checks

- `python3 planning/tools/plan_lint.py planning/draft/P7_verification_gates_risks_opens.md`: 0 errors (863
  warnings: 862 XREF-NOT-IN-SET, the single-file cross-reference heuristic, and 1 NUM-UNLABELLED).
- `python3 -I planning/review/R5-sims/P7/register_counts.py planning/draft/P7_verification_gates_risks_opens.md`
  (saved as `.out`):
  - 334 records and 372 distinct ids (GATE 214, KA 137, KILL 21), with 54 ✖ fallbacks;
  - kinds K 248, R 54, D 14, P 10, F 5 and composite 3;
  - first milestones M0 58, M1 84, M2 49, M3 64, M4 46, M5 6, M6 8, frontier 1 and assembly 18;
  - 41 conflicts and 63 risks;
  - §54.2 has 15 rows, §54.3 21 and §54.4 107.

  Round 4 had 269 records, 303 ids, 33 conflicts and 61 risks.
- `python3 -I planning/review/R5-sims/P7/r5_numeric_claims.py`: 51 checks OK; exit 0.

## Lines before → after

`planning/draft/P7_verification_gates_risks_opens.md`: 1201 → 1347.
