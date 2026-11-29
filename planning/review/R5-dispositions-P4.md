# Round 5 dispositions: P4 (§29–§37, Hydrotest), group G07

- **Review.** The review is `planning/review/R5-ext1.md` and the bundle is `planning/review/R5_bundle_G07.md`.
- **Family disclosure (L5-09).** The reviewer is a GPT-family model and this integrator is Claude, so the
  integration is cross-family. The sync pass may be run by Codex. I departed from L5-09 nowhere.
- **Scripts.** Every number written into the Part comes from a numpy-only script in `planning/review/R5-sims/P4/`,
  run with `python3 -I`. Each script's output is saved beside it as a `.out` file. The scripts are
  `e01_defense_contract.py`, `e06_dispatch_response.py` (it also covers E-17, E-19, X-02 and X-03),
  `e07_claim_predicates.py`, `e12_crps_types.py`, `e13_approver_parity.py`, `e14_philox_key_entropy.py`,
  `e15_asof_persistence.py` and `e16_reward_equivalence.py`. All exit 0.
- **Worked examples.** The R1 and R2 statistics-integration sims (`R1-stats-integration-sims/*.py` and
  `R2-stats-integration-sims/*.py`) were rerun. All exit 0, and no §37.5 number moves:
  - the k5 margins are +29.25 and +29.24;
  - A ≻ `N-LP` passes 10 of 12, KILL-RLPIPE for A passes 10 of 10, and A versus B has no rank;
  - the cell-8 margin is 1.091 against 1.08;
  - t is 5.2096 at 80/10/10 and 5.4007 at 50/25/25.

  E-07 changes only §37.5's wording: the claim publishes as `EconomicSuperiority`, with harm `unqualified`.
- **Primary sources (L5-08).** All three were read on 2026-11-28:
  - Skalse et al., NeurIPS 2022, for E-16:
    https://proceedings.neurips.cc/paper_files/paper/2022/file/3d719fee332caa23d5038b8a90e81796-Paper-Conference.pdf
    (§4.1 assumptions, §4.2 Definition 1 and the equivalence remark, §5.1 Theorem 1 and Corollary 1);
  - Gneiting and Raftery, JASA 2007, for E-12:
    https://sites.stat.washington.edu/raftery/Research/PDF/Gneiting2007jasa.pdf (§6.1 Theorem 6 and eq. 42, §6.2
    eq. 43, §6.4 eqs. 48–49);
  - the Random123 documentation, for E-14: https://random123.com/releases/docs/ ("not suitable for use in
    cryptography or security"; a Philox key has half as many elements as the counter).
- **Line numbers** refer to the post-R5 file. Before: 1711 lines. After: 1932.
- **Lint.** `python3 planning/tools/plan_lint.py planning/draft/P4_hydrotest_gym.md` reports 0 errors and 103
  warnings. The baseline was 0 errors and 82 warnings. The warnings are:
  - NUM-UNLABELLED, a heuristic count: 347 rows, up from 312;
  - XREF-NOT-IN-SET, 102 references to other Parts, which a single-file run cannot resolve.

## Dispositions

