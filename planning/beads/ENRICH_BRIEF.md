# Bead enrichment pass: make every bead self-contained

The plan's §57 bead table has been imported into `br`. Each of its rows became one bead. The import preserved every
dependency edge, including the rule-9 logging edges to BD-042. Each bead's body is currently a skeleton: the
verbatim §57 row plus an `<!-- ENRICH -->` marker.

Your job is to turn each bead in your batch into a **self-contained, self-documenting work order**. An implementing
agent must never need to open the plan. All paths are under `/Users/jemanuel/projects/franken_pipelines`.

## THE EXACT PROMPT (beads-workflow)

> OK so now read ALL of COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md; please take ALL of that and elaborate on it and
> use it to create a comprehensive and granular set of beads for all this with tasks, subtasks, and dependency
> structure overlaid, with detailed comments so that the whole thing is totally self-contained and self-documenting
> (including relevant background, reasoning/justification, considerations, etc.-- anything we'd want our "future
> self" to know about the goals and intentions and thought process and how it serves the over-arching goals of the
> project.). The beads should be so detailed that we never need to consult back to the original markdown plan
> document. Remember to ONLY use the `br` tool to create and modify the beads and add the dependencies. Use
> ultrathink.

In this pass the beads and the dependency structure already exist. You do **not** re-read the whole plan. For each
bead, read the parts of the plan that bear on it, then rewrite the bead.

## Inputs

- **The plan.** `COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md`, assembled and final for this pass. Find sections by
  heading or by id with grep. Do not read the whole file.
- **The binding sources (§0.8 of the plan).** These win over Part text for the clauses they name:
  - `planning/PLAN_SPINE_D_R5_EXT.md`;
  - `planning/PLAN_SPINE_D_R2_STATS.md`;
  - `planning/PLAN_SPINE_D_R1_STATS.md`;
  - `planning/PLAN_SPINE_D_B7_FINAL.md`;
  - `planning/PLAN_SPINE.md` §D.
- **Your batch file.** `planning/beads/batches/<batch>.md` lists your beads: the plan id, the br id and the WP
  heading.
- **A bead's current state.** Get it with `br show <br-id> --json`. To see the whole graph, use
  `bv --robot-insights` or `br dep tree <br-id>`. Never run bare `bv`.

## What to read for each bead

1. The bead's §57 row, which is already in its body. Also read its WP heading in §57 and the WP's owning sections.
   §56 and §55 map each WP and milestone to sections.
2. Every section the row cites (§n.m), and every id it names. Here is where each kind of id is defined:

   | Ids | Where they are defined |
   |---|---|
   | GATE-, KA-, KILL- | §52.3 |
   | OPEN- | §54 |
   | D-nn, AM-nn | The binding files and §D |
   | Refusal codes | §7.6 |
   | Verbs | §44.3 |
   | Crates | §42 |
   | Record prefixes | §0.3 |
   | Equations | The owning section, never the appendix copy |

3. The milestone acceptance that consumes the bead (§55.x), and the beads directly upstream and downstream of it.

## The bead body

Write the description with `br update <br-id> --description-file <file>`. Keep each body file under
`planning/beads/enrich/<batch>/<plan-id>.md` as the record. Use these sections, in this order. Omit a section only
when it truly does not apply, and say so in one line.

1. **`# BD-nnn · <title>`**, then a one-paragraph **Purpose**: what this bead delivers and for whom. The "whom" is
   usually the autonomous agent running a pipeline company, a gym entrant, or a reviewer.
2. **Background and why.** Give the domain background a strong engineer new to US/Canadian pipelines needs. That
   covers the regulatory, physical, commercial or statistical context. Also give the plan's reasoning: why this
   design, which alternatives were rejected and why, and which review findings shaped it. Keep the plan's labels:
   `[FACT]` (with its citation), `[DESIGN]`, `[HYP]`, `[TARGET]`, `[OPEN]`.
3. **Scope.** What is in, and what is explicitly out. Point to the bead that owns each out-of-scope piece, by plan
   id and br id.
4. **Design and interfaces.** Give the concrete contract:
   - the record types and fields;
   - the equations, written out in full, with units and validity domain;
   - the CLI/MCP verbs, with their classes;
   - the refusal codes, with numbers and names;
   - the key grammar;
   - the crate and module placement;
   - the file formats;
   - the determinism and replay requirements.

   Copy the exact names and numbers from the plan's registers.
5. **Binding constraints.** The D-nn, AM-nn, ADR and lead-ruling clauses that constrain this bead, quoted or exactly
   paraphrased. Also the licence and owner-decision conditions: OPEN-FSIM-LICENSE, OPEN-EBB-HARVEST and others.
6. **Acceptance criteria [TARGET].** A numbered, checkable list. Include the gate rows the bead must pass, with the
   gate id, the pass rule, the fixture and the tolerance.
7. **Tests.** Be concrete:
   - **Unit tests.** Named cases, with their inputs and expected outputs.
   - **Property or metamorphic tests.** The invariants.
   - **Golden and known-answer fixtures.** Name each and its source.
   - **End-to-end test scripts.** Each needs **detailed, structured logging**: JSONL events with the run id, seed,
     inputs digest, step, decision, refusal code and timings. The logging contract is BD-042 (rule 9).
   - **Negative tests.** The refusals that must fire.
8. **Dependencies.** For each upstream bead, give its plan id and br id and what it provides to this bead. Do the
   same for the main downstream consumers.
9. **Risks, kill criteria and OPENs.** What could make this bead wrong or unnecessary. The KILL- rows that govern
   it. Open questions, by OPEN id, with the default that applies until each is decided.
10. **Provenance.** The plan sections, and the review items that changed this bead, for example R5-ext1 C-01 or
    R4-cod2-05. Mark it "for traceability only; this bead is complete without them".

Also set the short fields:
- `br update <br-id> --acceptance-criteria "<the numbered list, compact>"`;
- `br update <br-id> --notes "<one line: key risks and OPENs>"`.

Use a Python `subprocess` argument list, not shell quoting, when you pass long text.

Typical length is 500–1,500 words. Epics are an exception: they summarise their children, with br ids, and the
milestone's acceptance. **Never thin a bead to save space. Do not oversimplify, and do not drop any feature,
check, fixture or constraint in the plan.**

## Rules

- **Change nothing but the four fields.** Use only the `br` CLI to modify beads. In this pass, change only the
  description, acceptance-criteria, notes and design fields.
- **Leave the graph alone.** Do not add or remove dependencies. Do not create, close or delete beads. If you think
  the graph or the decomposition is wrong, write it down in `planning/beads/enrich/<batch>-proposals.md`: the
  missing test bead, the wrong edge, the bead that should split. The polishing rounds act on that file.
- **Invent nothing silently.** Where the plan is silent and the bead needs a decision, write it as `[DESIGN,
  proposed at enrichment]`, and list it in the proposals file.
- **Keep the plan's ids, numbers, labels and owner-decision defaults exactly.** A HYP or TARGET never becomes a
  FACT.
- **Concurrency.** Other workers are updating other beads at the same time. Touch only the beads in your batch.
  Pass `--lock-timeout 60000` to every `br` call. If a call fails on a lock, retry it.
- **Do not:**
  - delete any file;
  - run cargo;
  - use git;
  - edit the plan or any planning file other than your enrich directory and your proposals file.
- **Reply.** When done, reply in one line: `DONE BEADS-ENRICH-<batch> <beads enriched> <proposals>`.
