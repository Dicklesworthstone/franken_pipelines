# Round 2 dispositions: P1 (§1–§5, thesis, bets, goals, North Stars, WorkflowCards)

Integrator: Claude subagent (P1 + P4). Bundle: `planning/review/R2_bundle_P1.md` (12 items: R2-agy1-01; R2-cc1-07;
R2-cod2-01, -02, -03, -04, -12, -14, -17, -20, -21 and -22).

Binding sources applied: the §0.8 order (R1_STATS AM-01 to AM-14, then B7 FINAL, then ADR-LEAD-01 to -07, then
PLAN_SPINE §D), R2_LEAD_DECISIONS L2-01 to L2-06, and the round-1 rulings (`question run` and `workflow run` stop at
the first `prepare` or `record` step; `workflow` is a utility noun). Before each change I grepped P1, and P4 where the
rule is shared, for every other statement of the same rule. Each copy I changed is listed in its row.

Sources I re-read myself for this pass: B7 FINAL D-12 (M0–M6 bullets), D-14 (BoundaryCoverage), D-20 (reveal after
the release decision), D-26 (35 eligible resolutions per family-year; T8); R1 AM-04 (claim-roster text and the
`cc3_07` simulation excerpt) and AM-12; P2 §6.2 (commit-time witnesses), §6.3 and §6.4 (effect automaton, key
grammar, FPLINE-REF-560); P2 GATE-CORE-04; P3b §17.5, §19.6 and §19.10 (including the new `tariff bill prepare` and
`tariff true-up prepare` rows); P3a §14.13 (`prover balance-close prepare`); P3d §28.1 (`dsa_` and `SimAct`) and its
renderer milestones (Form 3-Q at M2 for RegCo); P7 OPEN-001 and §51.10; P8 §55.5. No new FACT was added.

