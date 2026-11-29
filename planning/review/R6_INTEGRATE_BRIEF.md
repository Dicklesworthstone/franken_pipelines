# Round 6 Part integration: apply the bead-derived rulings

You integrate review round 6 into the Part files you own. All paths are under
`/Users/jemanuel/projects/franken_pipelines`.

## Read first

1. `planning/review/R6_LEAD_DECISIONS.md`, the binding rulings L6-01 to L6-07.
2. `planning/review/R6-from-beads.md`, the defect register. Apply its class-R rows. The class-M rows are already
   fixed in the drafts.
3. `planning/beads/polish/PR1/LEAD.md`, the "Rulings for the lead" section, for context.
4. The §0.8 binding files, in the order they rank: `planning/PLAN_SPINE_D_R5_EXT.md`, R2_STATS, R1_STATS, B7_FINAL,
   then `planning/PLAN_SPINE.md` §D.

## Your work

- **Items.** For every class-R row whose "§ and Part" column names one of your Parts, apply the ruling to your Part
  text. Locate the text by § and content, not line number.
- **Write the change in the plan's style:**
  - keep its labels (FACT, DESIGN, HYP, TARGET and OPEN);
  - use the exact ids;
  - use no growth padding;
  - point to the owning section rather than duplicating it (L5-10).
- **Items that name several Parts.** Apply the part that concerns your own text. Use the recommendation's wording,
  so the owners of the other Parts can match it.
- **The four rulings that qualify L6-01:**
  - **Statistics (L6-02).** Add the OPEN and keep the rule.
  - **Owner decisions (L6-03).** Write an owner-gated stage with its default.
  - **M0–M2 (L6-04).** Make additive changes only, and leave every firewall intact.
  - **Registries (L6-05).** Reuse existing codes and verb words wherever you can.
- **New registry entries.** Allocate any new refusal code from a free number in its owning block in §7.6, but only
  if P2 is yours. Otherwise, list the request in your dispositions file. The same applies to new OPEN ids (P7 §54),
  gate stage keys (P7 §52.3), FMT ids (P5 §39) and prefixes (P0 §0.3): make the entry if you own the file, and
  otherwise request it.
- **Bead-level consequences (L6-06).** Write them to `planning/review/R6-bead-actions-<Part>.md` and do not mirror
  them into §57's tables. Each line gives the BDF id, the plan id and br id where known, and the action: split,
  child, edge, body change or test bead.
- **Dispositions.** Write `planning/review/R6-dispositions-<Part>.md`. Each row gives:
  - the BDF id;
  - the ruling applied;
  - what changed, by §;
  - any new id allocated or requested;
  - `LEAD-R7` with your evidence, if you show that a recommendation is wrong.

## Rules

- **Edit only your own Part files.** Other integrators are editing the other Parts at the same time.
- **Do not edit:**
  - `PLAN_SPINE_D_*.md`;
  - `planning/PLAN_SPINE.md`;
  - Appendix H of P9;
  - the beads;
  - any other Part.
- **Lint.** Run `python3 planning/tools/plan_lint.py planning/draft/P*.md --quiet` when you finish. It must report 0
  errors. A warning about an id another Part owns is expected until the sync pass.
- **Do not:**
  - delete any file;
  - run cargo;
  - use git.
- **Shell redirects.** Be careful with them: a bare `>` followed by a number creates a file.
- **Reply.** When done, reply in one line: `DONE R6-<Parts> <items applied> <LEAD-R7> <new ids> <bead actions>`.
