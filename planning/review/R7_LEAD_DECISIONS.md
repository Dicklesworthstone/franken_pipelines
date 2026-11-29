# Round 7 lead decisions: the defects found in polishing round PR2

**Input.** `planning/review/R7-from-beads.md`, the PR2 lead integration, Part A. It holds 36 findings: 12 class M,
already fixed in the drafts; 5 class R; and 19 class N, most of them re-raises that round 6 had already ruled on.

PR1 produced 188 findings and PR2 produced 36, which is the steady-state trend H.12 anticipates.

- **L7-01 · Adopt the recommendations.** For BDF7-06, BDF7-26, BDF7-34, BDF7-35 and BDF7-36, the ruling is the
  recommendation in "Open rulings", as written. L6-02 to L6-06 still apply:
  - statistics stay frozen;
  - owner decisions stay owner-gated;
  - M0–M2 changes are additive only, and the firewalls stay intact;
  - registry entries are reused (verbs use the existing words `run` and `show`);
  - the beads are the live task graph.
- **L7-02 · Scheduling authority (BDF7-06).** The bead DAG in `.beads/` is the scheduling authority. Projected onto
  (WP, milestone) slices, it has strongly connected components. §56.1–§56.3 and §57.6 must:
  - report those components as coordination groups;
  - not claim that the package graph is acyclic;
  - keep the firewalls and the WP-31 exclusion exactly as they are.

  §57.6's earlier figure, "59 slices and 167 edges, acyclic", described the pre-polish table. Mark it as historical,
  with its date.
- **L7-03 · Items fixed at decomposition (BDF7-34, BDF7-36).** These are fixed at their milestone decomposition
  rounds, M5 and M4. The plan records the rule now, and the stage roster later.
- **L7-04 · Bead consequences.** Each item's bead consequences go to `planning/review/R7-bead-actions.md`, for
  polishing round PR3. PR3 also refreshes every bead the class-M quoter audit lists.

One integrator applies all five items, because no other agent edits the plan during round 7.
- **L7-05 · PR2 Part B's groups 6 to 8** (`planning/beads/polish/PR2/LEAD.md`).
  - **Group 6 (registry and durable-format owners).** Polishing round PR3 assigns each named item to the bead in its
    batch whose deliverable the plan already names. Examples: `check-roster`, the schema-only scaffold, FIX-PUB-1,
    Q-RATES-05 to Q-RATES-07, BD-043's fault ids, `gate run --from-record`, and the watch, injection and packet field
    schemas. An item with no such deliverable is recorded for its milestone decomposition, not invented. The
    625/711 mirror is complete in REGISTRIES (round-6 additions). The bootstrap count of 268 is BDF7-02's
    class-M fix.
  - **Group 7 (frozen statistics).** Rulings L6-02 and L7-01 apply. The AM-23 reservation and board writer is a
    structural owner and is assigned. The zero-draw, record-only and withheld-rank defaults stay. No proposal-level
    choice may change D-21, D-24 or a frozen procedure.
  - **Group 8 (owner scope).** Ruling L6-03 applies. No conditional link is added before the owner selects the scope,
    the rights and the frozen input identity. The dormant, withheld or local-incubation default holds until then.
