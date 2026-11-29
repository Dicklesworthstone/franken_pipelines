# Round 6 sync: make the Parts consistent after the bead-derived rulings

Five integrators applied round 6's class-R rulings, from `planning/review/R6-from-beads.md` under
`planning/review/R6_LEAD_DECISIONS.md`. Each worked on its own Part files. Their records are:
- `planning/review/R6-dispositions-*.md`;
- `planning/review/R6-bead-actions-*.md`.

All paths are under `/Users/jemanuel/projects/franken_pipelines`.

You make the Parts mutually consistent, **mechanically**: you settle no new design.

## Work

1. **Multi-Part items.** For every BDF item that names more than one Part, check that each owner applied the same
   ruling with compatible wording, ids and milestones. Reconcile any difference toward the recommendation's
   wording.
2. **Requested ids.** Allocate every id an integrator requested from a file it did not own:
   - refusal codes in P2 §7.6, each a free number in its owning block, with name and exit class;
   - OPENs in P7 §54;
   - gate stage keys and classes in P7 §52.3;
   - FMT ids in P5 §39;
   - prefixes in P0 §0.3;
   - verbs in P5 §44.3, reusing existing verb words only.

   Then replace each request's placeholder in the Parts.
3. **Superseded-rule sweep.** Grep every Part for statements that a ruling changed: old stage owners, old
   milestones, old producer beads, old refusal uses. Update each one, or point it to the owning section.
4. **Executable mirrors.** Appendix E, G and J entries that restate a changed rule must follow their owning
   section. Appendix H is lead-only; do not touch it.
5. **Bead actions.** Merge all `R6-bead-actions-*.md` files into `planning/review/R6-bead-actions.md`:
   - remove duplicates;
   - order the actions by batch, using `planning/beads/batches/Bnn.md` to map plan ids to batches;
   - add br ids from `planning/beads/BD_TO_BR.json`, or from `external_ref` in `.beads/issues.jsonl` for beads
     created after the import.

   Bead polishing round PR2 consumes this file.
6. **Checks.** `python3 planning/tools/plan_lint.py planning/draft/P*.md --quiet` must report 0 errors. Do not add
   warnings: the baseline is 22. Then confirm two things with a script over the drafts and `.beads/issues.jsonl`:
   - every gate, KA, KILL and OPEN id named in a draft exists in §52.3 or §54;
   - no ruling moved a WP-06, WP-18, WP-28 or WP-31 deliverable into a GATE-DLV-00 to GATE-DLV-02 closure.

## Output

Write `planning/review/R6-sync-report.md`, with these parts:
- a fix ledger;
- the allocations;
- the superseded-rule sweep;
- the check results;
- "Lead requests", listing anything only the lead can decide.

## Rules

- **Write only:**
  - `planning/draft/P*.md`, except Appendix H;
  - `planning/review/R6-sync-report.md`;
  - `planning/review/R6-bead-actions.md`.
- **Do not:**
  - edit `PLAN_SPINE_D_*.md`, `planning/PLAN_SPINE.md` or any bead;
  - delete any file;
  - run cargo;
  - use git.
- **Reply.** When done, reply in one line: `DONE R6-sync <fixes> <ids allocated> <bead actions>`.