| Item | Verdict | What changed (§, lines) | Reason |
|---|---|---|---|
| R2-agy1-01 | agree | §5.3 rules (l. 748–765), merged with R2-cod2-01:<br>- `workflow` gains `status`, and `workflow list --open` lists open runs (l. 748–749);<br>- each `workflow run` reprojects at a fresh authorized anchor and starts from the first unfinished step in the caller's lane;<br>- the `next_action` carries `workflow_ref: {wf_id, occurrence, step_id}` in the request body, never in the `fpline1:` key;<br>- `wfr_` is lane-filtered under INV-SUB-32, and a step behind another wall shows as an opaque dependency;<br>- every card declares declined, no-action and superseded closings (card fields, l. 725).<br>The P5 §44.3 hunks are P5's (Cross-Part notes). | All four defects are real: re-running stopped at step 1 for ever; concurrent runs could not be told apart; there was no read of an open run; declined triggers stayed open as zombies. I added one consequence the item missed. `workflow_ref` sits in the digested body, so preparing the same key under another `workflow_ref` is FPLINE-REF-560 (§6.4). That is stated, so a second run cannot silently re-credit an effect. |
| R2-cc1-07 | somewhat | §5.3 table: new WF-10, "Gas day to invoice" (l. 741). It runs nomination → schedule per cycle → flow → allocation with Identity I → `prover balance-close prepare` → `gasday imbalance show` and cash-out → `tariff true-up prepare` → `tariff bill prepare` → `books close status`; a PPA after close re-enters at allocation. WF-01 now runs "each monthly close through WF-10" (l. 732). | The gap is real, and every verb now exists. I checked P3a l. 1772, P3b l. 881–883 and l. 2037–2038 (P3b took cc1-03 and renamed the verb to `tariff true-up prepare`), and P5's `books close status`. I changed four things:<br>- I used P3b's verb name.<br>- "Flow under Console" became "flow on the episode's lane, under Console where qualified". RegCo's fitted lane has no control-room layer (P4 §30.4, R2-cod2-05).<br>- I dropped the "Timely-only at M1" claim, because GATE-WF-01 starts at M2.<br>- "controller" became "financial controller".<br>One card, not two: a daily/monthly split can be made later without changing any verb. The Appendix H hunk is P9's (L2-05). |
| R2-cod2-01 | agree | §5.3 card fields (l. 721–728): stable step id, typed bindings, owning role, predecessor and result references, clock, completion evidence, and branch predicates with their terminal dispositions. `wfr_` rule (l. 756–765): keyed by world, company, card version and trigger occurrence. A step is done only on its declared evidence (an accepted record, or a release or reconciliation receipt; in Shadow, the counterfactual). An indeterminate delivery returns `reconcile` with the original key. Gate summary (l. 774–779): replay, write barriers, receipt binding, lost ACK, unrelated receipt, repeated trigger, rejected effect and retry; GATE-ROBOT-02 allows explicit `record` calls. | The round-1 projection had no rule for which durable event completes a step, so a retry could credit someone else's receipt or a prepared-but-unreleased draft. This uses the existing §6.4 receipts and keys and adds no authority. The round-1 GATE-ROBOT-02 wording ("0 authority writes outside released effects") would have failed legitimate `record` steps. |
| R2-cod2-02 | agree | §5.3 WF-02 (l. 733): renamed "Rate event to disposition". It selects the basis and jurisdiction first (§19.6), then branches gas §4, §5 and settlement on the docket state; refunds and compliance follow only when they apply; a `pev_` opens only for an applicable comeback or moratorium end; the oil branch runs the ceiling and the separate PCT screen. Closing: the taken branch's evidence. | P3b §19.6 has separate §4, §5 and oil automata, and PCT is a separate screen (P3b l. 1468). One forced §4 chain would teach agents to manufacture filings and refunds. |
| R2-cod2-03 | agree | NS-06 TARGETs (l. 619–626): the reconciled capacity-right vintage enters the next WF-02 review; an unresolved right is carried as a pending dependency; the M4 fresh agent exercises the handoff with role-scoped views. WF-04 (l. 735): resolve renewal, ROFR match, rollover or turnback → reconciled capacity-right vintage handed to WF-02; `stp_` only for eligible unsold capacity. **Copy changed:** WF-02 now cites the WF-04 vintages (l. 733). | Without it, WF-02 and WF-04 both pass while rates still use an expired position. The item says both "refuses to use a stale or unresolved right" and "records the pending dependency". I kept only the second, because a refusal would block a lawful rate review on an unsettled renewal. |
| R2-cod2-04 | somewhat | §5.3 substitution rule (l. 766–772):<br>- fixtures name the branches each milestone enables;<br>- a step whose renderer has not shipped may run as a versioned simulated filing intent, with a separate `SimAct` and no draft credit;<br>- a missing record type, trigger, verb or renderer stays blocked, and that branch does not count;<br>- WF-05, WF-07 and WF-09 close on a declined, lapsed, denied or deferred disposition;<br>- WF-08 tests each form at its renderer milestone.<br>WF-01 (l. 732): triage into WF-04; "financial controller"; the filing act is spelled out as "`dsa_`; in G the approver persona files and a `SimAct` is recorded, §28.1". "Financial controller" also replaces "controller" in WF-03, WF-07 and WF-08 (l. 734, 738, 739). | Agree that a placeholder must not count as a dispatch or a RecoveryLink. I disagree in part on two points:<br>- **3-Q timing.** WF-01 keeps its 3-Q draft closure at M2, because P3d's renderer schedule gives Form 2 and 3-Q drafts for RegCo at M2 (P3d l. 1559). The proposed "filing closure when its renderer is due" was unnecessary there.<br>- **dsa_ and SimAct.** The item says WF-01 conflated the two. P3d §28.1 itself says the persona plays the filer and a `SimAct` is recorded, so I made the wording exact instead of dropping the act.<br>I did not adopt "intent-stage credit", because no gate defines it. "Controller" was ambiguous with P2's 192.3 `Controller` role and with the "scripted controllers" in GATE-WF-01. |
| R2-cod2-12 | agree | P1 side: WF-03 (l. 734). Hoop floor actions are scheduled and their resources reserved; capitalize or expense on the booked vintage; `rcl_` with timing, beneficiary and legal basis; a shortfall escalates; prospective recovery never substitutes for funding or releases a floor. Closing includes an explicit pending or unrecoverable `rcl_` status. The card runs at M4, and integrity ranks need GATE-HOOP-GEN-01/-02 separately. The §37.4 hunk is in P4 (see R2-dispositions-P4). | Running the card does not need ranks, so tying its runnability to the GEN gates was wrong. The floor-before-recovery rule is D-03. |
| R2-cod2-14 | agree | P1 side: §3 (l. 325–328). "Minting stays human-only (D-01)" became "who may release it in each mode is §6.3's rule (D-01)". **Copy changed:** GOAL-005 (l. 444), which said "Only the minter differs"; it now names minter, actuation, clock and the trusted world binding, citing GATE-CORE-04. P4 §32.2–§32.3 are in R2-dispositions-P4. | The gym mints through the sealed approver, so "human-only" was false without its live qualifier. GOAL-005 contradicted P4 §32.2's three-row table. |
| R2-cod2-17 | agree | BET-13 (l. 308): every preregistered task is paired with a blinded hand control in random order. It fails on any of three criteria: release-ready below 0.5 over all assigned tasks, lower completion at the common standard, or median total reviewer minutes per assigned task not below 0.5× the hand arm's. Triage, correction, rejection, retries and timeout caps are counted. Shadow gives trial evidence only, and a release needs its own `dsa_`. I kept "regulatory, commercial and accounting" and the `rdt_` pre-fix sentence. **Copy changed:** §1.3 "massive" row (l. 84). | Counting only released drafts rewards sending easy cases to review. Shadow has no release token (§6.3). The targets themselves (0.5 and 0.5×) are unchanged. |
| R2-cod2-20 | somewhat | Finding 5 (l. 166–171): the roster is "claim-roster candidate agents; reference and benchmark-only arms do not count; a mixed-roster value is descriptive", citing R1 AM-04 and §36.5. The Bonett–Wright sizing numbers became "at eight candidates the interval condition binds, so the gate will usually withhold" [HYP]. BET-12 (l. 307): GEN-02 withdrawal now uses AM-12's largest compatible τ below 0.2 on the frozen roster; an inconclusive GEN-02 withholds and falsifies nothing; GEN-01 keeps its ±30% and two-round wording. BET-07 (l. 302): a T8 window with no passing family withholds transfer wording for that window, not for good, and an inconclusive panel is reported apart. | These are stale restatements pointed at AM-04 and AM-12, which L2-04 allows. Three places where I went less far than the item:<br>- I kept the gate's thresholds in Finding 5 so the thesis still says what the gate is. The "usually withholds" claim matches AM-04's evidence (P(pass) ≤ 31% at N = 8 for ρ_c ≤ 0.7).<br>- I kept BET-12's explicit GEN-01 numbers.<br>- BET-07 keeps a falsifier for the window instead of only a withholding rule, because a bet needs one. No D-26 or AM text was changed. |
| R2-cod2-21 | agree | §2 intro (l. 290–292): GATE-PROG-01 in §55.5 owns the month-12 decision. BET-03 (l. 298): the claim is reviewer judgment; outside use is tracked apart under `OPEN-RB-ADOPTION`; the falsifier is the GATE-RB-02 criterion on the registered trials; a resolved forecast set satisfies only the other branch of part 1. Gate column: "GATE-PROG-01 (part 1, reader branch)". **Copy fixed:** the intro said "BET-02 and BET-03 together decide" the gate. BET-02 is the M0 Ratebase bet, and BET-01 carries GATE-PROG-01 part 2 (l. 296), so it now reads "BET-01 and BET-03 each test one part of it". | P8 §55.5 part 1 is (a) reader OR (b) resolved forecasts. Under the old falsifier the reader bet survived with zero reader interest. |
| R2-cod2-22 | agree | §1.5 (l. 216–219): I kept "No M0–M2 acceptance depends on frankensim, FA, an EBB archive or operator data" and the never-widens clause. I replaced "so no M0–M5 acceptance waits on the owner" with a statement that the independence settles no licence question: the rider default applies from M0, and OPEN-FSIM-LICENSE question (b) is decided before BD-001 (§54.2). | This is L2-01's ruling: asupersync and fsqlite, which M0 links, carry the same rider, so (b) is still decided before BD-001. The old sentence could send an agent into a covered build. Finding 6 (l. 183–187) already agreed; no other copy. |