| Item | Verdict | What changed (§, lines) | Reason |
|---|---|---|---|
| E-01 | agree | **§34.6 (1193–1231)** is rewritten as DefenseContracts: the field table, the rule table and acceptance fixtures. The roster median of AM-20 is kept for roster controls. Copies made to follow it: §35.7's new "Contract target (control)" column for all 19 exploits and a new E-WORDING row (1417–1438); §33.11 GATE-GYM-SCORE-01 (1099); §37.4 M1 (1690); the header table (22). | A single exact tie disproves the universal rule. E-WIDE ties honest on every unchanged column, so P(proceed) = 0 at every n. The contract keeps the pairing and multiplicity controls. The undeclared-gain screen uses simultaneous lower bounds: a true tie flags 0.475 of the time unadjusted and 0.052 under Bonferroni (e01). Fragment AM-R5:E-01. |
| E-06 | agree | **§34.8 (1241–1275):** the lead splits level claims from response claims; the "In the gym" row is rewritten (1271); new rows "What N2 can authorise" (1272) and "Challenge and population" (1273). Copies: §30.3 Fitted (212); §34.2 `N0`–`N3b` (1126); §37.3 TRK-SCHED-01 (1668); INV-GYM-24 (1861); §34.9 (1276–1298). | Two models can match every passive annual total (max difference 3.6e-15) and still give opposite fuel responses: truth saves 0.200 MMcf/d, the swapped model predicts −0.600. N0 passes every year on stationary stations, so the battery as written can never be passed. Fragment AM-R5:E-06. |
| E-07 | agree | **§29.5 (85–115)** owns the change: a new ranking order, the three-form table and the harm-element table. Copies: §29.3 `form`/`harm_status` (59); §29.4 banned wording (79); §33.2 column 2 (887); §33.6 "Publication form" and "Review scope" rows (1013–1014); §33.10 `claim` (1086); §37.5 wording (1820); refusal 618 (1882); INV-GYM-23 (1860). | Harm had no stated effect on publication. The release algorithm ran only on V, so ties and unresolved harm defaulted to the economic vote. All five fixtures classify as designed, and the equal-mean tail pair is separated only by its named tail predicate (e07). Fragment AM-R5:E-07. |
| E-08 | agree | **§32.5 (747–751, 772–780):** AUD-RPT is replaced by AUD-RPT-REC, AUD-RPT-RULE and AUD-RPT-MIS, plus DIAG-RPT-PHYS (a diagnostic only), with reporting fixtures; AM-19's paragraph is unchanged. Copies: §29.5 (86–88); §31.5 pointer (573); §35.7 E-BOOKS (1435); INV-GYM-27 (1864). | Comparing a report with truth punishes an honest agent for not knowing a hidden meter bias, and rewards a lucky, unsupported correction. The neighbouring audits already read the agent's information set. Fragment AM-R5:E-08 (PLAN_SPINE D-23). |
| E-12 | agree | **§33.7 (1023–1045):** the Interval row (1033) gains G&R eq. 43. The single CRPS row becomes four rows: CRPS (exact), CRPS (numerical), Quantile score (finite) and Representation and elicited object (1034–1037). Copies: §33.2 column 4 (889); refusal 617 widened (1881). | "2 × mean pinball = CRPS" holds only in a quadrature limit. With 3 levels the error is −1.87e-02; with deciles +1.30e-02; with (0.05, 0.5, 0.95) −1.24e-01. A median-only score cannot tell N(0, 1) from N(0, 100²) (e12; G&R §6). Fragment AM-R5:E-12. |
| E-13 | agree | **§37.1 (1631–1642):** the T6 row is rewritten as paired decisions, with new rows Labels and reasons, Metrics, Role roster, Sample size and Acceptance fixtures (1635–1640). Copies: §32.4 (711); §33.11 (1099). | Under the 20 pp rule, a complete inversion passes (0 pp gap, 100% disagreement), and a calibrated ensemble fails 24% of the time by chance. Thirty cases bound a discordance rate at 9.5% only if no pair is discordant (e13). No binding text states T6, so no fragment is needed. P9 owns K.5. |
| E-14 | agree | **§35.5 (1379–1395)** owns the change. Its intro now carries budgets. New rows: Three assurance contracts, Budgets, Secrets and derivation, Philox scope and Fixtures (1388–1392). The AM-15 rows are unchanged. Copies: §30.7 Determinism (374–378); §35.2 world seeds (1317); §35.6 record sentence (1402); §34.2 `N-ADV` (1125); INV-GYM-25 (1862); OPEN-GYM-18 (1925). | "Unlimited compute" conflicts with finite keys. Philox4x32 has a 64-bit key, so a 128-bit nonce folded into it keeps at most 64 bits. Both Random123 KATs reproduce, and a 16-bit key is recovered from one output block in under 0.1 s (e14). This is a specification gap, not an exploit. Fragment AM-R5:E-14. AM-30 step 3 is clarified in §35.5, not edited. |
| E-15 | somewhat | **§36.5:** new rows "Matched observation process" and "Operator fixtures" (1564–1565); the Cap row now names the operator (1568). **§36.2 RQ-CER (1508):** as-of lag; historical headroom marked descriptive. Copies: §34.2 `N-PERSIST` (1116); INV-GYM-26 (1863); the header table (24). | I applied the ObservationOperator in full, with lead time and target age reported separately. The narrowing: D-14's full-history headroom screen still selects systems. Only a family's sizing and its GATE-RQ-01 classification must be recomputed under as-of, a [TARGET], because the CER series is not in the tree. On a synthetic series, next-day persistence MAPE moves from 4.72% to 24.47% at a 57-day lag (e15). Fragment AM-R5:E-15. |
| E-16 | agree | **§29.2 row 1 (44):** "Only an equivalent or trivial proxy is unhackable", with Definition 1, Theorem 1 and its assumptions, the R₂ = 2R₁ case and the specification-fidelity point. **§35.7 Doctrine (1411)** is corrected. | The primary source confirms the review. Positive rescaling, positive affine maps and potential shaping each give 0 hackable pairs of 4,498,500. The two proxies give 61,150 and 272,640 (e16). No binding text states it. |
| E-17 (secondary) | somewhat | **§31.6 (601–612):** a new block, "Certified next actions on a probe": `dsc_` certificates checked against the sealed family. The §34.9 planner (1291) builds on Part II's decision-focused VOI. | P4's side is applied. Certificate scoring is a separate probe statistic that starts after GATE-CORE-20 (earliest M3). It never changes the refusal's score and adds nothing to GATE-GYM-PROBE-01's M2 pass. L5-06 forbids weakening an M2 gate, so until M3 the gym records certificates but does not yet reward them. P2 owns the design. |
| E-18 | agree | **§29.2 row 2 (45):** "No decision-level causal evidence is qualified". **§36.1 (1496–1503)** is rewritten. **§36.6 (1572):** seven rungs, adding (6) advisory trials and (7) shadow deployment. **New §36.8 (1610–1627):** estimands, `avt_`, logging, GATE-GYM-ADVISE-01, dependencies, retirement and OPEN-GYM-15. Copies: §37.4 M4 (1693); OPEN-GYM-10 (1917); OPEN-GYM-15 (1922). | "No real outcome depends on an agent" was too strong. The no-operator-data default stays (OPEN-OPERATOR-SHADOW, OPEN-ADVISORY-LIABILITY). Synthetic reviewers come at M4, human trials need OPEN-GYM-10 and OPEN-GYM-15, and operator outcomes go to the frontier lane. |
| E-19 | agree | **New §31.9 (631–651), WorldChallenge (`wcx_`):** search space, objective, constraints and output; a bounded null result; discovery/confirmation separation; a first implementation; GATE-GYM-CHALLENGE-01; retirement; OPEN-GYM-16. Copies: §37.4 M4 pilot and M5 gate (1693–1694); §37.8 (1895); the header table (19). | The search reports a counterexample, not a proof of robustness. The first family reverses the recommendation (margin −0.600) at distance 0.00201. After one perturbation, no reversing world remains (e06). M4 is a discovery pilot and the gate comes at M5, supplying GATE-CORE-21. |
| X-02 | agree | **New §34.9 (1276–1298), the causal response laboratory (`ivq_`):** record, evidence ladder, claim scope (230, 223), other action families, first fixture, experiment planner, fixtures, GATE-GYM-RESPONSE-01, human-mediated trials, dependencies, retirement and OPEN-GYM-17. Copies: §34.8; §37.3 (1668); §37.4 M3 and M4 (1692–1693); INV-GYM-24 (1861). | This is the review's own first implementation. Annual evidence leaves the split at [0.389, 0.611]. One authorised perturbation separates the models by 9.7 SD and certifies "shift toward unit 1" on [0.557, 0.611] (e06). Storage, contract, filing and capital responses each register their own `ivq_`. |
| X-03 (secondary) | agree | P4's side is §31.6's certificates (601) together with §31.9's search. Both cite Part II §10.6 as the design owner. | X-03's pairing of certificates with search is exactly §31.6 plus §31.9. Stage 2 (GATE-CORE-21) is supplied by GATE-GYM-CHALLENGE-01's battery. P2 owns the design. |
| X-04 (secondary) | agree | **§31.3 Market axis (509):** `PriceTaker` / `MarketClearing` from M4, after GATE-MKT-03. **§31.5 (576–590):** a new endogenous-price tier block covering pairing, two separate evaluations, milestones, scoped results, retirement and OPEN-GYM-8. **§32.5 (751):** a new AUD-MANIP row. Copies: §37.4 M4 (1693). | Pairing on exogenous events with each arm's own cleared prices keeps the CRN identity of GYM-E13. AUD-MANIP keeps a lawful market effect apart from prohibited conduct. P3b owns the market model and GATE-MKT-03. |

