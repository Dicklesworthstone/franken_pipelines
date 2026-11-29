# Harmonization brief (pass 1) for the original drafter of each Part

You drafted one Part of the plan. Since then, five things have been settled. Revise YOUR file in place, using Edit
in chunks, so that it matches all of them. Do not touch any other file. Delete nothing. No cargo, no br.

1. **The canonical registries:** `/Users/jemanuel/projects/franken_pipelines/planning/draft/REGISTRIES.md`.
   - Apply every REMAP row for your file: refusal codes, verbs, idempotency keys, crates and flags.
   - The human mint verb is `fpline auth mint`.
   - The idempotency grammar is P2's world-first effect key.
   - The flags are TEN. `tariff_effectiveness_claim` is added, and `return_to_service` is the one spelling.
2. **The lead decisions and audit corrections:** `/Users/jemanuel/projects/franken_pipelines/planning/draft/ASSEMBLY_NOTES.md`.
   Read all of it. Apply every item that names your Part (P2, P3a, …) or your sections. That includes the MOR audit
   corrections (C-ids), the "Lead decisions on REGISTRIES.md open points" and the "Idea wizard dispositions". Fold
   each adopted IW idea into the sections you own, in substance, with objects, verbs, gates and the milestone. Detail
   for each idea is in `planning/idea_wizard/IDEA_WIZARD_ROUND1.md`.
3. **The B7 cross-family supersession of §D:**
   `/Users/jemanuel/brennerbot_sessions/fpipe-b7-20261127/deliverables/`. Use the highest-numbered
   `PLAN_SPINE_D_B7_v<N>.md` that ends with its "END OF D_B7 v<N>" line. It supersedes D-03, D-10, D-11, D-12, D-13,
   D-14, D-15, D-18, D-19, D-21, D-24 and D-33, and any others its header lists. Bind your text to it. Notably:
   - **First systems.** SYS-GAS-1 is Alliance US (boundary reconciliation and rate screen; excluded from public
     fuel-model claims). SYS-GAS-2 is Viking Gas Transmission (fuel and forecast pilot). SYS-HYD-1 is a manufactured
     network plus GasLib. SYS-LIQ-1 is Keystone (monthly volume parity). SYS-LIQ-2 is the indexed oil-carrier cohort
     starting with SFPP. GTN and Northern Border are demoted; Northern Border is kept only for 549B
     recontracting/position-event modelling. Remove every "GTN first" statement.
   - **Ratebase known answers.** They use FERC's own workpapers as exact oracles (eLibrary 20251120-3018 and
     20260424-4000, ≤1e−9 pp), plus an independent reconstruction, per-filer fault injection, the annual 1 July
     ceiling and a separate gas earned-ROE known answer.
   - **Fuel and energy claims.** They must beat the no-physics null battery.
   - **Gym scoring.** Paired differences, interval-valued normalised regret, the rank gate, and the confirmation
     budget.
4. **The MOR audited ledger:** `planning/mor/MOR_CLAIMS.jsonl` and the report
   `planning/mor/MODES_OF_REASONING_REPORT_AND_ANALYSIS_OF_PROJECT.md`. Where your text cites a claim the audit
   corrected, use the corrected statement and cite `MOR C###`.
5. **The linter.** Run `python3 /Users/jemanuel/projects/franken_pipelines/planning/tools/plan_lint.py <your file>`
   before you finish. It must report zero errors for your file, apart from cross-file references to sections in other
   Parts. Report the remaining warnings.

Keep every feature and every piece of mechanism detail. Do not oversimplify. Stay within +10% of your current line
count; tighten prose if you need room.

Reply in ≤8 lines:
- the linter error count before and after;
- the 5 most substantive changes you made;
- anything in the inputs that you believe is wrong, with evidence.

**Late-version rule.** Before you finish, check the B7 deliverables folder again. If a newer complete
`PLAN_SPINE_D_B7_v<N>.md` has appeared since you started, apply its change-log rows (v<N-1>→v<N>) to your file too.
Report which version you are bound to.
