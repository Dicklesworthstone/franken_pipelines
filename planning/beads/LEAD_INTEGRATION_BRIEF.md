# Lead integration of a polishing round

You integrate polishing round PR<n> of the franken_pipelines beads. You act for the lead in everything except the
rulings, which you list for the lead. All paths are under `/Users/jemanuel/projects/franken_pipelines`.

## Inputs

- **This round's notes.** `planning/beads/polish/PR<n>/Bnn-notes.md`, one per batch. Each has these sections: beads
  changed, beads created, edges added, proposals for the lead, design items, plan defects, verdict.
- **New beads.** `planning/beads/polish/PR<n>/Bnn-created.jsonl`.
- **Earlier proposals.** The enrichment proposals in `planning/beads/enrich/Bnn-proposals.md` and
  `Bnn-proposals-partial/`. They matter only where a PR<n> worker said it deferred or declined one and gave the
  lead the decision.
- **The plan and binding files.** The plan is `COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md`, assembled from
  `planning/draft/P*.md`, with the §0.8 binding files. The plan is the ground truth.
- **Tools:**
  - `python3 planning/tools/beads_check.py`, the quality gate;
  - `python3 planning/tools/beads_diff.py diff <tag> live`, to measure change (snapshots are in
    `planning/beads/snapshots/`);
  - `bv --robot-insights`, `--robot-plan`, `--robot-suggest`, `--robot-alerts` and `--robot-priority`. **Never run
    bare `bv`.**

## Work, in order

1. **Cross-batch bead fixes.** Apply every proposal for the lead that is mechanical and supported by the plan.
   Check each against the plan before you apply it.
   - **Edges.** Add the missing edges between beads in different batches with `br dep add <child> <parent>`. `br`
     refuses a cycle; if it does, record the edge as declined.
   - **Bodies.** Where a bead gained an upstream edge, its body must name the new upstream, by plan id and br id,
     and say what that upstream provides. Make the minimal edit with `br update --description-file`, and keep the
     body file as `planning/beads/polish/PR<n>/LEAD/<plan-id>.md`.
   - **Retitles and fields.** Make the housekeeping retitles and the label and priority fixes the notes justify.
   - **Edge removals.** Under plan §57.7 rule 2, remove an edge only when it is proven redundant (implied
     transitively) or proven wrong, and record the reason in LEAD.md. The command is `br dep remove <child>
     <parent>`. If an edge is merely weak, record it and do not remove it.
   - **Never** close, delete or reopen a bead, or change a status.
2. **The plan-defect register.** Collect every "plan defects" item from all batches into
   `planning/review/R6-from-beads.md`. Merge duplicates and verify each one against the plan text by grep.
   - **Columns.** Give each item an id (`BDF-nn`), the § and Part file, the defect, the evidence (quoted plan text
     on both sides), the batches that reported it, and a class:
     - **M (mechanical).** Stale counts, a number that disagrees with its derivation or binding source, a typo in an
       id, a missing cross-reference. The fix is unambiguous.
     - **R (ruling).** The plan contradicts itself on a design choice, a milestone placement or an ownership
       question, and a decision is needed.
     - **N (not a defect).** Explain why it is not one.
   - **Fix every class-M item in `planning/draft/P*.md`.** Locate the text by § and content, never by line number.
     Do not edit `PLAN_SPINE_D_*.md`, `planning/PLAN_SPINE.md` or Appendix H. After the fixes,
     `python3 planning/tools/plan_lint.py planning/draft/P*.md --quiet` must report 0 errors. Also update any bead
     body that quotes the old text.
   - **For each class-R item,** give the options and your recommendation, with its consequences for the beads. Do
     not apply class-R items.
3. **Graph health.** Run the `bv` robot commands and the checker, then report:
   - cycles, which must be none;
   - roots and orphans;
   - articulation points and bottlenecks;
   - the longest chain;
   - priority misalignments that `bv --robot-priority` flags with high confidence (apply these if the plan
     supports them).

   Then confirm that the §57.6 firewall rules still hold on the live graph:
   - the closures of BD-107, BD-184 and BD-204 contain no WP-06, WP-18 or WP-28 bead, no BD-056, BD-067 or BD-170,
     and no bead from M3 or later;
   - no WP-31 bead lies in any GATE-DLV closure.

   Work these out from `.beads/issues.jsonl` with a script.
4. **`planning/beads/polish/PR<n>/LEAD.md`.** Record:
   - every change you applied, and every proposal you declined, with its reason;
   - the graph-health results;
   - the `beads_diff` summary against the round's starting snapshot;
   - the round verdicts per batch;
   - **Rulings for the lead.** The class-R items in compact form, plus any bead-level decision only the owner or the
     lead can make.

## Rules

- **Tools.** Change beads only with `br`, and pass `--lock-timeout 60000` on every call. Pass long text through a
  Python `subprocess` argument list. Never run bare `bv`.
- **Write only:**
  - `planning/beads/polish/PR<n>/LEAD.md` and `LEAD/`;
  - `planning/review/R6-from-beads.md`;
  - the class-M fixes in `planning/draft/P*.md`.
- **Do not:**
  - delete any file;
  - run cargo;
  - use git.
- **Shell redirects.** Be careful with them: a bare `>` followed by a number creates a file. Work files go under
  `planning/beads/polish/PR<n>/LEAD/` or your own scratch directory.
- **Keep the plan's labels, ids and owner-decision defaults exactly.** Never thin a bead, and never drop a feature.
- **Reply.** When done, reply in 8 lines or fewer, with:
  - the cross-batch fixes applied and the edges added or removed (counts);
  - the defects by class: M fixed, R open, N;
  - the graph-health headline;
  - the top rulings needed.