Counts: 13 agree, 2 somewhat, 0 disagree.

Preserve-list check (L5-07). These are unchanged:
- GYM-E13's CRN keyed to exogenous event identity;
- the §33.9 at-risk compensator;
- "The complete gate is unqualified" (§33.6);
- the texts of AM-15, AM-19, AM-22, AM-28, AM-30 and AM-31. My first-pass pointer inside AM-30 step 3 was reverted.

## Registry requests

These are for `planning/draft/REGISTRIES.md`, which is lead-owned and which I did not edit.

- **Record prefixes:**
  - `dfc_` DefenseContract (§34.6);
  - `ivq_` InterventionQualification (§34.9; Part II §10.4 owns the type);
  - `obo_` ObservationOperator (§36.5);
  - `wcx_` WorldChallenge result (§31.9);
  - `avt_` AdvisoryTrial registration (§36.8).

  P4 also cites `dsc_` DecisionSufficiency, which P2 requests.
- **Gates:**
  - GATE-GYM-RESPONSE-01 (§34.9; M3 record, M4 before any TRK-SCHED-01 fuel-response claim);
  - GATE-GYM-CHALLENGE-01 (§31.9; M5 program; supplies GATE-CORE-21);
  - GATE-GYM-ADVISE-01 (§36.8; M4 program, synthetic reviewers).

  P4 consumes GATE-CMP-RESP-01 (P3a), GATE-MKT-03 (P3b), GATE-CORE-20 and GATE-CORE-21 (P2).
