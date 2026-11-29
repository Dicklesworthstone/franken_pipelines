# Round 5 dispositions: P2 (§6–§10), group G02

- **Review.** The review is `planning/review/R5-ext1.md` and the bundle is `planning/review/R5_bundle_G02.md`.
- **Family disclosure (L5-09).** The reviewer is a GPT-family model and this integrator is Claude, so the
  integration is cross-family. I departed from L5-09 nowhere.
- **Scripts.** Every number written into the Part comes from a numpy-only script in `planning/review/R5-sims/P2/`,
  run with `python3 -I`. Each script's output is saved beside it as a `.out` file. The scripts are
  `e02_support_coverage.py`, `e03_calibration_transport.py`, `e09_good_turing.py`, `e10_ambiguity.py`,
  `e11_pit_bounds.py`, `e12_crps_quantile.py` and `e17_decision_sufficiency.py`.
- **Worked examples.** The R1 and R2 statistics-integration sims (`R1-stats-integration-sims/*.py` and
  `R2-stats-integration-sims/*.py`) were rerun. All exit 0, and no P2 change moves a number in a worked example.
  E-11 changes labels only: the R2 probe already used the correct stakes.
- **Primary sources (L5-08).** Both were read on 2026-11-28:
  - Skorski, arXiv 2104.07029 §I.A, for E-09;
  - the Random123 documentation (random123.com/releases/docs), for E-14's Philox sentence.
  No other external fact was added.
- **Line numbers.** Line numbers refer to the post-R5 file. Before: 1473 lines. After: 1749.

