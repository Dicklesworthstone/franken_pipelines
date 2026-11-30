# Round 10 lead decisions: the defects found in polishing round PR6

**Input.** `planning/review/R10-from-beads.md`, from the PR6 lead integration, which ran on Codex. It merges the ten
batch notes and the five unapplied PR5 B04 items:
- 25 class M, already fixed in the drafts;
- 8 class R;
- 18 class N.

PR6 was a Codex round after PR4 (Claude) and PR5 (a targeted Claude pass). The defect count fell from PR4's 82 to
51.

- **L10-01 · The recommendations are adopted.** For each class-R item, the ruling is the recommendation in "Open
  rulings", as written, with the specifics below. L6-02 to L6-06, L7-01 to L7-05, L8-01 to L8-07 and L9-01 to L9-07
  still apply:
  - statistics stay frozen;
  - owner decisions stay owner-gated;
  - M0–M2 changes are additive only, and the firewalls stay intact;
  - existing codes and verb words are reused;
  - the beads are the live task graph;
  - chain length alone is never a reason to decline a true dependency.

  The stage keys below are lead allocations in §52.3, in the existing `GATE/Mn/stage` form. Each one names evidence
  the beads already produce, so each is additive. Each key takes the class that §52.3 and §55.3 already give its
  milestone scope; the integrator copies that class. A scope with no stated class comes back to the lead as a lead
  request, and the integrator must not invent one.
- **L10-02 · BDF10-01, the authored-OPEN handoff (option B).**
  - BD-018 verifies the registries it authors.
  - The pre-freeze replay of the authored OPEN register, with its full map and filtered views on one input
    manifest, belongs to BD-421 at the specification-bundle boundary. BD-421 binds BD-047's authored OPEN digest.
  - Add the edge BD-421 → BD-047. BD-421 does not reach BD-047 today. If `br` refuses the edge as a cycle, record
    that and leave the replay at BD-018.
  - BD-009 and BD-385 keep the pinned fixtures.
- **L10-03 · BDF10-13, KA-RB-02 at M0 (option B).**
  - Allocate `KA-RB-02/M0/multiplier` and `KA-RB-02/M0/movement`.
  - BD-078 produces the multiplier witness and BD-079 the movement witness. BD-089 consumes both, and BD-097
    validates the selectors.
  - BD-107's composite requires both keys on the same cut. `KA-RB-02/M2/ceiling-audit` stays separate.
- **L10-04 · BDF10-14, GATE-SYS-01's coverage (option B).**
  - Allocate `GATE-SYS-01/M0/coverage`.
  - BD-087 emits the witness, because it already reaches BD-059, which supplies the coverage input. BD-087 also
    carries the independently versioned slot record. BD-097 validates the selector.
  - The M0 coverage rule and the separate SYS-GAS-2 fallback are unchanged.
- **L10-05 · BDF10-15 and BDF10-17, the nowcast and GATE-CORE-12's scopes (option B for both).**
  - Allocate `KA-RB-02/M0/ceiling-nowcast` for BD-095's reported ceiling nowcast. It is a typed record member that
    BD-107 cites apart from GATE-CORE-12, with zero counted skill and the same verified cutoffs. It needs a matching
    §55.3 entry.
  - Allocate `GATE-CORE-12/M0/internal` and `GATE-CORE-12/M2/public`. BD-095 binds the first and BD-193 the second,
    each on its own candidate cut, so a wrong-cut or wrong-scope substitution fails mechanically.
  - D-26 and the nowcast-only default are unchanged.
- **L10-06 · BDF10-16, forecast keys for filers with no SYS- slot (option A).**
  - §44.4's `fc` row admits the §28 respondent scope for a filer with no SYS- slot, as the `pkt` row already does.
    Period, concept, vintage and generation keep their meaning.
  - The integrator writes the collision rule: one subject, one key. A SYS filer uses its slot form only, and an
    absent or re-bound respondent identity refuses with an existing code.
  - BD-095 and the forecast writer and validator gain a non-slot fixture. Packet rights and forecast deadlines are
    unchanged.
- **L10-07 · BDF10-18, GATE-VERBS-01's stages (option B).**
  - Allocate `GATE-VERBS-01/M0/cli` (BD-102) and `GATE-VERBS-01/M1/transport` (BD-183).
  - BD-097 and the delivery gates consume the keys. The M1 abnormal-outcome replay (KA-SUB-18) is unchanged, and no
    verb or surface is added.
- **L10-08 · BDF10-48, the engineering-oracle default (option A).**
  - Until the owner rules otherwise, the default admits synthetic qualification. It also admits engineering
    diagnostics that are already admitted, separately labelled, and earn no real-system or ranked credit.
  - Independent hydraulic evidence and any real-operator work wait on OPEN-GYM-17 and OPEN-HYD-8.
  - **Why A, not B.** A admits only what admission has already cleared, and grants no credit. It therefore relaxes
    no owner gate, and it keeps BD-242's scoped claim role usable.
  - BD-263 stays a synthetic program. BD-246 and its later children may cite only admitted diagnostic evidence.
  - The OPEN text reconciles OPEN-GYM-17 with OPEN-HYD-8 on this wording.
- **L10-09 · The lead requests.**
  - **Hazard verb metadata (row 221).** The integrator checks that the generated metadata mirrors row 221. BD-127's
    proposed 601 negative stays at the sealed-data authorization boundary, and the verb gets its own test only if
    §44.3 names 601 for it.
  - **CELL-DEC ask-filing receipt.** BD-145 keeps the filing and the receipt. The verb's owner is the bead whose
    deliverable §44.3 names; if none is named, it is recorded for M1 decomposition (L7-05 group 6).
  - **AM-43 and P-03 transcripts.** Adopted as proposed. The original e12 transcript and the P-03 oracle are
    kept. The corrected forms are versioned: a versioned annotation for AM-43, and a capture with an independent
    reviewer for P-03 (§57.7 rule 5).
  - **Reassembly** follows the round-10 integration.
- **L10-10 · Bead consequences.**
  - The integrator writes `planning/review/R10-bead-actions.md`, for polishing round PR7. Actions are ordered by
    batch, with br ids.
  - PR7 applies them, then polishes again.
- **L10-11 · The integrator's lead requests** (`R10-dispositions.md`).
  - **`GATE-CORE-12/M2/public` takes class `record`.** §52.3 describes the scope as the "M2 public record", and
    its consumer BD-193 is an M2 record bead. Commitment audits earn no counted skill at registration.
  - **The CELL-DEC ask-filing writer** is assigned at M1 decomposition (L7-05 group 6). BD-145 keeps the filing
    and its receipt.
  - **The corrected P-03 transcript.** The pinned oracle and the original transcript are kept. The correction is
    captured as a new version with an independent reviewer (§57.7 rule 5) before any replay reference is rebound.
    This is a PR7 action for the bead that owns the P-03 replay.
  - **The generated mirrors** (hazard verb metadata with 221; the stage, OPEN and `fc` mirrors) are verified when
    the generator exists, at BD-009 and BD-097. The checked-in Markdown mirror already has 221.
