# Bead polishing round: check every bead super carefully

The plan's §57 became 263 beads in `br`, and an enrichment pass rewrote each one as a self-contained work order. This
round polishes one batch of those beads in **plan space**, before any code exists. All paths are under
`/Users/jemanuel/projects/franken_pipelines`.

## THE EXACT PROMPT (beads-workflow, standard polish)

> Reread AGENTS dot md so it's still fresh in your mind. Check over each bead super carefully-- are you sure it
> makes sense? Is it optimal? Could we change anything to make the system work better for users? If so, revise the
> beads. It's a lot easier and faster to operate in "plan space" before we start implementing these things!
>
> DO NOT OVERSIMPLIFY THINGS! DO NOT LOSE ANY FEATURES OR FUNCTIONALITY!
>
> Also, make sure that as part of these beads, we include comprehensive unit tests and e2e test scripts with great,
> detailed logging so we can be sure that everything is working perfectly after implementation. Remember to ONLY use
> the `br` tool to create and modify the beads and to add the dependencies to beads. Use ultrathink.

Here "AGENTS dot md" means:
- `/Users/jemanuel/projects/AGENTS.md`, the workspace rules;
- the plan's §0 doctrine: its labels, registries and binding precedence;
- §0.8, which ranks the binding files.

## Your inputs

- **Round and batch.** The dispatch message names your round (`PR<n>`) and your batch (`Bnn`). The batch's beads
  are listed in `planning/beads/batches/Bnn.md`, which gives each one's plan id and br id.
- **Proposals.** The enrichment worker's proposals are in `planning/beads/enrich/Bnn-proposals.md`. Earlier
  rounds' notes are in `planning/beads/polish/PR*/Bnn-*.md`. Act on every proposal that concerns your batch.
- **Checker output.** Run `python3 planning/tools/beads_check.py BD-nnn ...` with your batch's plan ids. Fix every
  failure it reports for those beads. The checks are:

  | Check | What it tests |
  |---|---|
  | S | Sections present |
  | W | Word count |
  | T | Test coverage |
  | F | Short fields set |
  | X | Cross-references resolve |
  | R | GATE, KA, KILL and OPEN ids exist |

- **The plan and binding files.** `COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md`, and the §0.8 binding files in the
  order they rank: R5_EXT, R2_STATS, R1_STATS, B7_FINAL, then PLAN_SPINE §D. Grep them by id or section; do not read
  them whole. The plan is the ground truth for every fact, number and id. Where a bead and the plan disagree, the
  bead is wrong.
- **The graph.** Use `bv --robot-insights`, `bv --robot-plan`, `bv --robot-suggest`, `bv --robot-alerts` and
  `bv --robot-priority`. Use `br dep tree <id>` and `br show <id> --json` for single beads. **Never run bare `bv`.**

## What to check in every bead

1. **Correctness against the plan.** Check every equation, unit, threshold, refusal code (number and name), verb,
   key, gate pass rule, fixture, tolerance, milestone and owner-decision default against its owning section and the
   binding clauses.
   - Fix any drift.
   - A `[HYP]` or `[TARGET]` never becomes `[FACT]`.
   - A frozen or unconverged statistics rule (D-21, D-24, GATE-GYM-STATREV-01) stays frozen.
2. **Self-containment.** An implementer must be able to work from this bead alone. Look for undefined terms, a "see
   §x" pointer standing in for content the bead needs, and unstated interfaces to neighbouring beads. Inline the
   missing material.
3. **Optimality for users.** The users are:
   - the autonomous agent running a pipeline company;
   - gym entrants;
   - reviewers;
   - the owner.

   Ask whether the design serves them better with a change: a missing diagnostic, an unclear refusal, an awkward
   verb, a missing replay hook. Make improvements the plan supports. If an improvement has no basis in the plan,
   write it as `[DESIGN, proposed at polish PR<n>]` and list it in your notes file.
4. **Tests.** Each bead needs all of these, named concretely:
   - unit tests;
   - property or metamorphic invariants;
   - golden and known-answer fixtures;
   - negative and refusal tests;
   - end-to-end scripts that emit **detailed structured JSONL logs**, following the BD-042 contract: run id, seed,
     inputs digest, step, decision, refusal code and timings.

   Where a feature's verification is large enough to be its own work, create a test bead. The rules for new beads
   are below.