**Related copies I changed (no bundle item of their own):**
- §1.6 item 4 (l. 233–235) and GOAL-024 (l. 463): seeds are revealed only after the release decision has retired
  every run that shares them (§35.3). This follows R2-cod2-10 in P4. It stays inside D-20's "reveal after the release
  decision".

## Registry requests

- **P5 `verbs.toml`:** add `fpline workflow status <wfr_>` (read) and the `--open` flag on `workflow list`. `status`
  is already in the closed verb list (§44.3), so no new verb word is needed.
- **Request envelope schema (P5 §44.4, P2 §6.4):** an optional `workflow_ref: {wf_id, occurrence, step_id}` body field
  on `prepare` and `record` requests. It is part of the digested body and is not a key slot.
- **`registries/workflows.toml`:**
  - add WF-10;
  - the card schema gains step id, predecessor and result refs, completion evidence, branch predicates and
    dispositions, and the per-milestone enabled branches.
- No new prefix, refusal code, OPEN or bead id.

## Cross-Part notes

- **P5 §44.3.** P5's side of agy1-01 and cod2-01:
  - the `workflow` verbs row: add `status` and `--open`;
  - "Recipe execution": first unfinished step in the caller's lane; `workflow_ref` in the body; fresh anchor per
    invocation;
  - the Workflows row: closing records include declined, no-action and superseded; `wfr_` is lane-filtered (INV-SUB-32);
  - §44.7 GATE-WF-01: "runs on its declared fixture", not "`FIX-SIM-1`", with the receipt, lost-ACK, unrelated-receipt,
    repeated-trigger and rejected-effect checks;
  - §44.7 GATE-ROBOT-02: "no write outside explicit `record` calls and released effects, and no unchanged retry of a
    refused effect".
