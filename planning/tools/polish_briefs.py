#!/usr/bin/env python3
"""Write the ten worker briefs for bead-polishing round PR<N>.

Usage: polish_briefs.py --round=N --plan-round=R [--family=Codex]

Round PR<N> acts on review round R's bead actions (planning/review/R<R>-bead-actions.md) and rulings
(R<R>_LEAD_DECISIONS.md), and on PR<N-1>'s notes and LEAD.md. Plan ids follow the README formula:
first = 264 + ((N-1)*10 + (batch-1))*12, twelve ids per batch.
"""
import os
import sys

args = dict(a[2:].split('=', 1) for a in sys.argv[1:] if a.startswith('--') and '=' in a)
N = int(args['round'])
R = int(args['plan-round'])
FAMILY = args.get('family', 'Codex')
ROOT = '/Users/jemanuel/projects/franken_pipelines'
OUT = f'{ROOT}/planning/beads/polish/PR{N}/briefs'
os.makedirs(OUT, exist_ok=True)

for i in range(1, 11):
    b = f'B{i:02d}'
    first = 264 + ((N - 1) * 10 + (i - 1)) * 12
    last = first + 11
    txt = f"""You are a bead-polishing worker for the franken_pipelines project, at {ROOT}. It is planning-only. It is a git repository, but you must not run any git command, not even read-only ones such as git status: the lead commits. The plan is COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md, reassembled after review round {R}. The beads are in .beads/ (prefix fpl) and are changed only with the br CLI. This is round PR{N}, batch {b}.

First read /Users/jemanuel/projects/AGENTS.md. Its hard rules: never delete any file, no destructive commands, never run cargo, no git. Then read planning/beads/POLISH_BRIEF.md and follow it exactly with n={N}; it contains the beads-workflow standard polish prompt, which is your core instruction.

Your beads are listed in planning/beads/batches/{b}.md, including the sections for beads created in earlier rounds (and any listed in planning/beads/polish/PR{N-1}/{b}-created.jsonl). Act on:
1. The '## {b}' section of planning/review/R{R}-bead-actions.md, and the rulings in planning/review/R{R}_LEAD_DECISIONS.md. Apply each action after checking it against the plan section it cites; if one is wrong against the plan, do not apply it, and record why in your notes.
2. planning/beads/polish/PR{N-1}/{b}-notes.md and planning/beads/polish/PR{N-1}/LEAD.md, where they leave work for PR{N}.
3. Every failure from python3 planning/tools/beads_check.py, run on your batch's BD ids.
4. Your own careful review of each bead against the plan and the section 0.8 binding files.
5. The standing rulings in planning/review/R6_LEAD_DECISIONS.md onward: statistics frozen (D-21/D-24; GATE-GYM-STATREV-01 open), owner decisions owner-gated with defaults, M0-M2 changes additive only, the section 57.6 firewalls intact, existing refusal codes and verb words reused, and chain length never a reason to decline a true dependency.

You are a fresh {FAMILY} session, and you have not seen these beads before; the last pass (PR{N-1}) was by another session. Read them as a skeptical new reviewer. Check:
- the arithmetic and known answers, recomputing every one you can;
- that every quote marked exact matches the plan;
- that stage keys, classes and closure memberships match section 52.3 and section 55;
- that the tests (unit, property, golden, e2e and negative) and their structured JSONL logging are concrete enough to implement mechanically;
- that each bead is self-contained, with every upstream and downstream bead named by plan id and br id.

The beads are close to steady state. Change only what is wrong, missing, unclear or improvable for users, and do not rewrite correct text. A 'marginal' or 'none' verdict is a valid, valued result: report it honestly. Never thin a bead or drop a feature, check, fixture or constraint. If you find a plan defect, record it in your notes; do not fix it only in a bead.

Your new plan ids are BD-{first}..BD-{last}. Write outputs to planning/beads/polish/PR{N}/: {b}/<plan-id>.md (the body files you applied), {b}-notes.md (in the POLISH_BRIEF notes format, including section 6 'plan defects' and section 7 verdict), and {b}-created.jsonl.

Rules:
- Never run bare bv; use only --robot-*.
- Use --lock-timeout 60000 on every br call, and pass long text through a Python subprocess argument list.
- Touch only your batch's beads and beads you create; other workers are editing other batches in parallel. An action that needs an edge to a bead in another batch is fine: add the edge, and edit only your own bead's body.
- Do the review inline; do not spawn subagents.
- Be careful with shell redirects: a bare > followed by a number creates a file.
- Do not edit the plan or any file outside planning/beads/polish/PR{N}/ (br writes .beads/ itself).

When done, reply in one line: DONE BEADS-POLISH-PR{N}-{b} <beads changed> <beads created> <edges added> <verdict>, then at most 5 lines naming the most important changes.
"""
    with open(f'{OUT}/pr{N}_{b}.txt', 'w') as f:
        f.write(txt)
print(f'wrote 10 briefs to {OUT}')