| Item | Verdict | What changed (§, lines) | Reason |
|---|---|---|---|
| E-02 | agree | NL-2 now defers to a registered `TransformContract`, and the universal intersection is gone: §7.4 L756. New TransformContract block with six operators, a coverage rule and fixtures: §7.4 L784–807. 103 extended to invented coverage: §7.6 L881. 223 extended to unregistered transforms: L885. G-SUPPORT: §7.7 L927. PO-CORE-03 and INV-CORE-27: §7.8 L957, L967. §8.2 support carries `coverage{measured, imputed, missing}`: L1002. Crate row: L12. `transforms.toml`: L26. | One set rule cannot serve sums and products. Disjoint days sum over their union (805,000 Dth), an overlap counts once (2,412,000, not 3,213,000), a missing February leaves 337/365 measured, and flow × heating value needs shared hours (18 h) (`e02_support_coverage.py`). Unknown transforms still refuse, and the contract is implemented once in `fpline-claim`, as the review asks. |
| E-03 | agree | NL-4 becomes "calibration transports only by proof": §7.4 L758. Calibration-transport block with a CDF proof, fresh-qualification list and fixtures: L808–825. §7.2: the class order ranks provenance ceilings, not accuracy, and error properties move to the `calibration` record: L700–703. INV-CORE-28: L968. §8.2 `calibration` row: L1005. §10.6 `calibration_score`: L1592–1593. INV-CORE-25: L1703. | The PIT is invariant under any exact strictly increasing map, not only affine ones. psi→kPa gives max ΔPIT 9.9e-15. A log map keeps the PIT, but its CRPS ratio is not constant, so unit-bearing scores are recomputed. An uncertain heating value treated as exact covers 0.599 at 80%. A sum assuming independence covers 0.661 when ρ = 0.8 (`e03_calibration_transport.py`). The §7.2 refinement was applied as the review states it. D-10's intraday cap is untouched. |
| E-04 | agree | `ClaimState` axes (observability, knowledge, freshness, conflict, finality, visibility); first-blocking-axis display label; `stale` redefined; display rule: §7.3 L711–747. NL-5 per-axis composition: L759. G-EXEC: L924. PO-CORE-04 and INV-CORE-29: L958–961, L969. §9.5: provisional is current, a later vintage supersedes, and the three close stages have completion conditions: L1254–1268. GATE-CORE-11 carries the E-04 acceptance tests: L1335. | Correctability and staleness are different properties. The old text made a current provisional balance `stale` for months and blocked the business-day-10 close. Refusal codes 202, 206 and 207 keep their meanings. An expired verification still blocks its use (206). PPA semantics are unchanged. |
| E-05 | agree | The lifecycle branch is renamed `RegisteredForecast{fc_, estimand}` → `Resolved{score, resolution_state}`: §6.4 L135. Shadow disposition: L233–237. Example 6-A registers an `IncumbentActionForecast` and states what it cannot score: L259–263. Wording follows in §6.1 L35, §6.3 L106, §6.10 L584, §6.12 L630, GATE-ORG-01 L658 and §6.13 L665. New NL-23 "A forecast is not an effect": L782. 223: L885. §10.4 frozen field: L1447. L1500. Estimands block with five types, causal record fields, resolution states, the qualification split and GATE-CORE-17 fixtures: L1519–1551. INV-CORE-30: L1705. GATE-CORE-17: L1714. | A forecast of the incumbent's action scores a prediction, never the effect of an unexecuted recommendation. The review offered a rename or a subtype. I renamed the branch and kept `IndividualCounterfactual` as a separate estimand that needs intervention qualification. The gym's paired CRN contrast is `model_conditional` on its sealed world family. |
| E-09 | agree | §10.2 form 2: the floor is a documented design choice informed by a scoped estimate, with a FACT citation and an illustration: L1381–1392. §10.3 ReferenceClass record fields, ontology versioning, and surprise-selected versus all-exposure scoping: L1426–1440. G-UU: L923. INV-CORE-23: L1701. GATE-CORE-18: L1715. OPEN-CORE-19 (default none, so the flip margin applies): L1749. **AM-R5:E-09.** | Good–Turing is an estimator with error, not a floor. Splitting one mechanism moves n₁/N from 0.30 to 0.55. Under exact IID sampling n₁/N fell below M₀ in 49.5% of samples. A never-detected mass of 0.3064 stays invisible to a detected-only record (`e09_good_turing.py`). The source is Skorski §I.A. No binding clause exists; the fragment exists under L5-03. |
| E-10 | agree | §10.2 form 1 becomes an `AmbiguityContract` (`amb_`) with domain, integrability, shared-world coupling, objective and solver guarantee; dominance versus maximin; `Unbounded{cause}` (204); structural expansion: L1362–1380. Form 3 reports perturbation geometry: L1393–1395. G-UU: L923. INV-CORE-23: L1701. GATE-CORE-18: L1715. **AM-R5:E-10.** | At ε = 0.2, a is the maximin choice (4.0 against 1.8), yet the shared-world inf E[V_a − V_b] = −1.2. The closed form matches enumeration (2.86). Unbounded loss grows as εM (`e10_ambiguity.py`). Refusal 204 is reused, so no new code is needed. |
| E-11 | agree | The GasDayPit row is rewritten as one numerical contract: c₀ to 17 digits, score support, stake domains, u = 0 and u = 1 limits, inward margin and clip factors: §10.6 L1601. GATE-CORE-19 [KA-CORE-05]: L1716. Milestone: L1722. **AM-R5:E-11** supersedes R1 AM-10 (line 569) and R2 AM-25 (lines 529 and 535). | The support is [−0.387269, 1.074848) and the stake domain is [−0.930364, 2.582184]. The old label makes λ = −0.9 give a factor of −1.32. I added two findings beyond the review, both in `e11_pit_bounds.py`. At u = 0 or 1, and in binary64 wherever tanh saturates (\|z\| ≳ 6.26), a closed stake endpoint gives a factor of exactly 0, so the review's "nonnegativity at both boundaries" is not enough and the clip must sit strictly inside. c₀ = −0.07484806175927664 agrees with the review's value to 4e-17. |
| E-17 | agree | §10.6 heading: L1590. `DecisionSufficiency` (`dsc_`) block: world set, action set, constraints, value functional, lower advantage bound, unresolved set with separating partition, revocation and invalidation by digest: L1621–1637. Decision-focused VOI: L1638–1642. Worked example 10-D: L1650–1669. Qualification, dependencies, milestones (earliest M3), retirement and OPENs: L1671–1687. Verbs `sufficiency run\|show`: L1692–1693. INV-CORE-31: L1706. GATE-CORE-20: L1717. OPEN-CORE-17 and -18: L1747–1748. | On {bias, leak}, a1 is certified with a margin of 100 although the cause stays unidentified. EVPI for bias versus leak is 0 at 1 bit. Adding timing revokes the certificate and returns {a0, a1}. A no-crew constraint invalidates it (`e17_decision_sufficiency.py`). Cited from the existing flip-margin and VOI entries, so D-41's header is unchanged. L5-06 placement: separately gated, and no existing milestone acceptance depends on it. |
| X-03 | somewhat | The adversarial-world-search bullet: §10.6 L1643–1648. Stage 1 (finite enumerated world sets, M3) and stage 2 (search, M5): L1671–1680. Retirement: L1681–1684. GATE-CORE-21, fed by §31.9 GATE-GYM-CHALLENGE-01: L1718. OPEN-CORE-17: L1747. | **What differs.** Until M5, "the plausible worlds that reverse it" come only from the registered finite world set, not from a search. Stage 2 waits for Part IV's qualified WorldChallenge (§31.9) and its structural families. A null search result never strengthens or enlarges a certificate, and OPEN-CORE-17's default admits no search-expanded set. OPEN-CORE-18's default keeps certificates out of Live-advisory. The rest is applied as written: lower bound, reversing worlds, distinguishing observations, a counterexample as a result, a scoped null, and frozen challenge panels (611). |
| X-02 (secondary; P4 primary) | agree | §10.4 estimand block: offering and adopting a recommendation are different interventions; X-02's lab builds on the estimand types, and its qualification adds confounded selection, poor overlap and post-action covariates: L1542–1545. The certificate's unresolved partition feeds X-02's planner: L1638–1642. | P2's side is the types and the decision-focused VOI target. Part IV owns the laboratory, and P3a §13.7 owns action-response qualification. |
| E-12 (secondary; P4 primary) | agree | §10.4 frozen field "declared representation and elicited object": L1447–1448. §10.5 note on exact versus numerical CRPS versus a quantile score, citing AM-R5:E-12 and 617: L1565–1571. | CRPS(N(0,1), 0) = 0.2336949773 against a one-median score of 0. A nonuniform 100-level equal-weight grid gives 0.344 against an exact 0.4216 (`e12_crps_quantile.py`). §33.7 owns the schema. P2 states only the registration requirement, with no second copy of the rule. |
| E-14 (secondary; P4 primary) | agree | §10.2: Philox gives reproducibility, not secrecy (FACT, Random123 documentation). Secrecy rests on a per-stream key derived with keyed BLAKE3 from an OS-CSPRNG secret and sealed until commitment. A stream whose outputs are observable before the draws it predicts uses a cryptographic PRF. Cites AM-R5:E-14 and §35.3–§35.5: L1400–1409. | R2 AM-25 binds keyed-Philox jump randomisation, so I kept Philox and supplied the review's alternative, "a specific justified threat argument": the security rests on domain-separated keys, and each registration's stream is unrevealed until that registration commits. |
| E-19 (secondary; P4 primary) | agree | §10.6 certificate block cites §31.9 WorldChallenge (`wcx_`) for stage 2, keeps the discovery/confirmation boundary, and names GATE-GYM-CHALLENGE-01 as GATE-CORE-21's battery: L1643–1648, L1677–1680, L1718. | P4 §31.9 already cites P2 §10.6 as owner of the certificate and its world-set admission rule (OPEN-CORE-17). The two Parts now point at each other with one owner each. |
| P-23 (secondary; P3a primary) | agree | Decision-focused VOI bullet: the §14.19 experiment-design compiler consumes the same unresolved partition; a certificate applies when an action is already justified across W, and the compiler applies when it is not: L1638–1642. | This matches P-23's own complementarity sentence. P3a §14.19 owns the compiler. |
| C-01 (secondary; P3b primary) | agree | §7.6 index row: `704 BasisLinkedNegotiated (AM-R5:C-01: fires only when the formula's authority is missing or inapplicable; §19.3 owns it)`: L907. | The trigger changes as C-01 asks. I kept the registered name rather than renaming in one Part: P3b has not renamed 704 (P3b:2260), and REGISTRIES.md:354 is canonical. A rename is listed under Registry requests. |
| C-12 (secondary; P3b primary) | agree | §7.6 index row: `288 UncontractedEbitda (R5 C-12: uncontracted value presented as contracted backlog or firm financing coverage; §27 owns it)`: L900. | P3d, the §27 owner, kept the name and narrowed the meaning (P3d:1541–1542). P2 mirrors that. No AM-R5:C-12 placeholder exists anywhere, so the row cites "R5 C-12". |

