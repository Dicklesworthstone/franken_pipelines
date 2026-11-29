# Round 4 dispositions · P3b

Line references use the resulting Part. All three items are cross-family under L3-04.

| Item | Verdict | What changed (§, lines) | Reason |
|---|---|---|---|
| R4-agy1-07 | agree | §19.6 L1488–1489 and §19.10 L2065 bind the stage-qualified case slot, owning prepare route and follow-on docket evidence. | §6.4 protects a receipted §4 effect. A settlement with its own subject can cite that receipt and proceed independently. The filing, acceptance and chargeability evidence stay separate under D-07 and §28. |
| R4-agy1-08 | agree | §19.2 L1296, §19.3 L1341–1347, §19.9 L2045–2050 and §19.10 L2066 replace the supersession rule with a distinct compensation slot, signed deltas and replay tests. | §6.4 protects the receipted bill and INV-FA-09 protects the close. §9.5 supplies a stable correction-vintage identity. For successive adjustments, the release witness includes already receipted deltas so neither correction can repay a delta already booked. |
| R4-agy1-13 | agree | §19.8.8 L1915 points to the §47.3 harvester and identifies its service-only principal. | §47.3 owns admission and dispatch. §47.8 supplies EBB archive rules. The harvester receipt, filing vintages and drift refusal stay on their existing paths. |

## Registry requests

- Extend the existing `ratecase` subject schema to `<case_id>.<stage>`. Use `sec4`, `settle`, `sec5-resp` and
  `compliance` with the routes in §§19.10 and 44.3.
- Extend tariff bill prepare and `EFFECT-TRF-BILL` with paired adjustment inputs and a
  `<sa_>.ppa.<source_vintage>` subject in the original production-month coordinate. Reuse `bil_`.
- No new refusal, verb word, gate, OPEN or bead requested.

## Cross-Part notes

- **P1 §5.3, P2 §§6.4 and 6.6, P5 §§44.3–44.4.** WF-02 binds the case stage and its applicable predecessor
  receipt through the authorized ratecase handler. Keep the fixture's receipted filing, follow-on settlement and
  acceptance evidence distinct. P5's registry side is integrated.
- **P1 §5.3, P3d §25.8, P5 §§44.3–44.4.** A post-close WF-10 handoff supplies the original bill and source
  correction vintage. Ledger consumes the distinct adjustment receipt and posts the money delta under §25.6.
  The P3d and P5 pointers are integrated.
- **P7 §52.3, P8 BD-126 and the WF-10 producer.** Mirror the KA-TRF-01 two-vintage replay fixture and assert
  unchanged receipts for both base bills and the old close. Exercise WF-02 filing and settlement on one case
  under the existing GATE-WF-01 and GATE-ROBOT-02 fixtures.
- **P5 §§44.3–44.5 and P6 §§47.3, 47.11–47.12.** Keep source check as typed dry-run planning and bind actual
  harvest to the authorized service. P5's restatement is integrated.

## Lines before → after

2,226 → 2,233. Part lint reported 0 errors and 148 warnings. **3 agree**.
