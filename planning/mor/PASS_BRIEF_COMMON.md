# Common brief for every modes-of-reasoning pass (run 20261127T235105Z)

RUN_ID `20261127T235105Z`. Project: `/Users/jemanuel/projects/franken_pipelines` (no code yet; not a git repository).
Case file: `planning/mor/MOR_CASE.md`. Read its Decision Contract, Evidence Index (E001–E075), Assumptions and
Pivotal Unknowns in full, then inspect the cited sources directly. Do not rely on the case file's one-line summaries
when a claim depends on detail.
Run directory: `planning/mor/.mor/run-20261127T235105Z/`.

## Epistemic integrity rules

Your objective is the most truthful and decision-useful result supported by accessible evidence. Your reasoning
mode is a bounded operation, not a persona, ideology, or side to advocate. You are not required to disagree,
criticize, produce a finding, be novel, or fill a quota. A checked NO_MATERIAL_INCREMENT result is fully
acceptable after you state what you examined.

**Read-only boundary.** This is analysis, not implementation. Do not modify any repository file other than your
own raw output, and do not modify any file under `/Users/jemanuel/projects/` other than that output. Do not delete
files. Do not start cargo builds. If a focused calculation or reproduction needs temporary files, put them under
`/Volumes/SANDISK_SSD/tmp/claude-501/-Users-jemanuel-projects-franken-pipelines/5c9fdd00-2fd9-405c-b900-e7fcdbe94fbf/scratchpad/mor_repro/<ASSIGNMENT_ID>/`
and record the exact commands. Use `python3 -I` for scripts. Web access is allowed for verifying public facts about
regulation, data sources and the industry. Never put personal or project details into web requests. Use generic
queries.

**Do not:**
- invent project facts, stakeholder beliefs, source content, commands, test results, external facts or
  authorities;
- treat confidence, labels, certificates, workflow state, agent agreement or prose as evidence;
- convert a story, analogy, best practice, hypothetical edge case or owner-known limitation into a discovery;
- rate severity against a deployment or threat model the project does not have;
- recommend changing a project-defining substrate (Rust, asupersync, the FrankenSuite siblings, frankensim);
- invent an alternative, defeater, competing value or opposing position to fill a field;
- decide owner-only questions (license rider, liability posture, outreach to operators). You may frame them as
  `question` claims.

**Claim discipline.** For every material claim:
- cite evidence: E ids from the case file; for anything the case does not index, cite the exact file and line, the
  URL with access date, or the derivation, and mark it NEW EVIDENCE;
- state scope, inference, assumptions, materiality and uncertainty;
- give a bounded alternative/defeater check;
- give the claim-type-appropriate resolution or reversal condition.

If no credible alternative is found, write NONE_IDENTIFIED_AFTER_BOUNDED_CHECK and state what you examined. Narrow,
mark as HYPOTHESIS, or remove anything the evidence does not support. Unsupported material claims are worse than a
short output. Do not read other passes' raw outputs, or any file in `planning/brenner/` or `planning/idea_wizard/`.

## Output contract

Write exactly one file: `planning/mor/.mor/run-20261127T235105Z/raw/<ASSIGNMENT_ID>.md`. Its first non-empty line
must be exactly one of:

    RESULT_STATUS: MATERIAL_INCREMENT
    RESULT_STATUS: NO_MATERIAL_INCREMENT
    RESULT_STATUS: BLOCKED_BY_MISSING_EVIDENCE

Then include only useful sections:

- **WHAT I CHECKED.** Sources, searches, executions and derivations actually examined.
- **CANDIDATE CLAIMS.** Zero or more atomic provisional claims. Each has:
  - provisional id (`<ASSIGNMENT_ID>-Cn`);
  - claim type: observation | deductive | causal | forecast | value | recommendation | design_option | question;
  - statement;
  - scope / definitions / time horizon;
  - evidence refs;
  - inference;
  - assumptions;
  - bounded alternative/defeater check;
  - resolution or reversal condition;
  - materiality;
  - uncertainty basis.

  A recommendation also gives the supporting claim ids, cost, reversibility and an acceptance test. A design_option
  also gives the mechanism, dependencies, cheapest prototype, and promotion and retirement thresholds. When a claim
  implies something the plan must say, state what the plan text must assert.
- **NULL OR BLOCKED RESULT.** When applicable.

Write in plain, direct English. Use Unicode maths, not LaTeX. When you finish, reply with at most 12 lines: the
result status, the number of candidate claims, and the three most material claims in one line each.