Totals: 15 agree, 1 somewhat (X-03), 0 disagree.

## Registry requests

- **Runtime prefixes (REGISTRIES §8, Plumb).** `dsc_` (DecisionSufficiency certificate) and `amb_`
  (AmbiguityContract). Neither collides with an existing prefix. A `CalibrationTransport` receipt is a `rcpt_` with
  `kind = calibration_transport`, so it needs no new prefix.
- **Registry file.** `registries/transforms.toml`, holding one `TransformContract` row per qualified transform, CI
  checked like `refclasses.toml`.
- **Knowledge states (REGISTRIES §6).** Replace the flat list with the `ClaimState` axes of P2 §7.3:
  - `observability`: `observable` | `not_observable{reason}` | `not_applicable`;
  - `knowledge`: `known` | `estimated` | `unknown` | `indeterminate`;
  - `freshness`: `current` | `stale{expired | superseded{by}}`;
  - `conflict`: `none` | `conflicted{sources}`;
  - `finality`: `provisional{correction_deadline, governing_rule}` | `final{event}` | `not_applicable`;
  - `visibility`: `visible` | `redacted{lane}`.

  The display labels and the codes 202, 206 and 207 are unchanged. The existing `not_observable` reasons carry
  over, including `not_yet_available`.
- **Refusal rows (REGISTRIES §1).** No new code. Descriptions change as follows:
  - **103:** add "or a transform claiming coverage its inputs and any qualified imputation lack".
  - **223:** add "including an unregistered transform, a calibration carried without an NL-4 transport receipt, and
    a forecast cited as an effect (NL-23)".
  - **204:** add "or an unbounded AmbiguityContract, or a numerical floor without an exposure denominator".
  - **704** (REGISTRIES:354): the description becomes "A basis-linked formula whose authority is missing or
    inapplicable (AM-R5:C-01)". A rename to `BasisLinkedWithoutAuthority` is requested, for P3b and the lead to
    decide. If they rename it, P2 §7.6 L907 follows.
  - **288** (REGISTRIES:233): the description becomes "Uncontracted value presented as contracted backlog, in the
    contracted subtotal or as firm financing coverage (C-12)". The name stays as P3d keeps it.
