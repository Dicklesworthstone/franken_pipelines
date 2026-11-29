# Common brief for plan-drafting agents

You are drafting one Part, or a group of sections, of `COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md`. The project
is franken_pipelines, at `/Users/jemanuel/projects/franken_pipelines`. It is:

- a bottom-up simulation system;
- a "gym" for AI agents;
- an evidence-first operating layer for US oil and gas pipelines, with Canadian data and interfaces and a short
  Mexico note.

Its goal is that AI agents can manage whole pipeline companies and assets end to end, in a way that is
agent-intuitive, agent-ergonomic and agent-legible, and makes the most productive long-run use of the assets. It is
built on asupersync and the FrankenSuite (Rust). It grows frankensim's physics and its materials database (fs-matdb)
into the pipeline domain. franken_mining's comprehensive plan is the worked example of the plan's form and doctrine.

## Binding inputs (read first, in this order)

1. `/Users/jemanuel/projects/franken_pipelines/AGENTS.md` (workspace rules).
2. `/Users/jemanuel/projects/franken_pipelines/planning/PLAN_SPINE.md`, in full. It defines:
   - the style rules (S1);
   - the subsystem names (S2);
   - the ID prefixes (S3);
   - the outline and numbering (S4);
   - the ID ranges (S5);
   - the **decision register §D**, which is binding.

   Do not contradict §D. If you believe §D is wrong, implement it anyway and add an `OPEN-<AREA>-n` item in your
   section that states the problem and the evidence. Say so in your reply.
3. `/Users/jemanuel/projects/franken_pipelines/planning/draft/P0_document_control.md`, the already drafted Part 0.
   Match its voice, labels and conventions. It uses `fpline` naming (D-32).

## Source material (read what your sections need; cite precisely)

- **Brenner passes:** `planning/brenner/B1_network_and_physics_representation.md`,
  `B2_gym_design_and_epistemics.md`, `B4_substrate_and_integration.md`, `B5_wedge_sequencing_premortem.md`,
  `B6_integrity_safety_controlroom_ot.md`. B3 (commercial) may appear later; use it if present. Their §8 "design
  consequences" sections are the richest input.
- **Modes-of-reasoning raw passes:** `planning/mor/.mor/run-20261127T235105Z/raw/P00…P06*.md`.
- **The evidence index:** `planning/mor/MOR_CASE.md` (E001–E075 plus additions). Cite `E###`.
- **Research digests (with file:line citations into the sibling repos):** `planning/research/`:
  - `R1_frankensim_and_matdb.md`;
  - `R2_suite_asupersync_and_siblings.md`;
  - `R3_mining_partIII_a_transplants.md`;
  - `R4_mining_partIII_b_transplants.md`;
  - `R5_franken_accounting_fit.md`;
  - `R6_public_data_catalog_us_canada.md`;
  - `parts/`.
- **Deep-research documents:** `/Users/jemanuel/projects/franken_pipelines/deep-research-result-chatgpt.md` (cite as
  `DR`) and `deep_research_prompt.md`.
- **The mining plan (form and doctrine model):**
  `/Users/jemanuel/projects/franken_mining/COMPREHENSIVE_PLAN_FOR_THE_DESIGN_OF_FRANKENMINING.md`. Its section map:
  - Part 0 at L20, Part I at L213;
  - Part II Plumb §6–§10 at L515–1098;
  - Part III §11–§24 at L1100–5614, where §20 Touchstone (L3944) and §21 Bullion (L4260) are the reconciliation
    and accounting models, §22–§23 are Helm, and §24 is Hallmark;
  - Part IV substrate §25–§32 at L5614–7164, where §26 Bedrock is at L5808 and §30 Adit at L6731;
  - Part V gates and risks at L7164–7541;
  - Part VI delivery at L7541 onward.

  Read the analogous mining sections for depth, structure and the level of mechanism detail expected. Then write
  the pipeline version. Restate mechanisms in full: a fresh agent must not need the mining plan.
- **Primary code, when a claim about it is load-bearing.** Use `rg` and `sed -n` on the siblings (read-only):
  `/Users/jemanuel/projects/frankensim`, `asupersync`, `franken_mining`, `franken_accounting`,
  `franken_oil_refining`.

## What each section must contain

Each section needs:

- the purpose and the questions it answers for its readers (agents first);
- the objects and records, with field lists, ID prefixes and `fpline-*` crate homes;
- the mechanisms and algorithms, with the equations written out (Unicode maths) where physics, statistics or
  economics is involved;
- invariants (`INV-<AREA>-nn`), guards (`G-`) and refusal codes (`FPLINE-REF-nnn`, in the right family);
- the agent surface: verbs, inputs and outputs, refusals, and how an agent discovers and uses it;
- the gym hooks: what Hydrotest simulates for this subsystem, what is sealed truth, what the agent observes, and
  what is scored;
- the public-data hooks: which free sources feed it, and how;
- known-answer and verification tests (`KA-`, `GATE-<AREA>-nn`);
- milestone placement (M0–M6, per D-12);
- `OPEN-` items;
- the pipeline-specific realism that a practising pipeline engineer, scheduler, rates analyst, integrity engineer
  or controller would expect. Use real industry terms, real regulations (with the CFR section) and real standards
  (API 1160/1163/1164/1173/1130/1175, ASME B31.4/B31.8/B31.8S, AGA 3/7/8/9/11, NAESB WGQ, and so on).

Use tables for records and registries, and prose for reasoning.

## Rules

- **Labels.** Every number and every load-bearing statement carries [FACT], [DESIGN], [HYP], [TARGET] or [OPEN].
  FACTs cite their source. No franken_pipelines code exists, so nothing may be presented as a measured result of
  it. Planning quickies from the B-passes are "planning quickie, single run".
- **Verify any regulatory or standard citation you make load-bearing.** Use eCFR or the issuing body. Web fetches
  are allowed for public regulations and data documentation. Never put personal or project details in a request.
- **Where you may write.** Write ONLY the file you are assigned under
  `/Users/jemanuel/projects/franken_pipelines/planning/draft/`. Do not edit any other file. Do not delete anything.
  Scratch files go under
  `/Volumes/SANDISK_SSD/tmp/claude-501/-Users-jemanuel-projects-franken-pipelines/5c9fdd00-2fd9-405c-b900-e7fcdbe94fbf/scratchpad/draft/<your file stem>/`.
- **Do not run cargo builds.** Do not run `br`. No git state changes.
- **Format.** Start the file with the Part heading or section headings exactly as numbered in PLAN_SPINE S4, using
  `#` for Parts, `##` for numbered sections and `###` for subsections (for example `### 13.4`).
- **Length.** Stay within your assigned line range. Depth beats breadth, but cover every section in S4 that is
  assigned to you.
- **Write in chunks.** Write the file in several steps (create, then append with Edit), so that a context limit
  never loses the whole draft.
- **Reply.** Reply in ≤12 lines:
  - file path and line count;
  - the 3–5 most consequential design choices you made beyond §D;
  - every `OPEN-` you raised against §D;
  - any source you could not verify.
