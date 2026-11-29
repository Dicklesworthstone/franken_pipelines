# Round 2: lead decisions (binding on every integrator)

These rulings cover items that span Parts or touch the licence. An integrator applies its own Part's side and cites
the decision id in its dispositions. Round-1 rulings (`R1_LEAD_DECISIONS.md` and the round-1 entries of
`planning/draft/ASSEMBLY_NOTES.md`) stay binding.

## L2-01 · R2-agy1-11: M0 hash and deterministic maths — somewhat

- **The engineering change is accepted.** M0–M2 carry no frankensim code, copied or linked. This follows FINAL
  D-12: "M0–M2 do not depend on frankensim".
  - `fpline-core::hash` wraps the crates.io `blake3` crate, built portable (pure Rust).
  - `fpline-core::det` is a rider-free, pure-Rust implementation: a pinned `libm` crate wrapped by `det`, or
    in-house code. ADR-SUB at BD-012 makes the pick.
  - GATE-DET-01 proves both bit-identical across the two determinism lanes at M0.
  - `deny.toml` admits each crate's licence. Label all of this [DESIGN]; no licence text is stated as FACT unless
    the integrator has checked it.
- **What happens at M3.**
  - Hash: if OPEN-FSIM-LICENSE allows, a 10⁴-input golden test against `fs-blake3` must show identical digests
    before any switch. BLAKE3 is one specification, so the digests should match.
  - det: a switch to `fs-math::det` changes K and E outputs, so it needs an ADR and a re-baseline of goldens.
- **The §41.7 lift table** keeps the mining precedent as FACT. The rows for these two lifts become "not lifted;
  rider-free crate used" rows. `lifts.toml` (L-6) gets no row for them.
- **The claim that this unblocks BD-001 is rejected.** The M0 substrate, asupersync and fsqlite, carries the same
  rider text, which the lead read in round 1 (Appendix H.3). OPEN-FSIM-LICENSE question (b) is therefore still
  decided before BD-001. GATE-SCOPE-01 (§45.7):
  - records every covered dependency;
  - verifies that no frankensim code enters the M0–M2 closures.

  It does not claim the closure is free of the rider.
- **Parts:**
  - P5: §39.4, §41.1, §41.7, §43.4 and §45.7.
  - P8: WP-01 and BD-012.
  - P7: the OPEN-FSIM-LICENSE row keeps "before BD-001".
  - P9: Appendix H is history. Leave H.3 alone; the lead adds a round-2 note.

## L2-02 · R2-cod1-13: who runs covered M0 work — somewhat

- **BD-001's roster records:**
  - each runner's operator and model family;
  - for covered work, the id of the owner's recorded decision on OPEN-FSIM-LICENSE question (b) that permits it.
- **The plan names no eligibility rule of its own** (NONGOAL-012: the plan does not interpret the rider).
- **Under the D-12 default,** no covered bead is assigned to a runner without such a record.
- **Contingency.** If the owner's decision excludes the planned runners, BD-001 waits for a roster that the owner's
  record covers. Do not add any wording that classifies particular vendors or agents.
- **Parts:** P8 (BD-001), P7 (RISK-01 and the OPEN-FSIM-LICENSE row).

## L2-03 · R2-cc2-01: M4 placement of capital, integrity and M&A records — agree

- **Moved to M4, as proposed:**
  - `igp_`, `abn_`, REFCLASS-GP-01 (scoped, D-42) and `aqc_`;
  - the first milestone of `fpline-dealroom`.
- **To M6:** the Subpart W drafts and EIA renderers.
- **The reason.** FINAL D-12 defines M5 as D-33's evidence map, plus the partner-conditional lane. WF-03, WF-07 and
  WF-09 are M4.
- **Parts:**
  - P3d: §26.13, §27.13 and §28.10.
  - P5: §42.3, where the crate map's first-ship counts must be recomputed if they change.
  - P8: the WP rows. M4 is not yet broken into beads, so there are no new beads.
- Grep for every other copy of these milestones.

## L2-04 · Statistics text in non-statistics bundles

Some items change a D-21 to D-26 or D-33 rule, or the AM-nn text, as stated in P4, P7 or P9. Apply none of them in
this pass, and mark them `LEAD-STATS`. The statistics integration that follows the re-audit
(`planning/review/R2_STATS_REAUDIT.md`) owns them. Candidates include:
- R2-cod2-07 (seeds per paired window);
- R2-cod2-09 (withholding comparisons when an episode becomes invalid);
- R2-cod2-18 (reference control);
- R2-cod2-14 where it touches gym statistics.

Judge the rest yourself.
- **Allowed:** process and dependency fixes to the statistics gates, such as R2-cod1-07 (bead dependencies and
  record classes for GATE-GYM-STATREV-01 and BD-202 to BD-204).
- **Allowed:** making a stale restatement of an AM-nn rule point to the AM-nn, as in R2-agy1-08.

## L2-05 · Appendix H

Appendix H.1–H.6 is the round-1 record. Integrators do not rewrite it. Where an H line is factually wrong, the P9
integrator lists it under "Cross-Part notes", and the lead writes H.7 for round 2.

## L2-06 · Shared ids

- **New ids** (codes, verbs, gates, OPENs, OB ids, beads) take a free number and are listed under "Registry
  requests". Next free numbers:
  - beads: BD-234;
  - OPENs: check §54.4.
- **One P7+P8 integrator owns the gate register and the beads.** Other integrators do not edit P7 or P8. They list
  what P7 or P8 needs in "Cross-Part notes", and the sync pass applies it.