- **Plan IDs.** All new and unique across `draft/` (grep, 2026-11-28):
  - Rule: NL-23.
  - Property tests: PO-CORE-03 and PO-CORE-04, under GATE-CORE-01 at M0.
  - Invariants: INV-CORE-27 to INV-CORE-31.
  - Gates: GATE-CORE-17 (M2), GATE-CORE-18 (M2), GATE-CORE-19 with KA-CORE-05 (M2), GATE-CORE-20 (M3) and
    GATE-CORE-21 (M5).
  - OPENs: OPEN-CORE-17, OPEN-CORE-18 and OPEN-CORE-19.
- **Verb registry (REGISTRIES §2; P5 §44.3).** A new noun `sufficiency`:
  - `fpline sufficiency run <decision> --worlds <set>` (class `compute`, stage 1, M3);
  - `fpline sufficiency show <dsc_>` (class `read`).

  Both are owned by Plumb §10.
- **Types** for the shared vocabulary: `TransformContract`, `CalibrationTransport`, `ClaimState`, `Estimand`
  (`ObservableOutcomeForecast`, `IncumbentActionForecast`, `InterventionOutcome`, `PolicyValue`,
  `IndividualCounterfactual`), `PredictionQualification`, `InterventionQualification`, `AmbiguityContract`,
  `ReferenceClass` and `DecisionSufficiency`.
