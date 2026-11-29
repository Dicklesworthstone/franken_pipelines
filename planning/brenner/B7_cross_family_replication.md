# B7 — cross-family replication (NTM squad), plan copy

Source workspace: `~/brennerbot_sessions/fpipe-b7-20261127/` (HANDBACK.md, DRIFT-CHECK.md, CHECKSUMS*.sha256). Binding §D text: `planning/PLAN_SPINE_D_B7_FINAL.md`.


**Question.** Which B1–B6 survivors hold up against real bytes and primary code under a cross-family squad? Which
§D decisions must change?

**Squad.** `franken_pipelines--b7`: pane 0 Claude, panes 1–2 Codex, pane 3 Gemini.

**Output.** 21 §D entries superseded. The binding copy is `franken_pipelines/planning/PLAN_SPINE_D_B7_FINAL.md`
(= `deliverables/PLAN_SPINE_D_B7_v8.md`), SHA-256 `93d931a91d0a04340e19a820526ea7647df8c5b0ad6e54433a15c71c15e7f672`.

**Status: frozen at the round cap, NOT converged** (see DRIFT-CHECK.md).
- Eight fresh-eyes rounds ran (F01–F79). Every version was authored by one family and audited by another.
- Round 9 was verification-only and found no critical or high. It cannot close Phase 7, because the method requires
  two consecutive trivial rounds and B7 never had them.
- 13 of the 16 highs in rounds 4–8 were introduced by the previous round's "exact fixes".
- 17 of 36 critical or high findings sit in D-21 and D-24, so those two are frozen-unconverged.

## Decisions that changed the plan

1. **First systems (D-14).**
   - GTN demoted: 78.38% boundary coverage in 2024 and 79.26% in 2025, 5/12 quarters, and the N2 null passes.
   - Northern Border kept for 549B recontracting only.
   - SYS-GAS-1 Alliance US: 87–90% coverage, 12/12 quarters.
   - SYS-GAS-2 Viking, provisional: heat-margin error of 0.82%, EBB moved to Trellis, fallback roster ranked in
     advance.
   - SYS-HYD-1 manufactured network plus GasLib. GasLib only under owner terms.
   - SYS-LIQ-1 Keystone; SYS-LIQ-2 the SFPP cohort.
2. **Wedge (D-11/D-12).**
   - FERC workpaper oracles, exact to ≤1e−9 pp: −1.423294048624 pp (20251120-3018) and −0.547985307557 pp
     (20260424-4000).
   - KA-RB-01R independent reconstruction.
   - Mutation gate: 100% detection in each of the 12 classes.
   - KA-RB-05 is the historical row replay, with a preregistered official row oracle as fallback. GATE-TRF-COS is the
     ≥95%-within-$1 production gate. CosShadow stays screen-only until it
     passes.
3. **Gym (D-20/D-21).**
   - Paired ΔV; G reported only as an interval; H_hi from a proved relaxation bound.
   - Pairwise both-run cell intersection: ≥80% of locked cells, ≥8 cells, zero reverse votes.
   - Panel W only for published orders of four or more arms, with every implied pair passing.
   - Conduct audited on all evidence.
   - Budget ≤0.5 Gtok. At the 20k tokens-per-call estimate the pilot is expected to stay unranked.
4. **Forecasts (D-26).** A forecast counts only if a verified commitment precedes both the target-period start and the
   earliest public disclosure of the same observation. Later ones are nowcasts: reported, never counted.
5. **Physics (D-10/15/18/19).**
   - Nulls N0–N3b gate fuel and energy claims.
   - Event-aligned θ substepping.
   - EOS tolerance relative 1e−8 at every published point; exact zeros checked explicitly.
   - ≥219,150 sim-days per hour per core.
6. **Value (D-38/D-39).**
   - Value lives at dated position events.
   - ≤2.5% operations share for in-kind systems only, about 81% of pipelines (OPEN-THESIS-1).
   - CapacityRight before CosShadow.

## Live threads

| Thread | Next action | Owner and when |
|---|---|---|
| D-21/D-24 unconverged | Independent out-of-family statistical review, with its fixes re-audited by a further family. Simulation calibration (OPEN-GYM-STAT-1, BD-202). No published rank until then. | plan, before M2 |
| OPEN-VIKING-HEAT / OPEN-SYS-GAS-2-FALLBACK | Independent heat bound; freeze the ranked roster before any fallback result is opened. | plan, M1 |
| OPEN-THESIS-1 | Estimate operations value for the ~19% of pipelines without in-kind fuel recovery. | plan, M2 |
| F71 COS probe | Rerun with an archived script (BD-075). | M0 |
| Owner OPENs | Naming real pipelines in public packets, EBB archive purchase, FERC key, GasLib terms, frankensim LICENSE rider. | owner |

## Risks

1. **Fixes as claims.** Fix-induced defects in the statistical clauses: treat any non-trivial fix as a new claim.
2. **Lead authoring.** The lead wrote text into the §D stack and the marching orders, which created defects
   (operator-as-investigator).
3. **No commit history.** There is no git history, so the checksums prove integrity now, not provenance over time.

## Next loop, if reopened

A D-21/D-24 statistics session of about 2 hours:
- one statistician-role pane per family;
- simulation-first: every proposed fix ships with a simulated counterexample search;
- the exit rule is two consecutive trivial rounds, with the hard cap labelled unconverged.

**Freeze.** `CHECKSUMS.sha256` (76 files) and `CHECKSUMS_corpus.sha256` (267 files). No commit, because the owner has
not asked for one. Coordination was through files plus `ntm send`; there was no Agent Mail.

**Drift.** `DRIFT-CHECK.md`, by a fresh agent. Verdict: divergent-regression. Its proposed skill patches L-1..L-3 are
not applied, pending the owner's OK.
