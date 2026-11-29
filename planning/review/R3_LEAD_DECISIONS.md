# Round 3: lead decisions (binding on every integrator)

The round-1 and round-2 rulings stay binding. They are in:
- `R1_LEAD_DECISIONS.md`;
- `R2_LEAD_DECISIONS.md` (L2-01 to L2-06);
- the round-1 and round-2 entries of `planning/draft/ASSEMBLY_NOTES.md`.

## L3-01 · Statistics

Do not apply any item that changes a D-21 to D-26 or D-33 rule, or AM-01 to AM-35 text, wherever it is stated. That
covers P4 §29–§37, P7 §52.3 gym gates, P9 E.12–E.13 and K.5–K.6, P2 §10.6 and P5 §43.6. Mark it `LEAD-STATS`. The
round-3 statistics lane owns it, and it runs from 2026-12-04 with a family that wrote none of the round-2
statistics text. Process and dependency fixes to gates are allowed.

## L3-02 · Shared registers

The P7+P8 integrator alone edits P7 and P8. Every other integrator lists what P7 and P8 need under "Cross-Part
notes", and the sync pass applies it. New ids take free numbers (next bead BD-235) and are listed under "Registry
requests".

## L3-03 · Appendix H

Do not edit Appendix H. The lead writes the round-3 record. List any H correction under "Cross-Part notes".

## L3-04 · Same-family integration

Claude subagents are unavailable until 2026-12-04. Some integrators therefore apply items written by their own
model family. When you do:
- check the item's claims against the binding text and the owning section yourself, as if a stranger had written
  it;
- reject what you cannot verify;
- say in the dispositions which items were same-family.

A later Claude round re-reviews them.

## L3-05 · Committing actions and the operability walk

R3-cod1 found dated decisions that have no committing action bound to them, such as renewal or turnback, an
acquisition bid and an abandonment. It also found an agenda row that gives no runnable trigger. The fix for each must
use the closed verb list (§44.3) and an existing effect or record family where one fits. A new effect family, record
prefix or verb word must be listed under "Registry requests" with a free id. A new verb word needs an ADR, so prefer
existing words: `prepare`, `register`, `run`, `show` and `status`.