- **Crate rows (REGISTRIES §4).** Update `fpline-claim` and `fpline-forecast` to match the P2 crate table, L12 and
  L17.

## Cross-Part notes

**P7, the gate register (§52 and §54).**
- GATE-CORE-01 (P7:448): "100% of NL-1…NL-22" becomes "NL-1…NL-23". Its scope becomes PO-CORE-01 to -04.
- GATE-CORE-11 (P7:458): add E-04's fixtures, as at P2 L1335. They are the ordinary provisional close, the earlier
  anchor reconstructing the earlier statement, an expired verification (206) and `final` only on the tariff or
  dispute event.
- Add rows for GATE-CORE-17 (M2), GATE-CORE-18 (M2), GATE-CORE-19 with KA-CORE-05 (M2), GATE-CORE-20 (M3) and
  GATE-CORE-21 (M5). Each row's test and threshold text is in P2 §10.7, L1714–1718. Mark GATE-CORE-20 and -21 as
  capability gates on which no existing milestone acceptance depends. GATE-CORE-21 is supplied by P4's
  GATE-GYM-CHALLENGE-01.
- GATE-ORG-01 (P7:465): "a Shadow counterfactual" becomes "a Shadow registered forecast", as at P2 L658.
- Add OPEN-CORE-17, -18 and -19, with the defaults at P2 L1747–1749.
- A retirement entry for the certificate stages (P2 L1681–1684).
- The P7 statistics family audit (GATE-GYM-STATREV-01) covers AM-R5:E-09, E-10 and E-11.

**P8, the beads (new beads from BD-238).**
- BD-032 (P8:1045): "NL-1…NL-22" becomes "NL-1…NL-23". Add the `TransformContract` with `transforms.toml`, and
  the `ClaimState` axes.
- BD-040 (P8:1053) and the P8:185 row: GATE-CORE-01 covers PO-CORE-01 to -04.
- BD-112 and BD-143: E-04's provisional close and three close stages.
- New beads:
  - calibration transport (PO-CORE-03, M0);
  - estimand types and GATE-CORE-17 (M2);
  - `AmbiguityContract` with the ReferenceClass record fields and GATE-CORE-18 (M2);
  - the GasDayPit numerical contract with KA-CORE-05 and GATE-CORE-19 (M2), beside BD-193;
  - certificate stage 1, `sufficiency run|show` and GATE-CORE-20, as an M3 epic depending on BD-193 and the §26 VOI
    beads;
  - the stage-2 pairing with GATE-CORE-21, as an M5 epic depending on P4's WorldChallenge bead.

**P9.**
- E.13 (P9:994–995) already carries AM-R5:E-11. Still to add: u = 0 and u = 1 take the limits, so ψ_disp reaches
  1 − c₀ there and line 994's "without reaching it" holds only for finite z. The clip also needs a registered inward
  margin.
- Glossary:
  - REFCLASS (P9:161): add "(sampling unit, exposure denominator, ontology version)".
  - Flip margin (P9:172, P9:1008): add "with its perturbation geometry".
  - Add entries for `ClaimState`, `provisional`, `Estimand`, `TransformContract`, `CalibrationTransport`,
    `AmbiguityContract` and `DecisionSufficiency`.
  - The `stale` and `known` glossary entries follow P2 §7.3 L736 and L732.
- P9:504 and P9:1476 use "Shadow counterfactuals" in history and candidate lists. Leave them as history.

**P1.**
- P1:209: "the §6.4 counterfactual path" becomes "the §6.4 registered-forecast path".
- P1:685: "supports a counterfactual" becomes "supports a registered forecast with its estimand (§10.4)".

