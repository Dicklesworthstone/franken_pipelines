# Round 3 dispositions · P2 Plumb

Every `R3-cod2-*` and `R3-cod3-*` item below is same-family (Codex; L3-04). Checked against §0.8, FINAL
D-01/D-04/D-12/D-26, spine D-05/D-07/D-08, the applicable amendments and the owning sections.
Line references are local to the revised P2 draft.

| Item | Verdict | What changed (§, lines) | Reason |
|---|---|---|---|
| R3-cod2-03 | agree | §6.3 L105–106; §6.4 L140–152; §6.10 L489–548; §6.13 L610. Bound the crossing's predicate, role, scope, fields, recipient, purpose and actual delivery evidence. Updated the taint, remedy, mode and outage examples to use the new receipt-scoped copy. | §6.10 and D-05 preserve compartment restrictions on cited evidence; D-01 and D-04 distinguish a Live advisory drop and a Shadow counterfactual from a posting. |
| R3-cod2-04 | agree | §6.4 L128–136, L160–165, L183–196, L244–251; §6.12 L567–569. Added the atomic successor, eligibility checks, approved replay semantics and crash/race cases; fixed the lost-ACK and strict-review examples. | A separate predecessor retirement could strand the still-active review. A potentially dispatched predecessor remains on the reconciliation path. |
| R3-cod2-05 | agree | §6.4 L140–145, L186–203, L247–251; §6.12 L567–569. Separated stable request hashing from the frozen world-bound effect digest and pinned the replay and conflict cases. | Server-selected anchors and witnesses can advance without changing the authorized request. A changed submitted anchor, recipient or workflow reference changes the request. |
| R3-cod2-06 | agree | §6.3 L105; §6.4 L134–135, L206–214, L231–232; §6.9 L440, L451–452; §6.12 L567–569. Added an explicit analysis-only disposition, corrected the OFO example and capability matrix, and tied workflow completion to declared evidence. | A private intent may have no independently resolving outcome. D-01 supplies no Shadow minter, and counted forecasts still follow D-26. |
| R3-cod2-09 | agree | §7.5 L739–741. Public classification and §47.5 transitive grants both apply to actual recipients, bytes and reconstruction inputs. | Confidentiality alone cannot authorize redistribution or model disclosure. |
| R3-cod2-10 | agree | §6.1 L34–38; §6.3 L94–98; §6.13 L614–618. Separated the M0 internal evidence deployment and the M2 agent workbench, preserving provenance. | FINAL D-12 needs M0-ingested Ratebase evidence and reserves the agent-facing public workbench for M2. |
| R3-cod2-11 | agree | §8.7 L994–997; §8.8 L1038; §9.5 L1127–1132; §9.8 L1190. Keyed each PPA by point or meter and source-correction vintage, checked its booked predecessor and window, and tested replay, a racing writer and a late correction. | D-08 keeps correction vintages and settlement identity distinct. Each legitimate vintage needs a new slot, and a contested predecessor needs refresh. |
| R3-cod2-13 | agree | §6.4 L201–204, L247–251. A nested or independent child invocation reuses the canonical occurrence, owning workflow reference and key. | A parent owns its dependency on a child receipt. The child owns the committing request and its deduplication identity. |
| R3-cod2-14 | somewhat | §6.3 L106; §6.4 L154–159, L179–180, L247–251; §6.12 L572; §6.13 L614–618; §7.6 L768. Added digest-bound, separately keyed review and release; used `effect review register` in place of the proposed `effect review`. | The Live docket needs typed rejection and questions. L3-05 and §44.3 favor the existing `register` word, avoiding a new verb word and ADR. |
| R3-cod2-15 | agree | §7.6 L766; §8.6 L976–977; §9.6–§9.8 L1142–1197. Used the upper availability endpoint and supported issuer revision order. Reworked the no-notice example, CER hook and as-of gate cases. | A deadline governs the due clock. Eligibility depends on the decision cut and evidenced availability, including early posts and late revisions. |
| R3-cod2-16 | somewhat | §10.4 L1255, L1292–1295; §10.7 L1399. Kept the §10.4 identity and timing text and linked the manifest and superseding proof disposition. Extended the existing earlier-disclosure fixture to check the current counted set. | L3-01 allows the evidence and gate workflow. The frozen target, timing eligibility, registered fallback and comparison rules continue to govern. |
| R3-cod2-18 | agree | §6.13 L612. Added identical actor-facing reports and repairs under unchanged allowed views, and a stale-visible-witness case with authorized refresh. §7.7 remains the owner. | Visibility and pinned-snapshot agreement are the existing contract. A mandatory commit-time recheck handles intervening changes. |
| R3-cod2-19 | agree | §7.7 L810; §8.5 L965; §8.7 L1013; §8.8 L1036–1037. Used issuer-backed operability rather than a status allowlist, and exercised the remand and refund guard through the billing path. | The accepted D-07 model in §8.4 keeps an operative remand's rate and refund condition, with the effect of prior collections reserved to OPEN-CORE-16. |
| R3-cod3-06 | agree | §6.10 L524–548; §6.13 L610. Added the released-but-unposted boundary and exactly one entitled MF visibility transition after the posting receipt, including lost-ACK replay. | A prepared draft, token and dispatch status alone cannot prove posting. This uses the same fixture as R3-cod2-03. |

## Registry requests

- R3-cod2-14. Register the unused string family ids `release` and `review` for the interactive admin operations.
  Each uses the effect's original authority scope, its `eff_` subject and `NT`. Register the new command id
  `effect.review.register` using the existing verb word. Update `auth.mint` with `--expect-digest`, its own key
  and a status-only result. Reuse 309, 560 and 561.
- Existing ids only for the other items. Sync the `ppa` subject shape, stable-request versus effect-digest fields,
  `AnalysisOnly{reason: 202}` response and 208 timing description with the registries.

## Cross-Part notes

- P1, P3b and P5 follow §6.4 for workflow receipts, independently observed Shadow outcomes, forecast-only completion
  and canonical child ownership (R3-cod2-06, -13). For WF-01 → WF-10, exercise both arrival orders and the opaque
  cross-lane dependency in GATE-WF-01. The commercial PPA path must use §9.5's source-vintage identity.
- P4 uses the same successor, authorized lifecycle result, digest split, Shadow dispositions and wall receipts
  (R3-cod2-04, -05, -06; R3-cod3-06). P5 §§44.3–44.4 and §45.6 should point to §6.4 for the lifecycle fixtures
  and review operations, and §45.3 to §6.10 for the actual payload and delivery boundary (R3-cod2-03, -14).
- P6 owns the operation grant in §47.5, internal ingest in §47.2/§47.11, availability in §47.7 and the corrected
  resolution manifest in §50.8 (R3-cod2-09, -10, -15, -16). Keep the resolved outcome distinct from proof eligibility.
- P7 §52.3 should consume the owning rows for GATE-ORG-01, GATE-CHECK-01 and GATE-CORE-06/-07/-08/-10/-11/-12,
  including the new fixtures. P8 BD-157 and its M1 closure row consume the wall trace including the one MF transition;
  BD-181 consumes the check fixtures, BD-112 the PPA cases, BD-098/BD-126 the billing guard and BD-030 the availability
  cases. P4 owns the explanatory 608 refusal row. No Appendix H edits requested.

## Lines before → after

1,378 → 1,427 (+49, 3.6%). Lint exited 0 with 0 errors. 12 agree, 2 somewhat, 0 disagree, 0 LEAD.
