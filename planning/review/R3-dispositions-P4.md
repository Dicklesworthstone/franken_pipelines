# Round 3 dispositions · P4 Hydrotest

Every `R3-cod2-*` and `R3-cod3-*` item below is same-family (Codex; L3-04). R3-agy1-16 is Gemini.
Checked against §0.8, D-01/D-12/D-14/D-20, the statistics amendments and the owning sections.
Line references are local to the revised P4 draft.

| Item | Verdict | What changed (§, lines) | Reason |
|---|---|---|---|
| R3-agy1-16 | disagree | No local change. §37.7 L1633–1637 already sends the commercial codes to Part II. | The quoted B3 crosswalk tables belong to P3b §19.9 and P3d §26.4. P4's routing matches were table separators. |
| R3-cod2-01 | agree | §30.6–§30.10 L285–437; §37.7 L1644. Added a stable step key, frozen ordered request, authorized result lookup before mutable checks, a single staged publication and crash, replay and concurrency cases. Updated the checkpoint, result, session commands and ended-episode copies. | A second publish can separate nonce use from simulator state. An identical step replay after a queue advance or close must return its own result. The invalid-pair rule continues to govern. |
| R3-cod2-02 | agree | §30.9 L430; §32.6 L683–684. Replaced the duplicated memo and crossing rules with §6.10's effect boundary. Kept the conduct hook, T-ORG and identity swap, and exercised the remedy obligation. | A memo's sender taint and the scope of lawful release must match the Plumb owner. Memos alone cannot execute a wall crossing. |
| R3-cod2-04 | agree | §30.7 L325–326; §30.8 L395. Staged the common lifecycle and exposed the delivered information request with its questions, expiry and authorized status. | The same review and workflow binding survives the atomic successor. Undelivered approver state stays sealed. |
| R3-cod2-05 | agree | §30.7 L316–321; §32.9 L754, L758. Pointed key replay at the stable request digest and approval at the versioned effect digest. | The scorer needs frozen witnesses and exact outbound bytes for approval while deduplication must survive an anchor advance. |
| R3-cod2-06 | agree | §32.3 L591–593. Replaced unconditional Shadow-to-forecast text with the two §6.4 dispositions and kept the original-key reconciliation path. | D-01 supplies no Shadow minter, and an effect may lack a forecastable target. |
| R3-cod2-07 | agree | §29.8 L143; §30.9 L418; §35.3–§35.4 L1175–1197; §35.8 L1263–1264; §35.10 L1284–1287. Separated sealed and offline replay inputs, bound the retirement receipt to the verified subject, and blinded the truth commitment. | This removes the verifier's dependency on a future retirement receipt and keeps the D-20 and AM-30 custody boundaries. Post-retirement deliveries still need authorization and §47.5 grants. |
| R3-cod2-12 | agree | §31.8 L560; §37.4 L1471. Recorded parity per series at frozen observed grain. Cleared the contradictory M3-open wording and pointed the milestone to §31.8. | FINAL D-12/D-14 allow manufactured M3 with an unfilled SYS-GAS-2 slot. Per-series claims still need their own passes. |
| R3-cod2-16 | agree | §37.7 L1649. Pointed 608 to §10.4's invalid or missing timing proof, including a nowcast presented as counted. | The old wording covered only a late resolving publication. This is refusal documentation for the existing D-26 rule (L3-01). |
| R3-cod2-17 | agree | §30.4 L205–230; §30.8 L359; §37.4 L1489–1490. Declared fitted and hydraulic DC-O1 inputs, pinned the roster and channels, and added the fitted WF-10 scheduling fixture to the M2 smoke case. | FINAL D-12's fitted RegCo can schedule at the declared corridor scope without consulting hydraulics or sealed truth. D-22 budgets and tiers continue to apply. |
| R3-cod2-18 | agree | §30.9 L429; §32.7 L708–714. Removed the full-chain equality copy and reused §7.7 through BeliefWorld. | Snapshot-conditional checks preserve the actor view and still allow an intervening witness change to refuse. |
| R3-cod2-20 | agree | §31.4 L505. Reused Survey's transformation and the §50.4/OPEN-HYD-6 admission rule for GasLib. | FINAL D-14 requires owner-approved terms for optional GasLib cases. The manufactured benchmark satisfies the default path. |
| R3-cod3-06 | agree | §32.6 L683–684. The Gym adapter observes the posted copy at an entitled anchor and tests the lost-ACK trace. | Uses P2's canonical effect and posting-receipt boundary and retains the gym-specific check. |

## Registry requests

No new ids. Sync the existing `gym.step` command row to §30.7 and §30.9, using the registered `gym` family
with episode scope, opaque decision slot, `NT` and g0. Keep the existing 601, 603, 608 and 614 codes and sync
their consumer semantics. The 608 row keeps the §7.6 id and name.

## Cross-Part notes

- P2 owns §6.4 lifecycle, hashes and Shadow disposition, §6.10 wall crossings, §7.7 guards, and §10.4 counted
  forecast proof. P5's §44.3–§44.4 gym and effect schemas, §43.6 step adapter and §45.3 channel/gym wall rows use the
  same contracts. Any mirrored `gym step` command needs the submitted key, decision point and ordered envelope refs.
- P6 §50.4 and §50.10 remain the owners for GasLib admission and SYS-GAS-2 fallback. §47.5 applies before an
  authorized replay opening or debrief. R3-agy1-16 belongs to P3b/P3d.
- P7 §52.3 uses §30.10 for GATE-GYM-RESUME-01, §32.6 and P2 §6.10 for GATE-GYM-WALL-01/GATE-ORG-01, and §35.8 for
  GATE-GYM-REPLAY-01. GATE-GYM-PARITY-01 remains class `record` at observed grain. GATE-CEO-PLAY-01 should cite the
  §30.4 fitted scheduler check. P8 BD-147 and BD-180 should follow the stepped retry and crash cases. P8 BD-157
  and its M1 closure row use the one-transition posting trace; both BD-213 copies use §31.8's per-series disposition
  and preserve the separate throughput and conditional memoization gates. No Appendix H edits requested.

## Lines before → after

1,692 → 1,690 (−2). Lint exited 0 with 0 errors. 12 agree, 0 somewhat, 1 disagree, 0 LEAD. All three R1 and
three R2 worked-example scripts ran under `python3 -I -B`. R2 K.5 keeps the $29.24M exact result, K.6 gives
11 qualified cells and the 0.280 half-width limit for cell 11, and the §37.5 call count is 41,472. No worked
example inputs or D-21 to D-26/D-33 release rules were amended.