- **P7 §52.3** (lines shift while P7 is edited; cited by id):
  - **GATE-WF-01 and GATE-ROBOT-02:** as for P5. WF-01 and WF-10 run on RegCo, so "`FIX-SIM-1`" is too narrow.
  - **GATE-WORK-01:** align to BET-13. Make it paired and blinded over every assigned task, with total reviewer
    minutes per assigned task counting triage, correction, rejection, retries and the timeout cap, and coverage parity
    with the hand arm. Shadow counts as trial evidence only. The row still says "median reviewer minutes per released
    draft".
  - **GATE-CEO-PLAY-01:** see R2-dispositions-P4.
- **P8:**
  - the bead that ships `workflows.toml` and GATE-WF-01 (P8 l. 1482 area) should name WF-10. WF-10 depends on BD-126's
    `bil_` and `tup_` verbs (P3b's cross-Part note);
  - §55.5 needs nothing: P1 now points to GATE-PROG-01.
- **P9:** Appendix H.2 still says "WF-01 to -09". That is the lead's under L2-05; P9's own dispositions already flag
  it.
- **P2 §6.4:** to document that `workflow_ref` is a body field (so re-preparing under another ref is 560). No key
  grammar change.
- **P3b:** no change needed. WF-10 uses P3b's `tariff true-up prepare` and `tariff bill prepare` (l. 2037–2038)
  exactly.
- **P3d §28.1:** no change needed. WF-01 now quotes its `dsa_`/`SimAct` wording.

## Lines before → after

`planning/draft/P1_thesis.md`: 753 → 779 (+26, +3.5%; limit 813). Nothing deferred for length.
`python3 planning/tools/plan_lint.py planning/draft/P1_thesis.md`: 0 errors. The warnings are XREF-NOT-IN-SET and
NUM-UNLABELLED only.
