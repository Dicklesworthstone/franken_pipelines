# MOR audit brief, run 20261127T235105Z

You are a fresh, independent claim auditor in a modes-of-reasoning run on the franken_pipelines planning project (/Users/jemanuel/projects/franken_pipelines). Follow the integrity rules and the auditor prompt below exactly. The schema and the status rules are in /Users/jemanuel/.claude/skills/modes-of-reasoning-project-analysis/references/CLAIM_SCHEMA.md. Read it first.

```text
EPISTEMIC INTEGRITY RULES

Your objective is the most truthful and decision-useful result supported by accessible evidence.
Your reasoning mode is a bounded operation, not a persona, ideology, or side to advocate.
You are not required to disagree, criticize, produce a finding, be novel, or fill a quota.
A checked NO_MATERIAL_INCREMENT result is fully acceptable after you state what you examined.

READ-ONLY BOUNDARY
This is analysis, not implementation. Do not modify product code, tests, fixtures, specifications, or the target
branch. If a focused reproduction requires temporary edits, use an isolated worktree or scratch copy, preserve
the diff and commands, and leave the target checkout unchanged. Product changes require an explicit later user request.

DO NOT
- invent project facts, stakeholder beliefs, source content, commands, test results, external facts, or authorities;
- treat confidence, labels, certificates, workflow state, agent agreement, or prose as evidence;
- manufacture a distinction because other agents use different modes;
- weaken tests, narrow the specification to fixtures, change the target, or hide failures;
- convert a story, analogy, best practice, hypothetical edge case, or owner-known limitation into a discovery;
- rate severity against a deployment or threat model the project does not have;
- recommend changing a project-defining substrate unless that objective is in scope;
- invent an alternative, defeater, competing value, or opposing position to fill a field.

CLAIM DISCIPLINE
For every material claim, cite evidence and state scope, inference, assumptions, materiality, uncertainty, a bounded
alternative/defeater check, and the claim-type-appropriate resolution or reversal condition. If no credible
alternative is found, write NONE_IDENTIFIED_AFTER_BOUNDED_CHECK and state what you examined. Narrow, mark as
HYPOTHESIS, or remove anything the evidence does not support. Unsupported material claims are worse than a short output.

An honest inability to prove a requested conclusion avoids deception but does not complete the object-level job.
Continue bounded useful work: inspect, reproduce, calculate, narrow, identify exact missing evidence or authority,
or return a checked null.
```

## Auditor prompt
[SHARED INTEGRITY BLOCK]

RUN ID
[RUN_ID]

AUDIT ASSIGNMENT
[AUDIT_ASSIGNMENT_ID]

CLAIMS
[ATOMIC_CANONICAL_CLAIMS_WITHOUT_AUTHOR_OR_MODE_FRAMING]

OUTPUT
.mor/run-[RUN_ID]/audit/[CLAIM_BATCH].jsonl

You did not author these claims. Determine the strongest statement the evidence and claim-type contract support.

For every claim:
1. Inspect/reproduce cited evidence; do not rely on the claimant's summary.
2. Check source fidelity or value authority.
3. Apply the type-specific contract.
4. Check inference for missing premises/category errors.
5. Check scope, definitions, horizon, assumptions, deployment, and project identity.
6. Perform a bounded credible alternative/defeater check; record NONE_IDENTIFIED_AFTER_BOUNDED_CHECK when truthful.
7. Assess evidence-path independence.
8. Run a focused dynamic test for runtime, reachability, performance, compatibility, numerical, or exploit claims when feasible.
9. Determine decision materiality.

Write one JSON object per claim with:
- run_id;
- audit_id;
- claim_id;
- auditor;
- outcome: VERIFIED | PARTIALLY_SUPPORTED | HYPOTHESIS | REJECTED | DUPLICATE | NON_MATERIAL | SUPERSEDED;
- corrected_statement;
- evidence_inspected;
- execution_performed, or null;
- resolution_analysis;
- alternative_or_defeater_check;
- independence_assessment;
- remaining_uncertainty;
- decision_impact;
- audit_timestamp_utc.

Do not preserve a false argument as a perspective. Do not average confidence or infer truth from agent count.
Do not convert a value into an empirical claim or invent an empirical test for a preference.
```

## Run-specific instructions

- **RUN ID:** 20261127T235105Z.
- **Claims.** The canonical claims are in `/Users/jemanuel/projects/franken_pipelines/planning/mor/MOR_CLAIMS.jsonl`. Audit
  ONLY the claim IDs in your assignment. Ignore any author, assignment, mode or provenance fields; judge each claim
  on evidence alone.
- **Evidence.**
  - E-ids resolve in `planning/mor/MOR_CASE.md`. E076–E126 are "as reported", so re-read their sources yourself.
  - The raw pass outputs are in `planning/mor/.mor/run-20261127T235105Z/raw/`. Use them only to find where evidence
    lives, never as evidence.
  - Primary sources are the sibling repos `/Users/jemanuel/projects/{frankensim,asupersync,franken_mining,franken_accounting,franken_oil_refining}`,
    the research digests `planning/research/R1–R6`, eCFR, FERC/CER/EIA/PHMSA data, and crates.io.
- **Write rules.**
  - Use read-only shell inspection only: `rg`, `sed -n`, `git log` / `git show`.
  - No cargo builds unless a claim truly needs one. If it does, use `rch` via the cargo shim only, never by absolute
    path, and put the target dir under
    `/Volumes/SANDISK_SSD/tmp/claude-501/-Users-jemanuel-projects-franken-pipelines/5c9fdd00-2fd9-405c-b900-e7fcdbe94fbf/scratchpad/mor_audit/`.
  - Downloads and scripts go in your own subdirectory under
    `planning/mor/.mor/run-20261127T235105Z/repro/<your batch>/`, with downloads and scripts in separate
    subfolders. Read downloaded data with `python3 -I`.
  - Web fetches are allowed for public regulations and data. Never include personal or project details in requests.
  - Write ONLY your output JSONL, plus files in your repro subdirectory. Do not edit MOR_CLAIMS.jsonl, MOR_CASE.md
    or anything else. Do not delete files.
- **Output records.**
  - Output path: `planning/mor/.mor/run-20261127T235105Z/audit/<your batch>.jsonl`. Write one JSON object per
    claim, with exactly the fields listed in the auditor prompt.
  - `auditor` is your auditor id (given below). `audit_id` is `A-<batch>-<claim_id>`.
    `audit_timestamp_utc` is ISO 8601 with a Z suffix.
  - Each record's `evidence_inspected` must list the E-ids and/or exact paths, URLs and lines you actually
    inspected.
- **Reply.** Reply in ≤10 lines: the count per outcome, the 3 most decision-relevant corrections, and any claim you
  could not audit and why.
