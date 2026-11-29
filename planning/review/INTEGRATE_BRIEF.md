# Integration brief: fold one review round into one Part

You own exactly one draft Part file under `planning/draft/`. Your bundle,
`planning/review/R<round>_bundle_<Part>.md`, holds every change item whose quoted `-` lines occur in your Part. The
routing table, `planning/review/R<round>_ROUTING.md`, shows the other Parts each item touches.

## THE EXACT PROMPT (planning-workflow)

```
OK, now integrate these revisions to the markdown plan in-place; use ultrathink and be meticulous. At the end, you can tell me which changes you wholeheartedly agree with, which you somewhat agree with, and which you disagree with:
```

The "revisions" are your bundle. The "markdown plan" is your Part file.

## Rules

1. **Judge every item on its merits.** Apply the ones you agree with, in place, with Edit. For an item you only
   partly agree with, apply the part you agree with and say what you left out. Reject an item that:
   - is wrong on the facts;
   - breaks a decision in `planning/PLAN_SPINE.md` §D or `planning/PLAN_SPINE_D_B7_FINAL.md`;
   - adds ceremony without a decision it changes;
   - turns a TARGET or HYP into a FACT.
2. **Decisions you do not apply.** An item labelled `RE-OPEN D-xx`, or one that would change a §D or FINAL
   decision, is not applied. Mark it `LEAD`. The lead decides those, and the plan's own decision rule (§54) governs
   them.
3. **D-21 and D-24 fixes from the statistics reviewer.** These are new claims (HANDBACK, risk 1). Apply one only when
   its simulation script exists and reproduces the stated result: run the command it gives (Python, numpy only;
   never cargo). Otherwise mark it `LEAD`. A further family re-audits every applied statistics fix.
4. **Cross-Part items.** When an item also touches another Part, apply only your Part's side. Name the other
   Part in your dispositions. Its own integrator applies that side from its own bundle.
5. **Keep the plan's doctrine.**
   - Keep the labels (FACT/DESIGN/HYP/TARGET/OPEN).
   - Use the code registry (§7.6), the verb registry (§44.3), the key grammar (§44.4) and the gate register
     (§52). A new refusal code, verb, gate or OPEN id takes a free number, and you list it under "Registry
     requests"; the lead allocates it at the end.
   - A new FACT needs a citation you have checked.
6. **Size.** Cut/merge items should shrink the Part. The net growth limit is +8% of your Part's current line count.
   Above that, list what you deferred and why.
7. **Lint.** `python3 planning/tools/plan_lint.py planning/draft/<your Part>` must report 0 errors when you finish.
8. **Write only:**
   - your Part file;
   - `planning/review/R<round>-dispositions-<Part>.md`.

   Delete nothing. Do not run cargo.

## Dispositions file

Use one row per item:

| Item | Verdict | What changed (§, lines) | Reason |
|---|---|---|---|

The verdict is one of:
- `agree`, applied in full;
- `somewhat`, applied in part, saying what was left out;
- `disagree`, not applied;
- `LEAD`, not applied and handed to the lead.

After the table, add three sections:
- **Registry requests:** new codes, verbs, gates or OPENs.
- **Cross-Part notes.**
- **Lines before → after.**

## Reply

Reply in ≤6 lines:
- the counts of agree, somewhat, disagree and LEAD;
- the line count before → after;
- the lint result;
- the top three changes you made.

## Round 2 additions (2026-11-28)

These hold from round 2 on, together with the rules above.

1. **Binding sources** are those of §0.8, in its precedence order:
   - `planning/PLAN_SPINE_D_R1_STATS.md`;
   - `planning/PLAN_SPINE_D_B7_FINAL.md`;
   - the ADRs;
   - `planning/PLAN_SPINE.md` §D.

   Rule 1's "breaks a decision" covers all four. An item that would change an AM-nn clause is `LEAD`, like an
   item that changes FINAL.
2. **Statistics.** A D-21 to D-26 or D-33 fix, or one to the AM-nn text in P4, P7 or P9, is applied only when its
   script reproduces the stated result: run `python3 -I <script>`. The fix must also leave the recomputed worked
   examples (§37.5, K.5 and K.6) reproducing. Rerun `planning/review/R1-stats-integration-sims/*.py` and, if your
   fix changes a number, update the plan text to the new output. When either check fails, mark the item `LEAD`.
3. **Fix-induced defects.** Before applying an item, grep your Part for every other statement of the same rule,
   gate, threshold or code. Change all of them, or replace the duplicates with a pointer to the owning section.
   Report every copy you changed.
4. **Round-1 rulings** in `planning/review/R1_LEAD_DECISIONS.md` and in the "Review round 1" entries of
   `planning/draft/ASSEMBLY_NOTES.md` remain binding, apart from the two withdrawn rulings (EOS absolute
   tolerance; the EBB probe). An item that would undo one is `LEAD`.
