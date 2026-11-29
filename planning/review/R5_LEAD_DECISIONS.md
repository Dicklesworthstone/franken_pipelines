# Round 5 lead decisions: the external deep review (binding on every round-5 integrator)

Round 5 folds one external review into the plan: `planning/review/R5-ext1.md`. It has 77 findings
(E-01..E-19, P-01..P-24, C-01..C-22, A-01..A-12) and eight expansion programs (X-01..X-08). A GPT-family model wrote
it. The owner supplied it on 2026-11-28 with the instruction to **reflect all of it in the plan, in place**.

The round-1 to round-4 rulings stay binding, except where a ruling below changes them:
- `R1_LEAD_DECISIONS.md`;
- `R2_LEAD_DECISIONS.md`;
- `R3_LEAD_DECISIONS.md`;
- `INTEGRATE_BRIEF.md`, including its "Round 2 additions".

## L5-01 · Reflect every item, and verify it

The owner's instruction replaces the brief's rule 1 grounds for rejection, all but one.
- **Apply every item.** Choose the leanest form that delivers it.
- **The only ground for `disagree` is a factual or mathematical error that you have demonstrated.** Demonstrate it
  with a script you ran, or with a primary source you fetched. Even then, reflect the item in the plan. Apply the
  corrected version, or record the rejected claim and its evidence where a future reader would look for it. Then
  explain in the dispositions.
- **`somewhat`** means you applied a corrected or narrowed version. Say exactly what differs and why.
- **Labels never inflate.** An expansion program or proposed mechanism is `[DESIGN]`/`[HYP]`/`[TARGET]`. A proposed
  test is `[TARGET]`. Rule 1's ban on turning a TARGET or HYP into a FACT stands.

## L5-02 · Binding-text conflicts become amendment fragments

These supersede brief rule 2 and the Round 2 additions rule 1. Some items cannot be applied without contradicting a
binding source:
- `planning/PLAN_SPINE_D_R2_STATS.md`;
- `planning/PLAN_SPINE_D_R1_STATS.md`;
- `planning/PLAN_SPINE_D_B7_FINAL.md`;
- an ADR;
- `planning/PLAN_SPINE.md` §D;
- a round-1 to round-4 lead ruling.

**Do not mark such an item `LEAD`, and never edit those files.** Instead:

1. **Write the fragment.** Write an amendment fragment in `planning/review/R5-amend-<YourPart>.md`, under the
   heading `## AM-R5:<item id> · <short title>`. It contains:
   - **Supersedes:** the file, the clause id and an exact quote of each clause it replaces. Grep it first.
   - **Replacement:** the new binding text, complete and self-contained.
   - **Why:** the reason, in one paragraph.
   - **Verification:** the script path and its output, or the source URL and the passage you read.
   - **Copies:** every Part statement that must follow, across all Parts.
2. **Apply your Part's change.** Make the change in your Part in its final form, and cite the placeholder
   `AM-R5:<item id>`. The lead assembles the fragments into a new top-precedence file,
   `planning/PLAN_SPINE_D_R5_EXT.md`, numbered AM-36 onwards. The sync pass then replaces each placeholder with its
   AM number.
3. **Who writes it.** Only the item's **primary** integrator writes its fragment. The primary Part is the first one
   listed in `R5_ROUTING.md`. A secondary integrator cites the same placeholder.

## L5-03 · Statistics

For this round, the owner's instruction suspends L3-01 (stats items are `LEAD-STATS`). The review's statistics
items are applied under L5-02. Those items are E-01, E-07, E-09 to E-13, E-16, and any item that changes a D-21 to
D-26 or D-33 rule or AM text.

Rule 3 and the Round 2 additions rule 2 still hold:
- **Script every numeric claim.** Each numeric or distributional claim you write needs a numpy-only script under
  `planning/review/R5-sims/<YourPart>/` that reproduces it, run with `python3 -I`. Examples are the PIT
  extrema, 3.971σ, the dependent-event union and the D.5 EVSI of +$0.172M.
