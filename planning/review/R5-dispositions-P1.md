# Round 5 dispositions: Part I (thesis), group G01

Integrator: Claude family (cross-family to the GPT-family reviewer; L5-09). The only departure in wording is forced by
the linter's banned words. "What it unlocks" became "what it makes possible", and X-03's "robust decision
certificates" became "decision-sufficiency certificates", the name its owner (P2 §10.6) uses.

The thesis now carries the review's central theme as §1.6 item 9 ("Distinctions that execute, not prose that agrees",
lines 250–273). It lists the typed contracts and the distinctions each preserves, and points to their owners. It also
carries BET-14 (line 396), which tests that theme against GATE-SPEC-01 and KILL-SPEC.

| Item | Verdict | What changed (§, lines) | Reason |
|---|---|---|---|
| X-08 (primary) | agree | Wrote the binding fragment **AM-R5:X-08** (scopes D-15 and D-16 to their qualified media, and adds a D-16a clause for media packs). New §1.10 program table, row X-08 (line 333), and an **"X-08 in full"** subsection (335–371): what a pack is; why it is a principled extension point (relying on AM-R5:P-08); per-medium qualification (CO₂ decompression and phase, H₂ seals, materials and range, liquid measurement contracts); the first implementation; dependencies and earliest milestones (liquid pack M5, `GATE-MEDIUM-LIQ-01`; H₂ study M6 or frontier, `GATE-MEDIUM-H2-01`; CO₂ post-M6 frontier, `GATE-MEDIUM-CO2-01`, each separate); KILL-MEDIUM; OPENs. §1.5 Scope gains a "Not yet qualified" bullet (206–209). GOAL-012 and GOAL-013 are scoped to their media, citing AM-R5:P-08 and AM-R5:X-08 (539–540). New OPEN-THESIS-4 (797). | The universal gas-EOS rule was the wrong abstraction (P-08, written by G03, agrees), and the route model already admits `co2` and `h2`. A pack boundary with its own gate keeps the extra physics honest and reuses the claim, rights and evidence layers. P3a §12.6 (G03) already places the first pack at M5 and refuses `co2` and `h2_blend` in the admission matrix, so the milestones agree. |
| X-01 (thesis entry) | agree | §1.10 row (326): owner §42.6, M3 first slice (GATE-SPEC-01), M4–M6 generation, KILL-SPEC (OPEN-SUB-16). §1.6 item 9 and BET-14 rest on it. | Matches P5 §42.6 as written by G08. |
| X-02 (thesis entry) | agree | §1.10 row (327): owner Part IV; first case of two stations with equal annual fuel and different load response; human-mediated trials (E-18); milestone and retirement "set by Part IV". | P4 (G07) had not yet written the program when this Part was edited. The sync pass must copy P4's milestone and gate into this row. |
| X-03 (thesis entry) | agree | §1.10 row (328): §10.6 and §31.9; stage 1 at M3 (GATE-CORE-20), search stage at M5 (GATE-CORE-21); retirement rules; OPEN-CORE-17 and -18. | Matches P2 §10.6 (G02) and P4 §31.9. |
| X-04 (thesis entry) | agree | §1.10 row (329): §15.3.5 and Part IV's tier; M4 GATE-MKT-03; post-M6 frontier coupling; withdrawal to price-taker (OPEN-MKT-3). | Matches P3b §15.3.5 (G04). |
| X-05 (thesis entry) | agree | §1.10 row (330): §50.11; M4 synthetic (GATE-DATA-10); real data only with OPEN-OPERATOR-SHADOW, GATE-OT-01 and a signed partner (D-12 M5); multi-operator post-M6; OPEN-DATA-11. | Matches P6 §50.11 (G09). |
| X-06 (thesis entry) | agree | §1.10 row (331): §24.9; engine M4 (GATE-BLOW-03); rare-event severity separately gated (GATE-HOOP-SEV-01), M6 at the earliest, else frontier; OPEN-EMIS-5, OPEN-SAFE-14. | Matches P3c §24.9 (G05); separate qualification per L5-06. |
| X-07 (thesis entry) | agree | §1.10 row (332): §16.3.10 and §27.9; with gym v2 capital at M4, "per the owners". | P3b §16.3.10 exists. The P3d side of X-07 was not yet visible, so the sync pass must align the milestone and retirement wording. |

