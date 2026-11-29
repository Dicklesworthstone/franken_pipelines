# Round 4 dispositions — P2

Line numbers refer to the revised draft. The three `cod2` items are same-family under L3-04. The owning sections and binding decisions were checked directly.

| Item | Verdict | What changed (§, lines) | Reason |
|---|---|---|---|
| R4-agy1-02 (structural) | agree | §6.4 L126–138, L155–168, L272–278. Made `Held` a Gym queue state, added eligible reviewer transitions and kept held effects on the entitled Gym docket. | `KEY-REVIEW` permits a rejection after a question on the same `eff_`. Live can reject `Prepared` or `InfoRequested`, and the sealed Gym reviewer handles `Held`. |
| R4-agy1-03 (structural) | agree | §6.4 L138, L176–186, L212–220, L264–278 and §6.12 L611. Specified keyed repair replay and the eligible next repair generation. | A fresh probe can follow an admitted unresolved repair or retryable worker/bridge failure. Writer admission checks the current predecessor, and every attempt keeps the original delivery and deduplication identity. |
| R4-agy1-05 (structural) | agree | §6.4 L155–162, §6.6 L363–378, §6.9 L491 and §6.10 L566–569. Added scoped approver mappings and the review role inheritance rule. | Family and scope must resolve to a designated human or Gym persona. Review-only scope grants questions and rejection while release requires the approver and commit-time witnesses. The table also mirrors the distinct filing roles and modes from R4-agy1-04. |
| R4-agy1-06 (structural) | agree | §6.5 L310–316. The visible `SimAct` uses an episode alias and visible role actor. The sealed approver identity lives in `SimActAudit`. | D-20 and INV-GYM-06 expose only allowed outcomes. Embedding the ensemble member in a receipt or LegalFact would violate that boundary. |
| R4-agy1-10 (structural) | agree | §6.4 L119–137, L169–175, L197–199, L275–278 and §6.12 L610. Added digest-bound keyed withdrawal with atomic eligibility, replay and a release-race fixture. | A separate request family preserves the business slot for a permitted successor. A losing fresh withdrawal refuses with 561 and a committed retry recovers the original outcome. |
| R4-agy1-11 (structural) | somewhat | §6.4 L141–147, L163–168, L203–230 and §6.12 L607. Use the same owning prepare verb with g+1, typed answers and the canonical origin. §44.3 owns the generated options. | The CLI and MCP may omit an origin for a uniquely resolvable slot under R4-cod2-01. A workflow-owned canonical request still requires the bound origin. Handler selection belongs to the verb registry, so this Part skips the duplicate list of owners. |
| R4-agy1-14 (marginal) | agree | §7.6 L809, L824–825, L835. Aligned 305 with mode and foreign-world refusals, clarified the separate interactive 309 boundary and named 344 `GrantConditionsExceeded`. | The numeric refusal contracts already cover those requests. The title now reflects the existing transitive-use rule at §47.5. |
| R4-cod2-01 (structural, same-family) | agree | §6.4 L141–147, L203–211 and L224–230. Resolve and freeze one workflow origin at the owning domain handler before admitting the write. Replay uses the admitted origin. | §5.3 requires the receipt's origin for a shared step. Omitting the field from an eligible direct call cannot strand that receipt. Unresolved origins leave the key unclaimed, and a changed origin on replay is 560. |
| R4-cod2-02 (structural, same-family) | agree | §6.4 L131, L212–220 and L276–278. Added atomic remediated replacement from an eligible rejection. The original disposition, origin and surviving obligations are preserved. | GATE-WF-01 exercises rejection and retry. The successor requires a family policy, a remediable disposition, repaired inputs and absence of any release or dispatch intent. |
| R4-cod2-05 (structural, same-family) | agree | §6.13 L647. Pointed the mirror to §52.3's matched world-binding controls. P1 §5.1 L686–688 now uses the same pointer. | The §6.3 token has separate world, scope, digest, role and nonce checks. Matched controls expose a verifier that rejects every input or rejects for an unrelated predicate. |

## Registry requests

- R4-agy1-10 requests `KEY-WITHDRAW` in §44.4 for `withdraw` with original effect authority scope, `eff_`, `NT` and g0. Register `effect withdraw <eff_> --expect-digest <digest> --key <k>` in §44.3 as `prepare` returning a keyed record. `withdraw` is an existing closed-list word. The request leaves the business-family key intact.
- R4-agy1-05 adds the role names `ContractingOfficer`, `TariffOfficer`, `CapitalDecisionOfficer`, `FinancialController`, `SocComplianceOfficer` and scoped `review_roles` in the §6.6 role contract. Use the joint P1 filing-family requests under R4-agy1-04 for §6.4 L196–199. No new numeric refusal, gate, OPEN or bead is requested.

## Cross-Part notes

- P5 §§44.3–44.4 and §45.6 own the lifecycle rows and the generated interfaces. Include Gym `Held` in the entitled docket, opted-in rejected successor repair, the eligible reconcile generation and `KEY-WITHDRAW`. Withdrawal needs `--expect-digest` and a distinct request key. An eligible reconcile re-probe binds both original intent key and predecessor repair key. The UI must distinguish replay from a fresh probe.
- P5's shared write options must permit omission of `--workflow-ref` on uniquely resolvable direct calls, as §6.4 requires. A supplied origin must match. The handler freezes the canonical origin before admission, and continuation schemas bind the same owning prepare verb, including `--review-answers` and an eligible `--supersede`.
- P1 §5.3 now points to the new origin, repair and retry rules. P7 §52.3 owns GATE-WF-01's entitled direct-before-card case, ambiguous unclaimed-key case and rejected retry. P7's GATE-CORE-03 and P8 §55.4/BD-150 must exercise matched positives and world-only negatives, including distinct same-mode deployments.
- P3c §21.10 and P4 §32.3 use the four-field actor `SimAct`. P4 §35.8 uses the sealed audit record only under authorized retirement openings. The sync pass should update the old canonical `SimAct` and lifecycle rows in `REGISTRIES.md`.
- Align P5 §44.3 and the working refusal registry with §7.6. Retain the specific interactive 309 refusals and the gym-only 305 rule from ADR-LEAD-05. Keep code 344 and sync its identifier to `GrantConditionsExceeded`.

## Lines before → after

1434 → 1471 (+37, +2.58%). Individual `plan_lint.py` run reported 0 errors.