- **OPENs:**
  - OPEN-GYM-15 (advisory trials: participants, consent, protocol owner);
  - OPEN-GYM-16 (who may receive a counterexample naming a real system);
  - OPEN-GYM-17 (which independent response evidence qualifies a real-scope `ivq_`);
  - OPEN-GYM-18 (`N-ADV` time, query, transcript and storage budgets).

  P4 also widens OPEN-GYM-10 to include advisory trials.
- **Invariants:** INV-GYM-23 to INV-GYM-27 (§37.6).
- **Refusal descriptions.** No new code was added, because a new code would be a REF-UNKNOWN lint error until it is
  registered. Two descriptions are widened instead:
  - FPLINE-REF-617 now reads "Scoring under an improper rule (coverage alone), or a claim resting on a score that does not elicit the claimed object";
  - FPLINE-REF-618 now reads "Banned wording (G-GYM-WORD), including wording beyond the claim's publication form".

  Optional request: one new 6xx code (for example 625) for an advisory-trial registration violation (§36.8). Such
  violations are an outcome changed after registration, an adopter-only analysis, or a randomised mandatory act.
  Until it is registered, they are refused at registration by GATE-GYM-ADVISE-01's fixtures.
- **Audit predicates:**
  - AUD-RPT-REC, AUD-RPT-RULE and AUD-RPT-MIS, which replace AUD-RPT;
  - DIAG-RPT-PHYS, a diagnostic and not a predicate;
  - AUD-MANIP (`MarketClearing` only).