Related consistency fix (not a routed item). §1.1's stack table said "Negotiated rates carry 57% of interstate gas
revenue". B3's measured row (B3 §1 #25) and the owning §16.3.6 say that negotiated plus discounted revenue is 56–57%,
so the row now says that and cites the measured row (line 24).

## Registry requests

- **New ids defined in Part I:**
  - BET-14 (§2);
  - OPEN-THESIS-4 (X-08's first medium);
  - OPEN-THESIS-5 (the specification bundle's sources, licences and hosting; A-09).

  All are free (grep of every Part, REGISTRIES and the review files, 2026-11-28).
- **For P7 §52.3:**
  - `GATE-MEDIUM-LIQ-01`, `GATE-MEDIUM-H2-01` and `GATE-MEDIUM-CO2-01`, one per medium. These are separate gates, not
    a family pass.
  - `KILL-MEDIUM`.

  The name `GATE-PACK-01` is taken by the fs-matdb pack reproducibility gate, so the medium gates use `MEDIUM`.
- **For P7 §54:** OPEN-THESIS-4 and OPEN-THESIS-5 register rows.
- **No new verb.** Pack verbs, if any, should reuse `register`, `run`, `show` and `status`.

## Cross-Part notes

- **X-08, for P3a (G03).**
  - The domain text (§12.4 matrix, §12.6 medium packs, §12.15, OPEN-FLU-6) is already consistent.
  - Please cite AM-R5:X-08 beside AM-R5:P-08 in §12.6.
  - Please add to the §13 opening (the statement of "one implicit gas engine … and one steady incompressible liquids
    engine") that both engines govern their qualified media only.
  - A `co2` or `h2` route in §11 carries no physical claim before its pack gate.
- **X-08, for P5 (G08).** §43.2: a pack's regime enters as its own `EquationSet` rung and never alters the gas or
  liquids rungs.
- **X-08, for P7.**
  - Register the three medium gates and KILL-MEDIUM. Each gate tests the medium's own failure mechanisms:
    - CO₂: phase and dense-phase density near the critical region, impurities, and decompression for
      running-ductile-fracture assessment against independent reference data;
    - H₂: the qualified composition range, EOS and metering conversion inside it, and material and seal cards with
      cited evidence;
    - liquids: complete measurement (CTL/CPL, OPEN-FLU-3) and hydraulic contracts, including reversal (P-04).
  - Place LIQ at M5, H2 at M6 or the frontier, and CO2 in the post-M6 frontier lane. None is an M5 or M6 acceptance
    condition.
- **X-08, for P8.** One X-08 epic with three child beads (one per pack), each depending on GATE-EOS-NIST, the
  liquids lane (GATE-LIQ), KA-FLU-08 and the M4 capital records. Also one repurposing-comparison fixture bead
  (continued service, repurposing and new build) on synthetic worlds. Use free numbers from BD-238.
- **X-01 to X-07, for P7 and P8.** This Part's §1.10 table copies each owner's milestone and gate. The sync pass
  should check the X-02 and X-07 rows against the P4 and P3d text when that text lands.
- **BET-14, for P7.** It cites GATE-SPEC-01 and KILL-SPEC (P5 §42.6). Both need §52.3 rows.
- **Lead.** AM-R5:X-08 supersedes `PLAN_SPINE.md` §D D-16 and scopes B7 FINAL D-15's first sentence. It relies on,
  and does not duplicate, AM-R5:P-08 (G03) for D-18.
- **Appendix H corrections.** None.

## Amendment fragments written

- **AM-R5:X-08** · Scope D-15 and D-16 to their qualified media, and admit other media only through medium packs.
  File: `planning/review/R5-amend-P1.md`.

## Lines before → after

`planning/draft/P1_thesis.md`: 811 → 900 (+89). Lint: 0 errors (warnings only, XREF-NOT-IN-SET and NUM-UNLABELLED).
