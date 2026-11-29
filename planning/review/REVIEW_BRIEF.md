# Plan review brief (planning-workflow rounds)

The plan under review is `/Users/jemanuel/projects/franken_pipelines/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md`,
assembled from `planning/draft/P*.md`.

It is too large to paste into a prompt, so you read it from disk in full: the whole file, or your assigned Parts plus
Part 0 and §D of `planning/PLAN_SPINE.md`. Wherever the exact prompt below says "the plan shown below", it means that
file.

## THE EXACT PROMPT

```
Carefully review this entire plan for me and come up with your best revisions in terms of better architecture, new features, changed features, etc. to make it better, more robust/reliable, more performant, more compelling/useful, etc. For each proposed change, give me your detailed analysis and rationale/justification for why it would make the project better along with the git-diff style change versus the original plan shown below:
```

## Context the reviewer needs (the owner's goal, verbatim)

"A complete bottoms up simulation system and 'gym' for doing and studying all aspects of pipeline management to make
the most productive use and money over the long term of these assets; to be the optimal agent-intuitive,
agent-ergonomic, agent-legible system for AI agents to manage entire pipeline companies and assets end to end
autonomously and unlock massive performance improvements and efficiencies." It is built on asupersync and the
FrankenSuite, and it leverages and expands frankensim and its materials database. franken_mining is the worked example.

## Ground rules for reviewers

1. **What not to change.** The decisions in `planning/PLAN_SPINE.md` §D, as superseded by
   `planning/PLAN_SPINE_D_B7_FINAL.md`, survived adversarial multi-family review. You may propose changing one, but
   only with new evidence or a concrete counterexample, labelled `RE-OPEN D-xx`. Most value is elsewhere:
   - architecture;
   - missing features;
   - agent ergonomics;
   - workflows;
   - sequencing;
   - redundancy across Parts. The plan is about 16k lines; say what should be cut or merged, and where.
2. **Format of each change.** Give:
   - an id (`R<round>-<reviewer>-nn`);
   - a title;
   - the plan sections affected;
   - your analysis and rationale;
   - a git-diff style change against the plan text, quoting the exact original lines (`-`) and the replacement
     (`+`);
   - your confidence (high, medium or low);
   - the category: architecture, feature, changed-feature, robustness, performance, ergonomics, cut/merge, or
     correctness.
3. **Ordering.** Rank by expected value. 15–40 changes is typical. Quality over count; no style-only edits.
4. **Labels.** Respect the plan's labels (FACT/DESIGN/HYP/TARGET/OPEN). Never turn a TARGET into a FACT. Cite sources
   for any new FACT.
5. **Where to write.** Write ONLY your output file, named in your assignment. Delete nothing. Do not run cargo.
