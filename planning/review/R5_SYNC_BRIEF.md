# Round 5 cross-Part sync pass (external deep review)

All round-5 Part integrators have finished. Round 5 folded one external review, `planning/review/R5-ext1.md`, into
the plan. That review has 77 findings (E/P/C/A) and eight programs (X-01..X-08). The owner instructed that the plan
reflect all of it.

Each integrator applied only its own side of every cross-Part item and listed what other Parts need. This pass
applies those lists, so that every copy of a rule agrees and no superseded statement survives anywhere. It reopens no
decisions. Its job is consistency and completeness. All paths are under `/Users/jemanuel/projects/franken_pipelines`.

## Sources of truth, in precedence order (§0.8 of `planning/draft/P0_document_control.md`)

1. **`planning/PLAN_SPINE_D_R5_EXT.md`** (AM-36 onwards) for the clauses it names. The lead assembled it from the
   integrators' fragments. `planning/review/R5_AM_MAP.json` maps each review item to its AM number.
2. **The statistics amendments.** `planning/PLAN_SPINE_D_R2_STATS.md`, then `planning/PLAN_SPINE_D_R1_STATS.md`,
   for the clauses they name.
3. **`planning/PLAN_SPINE_D_B7_FINAL.md`.**
4. **The ADRs and the lead rulings.** These are:
   - `planning/review/R5_LEAD_DECISIONS.md` (L5-01..L5-10);
   - `R3_LEAD_DECISIONS.md`;
   - `R2_LEAD_DECISIONS.md`;
   - `R1_LEAD_DECISIONS.md`.
5. **`planning/PLAN_SPINE.md` §D.**
6. **The owning section** in the Parts, where a rule, gate, code, verb, OPEN or record is defined.
7. **The registers:**
   - the §52.3 gates (P7);
   - the §54 OPENs (P7);
   - the §7.6 codes (P2);
   - the §44.3 verbs (P5);
   - the §42 crates (P5);
   - the P0 §0.3 prefixes;
   - the Appendix A glossary (P9).

## Work list

1. **Cross-Part notes.** Read the "Cross-Part notes" section of every `planning/review/R5-dispositions-*.md`
   file. There are 13: P0, P1, P2, P3a, P3b, P3c, P3d, P4, P5, P6, P7, P8 and P9.
   - Apply each note to its target Part, after checking it against the owning section.
   - Many notes ask P7 or P8 for gates, KA fixtures, OPENs or beads. The P7+P8 integrator worked in parallel from
     the review text, so check the current P7 and P8 text first. Where it already covers the need under another
     name, align the names. Where it does not, add the gate row or bead in the existing grammar.
   - New beads take the next free number after the highest in P8. Rerun the DAG check afterwards.
   - Notes addressed to "the lead", or about Appendix H, are not yours. List them in your report.
2. **Superseded-rule sweep.** This is the core of the pass. For every item in `planning/review/R5_ROUTING.md`, grep
   **all** Parts for the statement the item corrects. Fix every surviving copy, or replace it with a pointer to the
   owning section. The examples below are not the whole list.
   - **C-01.** A categorical ban on basis-linked negotiated rates, "2003 policy" wording, the refusal-704 trigger, or
     H-B3-7 restated as settled.
   - **E-02, E-03.** Universal support intersection (NL-2), or universal calibration reset (NL-4).
   - **E-04.** "Stale until final".
   - **A-01.** `G = U − r_U R`, or any close rule that mixes physical loss with retention.
   - **P-01.** An energy equation with gz in the flux but not in the storage.
   - **A-02.** The §43.2 constant-Z continuity coefficient.
   - **P-03.** The Appendix E zero-flow friction regularization, or a laminar transition or line-balance term that
     disagrees with the owning section.
   - **P-16.** `1 − ∏(1 − p_i)` presented as a general union.
   - **P-13.** z_{1−α}σ presented as the detectable size.
   - **P-02.** MAOP as a physical solver bound.
   - **C-08.** "Linefill is always shipper-owned".
   - **C-12.** "Only contracted capacity counts in value".
   - **C-13.** The subscription divided twice in the build multiple.
   - **C-10.** "Uncertain date ⇒ no ARO".
   - **C-18.** A Monte Carlo error on an exact VOI.
   - **E-11.** The PIT score's support and stakes swapped.
   - **E-13.** Approval-rate parity.
   - **E-01.** "≥ honest on any column".
   - **E-16.** The reward-hacking theorem without the equivalent-reward exception.
   - **P-21.** Three-year EBB retention treated as a maximum.
   - **P-19.** A field-level public inventory closure.
   - **A-04.** INT-AS-001 "exactly one … from commit one" without a BuildProfile.
   - **A-06.** BD-023's "truncate to the last verified record".
   - **C-20.** M0 shadow accounting inside the Ratebase closure.
   - **C-11.** The old return-on-rate-base name.