5. **Decomposition.** Split a bead that holds several separable deliverables. Do it by creating child beads with
   allocated ids, and keep the original as the integrating bead. Also check whether each epic's children cover the
   milestone acceptance it summarises.
6. **Dependencies.** Look for missing edges, such as a bead that uses a contract produced elsewhere without
   depending on it. Look for edges that are wrong or redundant: record those, but do not remove them yourself.
7. **No loss.** Never drop a feature, check, fixture, constraint, OPEN or kill criterion. If text moves to a child
   bead, the parent names it, with its plan id and br id.

## How to change beads

- **Text fields.** Write new text with `br update <br-id> --description-file <file>`. Also use
  `--acceptance-criteria`, `--notes` and `--design` as needed. Pass `--lock-timeout 60000` on every call. Pass long
  text through a Python `subprocess` argument list, not shell quoting.
- **Body records.** Keep each body you write as `planning/beads/polish/PR<n>/Bnn/<plan-id>.md`. Write a new file
  each round; never overwrite an earlier round's file.
- **New beads.** Use only the plan ids allocated to you, which are listed below. Create each with:

  ```
  br create --title "BD-nnn · <title>" -t <task|test|epic> -p <prio> -l "<labels>" --external-ref BD-nnn \
    --slug bd-nnn --description-file <file> --json --lock-timeout 60000
  ```

  - Copy the labels from the bead it serves: the milestone, the WP, the lane, and `polish-pr<n>`.
  - A new test bead must depend on `BD-042`.
  - Use the full ten-section body (ENRICH_BRIEF.md).
  - Append one JSON line per new bead to `planning/beads/polish/PR<n>/Bnn-created.jsonl`:
    `{"plan": "BD-nnn", "br": "<id>", "serves": "BD-mmm", "why": "..."}`.
- **Adding edges.** `br dep add <child> <parent>` means the child depends on the parent. `br` refuses any edge that
  would create a cycle. If it refuses, rethink the edge. Do not force it.
  - You may add edges that touch your batch's beads or the beads you created.
  - A missing edge between two beads that are both outside your batch goes in your notes file.
- **Never:**
  - remove an edge;
  - close, delete or reopen a bead;
  - change a status;
  - change priority, labels or title, except on beads you created.

  Write any such proposal in `planning/beads/polish/PR<n>/Bnn-notes.md`, with your evidence; the lead applies it.

## The notes file

Write `planning/beads/polish/PR<n>/Bnn-notes.md` with these parts:
1. A line per bead changed, saying what changed and why. Use the plan id.
2. The beads you created.
3. The edges you added.
4. Proposals for the lead: edges to remove, re-prioritisation, splits that cross batches, and edges outside your
   batch.
5. The `[DESIGN, proposed at polish]` items.
6. Plan defects found, where the plan itself is wrong or self-contradictory. Give the § and your evidence. Do not
   edit the plan.
7. Your verdict for the batch, as one of:
   - `material`: you made structural or correctness changes;
   - `marginal`: wording only;
   - `none`.

## Rules

- **Concurrency.** Other workers are polishing other batches at the same time. Touch only your batch's beads and
  the beads you create.
- **If `br` fails on a lock,** retry it.
- **Do not:**
  - delete any file;
  - run cargo;
  - use git;
  - edit the plan, the drafts or any planning file other than your `planning/beads/polish/PR<n>/` outputs.
- **When done,** run `python3 planning/tools/beads_check.py BD-nnn ...` on your batch and on the beads you
  created. It must report no failures for them.
- **Reply in one line:**
  `DONE BEADS-POLISH-PR<n>-Bnn <beads changed> <beads created> <edges added> <verdict>`.

## Plan-id allocation for new beads

Round PR<n> and batch Bnn (nn = 1..10) get 12 plan ids:

```
first = 264 + ((n - 1) * 10 + (nn - 1)) * 12
ids   = first .. first + 11
```

| Round | Batch | Ids |
|---|---|---|
| PR1 | B01 | BD-264..BD-275 |
| PR1 | B10 | BD-372..BD-383 |
| PR2 | B01 | BD-384..BD-395 |

If you need more than 12, stop at 12 and list the rest as proposals.
