# Common brief for Brenner hypothesis passes B1–B6 (franken_pipelines, 2026-11-27)

Session id `RS-20261127-franken-pipelines-design`. Mode: `fresh-question` (design-space investigation, archetype A1
design review). Tier: T3 (strategic). Coordination: files, not Agent Mail. Ledger: the markdown verdict register in
your own output file, not `br`.

Roster: B1–B6 are independent Claude-family passes. Each pass runs the Brenner loop alone, on one question, as
proposer, investigator, devil's advocate and adjudicator in sequence, and must actively attack its own favourite. A
later live NTM cross-family squad (B7: Codex and Gemini panes) will attack the surviving hypotheses. Make your
falsifiers sharp enough that another model family can fire them.

## Inputs (read before proposing)

- `planning/mor/MOR_CASE.md`: Decision Contract, Evidence Index E001–E075, Assumptions, Pivotal Unknowns PQ-1–PQ-8.
  Cite E ids.
- The research digests `planning/research/R1–R6` and `planning/research/parts/`. Read the sections your question
  needs, not everything.
- `deep-research-result-chatgpt.md` (DR) for industry substance.
- The mining worked example: `/Users/jemanuel/projects/franken_mining/COMPREHENSIVE_PLAN_FOR_THE_DESIGN_OF_FRANKENMINING.md`
  and its Brenner passes `/Users/jemanuel/projects/franken_mining/planning/brenner/B1–B7*.md`. Read B5 and B7 for
  the format and the level of rigour expected.
- Primary repositories under `/Users/jemanuel/projects/` when a claim about code matters. They are read-only.
- The web, for regulatory, industry and data facts. Never include personal or project details in queries. Tag web
  items V-P (primary read), V-S (secondary) or UNV, with the URL and access date.

Do not read `planning/mor/.mor/` raw outputs, other B-pass files, or `planning/idea_wizard/`. Independence matters.

## Method (mandatory)

1. **Frame.** Write the question of record and its falsifier: what observation would make the whole framing wrong.
2. **Propose.** At least four hypotheses (H-Bn-1 …). Each has a claim, mechanism, falsifier (✂: a pattern
   forbidden if the hypothesis is true), expected evidence (⌂: what you would see if it were true), category and
   origin. At least one must be `origin: third_alternative` (§103: "both could be wrong"), and it must not be a
   blend of the others.
3. **Test, refuter first.** For each hypothesis, look for disconfirming evidence before supporting evidence. Cite
   EV items with anchors (E ids, file:line, URL). Run quickie pilots where cheap: a calculation, a grep, reading a
   real public dataset's schema or sample, a Fermi estimate with units. Any assumption of type `scale_physics` must
   show its calculation.
4. **Attack.** Cross-examine the two strongest surviving hypotheses against each other on a discriminating
   prediction. Kill (†) whatever fails its falsifier. Downgrade whatever survives only in restated form. Do not
   relax a falsifier after seeing evidence.
5. **Quarantine anomalies (ΔE)** that fit no hypothesis. Do not patch them into a theory.
6. **Distil.** A verdict register with one row per hypothesis: state (refuted / downgraded / survives / open), the
   decisive evidence, and the plan implication.

## Output file structure

Write exactly one file, `planning/brenner/B<n>_<slug>.md`, with:

- **Header.** Session id, pass id, date, inputs read, and the statement that nothing else was modified.
- **Labels line.** [FACT] sourced; [DESIGN] a choice this pass recommends; [HYP] a testable belief; [TARGET] a
  number to hit; [OPEN] undecided or unknown. Numbers are targets, budgets or public figures, never
  franken_pipelines results.
- **§0 Verdict in brief.** At most 15 bullets.
- **§1 Web and source checks** that sharpen or contradict MOR_CASE. A table: #, finding, label, effect on the case.
  Then checked nulls.
- **§2 Decision frame.** Goal, constraints, asymmetric failure costs, available observables.
- **§3 Question of record and falsifier.**
- **§4 Hypothesis slate.** For each H: claim, mechanism, ✂ falsifier, ⌂ expected evidence, category, origin.
- **§5 Evidence and refutation.** For each H: refuter evidence first, then support, then verdict with reason.
- **§6 Cross-examination** of the leading pair and the adjudication.
- **§7 Decisive tests and quickies.** The ones you ran (with results) and the ones the plan should schedule (with
  cost and kill thresholds).
- **§8 Design consequences for the plan.** Concrete: objects, invariants, gates, kill criteria, IDs to reserve.
  Mark each [DESIGN] and give the reason.
- **§9 Pre-mortem.** The ways this area fails in implementation or adoption, with early warning signs.
- **§10 Anomaly register.**
- **§11 Verdict register.** Table: H | short claim | state | decisive evidence | plan implication.
- **§12 Open questions for the owner.** Only those that are genuinely the owner's to decide.

Aim for depth, not length. 400–900 lines is typical. Write in plain, direct English, with Unicode maths and no LaTeX.
When you finish, reply with at most 12 lines: the surviving hypotheses, the refuted ones, and the three most
consequential design implications.

## Rules

- Read-only except your own output file. No deletions, no builds. Scratch work goes under
  `/Volumes/SANDISK_SSD/tmp/claude-501/-Users-jemanuel-projects-franken-pipelines/5c9fdd00-2fd9-405c-b900-e7fcdbe94fbf/scratchpad/brenner/<pass>/`.
- Do not recommend replacing project-defining substrate (Rust, asupersync, FrankenSuite, frankensim).
- Do not decide owner-only questions (license rider, liability, outreach). List them in §12.
- No hedging prose in the distillation ("perhaps", "it might be"). State the verdict and cite the evidence, or mark
  the item [OPEN].