- **Keep the worked examples reproducing.** Rerun `planning/review/R1-stats-integration-sims/*.py` and
  `planning/review/R2-stats-integration-sims/*.py`. Any number your change moves must be updated in the plan
  text.

**GATE-GYM-STATREV-01 stays open.** Its scope now also covers the R5 statistics amendments. A different family
(Gemini) audits those amendments after the lead assembles them. No gym rank or G interval is published until then;
that is unchanged.

## L5-04 · Ownership

- **One integrator per file.** Edit only the files your group owns.
- **The gate register and beads.** The P7+P8 integrator alone edits P7 and P8 (L2-06, L3-02). Every other
  integrator lists what P7 and P8 need under "Cross-Part notes".
- **Appendix H.** Appendix H (in P9) is lead-only.
- **Cross-Part items.** For an item that touches another Part, apply only your side, and name the other Part.

## L5-05 · Registries and ids

- **New ids.** Use the code registry (§7.6), the closed verb list (§44.3), the key grammar (§44.4) and the gate
  register (§52) as before. A new refusal code, gate, KA, OPEN or record prefix takes a free number. List it under
  "Registry requests".
- **Verbs.** A new verb word needs an ADR, so prefer the existing ones: `prepare`, `register`, `run`, `show`,
  `status`.
- **Beads.** The next free bead is BD-238.
- **AM numbers.** The lead assigns them.

## L5-06 · Ambition programs X-01..X-08 and research extensions

Examples of research extensions are E-17, E-18, E-19, P-23 and P-24.

- **Add each as a planned, gated capability.** Each needs:
  - an owning section, either new or extended;
  - what it qualifies and how;
  - its dependencies, and the earliest milestone at which they exist;
  - its kill or retirement criteria;
  - its OPENs.
- **Milestones.** Place a program after its dependencies, usually M4–M6. If no milestone fits, place it in a
  post-M6 frontier lane that the P7+P8 integrator defines.
- **No weakening.** A program never weakens an M0–M2 acceptance or gate.
- **Separate qualification.** A program that the review says must be independently qualified must be gated
  separately. Examples are hydrogen and CO₂ packs, operator-hosted packs and rare-event severity.

## L5-07 · Locating the text, and what to keep

- **Locate by § and content.** Line numbers inside the review refer to an earlier assembled version of the plan.
  Find the text by § and content, and grep before editing.
- **Keep what the review says to keep.** Its "already correct" and "criticisms rejected" lists, and its
  "should remain intact" lists, are binding for this round. They are included in your bundle. Examples include the
  constant-Z box-flow telescoping identity and the CRN keyed to exogenous event identity.

## L5-08 · External facts

The review rests on several legal, accounting and data-publication claims:
- FERC's 2006 negotiated-rate order;
- 18 CFR 284.7(e) and 284.12;
- 49 CFR 192.619;
- the EIA-191 confidentiality instructions;
- FIN 47 / ASC 410-20;
- the Plains 10-K on linefill;
- the fsync(2) directory-entry semantics;
- the Cargo feature-unification semantics;
- Random123's security disclaimer;
- the NeurIPS 2022 reward-hacking paper.

For each one, fetch the cited primary source and read the passage before you write a `[FACT]`. Record the URL and
the date you accessed it (2026-11-28). If you cannot fetch or confirm the passage, write the claim as `[HYP]` and add
an OPEN. Do not put any personal details in a request.

## L5-09 · Family disclosure

The reviewer is a GPT-family model, and the round-5 integrators are Claude, which is cross-family. The sync pass
may run on Codex, which is GPT-family, so it applies only mechanical consistency. State any departure in the
dispositions.

## L5-10 · Size and duplication

This round adds capability, so brief rule 6's +8% growth cap is lifted. Instead:
- **One owning statement per rule.** Replace each duplicate with a pointer rather than adding a second copy. That
  is what A-09 and P-03 ask for.
- **Report your growth.** In the dispositions, give the lines before and after.
- **Keep the Part self-contained.** Do not compress or pare away existing content or features to make room. The
  owner wants ambition kept.
