# Round 3 dispositions — P5 Substrate, Suite and Engineering

All 15 items are **same-family** under L3-04. The checks in the Reason column use the owning sections and the
binding sources in §0.8. The line references below are to the resulting P5 draft.

| Item | Verdict | What changed (§, lines) | Reason |
|---|---|---|---|
| R3-cod1-01 | agree | §44.3 L1406 and L1483 serve stable authorized triggers and bound start, resume or status actions from the agenda, including bare triage. | `workflow run` requires a trigger. §5.3 preserves the occurrence across amendments and §44.3 keeps D-03 ordering, D-37 attribution and D-05 walls. |
| R3-cod1-02 | agree | §44.3 L1429, L1470–1475 and §39.7 L459 give the caller a visible status path and use §6.4 for Shadow dispositions. | D-01 supplies no Shadow minter. §6.3 and INV-GYM-06 limit view and release authority. |
| R3-cod1-03 | agree | §44.3 L1449–1456 and §44.4 L1497–1504 bind the originating `workflow_ref` in the canonical request and defer consumer-edge rules to §5.3. | The §6.4 key grammar represents one operation per domain slot. Reading the origin's evidence preserves its request identity. |
| R3-cod1-04 | agree | §44.3 L1449–1468 and L1480 defer readiness to the pinned §5.3 projection and render authorized handoffs. | Round 1 requires a recipe to stop for `prepare` and `record`. D-05 keeps hidden predecessor details out of the continuation. |
| R3-cod1-05 | somewhat | §44.4 L1501–1510 distinguishes the original lookup target from the reconciliation request at exit 9. | §6.4 distinguishes indeterminate delivery from non-application. The literal same-body test was replaced by stable-request matching (R3-cod2-05), because a fresh server-selected witness must not change replay identity. |
| R3-cod1-06 | agree | §44.3 L1458–1475 supplies lifecycle continuations for status, workflow boundaries and docket, including atomic g+1, refresh and reconcile. | Replaying a successful prepare cannot answer `InfoRequested`. §6.4 and §7.7 supply the governing state and witness checks. |
| R3-cod1-08 | agree | §44.3 L1436 requires the agreement explicitly and binds authorization and fixtures to that agreement. | §19.3 and §19.10 define bills and slots by agreement and month. Shipper alone does not identify the slot. |
| R3-cod1-12 | agree | §44.5 L1519–1530 and §44.7 L1597 use registry subcommand groups and preserve authenticated identity, request and cursor binding through transport handoffs. | The Gym noun in §30.9 has more than seven tools. D-31 allows groups generated from the same registry, and §44.5 still enforces the authenticated session. |
| R3-cod1-13 | agree | §40.2 L722, §44.3 L1395, L1401–1402, §44.5 L1531–1538 and §44.7 L1588 stage runnable surfaces and share result/refusal schemas. | §42.3 first ships MCP and TUI at M1. The existing GATE-CORE-04 includes a Live lab adapter, and D-01/§6.3 allow distinct lawful outcomes under a common schema. |
| R3-cod1-17 | agree | §44.3 L1480 and §44.7 L1593–1594 replace duplicate workflow definitions and gate predicates with owner pointers. | §5.3 defines execution and §52.3 defines pass conditions under §52.5 C-32. |
| R3-cod2-02 | agree | §45.3 L1660–1665 points at §6.10 for channel records, publication, remedies and GATE-ORG-01. | §6.10 combines session taint with cited inputs and owns the typed crossing effects. D-05's conduit rule reaches Faceplate indexes and retries. |
| R3-cod2-04 | agree | §39.7 L459, §39.12 L638–639, §44.3 L1465–1468 and §44.4 L1505–1506 reserve preparation and supersession in one transition. | §6.4's active information request and §39.3's atomic writer model require an unbroken review and obligation through a failed successor attempt. |
| R3-cod2-05 | agree | §39.12 L638–639 and §44.4 L1497–1504 separate canonical submitted intent from the first frozen release effect. | A retry after an intervening update must recover the same prepared digest. The effect still binds witnesses, and explicit client changes under the same key still refuse (560). |
| R3-cod2-14 | somewhat | §44.3 L1401, L1427–1429, L1444–1445, §44.4 L1511–1515, §44.5 L1534–1535 and §45.6 L1707–1713 give Live interactive approval and review distinct digest-bound operation keys. §45.8 L1742–1743 locates the lab slice. | Used `effect review register` under L3-05 instead of adding `review` as a new verb word. The review subject includes disposition so an eligible rejection after a request for information has its own slot. D-01 and §6.3 keep minting confined to the qualified human path in Live. |
| R3-cod3-05 | agree | §38.1 L23–24 and §38.11 L266, L271–273 stage the M0 unit oracles and the separate KA-SUB-06 prerequisite. | §52.3 already places KA-SUB-06 at M3 with the affected Canadian rows disabled on failure. The M0 aggregate does not need that claim to close. |