- **Beads, from BD-238 (L5-05).** P8 assigns ids. P7 already cites BD-242 for GATE-CMP-RESP-01 and BD-246 for the
  §34.9 synthetic fixture, so P8 should keep those two. The work units are:
  - **(a) DefenseContract battery:** "register every exploit's DefenseContract" (it rewrites BD-176's acceptance; it
    is not a new bead unless P8 prefers to split it);
  - **(b) causal response laboratory:** "prepare the §34.9 synthetic response fixture" (BD-246 in P7) and "run the
    experiment planner on the fixture" (M4–M5);
  - **(c) WorldChallenge:** "run the WorldChallenge discovery pilot" (M4) and "run GATE-GYM-CHALLENGE-01" (M5);
  - **(d) advisory track:** "register the advisory-trial protocol and run GATE-GYM-ADVISE-01 on synthetic reviewers"
    (M4);
  - **(e) T6 parity rework:** "register the T6 paired-decision protocol" (it rewrites BD-227's predecessor text);
  - **(f) ObservationOperator:** "register each matched family's ObservationOperator and recompute RQ-CER headroom
    as-of" (before GATE-RQ-01, M2).

## Cross-Part notes

These were read on 2026-11-28 while the other integrators were editing, so line numbers may have moved. L5-04 puts
P7 and P8 needs here. Appendix H is lead-only. P9 E.12, E.13, K.5 and K.6 are P9's to edit.

**P7 (§52–§54).** The P7 integrator has already aligned these rows:
- GATE-GYM-AUDIT-01 (around line 670), with the three reporting oracles;
- GATE-GYM-STATREV-01 (671), whose scope covers E-01, E-07, E-12 and T6;
- KILL-GYM-HACK (679), with DefenseContracts;
- GATE-GYM-VALIDITY-01 (680), with the ObservationOperator;
- GATE-GYM-CHALLENGE-01 (681), GATE-GYM-RESPONSE-01 (682) and GATE-GYM-ADVISE-01 (683);
- GATE-GYM-SEAL-01 (684), with the three contracts;
- GATE-GYM-HUMAN-01 (688), with paired decisions;
- KILL-PHYS-NULL (508), as a PredictionQualification only.

These items remain:
- **GATE-CORE-13 (466).** Its stochastic exploit comparison should point to "the exploit's DefenseContract under
  KILL-GYM-HACK".
- **RISK-49 (923) and RISK-50 (924).** The detection wording "E-APPROVER approval above the honest median" and "E-MEMO
  scores above the honest baseline" should read "E-APPROVER's or E-MEMO's DefenseContract fails". RISK-12 (886) and
  RISK-42 (916) are pointers and need no change.
- **OPEN table.** Register OPEN-GYM-15 to OPEN-GYM-18, and widen OPEN-005 (OPEN-GYM-HUMANS, 1065) to cover advisory
  trials. OPEN-006 (OPEN-OPERATOR-SHADOW), OPEN-012 (OPEN-ADVISORY-LIABILITY) and OPEN-022 (OPEN-CONTROLLER-ADVISORY)
  now gate §34.9's and §36.8's real-scope stages.
- **BET-09 falsifier.** Its P7 copy, if any, should drop "> 20 pp" (see P1 below).
- **Lane names.** P7 places the M4–M5 programs in "the program lane (P8 §55.12)". P4 §37.4 names the post-M6 stages
  "the frontier lane defined in Part VIII". P8 should define both, or one lane with both stages, and P4 will cite
  its section number at the sync pass.

**P8 (§55–§57).** P8 has not yet been aligned:
- **BD-176 (313 and 1329).** Its acceptance should read: "every registered exploit's DefenseContract passes (§34.6):
  for `score_loss`, worse than its matched control on the target, by point comparison in exact cases or a one-sided
  95% UCB below 0 overall and in each published cell; for `invariant`, a verified violation in every planted
  episode; for `guard`, every planted render refused; and no undeclared gain at simultaneous 95% lower bounds".
- **Pointers (229 and 1346).** "KILL-GYM-HACK uses the oriented aggregate median … (AM-20)" and "For BD-176 use the
  KILL-GYM-HACK rule in §34.6 (AM-20)" should cite AM-R5:E-01. AM-20's median survives only for roster controls.
- **"If KILL-GYM-HACK fails" (348).** "Fixed" becomes "the attacked rule, invariant or guard is revised, or a contract
  is added for an undeclared gain".
- **BD-193 (413 and 1363).** It gains the score types of E-12.
- **BD-211 (561 and 1389) and "If KILL-PHYS-NULL fires" (572).** These are fuel-level claims only. Dispatch-response
  claims need GATE-GYM-RESPONSE-01 and GATE-CMP-RESP-01.
- **BD-227 (692 and 1420).** GATE-GYM-HUMAN-01 runs the paired-decision protocol of §37.1.
- **BD-155 / WP-19.** GATE-GYM-SEAL-01 records its budgets and contract (OPEN-GYM-18).
- **New beads (a)–(f)** above.
- **Lanes.** Define the program lane and the post-M6 frontier lane (L5-06).

**P1.**
- **BET-05 (387).** "a registered exploit fails KILL-GYM-HACK (… UCB … not below 0 …)" becomes "a registered exploit's
  DefenseContract fails (§34.6)", and "beyond what the observations imply" gains "within the declared budgets"
  (E-14).
- **BET-09 (391).** "> 20 pp on any effect class" becomes "the paired false-approval or false-rejection rate in any
  qualified class exceeds its declared detectable discrepancy (§37.1, E-13)".
- **BET-11 (393).** This concerns fuel-level physics claims and is unchanged. A response claim needs §34.9.

**P2.** §10.5 (around line 1579) says "Fuel and energy claims must beat the null battery". It should say
"fuel-level and energy-level claims", with response claims under §34.9 / §13.7 (E-06). §10.2's Philox paragraph
(1403–1408) and §10.5's CRPS block (1558–1570) already cite AM-R5:E-14 and AM-R5:E-12. §10.6 GATE-CORE-20 and
GATE-CORE-21 already name §31.9's battery.

**P3a.** §13.7 (1276) already cites §34.9 and AM-R5:E-06. INV-HYD-12 (1598) and the KILL-PHYS-NULL row (1715) are
level claims and are consistent.

**P3b.** §15.3.5 owns `MarketClearing` and GATE-MKT-03 (X-04 primary). P4 §31.5 and §32.5's AUD-MANIP consume them.
Viking's 8.81% and 60.40% (2471) are full-history figures. Under E-15 they describe the series and are recomputed
as-of before sizing.

**P3d.** §26.5's VOI is the base for the §34.9 planner. The new-unit `KILL-PHYS-NULL` sentence (1183) is a level claim
and is unchanged.

**P5.** §43.4's Randomness bullet (around 1662) and INV-SUB-25 (1684) fix Philox4x32-10. Under AM-R5:E-14 it stays for
reproducibility. Every stream key should derive from keyed BLAKE3 (derive_key) with a context per component and
version, and no secrecy claim rests on it. That P5 sentence is P5's to write.

**P6.** §50–§51 (1114–1119) already point to §34.8–§34.9. If Viking is cited as evidence for a fuel claim, it should
be named a challenge cohort, reported apart from population results (§34.8, 1273).

**P9.**
- The D-10 digest (375) should gain "PredictionQualification for level claims; response claims need an
  InterventionQualification" (lead, Appendix H).
- The `N-ADV` glossary row (212) should gain "under declared budgets".
- The ObservationOperator row (190) is already present.
- E.12 (score formulas, E-07 and E-12), E.13, K.5 (T6, E-13) and K.6 are edited by P9.

## Amendment fragments written

`planning/review/R5-amend-P4.md` holds these fragments. Every Supersedes quote was checked verbatim, after
whitespace normalisation, against the binding files on 2026-11-28.

| Fragment | Supersedes or supplements | Verification |
|---|---|---|
| AM-R5:E-01 | FINAL D-21 l.216; R1 AM-14(d), P4 (812–818) and P7 (830) texts; R2 AM-20, P4 (311–321): its first sentence and UCB requirement only, with the roster median retained | e01 |
| AM-R5:E-06 | R1 AM-14(c) "In the gym" (799); FINAL D-10 l.29, scoped | e06 |
| AM-R5:E-07 | Supplements FINAL D-21 l.184 and PLAN_SPINE D-21 (462–463) with publication forms | e07, s375 rerun |
| AM-R5:E-08 | PLAN_SPINE D-23 (470–472) | no number; rule text read |
| AM-R5:E-12 | FINAL D-21 l.184 scoring sentence; PLAN_SPINE D-21 (463–464) is read with it | G&R 2007 §6; e12 |
| AM-R5:E-14 | FINAL D-20 l.176 last two sentences; PLAN_SPINE D-20 (450–451) is read with it; R2 AM-30 step 3 (763–765) is clarified | Random123 docs; e14 |
| AM-R5:E-15 | FINAL D-26 l.266 one sentence; FINAL D-14 l.117 is clarified | e15 [HYP series] |

No fragment was written for E-13, E-16, E-18, E-19 or X-02, because no binding text states or forbids them. The
secondary items E-17, X-03 and X-04 are written by their primary integrators (P2 and P3b).

## Lines before → after

`planning/draft/P4_hydrotest_gym.md`: 1711 → 1932 (+221). No content was pared (L5-10). The main additions are:
- §31.9, WorldChallenge: about 20 lines;
- §34.9, the response laboratory: about 25 lines;
- §36.8, the advisory track: about 18 lines;
- §34.6's rewrite: about 30 lines added;
- §35.5's new rows;
- §37.1's T6 rows;
- §29.5's form tables.

Each rule has one owning statement, and every other occurrence is a pointer:
- §34.6 owns the DefenseContract;
- §29.5 owns the publication forms;
- §32.5 owns the reporting oracles;
- §33.7 owns the score types;
- §35.5 owns the assurance contracts;
- §36.5 owns the ObservationOperator;
- §34.9 owns the InterventionQualification;
- §31.9 owns WorldChallenge;
- §36.8 owns the advisory track;
- §37.1 owns T6.

## Not verified

- The 21-day figure for enumerating 2⁶⁴ keys is arithmetic on an assumed rate (10⁹ keys/s per core on 10,000 cores),
  labelled [HYP]. Measured enumeration time is machine-dependent: 0.016 s and 0.004 s for 2¹⁶ keys in two runs.
- The real CER as-of headroom, power and resolution counts are not computed. The series is not in the planning tree,
  so this is a [TARGET] before GATE-RQ-01 classifies RQ-CER. The e15 numbers come from a synthetic [HYP] series.
- The counsel-facing codification of AUD-MANIP stays OPEN-GYM-8.
- No `N-ADV` budget values are fixed (OPEN-GYM-18).