3. **Placeholders.** No `AM-R5:<id>` placeholder should remain; the lead already replaced the ones that have an AM.
   If one remains, its item has no amendment. Either point it to the owning section, or list it for the lead.
4. **Appendix mirrors.** Appendix E and Appendix K must either copy the owning section's corrected formula exactly,
   or point to it (A-09, P-03). Check every equation the round touched:
   - §12.2–§12.6;
   - §13.4–§13.10;
   - §14.7–§14.10;
   - §21.4–§21.6;
   - §22.6;
   - §23.5;
   - §24.3–§24.4;
   - §39.6;
   - §43.2–§43.3;
   - §49.4.
5. **Registry requests.** Collect every "Registry requests" section. For each new id (code, verb, gate, KA, KILL,
   OPEN, record prefix or bead), check that it collides with nothing and has a row in the right register.
   - Where two Parts chose different ids for the same thing, keep one and point the other to it.
   - A new verb word needs an ADR. If one appears, flag it rather than adding it.
   - List the S3 or REGISTRIES rows that the lead must add outside `planning/draft/P*.md`.
6. **Ambition programs X-01..X-08.** Each must appear consistently:
   - its owning section;
   - the P1 thesis entry;
   - its P7 gates and OPENs;
   - its P8 epic or beads;
   - the milestone or frontier lane, which must be the same in all of these.
7. **Counts and the DAG.**
   - Run `python3 -I planning/review/R1-sync-sims/dag_check.py planning/draft/P8_delivery_milestones_beads.md`.
     Report the beads, edges, cycles, roots and longest chain, and make §57.6 match.
   - Recheck that the §52.6 register counts, the §42.3 crate counts and the §54 OPEN counts match their tables.

## Out of scope

- **Statistics design.** Make statistics text consistent with `PLAN_SPINE_D_R5_EXT.md`, but do not redesign it.
  A Gemini audit of the R5 statistics amendments is running in parallel. Its revisions are applied afterwards.
- **Appendix H.** It is lead-only (L5-04).

## Rules

- **Edit.** Edit only `planning/draft/P*.md` files.
- **Report.** Write `planning/review/R5-sync-report.md`. It needs:
  - one row per fix: id, file and lines, before → after, and source of truth;
  - the superseded-rule sweep results, per item, as "copies fixed" or "none found";
  - the registry allocations;
  - the requests for the lead;
  - the DAG output;
  - anything you could not resolve.
- **Lint.** Lint the whole set to 0 errors: `python3 planning/tools/plan_lint.py planning/draft/P*.md`.
- **Do not:**
  - delete anything;
  - run cargo;
  - edit `PLAN_SPINE_D_*.md`, `planning/PLAN_SPINE.md` or `planning/draft/REGISTRIES.md`.
- **Family disclosure (L5-09).** The reviewer is GPT-family. If you are Codex, you are the same family, so keep
  to consistency and completeness. Do not re-judge items.

## Lead allocations and rulings for this pass (2026-11-28)

1. **Placeholders and AM numbers.** Every `AM-R5:<id>` placeholder is already replaced: AM-36..AM-51, mapped in
   `planning/review/R5_AM_MAP.json`. Every other mention of a round-5 amendment must use the AM number.
2. **Refusal 704.** It is renamed `NegotiatedFormulaUnauthorized` (C-01, AM-50). Apply the name in §7.6 and every
   copy. P2's suggested `BasisLinkedWithoutAuthority` is not used.
3. **New refusal codes from P5.** `WriterDegraded` and `AccessAuditUnavailable` (A-05, A-12) take 542 and 543, if
   those numbers are free in §7.6. Otherwise they take the next free numbers in their class. Add the rows, with
   exit codes per ADR-LEAD-04, and number every copy.
4. **AM-46 and AM-47.** AM-46 (P-08) yields to AM-47 (P-10) on heating value. Make every copy say that heating value
   comes from the component method and never from an equation of state.
5. **Bead numbers.** P8's allocation governs: BD-238..BD-260, with GATE-RB-05 at BD-240. The bead numbers that
   other dispositions files proposed (for example P3d's BD-238 and P3a's BD-238..251) are superseded. Fix any Part
   text that cites them.
6. **Three disagreements the P7+P8 integrator flagged.**
   - KA-FLU-06 is at M3 everywhere. P3a states both "M1–M3" and M3; use M3 unless P3a's owning text clearly needs
     an earlier freeze.
   - KA-DATA-11's milestone must equal the milestone of the bead that freezes it. Make P6 and P7 agree.
   - GATE-WF-01's "Shadow counterfactual" wording follows the change made to GATE-ORG-01 (P2 §6.4 and the E-05
     estimand types).
7. **§0.9.** It now exists in P0 and in the `PLAN_SPINE.md` S4 outline. Any reference that spells it out in words
   only can become "§0.9".