## Registry requests

Proposed ids and family names are free in the working registry. Apply through the lead's sync pass (L3-02, L3-05).

- `effect.review.register` in `verbs.toml`, class `admin`, Live interactive with review-role authorization and no
  MCP tool. It uses the existing closed word `register`. Update `auth.mint` to require the expected digest and
  its own key.
- `KEY-RELEASE` (`release`), `KEY-REVIEW` (`review`) and `KEY-RECONCILE` (`reconcile`) in the operation
  key-family registry. They share the target effect's scope and `NT`. Review's subject is
  `eff_.<disposition>`, and release and reconcile use `eff_`. Reconcile keeps the original key as a typed lookup
  argument. A retry recovers the same repair request and authorized status. These keys cover lifecycle operations
  on an existing effect.
- Update the existing `bill` input schema for `--agreement <sa_>`, and update existing 305, 309, 505, 560 and
  561 continuation templates to the authorized state, request key and visibility rules where applicable.
- No new verb word, record prefix, refusal, gate, OPEN or bead requested. The dated-decision effect families are
  collected in the P1 dispositions.

## Cross-Part notes

- **P1 §5.3 and P2 §6.4** own workflow readiness, originating evidence and effect lifecycle. P2 §6.12 needs the
  distinct reconcile request key while retaining the original target key. The successor uses the current eligible
  same-slot predecessor and carries the bound workflow reference, review and surviving obligations across one commit.
  P4 §§30.7–30.8 and 32.9 consume the corresponding typed lifecycle and effect digest.
- **P2 §§6.3–6.4, 6.12 and 7.6** sync Live approval/review commands and the 309 surface condition. Check stale
  digest or lifecycle, authorized unchanged replay, and no second nonce spend. Wire Shadow status to the registered
  forecast or analysis-only result and keep the public forecast rules owned by §10.4. P4 records equivalent Gym
  dispositions via its existing environment path.
- **P2 §6.10, P4 §§30.9 and 32.6, P7 §§52.3 and 52.5** use one wall and disclosure contract for GATE-ORG-01
  and GATE-GYM-WALL-01. Include the TF-tainted report with Public-only citations, the injected disclosure with
  its remedy, and MF visibility before and after the authorized posting receipt. Preserve the affiliate swap fixture.
- **P3b §19.3, §19.10 and KA-TRF-01, P7 §52.3 and P8 BD-126** propagate the required agreement argument and its
  scope, shipper and determinant checks. Use one shipper with two distinct agreements and correct only one bill.
  P1 WF-10 uses the agreement-grain handoff.
- **P7 §52.3 and P8 BD-201 and later producers** carry GATE-AGENDA-01's runnable start and resume fixture and
  GATE-WF-01's disposition-after-reconnect cases. Include a declined decision with an outstanding floor clock,
  stale g0 retry, information request and atomic answer, lost ACK, hidden dependency and unchanged trigger
  identity after source amendment. See the P1 dispositions for shared-event, effective-vintage and Shadow
  assertions. Keep GATE-ROBOT-02's discovery-only handoff and closure predicates in §52.3.
- **P7 §§52.3–52.4 and P8 §§55.3–55.4, BD-102, BD-113, BD-114 and BD-151** distinguish M0 CLI and generation
  checks from first runnable transports. INT-FMCP-001 covers a two-cluster eligible handoff and an ineligible
  cluster and expired epoch over real MCP transport, including the registered fallback if used. INT-FTUI-01
  keeps snapshots and adds live parity evidence when shipped. BD-151 includes the Live lab adapter alongside both
  Gym variants and Shadow under the same intent/schema and mode-specific outcomes. Exercise the unminted Live
  state and unavailable mint from Shadow and MCP.
- **P7 §52.3 and P8 §§55.3, 57.3, BD-021 and BD-212** remove KA-SUB-06 from the M0 aggregate and place it with
  the M3 Canadian multiplier fixtures and its own output prerequisite. Keep KA-SUB-01..05 and 08 in M0.

## Lines before → after

1724 → 1747 (+23, +1.33%). Verdicts are 13 agree, 2 somewhat, 0 disagree, 0 LEAD. The single-Part
`plan_lint.py` run exited 0 with 0 errors and 167 warnings from out-of-set references and the number-label heuristic.
