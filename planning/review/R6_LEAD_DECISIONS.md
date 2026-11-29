# Round 6 lead decisions: the defects found while converting the plan to beads

**Input.** `planning/review/R6-from-beads.md`, the PR1 lead integration, Part A. It holds 188 findings: 55 class M,
already fixed in the drafts; 115 class R; and 18 class N. Part B's bead-side record is
`planning/beads/polish/PR1/LEAD.md`. It holds 15 grouped rulings, which bundle the same R items.

**Rulings.** These rulings are binding on round 6's integrators and on bead polishing round PR2 onward. They are
written as lead rulings under §0.8 and are not amendments to the binding statistics files.

- **L6-01 · Adopt the recommendations.** For every class-R item, the ruling is the recommendation in its Disposition
  column, as written. Apply each item where it says, along with the bead consequences it lists. L6-02 to L6-07
  narrow or qualify this rule. An integrator who shows a recommendation is wrong must not apply it. They record
  `LEAD-R7` with their evidence and keep the current plan text, which is the conservative reading.

- **L6-02 · Statistics stay frozen.** No ruling here changes a statistics rule. That covers:
  - D-21 and D-24;
  - AM-15 to AM-49 in R1_STATS, R2_STATS and R5_EXT;
  - the §33 to §35 inference procedures;
  - α-spending;
  - estimability;
  - null selection;
  - any preregistered test.

  Where a class-R item asks for such a decision (Part B group 8, and BDF-096, BDF-112, BDF-113 and BDF-121 among
  others), the ruling has three parts. First, record the question as a new OPEN in the GATE-GYM-STATREV-01 family.
  Second, keep the current rule. Third, take the conservative default: record class, no claim promotion, and no
  publication rank on the contested branch. Purely structural parts of the same item still apply, such as a stage
  key, a producer bead or an owner. These include the stage key, the producer bead, a separate receipt and a
  NOT-RUN default.

- **L6-03 · Owner decisions stay with the owner.** Where a recommendation depends on an owner decision, the
  dependent part takes effect only through that decision, and the conservative default holds until then. Examples:
  - the data.ferc.gov key and the source terms for Form 552 (BDF-038);
  - the OPEN-FSIM-LICENSE and OPEN-EBB-HARVEST postures;
  - the fs-gasnet submission (BDF-142, BDF-143);
  - operator data;
  - counsel determinations.

  An integrator writes such an item as an owner-gated stage, with the owning OPEN and the default. Never as a
  decision already taken.

- **L6-04 · M0–M2 scope.** A ruling may add evidence producers, stage keys, receipts, oracle beads and NOT-RUN or
  unsupported dispositions to M0–M2. It must never relax an acceptance criterion, a gate pass rule or a firewall.
  This follows L5-06.
  - The §55.10 and §57.6 firewalls stay exactly as they are.
  - The BD-107, BD-184 and BD-204 closures exclude WP-06, WP-18 and WP-28, BD-056, BD-067, BD-170 and every bead
    from M3 onward.
  - No WP-31 bead may enter a GATE-DLV closure.

  If a recommendation would move work earlier into M0, give it the candidate-only or pinned-offline form the
  recommendation names. For BDF-004, BDF-045 and BDF-046 that is candidate-only work and BD-288's pinned capture.

- **L6-05 · Registries.**
  - **Refusal codes.** A recommendation that reuses an existing refusal code wins over allocating a new one. Use
    existing codes for BDF-035 (validator exit with `log_invalid:<V-id>`), BDF-171 and BDF-177. Where a new code
    is required (BDF-169, and BDF-180 where a recovery is distinct), allocate it from a free number in its owning
    block in §7.6 and list it in the integrator's report. The lead mirrors it into REGISTRIES.
  - **Verbs.** A verb reuses an existing §44.3 verb word. A new word needs an ADR, so where one seems needed, keep
    the behaviour under an existing word and list the request.
  - **Formats.** New durable formats go into the §39 FMT table, with N and N−1 readers. `fpline.testlog/1`
    becomes FMT-TESTLOG-1 (BDF-005, Part B group 1). Record prefixes go into §0.3, and gate stage keys and classes
    into §52.3.

- **L6-06 · The beads are the live task graph (P8 §57.6, conversion record).** Integrators do not mirror individual
  beads back into §57's tables. A ruling that concerns a bead goes into `planning/review/R6-bead-actions.md` for
  polishing round PR2 to apply. Examples: a split, a new child bead, an edge, or a body change.
  - Plan-level text still changes in the plan: §55 milestone acceptance, §52.3 gate rows, the owning-section
    contracts, and the §56 package maps.
  - Splits: BD-111's WatchRule and OB-WATCH core split from GATE-DIFF-02 to protect the April 2027 BD-135 clock
    (Part B group 5).
  - Implementation and test children for M3 and later epics are placed at their milestone planning rounds (§57.1,
    Part B group 15). PR2 may create children only for M0–M2, or where the plan already names a deliverable that
    earlier milestones depend on.

- **L6-07 · Lead rulings on Part B's groups.**

  | Group | Ruling |
  |---|---|
  | 1 | Ratify BD-276's sweep. Logs written before BD-042 are validated before acceptance, or when cited. |
  | 3 | GATE-RB-01's first failure is an immediate recorded stop (BDF-054). |
  | 7 | Use a neutral intent type, with no V→K crate edge (BDF-101). Gasday and Prover compose over a neutral allocation contract (BDF-107). |
  | 12 | The Manifold–Prover VOI uses top-layer composition over neutral records (BDF-165). |

  Every other group follows L6-01 to L6-06.

## Integration (round 6)

- **One integrator per Part file,** under L5-04.
  - Each applies, for its own Part, every class-R item whose § and Part column names it.
  - An item that names several Parts is applied by each owner. Each owner applies the recommendation's wording to
    its own text, and a sync pass then reconciles them.
- **Each integrator writes** `planning/review/R6-dispositions-<Part>.md`, one row per item. Each row gives the item
  id, the ruling applied (L6-01 to L6-07), what changed, the new codes, verbs or formats, and `LEAD-R7` if any.
- **Bead actions** go to `planning/review/R6-bead-actions-<Part>.md`.
- **Appendix H** is lead-only. The lead writes the H.11 entry for round 6.
