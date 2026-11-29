# Round 4 dispositions — P4

Line numbers refer to the revised draft. All P4 items were reviewed by Gemini.

| Item | Verdict | What changed (§, lines) | Reason |
|---|---|---|---|
| R4-agy1-01 (structural) | agree | §30.6 L289–292, §30.7 L314–349, §30.8 L400–406, §30.9 L428, §30.10 L450 and §32.6–32.7 L697, L725–729. Added authenticated per-principal turns, opaque pending status, lane-scoped continuations, frozen merge order and one durable cut. Extended resume and transcript fixture scope. | A shared submission would require cross-wall visibility, and racing single-slot calls leaves one turn stale. Per-principal admission preserves D-05 and allows the bound `gym step` continuation to advance the approver queue. A fixed publication schedule hides sibling arrival and timeout. |
| R4-agy1-06 (structural) | agree | §32.3 L609–613, §32.7 L725–729, §35.8 L1277–1278. Mirrored §6.5's `SimAct` and its custody-only approver audit and included observed acts in transcript comparison. | Equal allowed observations and delivered outcomes must survive changes of sealed approver identity. The manifest can carry the audit evidence inside custody and open it only for authorized replay after retirement. |
| R4-agy1-12 (structural) | LEAD-STATS | §30.9 and §§35.3–35.4, 35.8. Deferred the proposed commitment split, opening fields and associated invocation changes as a single item. | The split changes AM-30's operative §35.3 step 4 by replacing its truth commitment with a pre-run exogenous commitment. L3-01 reserves that amendment to the statistics lane. The actor/custodian invocation distinction is eligible for separate process review independently of that replacement. |

## Registry requests

- No new verb, effect family, refusal, gate, OPEN or bead. Keep the existing `gym` key family for both the single-principal slot and the authenticated per-principal subject. `awaiting_step_commit` is an authorized result tag for that route.

## Cross-Part notes

- P5 §§44.3–44.4 must expose the bound `gym step` continuation with the caller's `ep_`, slot, key and eligible lane-scoped refs. Use an empty set if only virtual latency remains. Pending turns may replay their original request. One cut advances the episode. P7's GATE-GYM-RESUME-01 and GATE-ROBOT-02 fixtures should exercise the per-principal turns and the fresh-agent continuation, with mirrored coverage in P8's existing protocol work.
- P2 §6.5 owns the `SimAct`/`SimActAudit` boundary. P3c §21.10 must use the four actor fields. P7's GATE-GYM-OBS-01 should point to the §32.7 comparison with fixed allowed views and varied sealed member identity and sibling arrival.
- §30.6 L292 mirrors the P1/P5 company filing clocks under R4-agy1-04. Carry both through a Gym checkpoint. The external filing observation keeps its own clock in §39.7.

## Lines before → after

1690 → 1709 (+19, +1.12%). Individual `plan_lint.py` run reported 0 errors.
