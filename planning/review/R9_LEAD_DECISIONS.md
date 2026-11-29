# Round 9 lead decisions: the defects found in polishing round PR4

**Input.** `planning/review/R9-from-beads.md`, the PR4 lead integration, Part A. It holds 82 entries, merged from 95
reports:
- 31 class M, already fixed in the drafts;
- 21 class R, in groups A–K;
- 30 class N.

PR4 was the first Claude cross-model round since PR1. It found more than PR2 (36) or PR3 (18), as a cross-model
round should.

- **L9-01 · The recommendations are adopted.** For groups A to K, the ruling is the recommendation in "Open rulings",
  as written. L6-02 to L6-06 still apply, and so do L7-01 to L7-05 and L8-01 to L8-07:
  - statistics stay frozen;
  - owner decisions stay owner-gated;
  - M0–M2 changes are additive only, and the firewalls stay intact;
  - existing codes and verb words are reused;
  - the beads are the live task graph.

  In brief:
  - **A.** Each of the three M0 check procedures becomes one [DESIGN] sentence in its owning section.
  - **B.** `cause` stays a registry relation, and the FA code goes in `evidence[]`. Agreement determinants reuse 201
    and 103. A `pkt` row joins the existing §28 respondent key scope.
  - **C.** Alliance 2021 is reported as a non-comparable case. A new M1 oracle bead, class `pass`, freezes an
    independent retained-versus-used census before the M1 replay.
  - **D.** The lead's M0 diagnosis is recorded with the existing `gate decision register`.
  - **E.** The `TrackCard` schema moves to `fpline-gym-contract`. GATE-CORE-14 is read as transitive.
  - **F.** See L9-02. §33.8's IW-10 measure is renamed "first-fix success", with its definition unchanged.
  - **G.** See L9-03.
  - **H.** M1 memberships are explicit in §55.4.
  - **I.** WP-22 ships the gas slice of `fpline-assay` at M3. `MixingCard` moves to `fpline-liquids`.
  - **J.** §52.3 takes §55.7's GATE-CAP-01 kill wording. KA-STOR-03 is class `pass` at M4, and its aggregate request
    refuses with 131 `InfeasibleBoundary`, citing the S1 deliverability bound.
  - **K.** Each tier's throughput target is frozen in the stage scope before measuring. A BD-246 child in the program
    lane produces GATE-GYM-RESPONSE-01's M4 stage, outside every GATE-DLV closure.
- **L9-02 · OPEN-GYM-STAT-7 is allocated (group F, BDF9-16).**
  - It covers minimum bin support and empty-bin handling for the thin calibration deciles.
  - It sits under GATE-GYM-STATREV-01 and has a record-only default.
  - No rule changes, and the interval keeps no acceptance authority.
- **L9-03 · ADR-LEAD-08 is allocated (group G, BDF9-42).**
  - The served envelope renders FMT-ANCHOR-1's `(seq, digest)` heads only for the contexts the caller's lane may
    read. This is lane-scoped anchor rendering.
  - Storage, sequence numbering and INV-SUB-32 are unchanged.
  - The ADR is recorded at M0 with ADR-LEAD-01 to ADR-LEAD-07 (P0 §0.8; BD-008). The served form is versioned with
    N and N−1 readers.
- **L9-04 · The lead requests are done.**
  - **Registry.** Row 618 is widened to the unified wording registry in any context class (BDF9-03). Row 125 mirrors
    P3a §12.10's new description (BDF9-63).
  - **OPEN-DLV-1 (BDF9-04).** P8's sentence now matches §42.3: `fpline-fa-bridge` has no `fpline-books` edge at any
    milestone, and the M2–M3 subprocess bridge carries the neutral money-only intent (§25.15, L6-07).
  - **Lint.** It still reports 0 errors, the 22-warning baseline and 272 canonical codes.
  - **Reassembly** follows the round-9 integration.
- **L9-05 · Bead consequences.**
  - Each group's consequences, the class-M quoter audit and the beads that cite ADR-LEAD-01 to ADR-LEAD-07 go to
    `planning/review/R9-bead-actions.md`, for polishing round PR5.
  - The new M1 oracle bead of group C is created in PR5, in its batch's id block.
  - BDF9-10 and BDF9-52 are ruled with PR4's Part B results (L9-06, added later).
- **L9-06 · PR4 Part B's bead rulings** (`planning/beads/polish/PR4/LEAD.md`). PR5 applies each in the batch named.
  - **The allocation types in `fpline-formats`** (`sch_`, `ms_`, `alc_`, FMT-CURTAIL-1; BDF9-52). PR5's B07 worker
    creates one M1 S0 bead that owns them, upstream of BD-338, BD-160, BD-126 and BD-162. A shared type with no owner
    is a real gap, and no existing bead's deliverable names these types. BD-338 keeps returning `alc_`.
  - **BD-099 → BD-072 (B03).** Add the edge and the input only if GATE-DATA-02's §52.3 row covers BD-072's link facts.
    Otherwise record "not covered", with the quote.
  - **GATE-SEC-01's owner at M1 (B03).** Name the owner §52.3 names. If §52.3 names none, BD-103's registry check
    carries forward to BD-408's fuzz targets, and the bead says so.
  - **The staged `gtr_` records of BD-030 and BD-031 (B01).** BD-276 registers them, as it does for BD-039 and BD-040.
  - **Edges carried from B01, B04, B05, B06 and B08,** and those declined for chain length (BD-331's engine edges).
    Each batch decides on the plan's merits, with the quote that supports or rejects each edge. Chain length alone is
    never a reason. M2 domain edges, such as BD-237's, are set at M2 decomposition.
  - **BD-139 → BD-330.** Do not add this edge. BD-139's Live-advisory clause in AC 5 moves to BD-151, which owns the
    Live-advisory lab adapter (GATE-CORE-04).
  - **B07's design items.** BD-171 → BD-156 stays under `[DESIGN]`. BD-187 cross-references BD-174's T1 arms and does
    not re-own them.
  - **B09's questions.** Round 9 covers them: AdmittedLaw is group I, KA-STOR-03 is group J, and BDF9-59, BDF9-66 and
    BDF9-67 are class-M fixes. Their bead sides are in `R9-bead-actions.md`.
  - **The WorldId text form (BDF9-10).** BD-012 owns it, as Part B applied.
  - **The stray root files.** These are 15 files of 260 bytes from 2026-11-28. They were left in place until the owner
    gave the deletion command. The owner removed them on 2026-11-29.
- **L9-07 · The integrator's LEAD-R10 items.**
  - **P1 §5.1.** The lead now writes "Refusal recovery (P2 §7.7) is ≥ 0.8", following group F's naming: refusal
    recovery is IW-10's metric, and "first-fix success" is §33.8's measure.
  - **BDF9-57.** It cites §56.3, not §56.4, and the integrator edited §56.3.
  - **BDF9-67's note.** It means BD-215.
  - **BDF9-59 and BDF9-67.** The register classes them N, not M as L9-06 said. Their bead rows stand, as L9-06 asks.
  - **Group D.** The M0 stop record goes through BD-310.
  - **Group H.** PR5's B07 worker decides whether BD-176 or a new B07 child produces GATE-CORE-13's M1 toy stage, on
    the plan's evidence.