**P3a.**
- §14.7 (the physical/title close policy) is cited by P2 §9.5's provisional close. It should state the provisional
  close's completion condition in the same words: Identity II balances on the current vintages at the close
  deadline.
- §14.9's confounding fixture (KA-MEAS-01) is the stage-1 certificate fixture, worked example 10-D.
- §14.19 is cited as the compiler that consumes the certificate's unresolved partition.

**P3b.**
- §19.3 owns 704's trigger (AM-R5:C-01). AM-R5:C-01's **Copies** list should name P2 §7.6 L907.
- §19.7: a basis-linked formula's authority proposition is the only 704 trigger.

**P3d.**
- §25.8, monthly close dependencies: books depend on the provisional close, and only finality-dependent records
  wait for final settlement (E-04; P2 §9.5 L1260–1268).
- §26.2 `uu` field (P3d:799): it names its `AmbiguityContract` when it is an ε term, and it may cite a `dsc_` from
  the flip-margin and VOI entries.
- §26.6: each flip margin reports its perturbation geometry (units, distance, admissible coordinates).
- §27.6 `RefClass` (P3d:1520): carry the §10.3 record fields whenever a row supplies a UU ε or floor.
- §27.11, 288: the name stays and the meaning is narrowed, as P3d already wrote.

**P4.**
- §32.2 (P4:667): "a registered counterfactual" becomes "a registered forecast with its estimand (P2 §10.4)".
- §32.3 (P4:680): "§6.4's counterfactual or analysis-only disposition" becomes "§6.4's registered-forecast or
  analysis-only disposition".
- §31.9 WorldChallenge: it should cite GATE-CORE-21 by that id, as it already does. Any reported worst-case margin
  names its `AmbiguityContract`.
- §33.7 owns the representation and elicited-object schema (E-12).
- §35.3–§35.5 own the threat model. P2 §10.2 depends on its keyed-BLAKE3 per-stream key derivation and the
  cryptographic PRF for observable-before-use streams.
- §36.3: keep recommendation and forecast receipts linked and scored separately (NL-23).

**P5.**
- §44.3: register the `sufficiency` noun and its two verbs (P5:1807 noun list, P5:1881 Plumb noun list).
- The `fpline-claim` crate row should mention the single `TransformContract` implementation.

**Appendix H.** No correction is needed. Its P2 references (P9:1397 onward) are round history, and no P2 section
number changed: §10.7 keeps its number for P5:1485 and P7:719.

## Amendment fragments written

`planning/review/R5-amend-P2.md`:
- **AM-R5:E-11** · The PIT dispersion score's support and its admissible stakes, in one numerical contract.
  It supersedes R1 AM-10 (line 569) and R2 AM-25 (lines 529 and 535).
- **AM-R5:E-09** · A catch-all floor is a documented design choice, not a Good–Turing guarantee. No binding clause
  exists; L5-03 routes it here.
- **AM-R5:E-10** · ε-contamination needs an AmbiguityContract with finite, shared decision semantics. No binding
  clause exists; L5-03 routes it here.

Placeholders P2 cites but does not write:
- AM-R5:E-12 and AM-R5:E-14, written by P4;
- AM-R5:C-01, written by P3b.

## Lines before → after

`planning/draft/P2_epistemic_authority_core.md`: 1473 → 1749 (+276). Nothing was compressed, and no section was
renumbered. Each changed rule has one owning statement; every other mention is a pointer:
- NL-2 and the TransformContract in §7.4;
- NL-4 and calibration transport in §7.4;
- `ClaimState` in §7.3;
- estimands in §10.4;
- UU forms in §10.2;
- the ReferenceClass record in §10.3;
- the PIT contract in §10.6;
- certificates in §10.6.

**Lint.** `python3 planning/tools/plan_lint.py planning/draft/P2_epistemic_authority_core.md` reports 0 errors and
228 warnings. The warnings are XREF-NOT-IN-SET for other Parts' sections and the NUM-UNLABELLED heuristic, both
expected.
