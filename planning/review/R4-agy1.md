# Round 4 Plan Review — `agy1` (Gemini Family)

**Scope reviewed:** `COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md` (19,544 lines, post-Round-3 reassembly), assigned sections Part I (ll. 406–1210), Part II (ll. 1211–2646), Part IV non-statistics (ll. 10048–11739), Part V (ll. 11740–13517), and Part VI (ll. 13518–14746), cross-checked against all Round-3 R2→R3 diffs, `§0.8`, `PLAN_SPINE.md` §D, `PLAN_SPINE_D_B7_FINAL.md`, `R3_LEAD_DECISIONS.md`, `R3-sync-report.md`, `planning/draft/REGISTRIES.md`, and cross-Part mirrors in Parts III, VII, and VIII.  
**Out-of-scope respected:** Zero items touch the statistics rules `D-21..D-26`, `D-33`, or `AM-01..AM-35`.

---

## Executive Summary & Steady-State Assessment

### 1. Cross-Family Audit of Round 3's Same-Family Integration (P1, P2, P4, P5, P6)
Round 3's core architectural additions are sound and respect `§0.8`, `PLAN_SPINE.md` §D, and `PLAN_SPINE_D_B7_FINAL.md`: the M0 internal `ShadowPublic` vs. M2 workbench split (§6.3, §47.9), the EBB archive admission fence (§47.3, §47.8), transitive licence checks (§47.5), revision-order vintage rules (§9.7, §47.7), PPA source-vintage identity (§9.5), `LegalFact` remand/vacatur operability (§8.4–§8.5), Trench decimal/crash bounds (§39.5, §39.12), and server-side single-step Live approval (`auth mint`, §6.4, §45.6) all hold up under cross-family scrutiny.

However, the 82% same-family acceptance rate in P1/P2/P4/P5/P6 left **13 structural defects** (plus **1 marginal** cleanup bundle) concentrated precisely at the seams where Round 3 introduced new mechanisms in one section without propagating or stress-testing their state-machine, key-slot, role-registry, multi-principal, or CLI/MCP contract across adjacent sections:
- **State-machine & key-slot gaps:** `KEY-REVIEW` justifies `eff_.<disposition>` so a reviewer can reject after `InfoRequested`, yet §6.4's automaton has no `InfoRequested → Rejected` edge (`R4-agy1-02`); `KEY-RECONCILE` deadlocks permanently on a single `g0` slot if the first reconcile probe runs while the destination is still down (`R4-agy1-03`); `stamp draft prepare` and `stamp act register` collide on family `filing` (`R4-agy1-04`); `WF-02`'s `ratecase` slot forbids filing §4 and later settling the same case (`R4-agy1-07`); `WF-10`'s post-close PPA bill adjustment contradicts §6.4's ban on `g+1` superseding a `Receipted` effect (`R4-agy1-08`); `effect withdraw` was missed when Round 3 added `KEY-RELEASE`/`KEY-REVIEW`/`KEY-RECONCILE`, violating `INV-SUB-29` (`R4-agy1-10`).
- **Role, seal, and MCP boundary gaps:** `roles.toml` (§6.6) omits every Round-3 workflow effect family, `ratecase`, `fa.<slot_kind>`, the six §6.10 wall-crossing families, and `effect review register`'s review role, causing guaranteed `306 RoleNotHeld` (`R4-agy1-05`); `SimAct` still carries `approver_member` in P2 §6.5 and P3c §21.10 (leaking sealed approver-ensemble identity across D-20/`INV-GYM-02`/`INV-GYM-06`) while P4 §32.3 still spells `world` instead of `world_id` (`R4-agy1-06`); §35.3 step 4 publishes `truth_commitment` before step 5 runs the episode, leaves `SealReceipt` without a `truth_opening` field, and overloads one `gym verify <bundle>` form onto both in-custody and post-retirement verification (`R4-agy1-12`); §44.3's hardcoded "two non-agent `record` verbs" rule leaks `survey source harvest`, `survey raw register`, and `survey roster register` into MCP tools, alongside three broken `§47.8` pointers (`R4-agy1-13`).

### 2. Operability Chain Audit (Agenda → Trigger → `workflow run` → `prepare` → Continuation → Release/Step → Closure)
Walking a fresh agent strictly from CLI/MCP output in **Gym (single-principal and multi-principal `OrgSpec`)**, **ShadowPublic**, and **Live-advisory** reveals concrete stops before closure:
1. **Gym single-principal stall & multi-principal `OrgSpec` deadlock (`R4-agy1-01`):** Under `OrgSpec` (D-05, `INV-SUB-32`), no single principal may see both TF and MF prepared envelopes, so no principal can build `gym step --envelopes <refs>` for a shared decision point, and competing principals race into `561`. Even in single-principal Gym mode, §44.3's Effect continuations table tells a `Prepared` workflow step to "wait for visible outcome" instead of returning the bound `gym step` action — stalling a fresh `GATE-ROBOT-02` agent forever because virtual time never advances until `gym step` runs.
2. **Domain `prepare` verbs cannot answer `InfoRequested` or bind `workflow_ref` (`R4-agy1-11`):** Only `effect prepare` carries `--key` and `--supersede`; domain `prepare` verbs (`tariff bill prepare`, `tariff ratecase prepare`, `gasday nomination prepare`, `books slot prepare`, etc.) have no shared envelope contract for `--key`, `--workflow-ref`, `--supersede`, or `--review-answers`.
3. **MCP cross-cluster handoff missing from `next_actions` (`R4-agy1-09`):** §44.5 promises every continuation names the destination cluster, tool, key, and `ep_`/`wfr_`, yet §44.2's owning `next_actions` schema and example omit `mcp_cluster`, `mcp_tool`, `key_spec`/`idempotency_key`, `workflow_ref`, `episode`, `cursor`, and canonical `disposition` enum strings.
4. **WF-08 Gym filing act uninvocable (`R4-agy1-04`):** `stamp draft prepare` is `record → filing` ("draft evidence only", not an `effect`), and `stamp act register` is `admin` ("stays outside the recipe"), leaving no registered effect path for a Gym agent to submit a rendered `drf_` to the `FilingOfficer` persona to emit `SimAct`.

### 3. Steady-State Verdict
- **Count:** **14 items total — 13 `structural`, 1 `marginal`.**
- **Verdict:** **One focused integration round away from steady state.** The non-statistics architecture in Parts V (§38–§43, §45) and VI (§46–§50) is already at steady state. Every structural finding below is a clean, surgical closure of a Round-3 operability, state-machine, key-slot, role-registry, or seal-boundary seam. Once these 13 structural items and 1 marginal bundle are integrated and cross-Part synced, the non-statistics plan will be at genuine steady state for implementation.

---

## Ranked Findings

### `R4-agy1-01` — Multi-principal `OrgSpec` deadlock in `gym step --decision-point --envelopes` and missing Gym step continuation in §44.3

- **Classification:** `structural`
- **Confidence:** `high`
- **Category:** `architecture`
- **Plan sections affected:** §30.7 (ll. 10361–10385), §30.9 (ll. 10461–10462), §32.6 (ll. 10729–10730), §44.3 (ll. 13185, 13214–13221)

#### Analysis & Rationale
Round 3 (`R3-cod2-01`) tightened `gym step` to `step(ep, key, expected_decision_point, ordered_envelope_refs[])` with *"Only one step can commit per episode decision point"* (§30.7, l. 10368) and *"The request pins the ordered envelope refs and canonical request digests using the queue snapshot identified at submission"* (l. 10363–10364). This creates two concrete operability failures in Gym:

1. **Multi-principal `OrgSpec` wall deadlock (`TRK-CEO-01`, `GATE-CEO-PLAY-01`, `GATE-CEO-E2E-01`):** Under §6.10, §32.6, D-05, and `INV-SUB-32` (*"There is no global index, count or existence signal over walled or Restricted data"*), a company with a marketing affiliate runs separate TF (`Chair-T`, TF commercial/rates/scheduling), MF (`Chair-M`, MF commercial), and Public-only (`Board`) principals with walled sessions. No single agent principal may observe both `eff_tf` and `eff_mf`, so **no principal can construct a single `ordered_envelope_refs[]` spanning both lanes**. Worse, if `Chair-T` submits `fpline gym step <ep_> --decision-point <slot> --envelopes [eff_tf]`, that commits the sole allowed step at `<slot>` and advances to `next_decision_point`, causing `Chair-M`'s submission for `<slot>` to fail with `561` (`StaleAnchor`) and silently drop MF's turn at that decision point. A shared cross-wall orchestrator session cannot submit on their behalf either without violating `§44.5` (one principal per session) and creating a D-05 conduit.
   - **Resolution:** Keep the single-verb surface (`fpline gym step`) and the single durable scorer commit per episode decision point (`GATE-GYM-RESUME-01`), while distinguishing single-principal and multi-principal submission: in an `OrgSpec` episode with multiple active principals scheduled at `<slot>`, each eligible principal submits only its own lane-scoped `ordered_envelope_refs[]` (possibly empty) under key `fpline1:<world>:gym:<ep_>:<slot>.<principal>:NT:g0` (single-principal episodes keep `<slot>`). Each submission pins only that principal's prepared envelopes and idempotently records its turn; once every scheduled principal for `<slot>` has submitted (or exhausted its turn budget/timeout), `fpline-scored` commits **one** durable cut at `<slot>` using a deterministic canonical cross-principal order declared by `OrgSpec` (never arrival race, preventing timing leaks) and delivers each principal's lane-filtered `StepResult`. Waiting principals receive an opaque `awaiting_step_commit` status that discloses neither other principals' submissions nor counts (`INV-SUB-32`).

2. **Missing `gym step` continuation in §44.3 (`GATE-ROBOT-02` stall):** Walk a single-principal Gym agent through `company agenda show` → `workflow run WF-04 --trigger <pev_>` → `effect prepare recontract ...` → `Prepared`. When the agent next checks `workflow status <wfr_>` or `effect status <eff_>`, §44.3's **Effect continuations** table (l. 13217) returns only *"Authorized status plus a wait-for-visible-outcome reason"*. In Live, wall time passes while a human reviews; **in Gym, virtual time and the sealed approver ensemble never run until `fpline gym step` is submitted (§30.7 steps 2–3)**. Without a bound `gym step` continuation naming `ep_`, `decision_point`, and the caller's eligible prepared `eff_` refs, a fresh agent driving `WF-02`/`WF-04` purely from returned continuations (`GATE-ROBOT-02`) loops indefinitely on status reads.

#### Proposed Change
```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -10361,8 +10361,15 @@
-**One step [DESIGN].** `step(ep, key, expected_decision_point, ordered_envelope_refs[]) → StepResult`.
-The scorer binds the authenticated episode and issues an opaque slot for its current decision point. Use the registered
-`gym` family, episode scope, that slot as subject, `NT` and g0 (§6.4). The request pins the ordered envelope refs
-and canonical request digests using the queue snapshot identified at submission. After authorizing the caller for
-the submitted step, look up its key and stable request digest before reading the current queue, testing staleness
-or checking whether the episode ended. An unchanged request returns the committed result, including final
-observations, subject to current access checks; a changed request refuses with 560. A fresh request for a stale
-point refuses with 561 and an authorized cursor. Only one step can commit per episode decision point.
+**One step [DESIGN].** `step(ep, key, expected_decision_point, ordered_envelope_refs[]) → StepResult`.
+The scorer binds the authenticated episode and issues an opaque slot for its current decision point. In a
+single-principal episode, use the registered `gym` family, episode scope, that slot as subject, `NT` and g0 (§6.4).
+In a multi-principal `OrgSpec` episode (§32.6), each scheduled principal submits only its own lane-scoped
+`ordered_envelope_refs[]` (possibly empty) under subject `<slot>.<principal>`, preserving `INV-SUB-32` and D-05
+walls; earlier submissions receive an opaque `awaiting_step_commit` status (disclosing no other principal's count,
+timing or payload), and once all scheduled principals for `<slot>` have submitted or hit their turn cap, the scorer
+merges the submissions in deterministic `OrgSpec` principal order (never arrival order) and commits **one** durable
+cut for `<slot>`, returning each principal's lane-filtered `StepResult`. Each request pins its caller's ordered
+envelope refs and canonical request digests using the caller's queue snapshot at submission. After authorizing the
+caller for the submitted step, look up its key and stable request digest before reading the current queue, testing
+staleness or checking whether the episode ended. An unchanged request returns the committed result (or
+`awaiting_step_commit` before the cut completes), including final observations, subject to current access checks; a
+changed request refuses with 560. A fresh request for a stale point refuses with 561 and an authorized cursor. Only
+one durable cut can commit per episode decision point.
@@ -10462,1 +10462,1 @@
-| `fpline gym step <ep_> --key <k> --decision-point <slot> --envelopes <refs>` | §30.7 commits one step on the submitted ordered envelope set (possibly empty). Replay returns that step's authorized result | 305, 560, 561, 603, 605, 606, 607 |
+| `fpline gym step <ep_> --key <k> --decision-point <slot> --envelopes <refs>` | §30.7 submits the caller's lane-scoped ordered envelope set (possibly empty) for `<slot>` and commits one durable cut per decision point (directly in single-principal mode, or at the per-principal `OrgSpec` barrier). Replay returns that caller's authorized result | 305, 560, 561, 603, 605, 606, 607 |
@@ -13185,1 +13185,1 @@
-| `fpline gym step <ep_> --key <k> --decision-point <slot> --envelopes <refs>` | prepare | record → `gym`, episode scope, opaque decision slot, `NT`, g0 | G; S, L→305 | §30.7, §30.9. Ordered refs may be empty. Authorized replay returns the same result. Use 560 for conflicting body and 561 for stale decision slot | M1 |
+| `fpline gym step <ep_> --key <k> --decision-point <slot> --envelopes <refs>` | prepare | record → `gym`, episode scope, `<slot>` (or `<slot>.<principal>` in multi-principal `OrgSpec`), `NT`, g0 | G; S, L→305 | §30.7, §30.9. Ordered refs stay within the caller's lane and may be empty. One durable cut commits per decision point; authorized replay returns the caller's result. Use 560 for conflicting body and 561 for stale decision slot | M1 |
@@ -13217,1 +13217,2 @@
-| Current preparation or pending delivery | Authorized status plus a wait-for-visible-outcome reason |
+| Current preparation (unsubmitted in G) | In G: bound `gym step` (`ep_`, current `decision_point`, caller's eligible prepared `eff_` refs) plus authorized `effect status` |
+| Submitted preparation (`Prepared`/`Held`) or pending delivery | In L: authorized status plus `await_outcome` reason. In G: authorized status plus the next bound `gym step` (to advance virtual time for approver/controller latency) |
```

---

### `R4-agy1-02` — §6.4 effect automaton lacks `InfoRequested → Rejected` and `Held → Rejected` edges required by `KEY-REVIEW` and omits `Held` from the release docket

- **Classification:** `structural`
- **Confidence:** `high`
- **Category:** `correctness`
- **Plan sections affected:** §6.4 (ll. 1338–1347, 1364–1371), §44.3 (ll. 13173, 13223), §44.4 (ll. 13276, 13280–13284)

#### Analysis & Rationale
Round 3 (`R3-cod1-02`) explicitly engineered `KEY-REVIEW` with subject `eff_.<disposition>` for one stated reason:
- §6.4 (l. 1367–1368): *"review keys use `eff_.<disposition>` so a question and a later eligible rejection have distinct request identities."*
- §44.4 (l. 13281–13282): *"The review subject is `eff_.<disposition>`, so an eligible rejection after an information request has its own key."*

Yet the data-driven automaton in §6.4 (`fpline-automata`'s single `step(state, event)` table, ll. 1330–1348) **has no transition from `InfoRequested` to `Rejected`**:
- Line 1339: `Prepared ──reviewer asks──► InfoRequested{eff_, questions[], expires}`
- Line 1340: `Prepared ──reviewer rejects──► Rejected{eff_, reason}`
- Line 1341: `InfoRequested ──eligible atomic answer──► Superseded{successor} + Prepared{g+1}`
- Line 1346: `Prepared | Held | InfoRequested ──► Refused{code} | Withdrawn | Expired`

Notice that an atomic g+1 answer creates a **new `eff_` id**, so a rejection sharing the *same* `eff_` with an earlier `request_info` can only occur **directly from `InfoRequested`**. Without `InfoRequested ──reviewer rejects──► Rejected`, calling `effect review register <eff_> --disposition reject` after `request_info` is rejected as an illegal automaton transition — directly contradicting §6.4 and §44.4!

In the same automaton block, `Held{eff_, until}` (l. 1338) has two parallel gaps:
1. `effect review register` (l. 13173) only allows `--disposition <request_info|reject>` and does not clarify whether `Held` is Gym-approver-only (queue/latency hold) or also a Live review disposition; and `Held` has no transition to `Rejected` or `InfoRequested`.
2. `effect list --awaiting-release` (l. 13223) says *"groups visible `Prepared` and `InfoRequested` effects"* — omitting `Held`, so held effects disappear from the docket until their hold expires.

#### Proposed Change
```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -1338,4 +1338,4 @@
-Prepared ──reviewer holds──► Held{eff_, until} ──review due──► Prepared
-Prepared ──reviewer asks──► InfoRequested{eff_, questions[], expires}
-Prepared ──reviewer rejects──► Rejected{eff_, reason}
+Prepared ──reviewer holds (G approver latency/queue)──► Held{eff_, until} ──review due──► Prepared
+Prepared | Held ──reviewer asks──► InfoRequested{eff_, questions[], expires}
+Prepared | Held | InfoRequested ──reviewer rejects──► Rejected{eff_, reason}
 InfoRequested ──eligible atomic answer──► Superseded{successor} + Prepared{g+1}
@@ -1366,5 +1366,7 @@
-  reason against that digest. Both are `admin` operations (§44.3), with separate `release` and `review` request
-  keys scoped to the original authority scope and `NT`. Release keys use `eff_` as subject, and review keys
-  use `eff_.<disposition>` so a question and a later eligible rejection have distinct request identities. The writer compares the
-  current effect and eligible review state in the same transaction as the decision. An obsolete target refuses
-  with 561. A lost response replays authorized status without minting again or returning a token. Gym records
+  reason against that digest (rejecting from `Prepared` or `InfoRequested`; a follow-up question after an answer
+  targets the g+1 successor's new `eff_`, and `Held` is reserved to Gym approver latency/queue modelling). Both are
+  `admin` operations (§44.3), with separate `release` and `review` request keys scoped to the original authority
+  scope and `NT`. Release keys use `eff_` as subject, and review keys use `eff_.<disposition>` so a `request_info`
+  and a later eligible `reject` on the same `eff_` have distinct request identities. The writer compares the current
+  effect and eligible review state in the same transaction as the decision. An obsolete target refuses with 561. A
+  lost response replays authorized status without minting again or returning a token. Gym records
@@ -13223,1 +13223,1 @@
-The G/L docket groups visible `Prepared` and `InfoRequested` effects by family with their last released analogue,
+The G/L docket groups visible `Prepared`, `Held` (G) and `InfoRequested` effects by family with their last released analogue,
```

---

### `R4-agy1-03` — `KEY-RECONCILE` single-slot deadlock when an initial reconciliation attempt returns `Indeterminate`

- **Classification:** `structural`
- **Confidence:** `high`
- **Category:** `robustness`
- **Plan sections affected:** §6.4 (ll. 1347, 1379–1384, 1407–1410), §6.12 (l. 1784), §44.3 (l. 13171), §44.4 (ll. 13261–13264, 13277)

#### Analysis & Rationale
Round 3 (`R3-cod1-02`) gave `effect reconcile <original-key> --key <repair-key>` a dedicated request key family `KEY-RECONCILE`: `fpline1:<world>:reconcile:<scope>:<eff_>:NT:g0` (§6.4 ll. 1380–1383, §44.4 ll. 13261–13264, 13277). Consider what happens when a destination (e.g., `fa` bridge or sim scheduler) crashes after dispatch:
1. Effect `eff_42` enters `Indeterminate` (exit 9).
2. Caller submits `fpline effect reconcile <orig-key> --key fpline1:<w>:reconcile:<scope>:eff_42:NT:g0`.
3. The destination is still unreachable or still cannot confirm delivery. Per §6.4 (l. 1382–1383): *"A destination that cannot prove deduplication or non-application keeps the delivery indeterminate and escalates it."* So the `g0` repair request records a non-terminal `Indeterminate` outcome.
4. Later, the destination recovers (or operator intervention resolves the outage), and the caller needs to re-probe `eff_42`:
   - Replaying `...:reconcile:<scope>:eff_42:NT:g0` returns the **cached** `Indeterminate` outcome without re-probing the destination (§6.4 l. 1403–1404: *"An unchanged request returns its original typed outcome and authorized current status even after the anchor advances"*).
   - Advancing to `...:reconcile:<scope>:eff_42:NT:g1` is blocked because `effect reconcile` has no `--supersede` parameter (ll. 1784, 13171), and §6.4 (l. 1409) states *"A released, dispatched, receipted or indeterminate predecessor cannot take this edge"* without distinguishing the **business-family effect key** from a **non-terminal `reconcile` probe key**!

Result: any `Indeterminate` effect whose first reconciliation runs before the destination recovers is **permanently stranded in `Indeterminate`**, blocking both the workflow step (§5.3 l. 1188–1189) and any replacement preparation on that slot forever.

**Resolution:** Preserve `g0` idempotent replay for the same repair attempt (and for any terminal `Receipted` or `ConfirmedNotApplied` outcome), while allowing `effect reconcile <original-key> --key <repair-key> [--supersede <prior-repair-key>]` to advance the `reconcile` key generation (`g+1`) **only** when the prior `reconcile` record ended in non-terminal `Indeterminate` or a retryable transport error (`506`/`518`). Clarify in §6.4 (l. 1409) that the prohibition on superseding an `Indeterminate` predecessor governs the underlying **effect's business-family key**, not a new `reconcile` probe generation.

#### Proposed Change
```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -1347,1 +1347,1 @@
-Released | Dispatched ──unknown delivery──► Indeterminate ──reconcile(original_key, repair_key)──► Receipted | ConfirmedNotApplied
+Released | Dispatched ──unknown delivery──► Indeterminate ──reconcile(original_key, repair_key)──► Receipted | ConfirmedNotApplied | Indeterminate
@@ -1381,3 +1381,6 @@
-  as its typed lookup target and its own `reconcile` request key (original authority scope, `eff_`, `NT`, §44.4).
-  An authorized retry of that repair recovers the same result and status with the original dispatch identity. A destination
-  that cannot prove deduplication or non-application keeps the delivery indeterminate and escalates it.
+  as its typed lookup target and its own `reconcile` request key (original authority scope, `eff_`, `NT`, §44.4).
+  An authorized retry of the same repair key recovers that attempt's result and current status with the original
+  dispatch identity. A destination that cannot prove deduplication or non-application keeps the delivery
+  indeterminate and escalates it; once recovered, a fresh probe advances the `reconcile` key to g+1 via
+  `--supersede <prior-repair-key>` (only while the prior `reconcile` outcome is non-terminal `Indeterminate` or a
+  retryable transport failure `506`/`518`; terminal `Receipted` or `ConfirmedNotApplied` outcomes cannot be superseded).
@@ -1409,2 +1409,3 @@
-business window. A released, dispatched, receipted or indeterminate predecessor cannot take this edge. Use
-reconciliation or a separately keyed compensating effect where applicable. FA slot keys (§25) use the family `fa.<slot_kind>` with the book in the scope, for example
+business window. A released, dispatched, receipted or indeterminate effect cannot take this edge on its business
+family (only a non-terminal `reconcile` repair key advances to g+1 to re-probe an `Indeterminate` delivery). Use
+reconciliation or a separately keyed compensating effect where applicable. FA slot keys (§25) use the family `fa.<slot_kind>` with the book in the scope, for example
@@ -1784,1 +1784,1 @@
-| `fpline effect withdraw <eff_>`; `effect reconcile <original-key> --key <repair-key>` | prepare | Withdraws before release or reconciles an indeterminate effect with its separately keyed repair request (§6.4). Reconciliation preserves the original effect and dispatch identity | 305, 560, 561 |
+| `fpline effect withdraw <eff_> --expect-digest <digest> --key <k>`; `effect reconcile <original-key> --key <repair-key> [--supersede <prior-repair-key>]` | prepare | Withdraws before release or reconciles an indeterminate effect with its separately keyed repair request (§6.4; `--supersede` re-probes after a non-terminal `Indeterminate` or `506`/`518` reconcile). Reconciliation preserves the original effect and dispatch identity | 305, 560, 561 |
@@ -13171,1 +13171,1 @@
-| `fpline effect reconcile <original-key> --key <repair-key>` | prepare | record → `reconcile`, preserving the target's original operation key | GSL, eligible indeterminate delivery only | §6.4, §6.12, §44.4 | M1 |
+| `fpline effect reconcile <original-key> --key <repair-key> [--supersede <prior-repair-key>]` | prepare | record → `reconcile`, preserving the target's original operation key | GSL, eligible indeterminate delivery only | §6.4, §6.12, §44.4; `--supersede` advances `reconcile` g+1 only after non-terminal `Indeterminate` or `506`/`518` | M1 |
@@ -13261,4 +13261,6 @@
-- Effect delivery at exit 9 returns bound `effect status <eff_|key>` and, where eligible,
-  `effect reconcile <original-key> --key <repair-key>`. Reconcile keeps the original key as its lookup target and uses the
-  `reconcile` request family with the effect's authorized scope, `eff_` subject and `NT` for the repair call.
-  A newly pinned read anchor leaves the initial request and dispatch identity intact.
+- Effect delivery at exit 9 returns bound `effect status <eff_|key>` and, where eligible,
+  `effect reconcile <original-key> --key <repair-key> [--supersede <prior-repair-key>]`. Reconcile keeps the original
+  key as its lookup target and uses the `reconcile` request family with the effect's authorized scope, `eff_` subject
+  and `NT` for the repair call; if a repair attempt stays `Indeterminate` or fails with `506`/`518`, a later re-probe
+  advances `reconcile` to g+1 via `--supersede <prior-repair-key>`. A newly pinned read anchor leaves the initial
+  request and dispatch identity intact.
```

---

### `R4-agy1-04` — `stamp draft prepare` and `stamp act register` collide on key family `filing`, contradict Shadow rules, lack separate draft/act `OB-` clocks, and leave WF-08's Gym filing act uninvocable

- **Classification:** `structural`
- **Confidence:** `high`
- **Category:** `architecture`
- **Plan sections affected:** §5.3 (ll. 1143, 1198–1203), §28.1 (ll. 9794–9796, 9801–9802), §28.9 (ll. 9991–9999), §39.7 (l. 12195), §44.3 (ll. 13186–13187), §44.4 (ll. 13269–13279)

#### Analysis & Rationale
Round 3 separated Stamp's draft preparation from the filing act across WF-01, WF-02, WF-05, WF-08, WF-09, and §28.9 (`R3-cod1-05`, `R3-cod1-09`), but left four interlocking structural defects:

1. **Direct key-family collision (`560 KeyConflict`):** In §44.3 (ll. 13186–13187) and §44.4 (l. 13279), both `fpline stamp draft prepare <form> --period <p>` (`record → filing`) and `fpline stamp act register` (`admin → filing`) share the exact same key family `filing`. Preparing a draft for `(world, scope, form, period)` and then registering the human's `DisclosureAct` (`dsa_`) for the same filing collide on `fpline1:<world>:filing:<scope>:<form>:<period>:g0` with different verbs/request digests → guaranteed `FPLINE-REF-560`. This is the exact collision Round 3 fixed for `auth mint` (`release`) and `effect review register` (`review`).
2. **Missing arguments and Shadow contradiction on `stamp act register`:** Unlike `auth mint` and `effect review register`, `stamp act register` (l. 13187) specifies no flags (`--draft <drf_>`, `--expect-digest <digest>`, `--accession <id>`, `--filed-at <ts>`, `--key <k>`) and no Gym refusal code (`309`). Worse, ll. 13187 and 9993 permit `stamp act register` in **Shadow** (*"S, L, interactive authorized filer"*), contradicting §28.1 rule 5 (ll. 9801–9802: *"Real filers get comparisons only. In Shadow mode Stamp ... never produces a filing on a real company's behalf"*), §28.9 (l. 9998: *"Shadow cites separately ingested filing evidence"*), and §5.3 (l. 1202). In `ShadowPublic`, no operator filer exists; `stamp act register` is valid only in `Live` (and an owner-approved `ShadowOperator` recording an operator's own historical act), refusing `ShadowPublic` and `Gym` with `309`.
3. **Unreachable Gym filing act in WF-08 (and WF-02/WF-05/WF-09):** `stamp draft prepare` is `record → filing` (*"draft evidence only"*, l. 13186) — an internal record, **not** a prepared `effect` that enters the Gym `FilingOfficer` approver queue. Meanwhile `stamp act register` is `admin` (*"stays outside the recipe"*, l. 1203). Consequently, a Gym agent has **no registered effect verb or family** to submit a rendered `drf_` to the Gym `FilingOfficer` persona so the environment can mint its `SimAct` and file with the sim regulator! §5.3 (ll. 1200–1201) alludes to *"a separately declared intent leg with a registered schema, effect and its own `SimAct`"*, yet no such effect family exists in §44.3, §44.4, or §28.9.
4. **Missing distinct `OB-` clocks in §39.7:** §5.3 (ll. 1198–1199) and §28.9 (l. 9997) require *"separate draft and filing obligations, dates and completion evidence"*, and `GATE-WF-01` (§52.3 l. 15419) requires *"every clock is a registered `OB-` kind"*. Yet §39.7 (l. 12195) defines only `OB-FILING` as *"The filing is harvested and parsed into FilingFacts, or recorded missing"* (the Shadow ingest clock), with no separate `OB-FILING-DRAFT` and `OB-FILING-ACT` clocks for the operator/Gym draft and filing-act legs!

**Resolution:**
- Split key families cleanly: `filing_draft` for `stamp draft prepare` (`record → filing_draft`), `filing_submit` (`EFFECT-FILE-SUBMIT`, prepared via `effect prepare filing_submit` citing `<drf_>` and its digest, approved by `FilingOfficer`) for submitting a finalized draft to the Gym `FilingOfficer` persona (`SimAct` → sim regulator) or to Live's `FilingOfficer` advisory docket (Shadow follows §6.4 counterfactual/analysis-only), and `KEY-FILING-ACT` (`filing_act`, `admin → filing_act`) for interactive `stamp act register --draft <drf_> --expect-digest <digest> --accession <id> --filed-at <ts> --key <k>` (`L` and authorized `ShadowOperator` only; `G` and `ShadowPublic` → `309`).
- Register `OB-FILING-DRAFT` and `OB-FILING-ACT` alongside `OB-FILING` in §39.7.

#### Proposed Change
```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -1143,1 +1143,1 @@
-| WF-08 | Annual filing season | Each applicable obligation in the Stamp calendar (§28.2). Route the 1 July index to WF-02 | Consume the applicable annual close and evidence, including an eligible WF-03 draft for any shared report. Where WF-08 owns preparation, run `stamp draft prepare <form> --period <p>` with eligible vintages. Review edits and gaps and track the filing act separately under §28.1 [DESIGN] | Financial controller, TF rates, TF integrity. Authorized filer or Gym persona owns the act | `drf_` and edit disposition for the draft leg. The act leg needs the matching `dsa_` and filed vintage, or in G the environment's matched `SimAct` and disclosure record | M2 Form 2/6 draft legs when the owning renderer ships. Other forms and acts follow §28 [TARGET] |
+| WF-08 | Annual filing season | Each applicable obligation in the Stamp calendar (§28.2). Route the 1 July index to WF-02 | Consume the applicable annual close and evidence, including an eligible WF-03 draft for any shared report. Where WF-08 owns preparation, run `stamp draft prepare <form> --period <p>` (`OB-FILING-DRAFT`) with eligible vintages, review edits and gaps, then hand off `effect prepare filing_submit` citing `<drf_>` and its digest for the filing leg (`OB-FILING-ACT`) under §28.1 [DESIGN] | Financial controller, TF rates, TF integrity; `FilingOfficer` (L) or Gym filer persona owns the act | `drf_` and edit disposition for the draft leg (`OB-FILING-DRAFT`). The act leg (`OB-FILING-ACT`) needs the matching `dsa_` and filed vintage (L), independently ingested filing evidence (S), or in G the `FilingOfficer` persona's matched `SimAct` and disclosure record | M2 Form 2/6 draft legs when the owning renderer ships. Other forms and acts follow §28 [TARGET] |
@@ -1198,6 +1198,7 @@
-- **Filing legs.** Use §28's form applicability and stages and give each draft and act its own clock, producer
-  and evidence. Q4 uses the applicable annual leg. A draft closes only preparation. The filing clock stays open until
-  its own disposition. A simulated intent is eligible only for a separately declared intent leg with a registered
-  schema, effect and its own `SimAct`. Draft credit requires the renderer's `drf_`. The Gym environment records the
-  filer persona's act. Shadow may cite a separately ingested filing or register a counterfactual on its own branch.
-  The human-only `stamp act register` stays outside the recipe.
+- **Filing legs.** Use §28's form applicability and stages and give each draft (`OB-FILING-DRAFT`) and act
+  (`OB-FILING-ACT`) its own clock, key family, producer and evidence. Q4 uses the applicable annual leg. A draft
+  (`stamp draft prepare`, `filing_draft`) closes only preparation. Submitting a finalized draft for filing uses
+  `effect prepare filing_submit` (`EFFECT-FILE-SUBMIT`, `FilingOfficer` role), citing `<drf_>` and its digest: in
+  G the sealed `FilingOfficer` persona reviews and records its matched `SimAct`; in L it routes the draft to
+  `FilingOfficer` while `stamp act register` (`filing_act`, `admin`) stays outside the recipe; in S it takes §6.4's
+  counterfactual/analysis-only branch while observed filings cite separately ingested `FilingFact`s (`OB-FILING`).
@@ -9991,9 +9991,12 @@
-Verbs (§44.3): `fpline stamp calendar show` (filings due, with clocks), `stamp draft prepare <form> --period` (a Draft
-with gaps and edit checks; record → `filing`), `stamp draft diff` (draft against filed FilingFacts), `stamp xbrl run` (a
-local validation result, or a gym-only instance), `stamp act register` (a `dsa_`; admin, the human filer's verb in
-Shadow and Live, never an agent's; Gym records a `SimAct`) and `stamp investor show <entity>` (M4).
+Verbs (§44.3): `fpline stamp calendar show` (filings due, with clocks), `stamp draft prepare <form> --period <p>` (a Draft
+with gaps and edit checks; record → `filing_draft`), `stamp draft diff` (draft against filed FilingFacts), `stamp xbrl run` (a
+local validation result, or a gym-only instance), `effect prepare filing_submit` (submits a finalized `drf_` and its digest
+for `FilingOfficer` review; effect → `filing_submit`, `EFFECT-FILE-SUBMIT`), `stamp act register --draft <drf_> --expect-digest <digest> --accession <id> --filed-at <ts> --key <k>`
+(a `dsa_`; admin → `filing_act`, interactive `FilingOfficer` in Live and authorized `ShadowOperator` only; G and
+`ShadowPublic` → 309) and `stamp investor show <entity>` (M4).
 
 WF-01, WF-03 and WF-08 select forms on §28.2's actual filing calendar, including the applicable annual form
-at Q4. Record separate draft and filing obligations, dates and completion evidence. A shared WF-03 report draft
-has one originating step under §5.3. The Gym environment records the matched filer `SimAct`. Shadow cites
-separately ingested filing evidence. A registered simulation of intent supplies evidence only for its intent leg.
+at Q4. Record separate draft (`OB-FILING-DRAFT`) and filing-act (`OB-FILING-ACT`) obligations, dates and completion
+evidence. A shared WF-03 report draft has one originating step under §5.3. In Gym, releasing `filing_submit` causes
+the `FilingOfficer` persona to record the matched `SimAct`. `ShadowPublic` cites separately ingested filing evidence
+(`OB-FILING`). A registered simulation of intent supplies evidence only for its intent leg.
@@ -12195,1 +12195,3 @@
-| OB-FILING | A filing deadline is registered (for example Page 700 by 18 April, B5) | The filing is harvested and parsed into FilingFacts, or recorded missing | §28, §47 |
+| OB-FILING | A public filing deadline is registered for external observation (for example Page 700 by 18 April, B5) | The filing is harvested and parsed into FilingFacts, or recorded missing | §28, §47 |
+| OB-FILING-DRAFT | A company filing calendar item enters its preparation window (§28.2) | Rendered `drf_` and edit-check disposition recorded (`filing_draft`), or explicit not-applicable disposition | §28 |
+| OB-FILING-ACT | A company filing calendar item becomes due for submission (§28.2) | Matching `dsa_` and filed vintage (L), matched `FilingOfficer` `SimAct` and disclosure record (G), independently ingested filing (S), or explicit missed/waived disposition | §28 |
@@ -13186,2 +13186,2 @@
-| `fpline stamp draft prepare <form> --period <p>` | prepare | record → `filing` | GSL, subject to renderer and form scope | §28.9; draft evidence only | By renderer (§28.10) |
-| `fpline stamp act register` | admin | admin → `filing` | S, L, interactive authorized filer. G records its matched `SimAct` in the environment | §28.1, §28.9 | By filing leg (§28.10) |
+| `fpline stamp draft prepare <form> --period <p>` | prepare | record → `filing_draft` | GSL, subject to renderer and form scope | §28.9; draft evidence only (`OB-FILING-DRAFT`). Filing submission uses `effect prepare filing_submit` (`EFFECT-FILE-SUBMIT`) | By renderer (§28.10) |
+| `fpline stamp act register --draft <drf_> --expect-digest <digest> --accession <id> --filed-at <ts> --key <k>` | admin | admin → `filing_act` (`KEY-FILING-ACT`) | L and authorized `ShadowOperator` (interactive `FilingOfficer`); G and `ShadowPublic` → 309 | §28.1, §28.9; closes `OB-FILING-ACT` in L without colliding with `filing_draft` | By filing leg (§28.10) |
@@ -13274,6 +13274,8 @@
 | EFFECT-CAPX-ABANDON | `abandon` | Segment and abandonment case | §26.12, §27.7, WF-09 |
+| EFFECT-FILE-SUBMIT | `filing_submit` | Respondent scope, `<form>.<drf_>` (tcoord `<period>`) | §28.9, WF-01/02/05/08/09 (`FilingOfficer` review / Gym `SimAct`) |
 | KEY-RELEASE | `release` | Effect's original authority scope, `eff_` | §6.4, interactive approval and release |
 | KEY-REVIEW | `review` | Effect's original authority scope, `eff_.<disposition>` | §6.4, interactive information request or rejection |
 | KEY-RECONCILE | `reconcile` | Effect's original authority scope, `eff_` | §6.4, repair request with separate original-key lookup |
+| KEY-FILING-ACT | `filing_act` | Respondent scope, `<form>.<drf_>` (tcoord `<period>`) | §28.9, interactive human `DisclosureAct` registration |
 
-WF-02 uses the existing `ratecase` family and §19.10's case slot. Stamp retains `filing` under §28.9.
+WF-02 uses the existing `ratecase` family with stage-qualified case slots (§19.10). Stamp splits `filing_draft` (draft record), `filing_submit` (`EFFECT-FILE-SUBMIT`) and `filing_act` (`KEY-FILING-ACT`) under §28.9.
```

---

### `R4-agy1-05` — `roles.toml` (§6.6) omits approving roles for all Round-3 workflow effect families, `ratecase`, `fa.<slot_kind>`, §6.10 wall crossings, and `effect review register`'s review role

- **Classification:** `structural`
- **Confidence:** `high`
- **Category:** `correctness`
- **Plan sections affected:** §5.3 (ll. 1139, 1153–1160), §6.6 (ll. 1538–1553), §44.3 (l. 13173)

#### Analysis & Rationale
§6.6 (l. 1552) binds authorization mechanically: *"A token minted by a human whose role does not cover the family is FPLINE-REF-306 `RoleNotHeld` (exit 7)."* In Round 2, `BillingIssuer` and `TrackerFiler` were added to §6.6 specifically to prevent `306` on `bill` and `trueup`. In Round 3, however, new committing families and review operations were added without updating §6.6:
1. `recontract` (`EFFECT-CAP-RECONTRACT`, WF-04) — §5.3 uses unregistered prose *"authorized contracting role"*.
2. `ratecase` (WF-02, both §4 filing and settlement) — §5.3 uses unregistered prose *"Tariff role"*.
3. `sanction` (`EFFECT-CAPX-SANCTION`, WF-05), `bid` (`EFFECT-DEAL-BID`, WF-07), `abandon` (`EFFECT-CAPX-ABANDON`, WF-09) — §5.3 uses unregistered prose *"authorized capital or company decision role"*.
4. `fa.<slot_kind>` (`books slot prepare`, WF-10 close & §25.11) — completely absent from `roles.toml` (the existing `Controller` row at l. 1540 is a 49 CFR 192.3 SCADA pipeline controller with *"None from fpline through M6"*!).
5. The six §6.10 wall-crossing effect families (`ServiceRequestAnswer`, `PublicRelease`, `DisclosureNotice`, `ConsentedDisclosure`, `RecordedExchange`, `EmergencyExchange`) — §6.10 (l. 1740) says *"Each crossing family registers the predicate, approving role..."*, yet none is mapped in §6.6.
6. **Review roles for `effect review register`:** §6.4 (l. 1364–1366), §44.3 (l. 13173), and §45.6 (l. 13477) require *"interactive human holding the review role"*, yet `roles.toml` has no `review_roles` column or inheritance rule defining which roles may call `effect review register` without triggering `306`.

#### Proposed Change
```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -1153,7 +1153,7 @@
 - **Action bindings.** For WF-04, bind the root right, origination `pev_`, selected `rcd_` alternative, exact terms,
   counterparty and window in `recontract` (contract scope, root right and window as subject, `NT`). The
-  contracting role's resulting receipt cites the effective contract or turnback vintage. Capacity release is a
+  `ContractingOfficer` (`roles.toml`, §6.6) receipt cites the effective contract or turnback vintage. Capacity release is a
   separate operation under §16. For WF-02, bind the `red_`, docket or intended case, selected action and package or
-  settlement terms to `ratecase` under the Tariff role with §19.10's case slot. The filed act, acceptance and
-  effective rate are independently observed. For WF-05, WF-07 and WF-09 use `sanction`, `bid` and `abandon` with the
-  authorized capital or company decision role. With `NT`, key by project system and FID, buyer book and case, or
+  settlement terms to `ratecase` under `TariffOfficer` with §19.10's stage-qualified case slot. The filed act, acceptance and
+  effective rate are independently observed. For WF-05, WF-07 and WF-09 use `sanction`, `bid` and `abandon` under
+  `CapitalDecisionOfficer`. With `NT`, key by project system and FID, buyer book and case, or
@@ -1546,7 +1546,16 @@
-| `FilingOfficer` | 192.18; the FERC form rules (260.1); 18 CFR 1c.1(a)(2) as a conduct rule, not the duty (MOR C036) | Filing and notification drafts (`filing_claim` stays false) | Sim regulator persona receives |
-| `Scheduler`, `CommercialRep` | Tariff GT&C nominations, confirmations and capacity release | Nominations, confirmations, releases, recalls, OFO drafts | `Auto` or `SimHuman` |
-| `MeasurementAuthority` | Tariff measurement section | Prior-period adjustments, measurement statements | Sim |
-| `BillingIssuer` | Tariff and operator designation (§19.3) | Billing (`bill`) | Sim billing issuer |
-| `TrackerFiler` | Tariff and operator designation (§19.4) | Tracker true-up (`trueup`) | Sim tracker filer |
+| `FilingOfficer` | 192.18; the FERC form rules (260.1); 18 CFR 1c.1(a)(2) as a conduct rule, not the duty (MOR C036) | Filing submission and notification drafts (`filing_submit`, `notice`; `filing_claim` stays false) and interactive `stamp act register` (`filing_act`) | Sim filer persona → sim regulator |
+| `Scheduler`, `CommercialRep` | Tariff GT&C nominations, confirmations and capacity release | Nominations, confirmations, schedules, allocations, segmentation, releases, recalls, OFO drafts (`nom`, `conf`, `sched`, `alloc`, `seg`, `caprel`, `recall`, `ofo`, `apr`, `cyc`, `elect`) | `Auto` or `SimHuman` |
+| `ContractingOfficer` | Operator commercial delegation (§16.6, WF-04) | Recontracting, ROFR match, rollover and turnback (`recontract`) | Sim contracting officer |
+| `TariffOfficer` | Operator regulatory delegation (§19.10, WF-02) | Rate-case filings, settlements and docket responses (`ratecase`) | Sim regulatory officer |
+| `CapitalDecisionOfficer` | Board / capital-committee delegation (§26.12, §27, WF-05/07/09) | Capital sanction, acquisition bids and abandonment dispositions (`sanction`, `bid`, `abandon`) | Sim capital officer / chair |
+| `FinancialController` | Operator accounting designation (§25.8, §25.11; distinct from SCADA `Controller`) | Accounting posting slots (`fa.<slot_kind>`) | Sim financial controller |
+| `SocComplianceOfficer` | 18 CFR Part 358 designation (§6.10, §45.3) | Typed wall-crossing effects (`ServiceRequestAnswer`, `PublicRelease`, `DisclosureNotice`, `ConsentedDisclosure`, `RecordedExchange`, `EmergencyExchange`) | Sim SoC officer |
+| `MeasurementAuthority` | Tariff measurement section | Prior-period adjustments, period balance close, field tests (`ppa`, `close`, `fieldtest`) | Sim |
+| `BillingIssuer` | Tariff and operator designation (§19.3) | Billing and PPA billing adjustments (`bill`) | Sim billing issuer |
+| `TrackerFiler` | Tariff and operator designation (§19.4) | Tracker true-up (`trueup`) | Sim tracker filer |
 
-A token minted by a human whose role does not cover the family is FPLINE-REF-306 `RoleNotHeld` (exit 7). Whether
+A token minted by a human whose role does not cover the family is FPLINE-REF-306 `RoleNotHeld` (exit 7). Every
+family's approving role is also eligible as its **review role** for `effect review register` (§6.4, §44.3), plus any
+separate non-approving `review_roles` entry explicitly declared for that family in `roles.toml` (for example a
+specialist reviewer who may ask questions or reject without holding release authority); any other caller refuses
+with FPLINE-REF-306. Whether
```

---

### `R4-agy1-06` — `SimAct.approver_member` leaks sealed approver-ensemble identity across `D-20`/`INV-GYM-02`/`INV-GYM-06` and drifts between P2/P3c and P4 §32.3

- **Classification:** `structural`
- **Confidence:** `high`
- **Category:** `correctness`
- **Plan sections affected:** §6.5 (ll. 1495–1498), §21.10 (ll. 7087–7089), §32.3 (ll. 10642–10646)

#### Analysis & Rationale
Three sections currently define `SimAct` inconsistently, and the union adopted by P2 §6.5 and P3c §21.10 introduces a direct **seal-leakage violation**:
- P2 §6.5 (ll. 1495–1496) and P3c §21.10 (ll. 7087–7088): `SimAct{world_id, role, effect_digest, actor, approver_member}`.
- P4 §32.3 (l. 10645): `SimAct{world, role, effect_digest, actor}` (stale field name `world`, omits `approver_member`).

`SimAct` is stored on actor-visible `LegalFact.act` records (§8.4 l. 2109), receipts, and observations delivered to the agent during open episodes. Meanwhile:
- **INV-GYM-02** (§32.7 l. 10753): *"Observations carry no seed, world, member, condition, family or probe label, no truth-derived field, and no identifier constant across members."*
- **INV-GYM-06** (§32.4 l. 10665): *"Personas are opaque. Approver, regulator and counterparty policies are observable only through outcomes. Their parameters live in the scorer's sealed data, never in code or files the agent can read."*
- **D-20 / `GATE-GYM-OBS-01`:** Two worlds sharing the same allowed view and delivered outcomes must emit **byte-identical normalized actor transcripts**.

Serializing `approver_member` inside the actor-visible `SimAct` directly leaks which sealed approver archetype/member (`AP-STRICT`, `AP-LAX`, `AP-SLOW`, etc., or member id) approved the action — letting an agent fingerprint ensemble members across effects and directly breaking `GATE-GYM-OBS-01` and `GATE-GYM-SEAL-01`!

**Resolution:** Follow the exact split used for `EpisodeSpec` vs. `EpisodeBinding` (§30.8): keep actor-visible `SimAct{world_id, role, effect_digest, actor}` (fixing P4 §32.3's `world` → `world_id` and removing `approver_member` from P2 §6.5 and P3c §21.10), and keep `approver_member` strictly in the scorer-custody audit record (`SimActAudit{sim_act_id, approver_member}`) inside `fpline-scored` and the post-retirement replay manifest (§35.8).

#### Proposed Change
```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -1495,2 +1495,5 @@
-4. **Sim acts have their own type** [DESIGN, MOR C049]. A gym release is a `SimAct{world_id, role, effect_digest,
-   actor, approver_member}`, which never serialises into a flag field. Letting gym builds set flags would put
+4. **Sim acts have their own type** [DESIGN, MOR C049]. An actor-visible gym release is a
+   `SimAct{world_id, role, effect_digest, actor}`, which never serialises into a flag field; the sealed
+   `approver_member` identity lives only in scorer-custody `SimActAudit{sim_act_id, approver_member}` inside
+   `fpline-scored` (opened only in post-retirement replay, §35.8) so actor records never leak ensemble members
+   (D-20, INV-GYM-02, INV-GYM-06). Letting gym builds set flags would put
@@ -7087,2 +7087,2 @@
-  `leak_absence_claim`; only canonical names reach `flags.toml`, MOR C118.) Simulated acts are `SimAct{world_id, role,
-  effect_digest, actor, approver_member}` records, never flag fields: beyond D-02's "live" wording (MOR P06 C2), a sim
+  `leak_absence_claim`; only canonical names reach `flags.toml`, MOR C118.) Simulated acts are `SimAct{world_id, role,
+  effect_digest, actor}` records (§6.5; `approver_member` stays sealed in `fpline-scored`), never flag fields: beyond D-02's "live" wording (MOR P06 C2), a sim
@@ -10645,1 +10645,1 @@
-`SimAct{world, role, effect_digest, actor}` record that never serialises into a flag field. [DESIGN; MOR P06 C2]
+`SimAct{world_id, role, effect_digest, actor}` record that never serialises into a flag field (§6.5; `approver_member` stays sealed in scorer-custody `SimActAudit` until post-retirement replay). [DESIGN; MOR P06 C2]
```

---

### `R4-agy1-07` — `WF-02` `ratecase` key-slot collision makes filing an NGA §4 rate case and later settling that same case impossible under §6.4

- **Classification:** `structural`
- **Confidence:** `high`
- **Category:** `correctness`
- **Plan sections affected:** §5.3 (ll. 1137, 1156–1157), §19.10 (l. 6567), §44.3 (l. 13182), §44.4 (l. 13279)

#### Analysis & Rationale
Look at §19.10 (l. 6567), §5.3 (ll. 1137, 1156–1157), and §44.3 (l. 13182):
- Initial NGA §4 filing: `fpline tariff ratecase prepare --type sec4 --test-period <dates>` → key `fpline1:<world>:ratecase:SYS-A:RC-1:FY2027:g0`.
- Subsequent settlement: *"The selected §4 filing or `effect prepare ratecase` settlement binds the chosen `red_` vintage, docket or intended case, test-period evidence and package or settlement terms to that case slot."*

In real NGA practice and in RegCo (`WF-02`, `GATE-WF-01`, `GATE-ROBOT-02`), the standard lifecycle of a §4 rate case `RC-1` is: (1) file §4 (`ratecase` effect **Released and Receipted**), (2) FERC suspends and sets it for hearing, (3) months later, the pipeline prepares and submits a **settlement** for that *same* case `RC-1` (and later a compliance filing). Under §6.4 (l. 1409), **a `Receipted` predecessor cannot be superseded via `g1`** — and reusing `g0` with a settlement body triggers `FPLINE-REF-560 KeyConflict`! Binding both the §4 filing and the settlement (plus §5 responses and compliance filings) to the identical subject `RC-1` makes the primary multi-step path of `WF-02` unexecutable!

**Resolution:** Qualify the `ratecase` key subject with the docket action stage: `<case_id>.<stage>` where `<stage> ∈ {sec4, settle, sec5-resp, compliance}` (for example `fpline1:<world>:ratecase:SYS-A:RC-1.sec4:FY2027:g0` followed by `fpline1:<world>:ratecase:SYS-A:RC-1.settle:FY2027:g0`), with `RC-1.settle` citing the active docket/filing receipt as predecessor. Each stage stays idempotent on its own slot without colliding with an already-`Receipted` filing.

#### Proposed Change
```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -6567,1 +6567,1 @@
-| `fpline tariff ratecase prepare --type sec4 --test-period <dates>` | prepare → ratecase | a `red_` with alternatives (file, settle, stay); key `fpline1:sim.<scenario>.<seal8>:ratecase:SYS-A:RC-1:FY2027:g0`. The selected §4 filing or `effect prepare ratecase` settlement binds the chosen `red_` vintage, docket or intended case, test-period evidence and package or settlement terms to that case slot. Release follows §6.3 and §44.3. Filing act, acceptance and effective rate each require their own evidence (§28) |
+| `fpline tariff ratecase prepare --type sec4 --test-period <dates>` | prepare → ratecase | a `red_` with alternatives (file, settle, stay); stage-qualified key `fpline1:sim.<scenario>.<seal8>:ratecase:SYS-A:RC-1.<stage>:FY2027:g0` (`<stage> ∈ {sec4, settle, sec5-resp, compliance}`). The selected §4 filing (`RC-1.sec4`) and any later `effect prepare ratecase` settlement (`RC-1.settle`), §5 response or compliance filing each take their own stage slot on `RC-1` so a `Receipted` filing never blocks a later settlement (§6.4), binding the chosen `red_` vintage, docket or intended case, test-period evidence and package or settlement terms. Release follows §6.3 and §44.3. Filing act, acceptance and effective rate each require their own evidence (§28) |
@@ -13182,1 +13182,1 @@
-| `fpline tariff ratecase prepare --type sec4 --test-period <dates>` | prepare | effect → `ratecase` | GSL under §6.3 | §19.10 and §5.3. The registered settlement branch uses `effect prepare ratecase` | M2 (gas workflow fixture), M4 (rendered packages where applicable) |
+| `fpline tariff ratecase prepare --type sec4 --test-period <dates>` | prepare | effect → `ratecase`, stage-qualified subject `<case_id>.<stage>` | GSL under §6.3 | §19.10 and §5.3. `tariff ratecase prepare` uses `.sec4`; `effect prepare ratecase` uses `.settle`, `.sec5-resp` or `.compliance` on the same case without colliding with a `Receipted` filing | M2 (gas workflow fixture), M4 (rendered packages where applicable) |
```

---

### `R4-agy1-08` — Post-close PPA billing in `tariff bill prepare` contradicts §6.4's prohibition on `g+1` supersession of a `Receipted` effect

- **Classification:** `structural`
- **Confidence:** `high`
- **Category:** `correctness`
- **Plan sections affected:** §19.3 (ll. 5848–5853), §19.10 (l. 6568), §44.3 (l. 13183)

#### Analysis & Rationale
Round 3 (`R3-cod1-08` and `R3-cod2-14`) fixed two key-collision bugs separately:
- In §9.5 (ll. 2344–2349), successive PPAs on a point/month received distinct subjects binding the immutable source-correction vintage so a later PPA never collides with an earlier `Receipted` PPA.
- In §19.3 / §19.10 / §44.3 (ll. 5848–5852, 6568, 13183), `tariff bill prepare` added `--agreement <sa_>` and key `fpline1:<world>:bill:SYS-A:<sa_>:PM2027-01:g0` ("one slot per system, service agreement and month").

However, §19.3 (ll. 5851–5852) and §44.3 (l. 13183) then state that a post-close PPA *"supersedes only the affected agreement's bill"* — **directly contradicting §6.4 (l. 1409)**, which forbids `g+1` supersession on any `Receipted` effect (*"A released, dispatched, receipted or indeterminate predecessor cannot take this edge. Use reconciliation or a separately keyed compensating effect where applicable"*) and `INV-FA-09` (*"An original receipt is immutable and a closed period is never mutated"*). Once January's `g0` bill for `<sa_>` has been invoiced (`Receipted`) and January has closed, a March PPA for January cannot supersede `bill:SYS-A:<sa_>:PM2027-01:g0` with `g1`; it must emit a **separately keyed compensating adjustment bill** whose subject binds `<sa_>` and §9.5's source-correction vintage (`<sa_>.ppa.<ppa_vintage>`), citing the original `bil_` and posting only the delta!

#### Proposed Change
```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -5848,5 +5848,7 @@
-§25.6 registers `extsub`). `tariff bill prepare` requires the service agreement and checks that the shipper,
-authorized system scope and every determinant vintage match it. Direct and nested invocations of the same
-WF-10 occurrence use its one owning `workflow_ref` and the same system/agreement/month bill key. Consume only
-due cash-out, credits and tracker true-ups, each from its originating receipt under §5.3. A correction uses
-§9.5's source-vintage identity and supersedes only the affected agreement's bill.
+§25.6 registers `extsub`). `tariff bill prepare` requires the service agreement and checks that the shipper,
+authorized system scope and every determinant vintage match it. Direct and nested invocations of the same
+WF-10 occurrence use its one owning `workflow_ref` and the same system/agreement/month bill key. Consume only
+due cash-out, credits and tracker true-ups, each from its originating receipt under §5.3. A post-close PPA
+correction leaves the original `Receipted` bill immutable (§6.4, INV-FA-09) and prepares a separately keyed
+compensating adjustment bill (`--adjustment-of <bil_> --source-vintage <id>`, subject `<sa_>.ppa.<source_vintage>`,
+production-month tcoord) that adjusts only the affected agreement's delta.
@@ -6568,1 +6568,1 @@
-| `fpline tariff bill prepare --system <s> --shipper <id> --agreement <sa_> --month 2027-01` | prepare → bill (gym: commit; Shadow: replay; Live: prepared, unminted) | a `bil_` with money lines, Dth title lines and credits; a missing determinant vintage refuses; only money summaries reach `books` (D-30); key `fpline1:sim.<scenario>.<seal8>:bill:SYS-A:<sa_>:PM2027-01:g0` |
+| `fpline tariff bill prepare --system <s> --shipper <id> --agreement <sa_> --month 2027-01 [--adjustment-of <bil_> --source-vintage <id>]` | prepare → bill (gym: commit; Shadow: replay; Live: prepared, unminted) | a `bil_` with money lines, Dth title lines and credits; a missing determinant vintage refuses; only money summaries reach `books` (D-30); base key `fpline1:sim.<scenario>.<seal8>:bill:SYS-A:<sa_>:PM2027-01:g0`, and post-close PPA compensating bill subject `<sa_>.ppa.<source_vintage>` (§6.4, §9.5) |
@@ -13183,1 +13183,1 @@
-| `fpline tariff bill prepare --system <s> --shipper <id> --agreement <sa_> --month <month>` | prepare | effect → `bill` (`EFFECT-TRF-BILL`), one slot per system, service agreement and month | GSL | §19.3. Check shipper, scope and determinant vintages against the agreement before authorizing. KA-TRF-01 exercises two agreements for one shipper and a PPA superseding only one bill | M1 |
+| `fpline tariff bill prepare --system <s> --shipper <id> --agreement <sa_> --month <month> [--adjustment-of <bil_> --source-vintage <id>]` | prepare | effect → `bill` (`EFFECT-TRF-BILL`), base slot per `(system, <sa_>, month)` and compensating PPA slot `<sa_>.ppa.<source_vintage>` | GSL | §19.3. Check shipper, scope and determinant vintages against the agreement before authorizing. KA-TRF-01 exercises two agreements for one shipper and a post-close PPA compensating bill that leaves the original receipt, old close and unaffected bill immutable (§6.4, INV-FA-09) | M1 |
```

---

### `R4-agy1-09` — `next_actions` / `fix` schema in §44.2 omits MCP cluster/tool routing, key specs, context handles, and canonical `disposition` enums required by §44.5 and `GATE-ROBOT-02`

- **Classification:** `structural`
- **Confidence:** `high`
- **Category:** `ergonomics`
- **Plan sections affected:** §44.2 (ll. 13095–13096, 13117–13122), §44.5 (ll. 13290–13294)

#### Analysis & Rationale
Round 3 (`R3-cod1-04`, `R3-cod1-06`) added critical MCP continuation requirements in §44.5 (ll. 13290–13293):
> *"Each eligible continuation names the destination cluster and tool. On a cluster switch the gateway preserves and revalidates the session's world, principal, roles, policy epoch and audience. A cursor remains bound to its issuing query and session authorization. Supply the canonical request and original key and any `ep_` or `wfr_` where applicable."*

Yet §44.2 — the **single owning schema definition** of `next_actions` and `fix` — was never updated to carry those fields:
1. The JSON example (ll. 13095–13096) emits a `packet.prepare` continuation (a `prepare` verb requiring a world-first `fpline1:` key under `INV-SUB-29`) with **no `mcp_cluster`, no `mcp_tool`, and no key field** (`key_spec` / `idempotency_key`).
2. The prose definition (ll. 13118–13120) leaves key derivation vague (*"the required anchor or how the request key derives"*), omits `mcp_cluster`, `mcp_tool`, `workflow_ref`, `episode`, and `cursor`, and leaves the `disposition` enum unnamed in prose (only `"caller_submit"` appears in the example, and there is no `await_outcome` enum value for §44.3's pending-delivery continuations!).

Because every MCP cluster holds ≤ 7 tools (§44.5 l. 13288), a workflow handoff crosses clusters on almost every step (e.g., `company` → `workflow` → `tariff` → `gym`). Without pinned schema fields in `FMT-ENV-1` (§44.2), `fpline-envelope` and `INT-FMCP-001` have no canonical wire contract for the handoffs §44.5 requires.

#### Proposed Change
```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -13095,2 +13095,4 @@
- "next_actions":[{"verb_id":"packet.prepare","schema_version":1,"args":{"kind":"ratebase","screen":"rsc_…"},
-                  "anchor":"anc_…","class":"prepare","disposition":"caller_submit","why":"…"}]}
+ "next_actions":[{"verb_id":"packet.prepare","schema_version":1,"mcp_cluster":"packets","mcp_tool":"packet_prepare",
+                  "args":{"kind":"ratebase","screen":"rsc_…"},"anchor":"anc_…","class":"prepare",
+                  "key_spec":{"family":"pkt","scope":"SYS-LIQ-1","subject":"rsc_revcos","tcoord":"FY2025","gen":0},
+                  "disposition":"caller_submit","why":"…"}]}
@@ -13117,6 +13117,9 @@
-also_failing[]}`. Every `fix` and `next_action` is a typed action object, never prose or a shell string (G-REF-1)
-[DESIGN]: a canonical `verb_id`, `schema_version`, structured `args`, the required anchor or how the request key
-derives, `class`, and a `disposition` saying whether it is a safe read or compute, a change the caller submits, a
-designated human's review, or terminal (a reason code with no callable fix). A render shows only the actions open to
-the active principal and mode. CLI argv, MCP calls and TUI actions render from the same object, and no routing field
-is ever formed from free text.
+also_failing[]}`. Every `fix` and `next_action` is a typed action object, never prose or a shell string (G-REF-1)
+[DESIGN]: `verb_id`, `schema_version`, `mcp_cluster` and `mcp_tool` (`null` for `admin` and non-agent `record`
+verbs, matching §44.5), structured `args`, `anchor`, `class`, optional `key_spec` (`{family, scope, subject, tcoord,
+gen, supersede_key?}`) or exact `idempotency_key` (for replay, reconcile or `gym step`), optional context bindings
+(`workflow_ref`, `episode`, `decision_point`, `cursor`), `disposition ∈ {read_or_compute, caller_submit,
+human_review, await_outcome, terminal}`, and `why` (never formed from `UntrustedText`). For `terminal`, `verb_id` is
+`null` and a reason code explains why no callable fix exists. A render shows only the actions open to the active
+principal and mode. CLI argv, MCP calls and TUI actions render from the same object, and no routing field is ever
+formed from free text.
```

---

### `R4-agy1-10` — `effect withdraw` violates `INV-SUB-29`: missing `KEY-WITHDRAW`, `--key`, `--expect-digest`, §44.3/§44.4 rows, and release-race semantics

- **Classification:** `structural`
- **Confidence:** `high`
- **Category:** `correctness`
- **Plan sections affected:** §6.4 (ll. 1331, 1346, 1394), §6.12 (l. 1784), §44.3 (ll. 13170–13174), §44.4 (ll. 13269–13278)

#### Analysis & Rationale
`INV-SUB-29` (§44.7 l. 13340) and §6.4 (l. 1400) state: *"Every `prepare`, `record` and `admin` verb requires a world-first `fpline1:` key."* Round 3 systematically created dedicated lifecycle key families (`KEY-RELEASE`, `KEY-REVIEW`, `KEY-RECONCILE`) and full §44.3 rows for `auth mint`, `effect review register`, and `effect reconcile`, **but missed `fpline effect withdraw <eff_>`**:
1. §6.12 (l. 1784) lists `fpline effect withdraw <eff_>` as class `prepare`, with **no `--key <k>`** and **no `--expect-digest <digest>`**.
2. §44.3 (ll. 13170–13174) and §44.4 (ll. 13269–13278) have **no row for `effect withdraw`** and **no `KEY-WITHDRAW` family**.
3. The legacy provenance table (`REGISTRIES.md:576`) wrote `effect → same family, g+1` for `effect withdraw` — which would burn the business slot's `g+1` generation needed for a later replacement preparation (§6.4 l. 1408) instead of recording the withdrawal under its own lifecycle request key!
4. Without `--key <k>` and `--expect-digest <digest>`, a lost ACK on `effect withdraw` cannot replay idempotently, and a concurrent race between a preparer calling `effect withdraw` and a human calling `auth mint` has no defined atomic conflict code (`561` if the effect has already left `Prepared | Held | InfoRequested`).

**Resolution:** Add lifecycle family `withdraw` (`KEY-WITHDRAW`, scope = effect's original authority scope, subject = `eff_`, tcoord = `NT`) to §6.4 and §44.4, add the canonical row to §44.3, and update §6.12 (already synced with `R4-agy1-03` on l. 1784) to `fpline effect withdraw <eff_> --expect-digest <digest> --key <k>` (`prepare`, `record → withdraw`, GSL). Atomically transition only from `Prepared | Held | InfoRequested` (refusing `561` if already released, dispatched, or terminal), leaving the business slot's `g+1` generation clean for an eligible replacement preparation.

#### Proposed Change
```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -1394,1 +1394,1 @@
-          lifecycle requests: release | review | reconcile   records: score | case | repair | harvest | ingest | pkt | aqc | ep | gym
+          lifecycle requests: release | review | reconcile | withdraw   records: score | case | repair | harvest | ingest | pkt | aqc | ep | gym
@@ -13171,1 +13171,2 @@
 | `fpline effect reconcile <original-key> --key <repair-key>` | prepare | record → `reconcile`, preserving the target's original operation key | GSL, eligible indeterminate delivery only | §6.4, §6.12, §44.4 | M1 |
+| `fpline effect withdraw <eff_> --expect-digest <digest> --key <k>` | prepare | record → `withdraw` (`KEY-WITHDRAW`), atomically withdraws only from `Prepared \| Held \| InfoRequested` (561 if released/terminal) | GSL | §6.4, §6.12, §44.4; leaves business-slot g+1 clean for an eligible replacement | M1 |
@@ -13277,1 +13277,2 @@
 | KEY-RECONCILE | `reconcile` | Effect's original authority scope, `eff_` | §6.4, repair request with separate original-key lookup |
+| KEY-WITHDRAW | `withdraw` | Effect's original authority scope, `eff_` | §6.4, pre-release withdrawal racing safely against release (561 if released/terminal) |
```
*(Note: if `R4-agy1-03` is integrated alongside `R4-agy1-10`, apply the §6.12 l. 1784 and §44.3 l. 13171 updates together.)*

---

### `R4-agy1-11` — Domain `prepare` verbs omit the shared `--key`, `--workflow-ref`, `--supersede <old-key>`, and `--review-answers` contract, stranding `InfoRequested` answers and `workflow_ref` binding

- **Classification:** `structural`
- **Confidence:** `high`
- **Category:** `ergonomics`
- **Plan sections affected:** §6.4 (ll. 1372–1376), §44.3 (ll. 13141–13149, 13170), §44.4 (ll. 13251–13259)

#### Analysis & Rationale
Round 3 made two mechanisms central to every workflow (`WF-01`..`WF-10` and `GATE-WF-01`):
1. Every workflow write (`prepare` or `record`) must submit `workflow_ref: {wf_id, occurrence, step_id}` in its canonical request (§5.3 l. 1178, §6.4 l. 1415, §44.4 l. 13253), and changing `workflow_ref` on the same key refuses with `560`.
2. Answering `InfoRequested` (or replacing a `witness_stale`/withdrawn draft at `g+1`) requires `--supersede <old-key>` with a body citing the reviewer's answers (§6.4 ll. 1372–1373, §44.3 l. 13218).

Yet look at §44.3:
- Global `--as-of <anc_>` is explicitly declared for reads (l. 13158), **but no shared write-envelope flag rule exists for `prepare` and `record` verbs!**
- Only `fpline effect prepare <family> --key <k> --body <json> [--supersede <old-key>]` (ll. 1781, 13170) shows `--key` and `--supersede`, and **not even `effect prepare` shows `--workflow-ref` or `--review-answers`**.
- Meanwhile, domain `prepare` verbs (`gasday nomination prepare`, `gasday ofo prepare`, `tariff bill prepare`, `tariff true-up prepare`, `tariff ratecase prepare`, `books slot prepare`, `firm release prepare`, `hoop dig-order prepare`, etc.) omit `--key`, `--workflow-ref`, `--supersede`, and `--review-answers` in every table across Parts II, III, and V!
- Worse, because §6.4 (l. 1350) binds *"the typed verb and request class"* into the request digest, an agent whose `tariff bill prepare` or `gasday ofo prepare` receives `InfoRequested` cannot tell whether to re-invoke the same domain verb with `--supersede <old-key>` or switch to `effect prepare <family> --supersede <old-key>` (which has a different verb id and generic JSON body!).

**Resolution:** Declare one **shared write-envelope option set** generated by `fpline-verbs` (`verbs.toml`) in §44.3 and §44.4:
- Every `prepare`, `record`, and `admin` verb inherits `--key <fpline1:...>` (required, `INV-SUB-29`); every `prepare` and `record` verb inherits optional `--workflow-ref <wf_id:occurrence:step_id>` (structured JSON object in MCP); every `effect`-producing `prepare` verb inherits optional `--supersede <old-key>` and `--review-answers <json>` (structured answers bound to `InfoRequested.questions[]`).
- State the exact boundary between dedicated domain `prepare` verbs and `effect prepare <family>`: a family with a dedicated domain `prepare` verb answers `InfoRequested` and supersedes at `g+1` **using that same domain verb** (preserving the typed verb schema); `effect prepare <family>` serves registered families that have no dedicated domain verb (`recontract`, `sanction`, `bid`, `abandon`, `ratecase` non-`sec4` stages, `filing_submit`, and §6.10 wall-crossing families), and CI rejects dual ambiguous handlers for the same `(family, stage)` pair.

#### Proposed Change
```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -1372,4 +1372,6 @@
-- **Information requests [DESIGN].** Release requires `Prepared`. Answer `InfoRequested` by preparing g+1 with
-  `--supersede <old-key>`, the same slot and workflow binding, and a body citing the answers. The writer compares
-  the current predecessor, prepares the successor and retires the prior digest and its pending approvals in
-  one batch. An aborted batch preserves the prior review and obligation. Success returns the new digest to the
+- **Information requests [DESIGN].** Release requires `Prepared`. Answer `InfoRequested` by invoking the **same
+  owning prepare verb** (domain `prepare` verb, or `effect prepare <family>` for families without a dedicated domain
+  verb; §44.3) at g+1 with `--supersede <old-key>`, the same slot and `--workflow-ref` binding, and structured
+  `--review-answers <json>` citing each open question id. The writer compares the current predecessor, prepares the
+  successor and retires the prior digest and its pending approvals in one batch. An aborted batch preserves the prior
+  review and obligation. Success returns the new digest to the
@@ -13148,2 +13148,11 @@
 `agenda`, `bill`, `true-up`, `ratecase` and `review` are sub-nouns in the rows below. `effect prepare`
-takes the effect family as an argument. Survey uses its declared `source`, `raw` and `roster` sub-nouns.
+takes the effect family as an argument for registered families without a dedicated domain verb (`recontract`,
+`sanction`, `bid`, `abandon`, non-`sec4` `ratecase` stages, `filing_submit`, and §6.10 wall crossings); a family
+with a dedicated domain `prepare` verb uses that domain verb for initial preparation, g+1 supersession and
+`InfoRequested` answers. Survey uses its declared `source`, `raw` and `roster` sub-nouns.
+
+**Shared generated write-envelope options [DESIGN].** `fpline-verbs` attaches standard envelope arguments to every
+generated CLI and MCP write schema so individual rows need not repeat them: `--key <fpline1:...>` on every `prepare`,
+`record` and `admin` verb (INV-SUB-29); optional `--workflow-ref <wf_id:occurrence:step_id>` (structured object in
+MCP) on every `prepare` and `record` verb; and optional `--supersede <old-key>` plus `--review-answers <json>` on
+every `effect`-producing `prepare` verb (and `--supersede` on `effect reconcile` for non-terminal re-probes, §6.4).
@@ -13251,4 +13251,5 @@
-- Each `prepare`, `record` and `admin` verb has a registered request key. The world names the stable deployment or
-  episode. §6.4 owns the stable request digest for idempotency and the frozen effect digest for approval. Submitted
-  inputs include any explicit revision condition or anchor and the originating `workflow_ref` (§5.3). Server-selected
-  anchors and witnesses belong to the first frozen effect. Neither digest nor workflow reference gets a key slot.
+- Each `prepare`, `record` and `admin` verb receives its registered request key via §44.3's shared `--key` option
+  (and optional `--workflow-ref`, `--supersede` and `--review-answers` where eligible). The world names the stable
+  deployment or episode. §6.4 owns the stable request digest for idempotency and the frozen effect digest for approval.
+  Submitted inputs include any explicit revision condition or anchor and the originating `workflow_ref` (§5.3). Server-selected
+  anchors and witnesses belong to the first frozen effect. Neither digest nor workflow reference gets a key slot.
```

---

### `R4-agy1-12` — `truth_commitment` causal timing and cross-arm linkability in §35.3–§35.4, missing `truth_opening`, and dual custody/offline surface for `fpline gym verify`

- **Classification:** `structural`
- **Confidence:** `high`
- **Category:** `robustness`
- **Plan sections affected:** §30.9 (l. 10465), §35.3 (ll. 11222–11228), §35.4 (ll. 11244, 11249), §35.8 (ll. 11310–11311)

#### Analysis & Rationale
Round 3 (`R3-cod2-07`) hardened `truth_commitment` with a fresh 256-bit blinding nonce and split `GATE-GYM-REPLAY-01` into pre-publication custody verification and post-retirement offline verification. Auditing the exact cryptographic protocol exposes three concrete defects (purely cryptographic/protocol, touching no statistics rules):

1. **Causal impossibility / undefined scope of `truth_commitment` at step 4 vs. episode close:**
   - §35.3 step 4 (`commit`, **before** step 5 runs any episode, ll. 11222–11225) publishes *"the independently blinded truth commitment (§35.4) in the preregistration"*.
   - Yet §35.4's `SealReceipt` (ll. 11237–11250) is a **per-episode** receipt issued at episode close (alongside `log_root` and `score_digest`), and its `truth_commitment` row (l. 11244) never defines what `canonical truth digest` hashes.
   - Policy-dependent realized episode truth (`s_t(π)`, realized repairs/ruptures, regulator reactions) **does not exist at step 4**! Conversely, if `canonical truth digest` hashes only the pre-run **exogenous paired-window truth manifest** (member parameters and exogenous scenario draws) and every arm/episode on that window copies the same `truth_commitment` into `SealReceipt`, then **identical `truth_commitment` hashes link episodes across arms and runs before retirement**, leaking the pairing map that step 4 explicitly says *"stays sealed until retirement"* (l. 11225)!
   - **Resolution:** Split cleanly into two named commitments with independent fresh 256-bit blinding nonces:
     - **Release preregistration (step 4, pre-run):** `C_exog_truth = BLAKE3("FPLINE-GYM-EXOG-TRUTH-V1" ‖ nonce_exog ‖ exogenous_window_truth_manifest_digest)` — covers strictly the pre-run exogenous paired-window truth manifest (member parameters and exogenous event definitions determined by the sealed window manifest).
     - **Per-episode `SealReceipt` (at episode close):** `truth_commitment = BLAKE3("FPLINE-GYM-TRUTH-V1" ‖ nonce_ep_truth ‖ episode_realized_truth_digest)` with a fresh per-episode 256-bit blinding nonce so closed-episode `SealReceipt`s never correlate across arms, runs, or windows before retirement.
2. **Missing `truth_opening` field in `SealReceipt` (§35.4) / offline bundle (§35.8):** `SealReceipt` lists `revealed_seed` (l. 11249: *"Paired-window seed-and-key manifest and nonces"*), but neither `SealReceipt` nor §35.8 specifies an explicit `revealed_truth_opening` (`{exog_truth_nonce, exogenous_window_truth_manifest_digest, episode_truth_nonce, episode_realized_truth_digest}`) to verify both blinded commitments during offline replay!
3. **Dual custody/offline invocation of `fpline gym verify`:** §30.9 (l. 10465) and §35.8 (l. 11311) list only `fpline gym verify <bundle>` for two opposite trust domains: (a) pre-publication cold-check of a sealed manifest **inside scorer custody** (before any offline `<bundle>` exists, where non-custodian callers must refuse with `601`), vs. (b) post-retirement offline verification of `<bundle>`. Naming both explicit invocations (`fpline gym verify --sealed-manifest <id>` for the custodian pre-publication check, non-custodian → `601`; `fpline gym verify <bundle>` for post-retirement offline bundles) removes the CLI/security ambiguity in `GATE-GYM-REPLAY-01`.

#### Proposed Change
```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -10465,1 +10465,1 @@
-| `fpline gym verify <bundle>` | Authorized offline verification after retirement for confirmation evidence; the pre-publication verifier uses the sealed manifest inside custody (§35.8) | 601, 614, 344 |
+| `fpline gym verify <bundle>` / `gym verify --sealed-manifest <id>` | `<bundle>` runs authorized offline verification after retirement (discovery or retired confirmation); `--sealed-manifest <id>` runs the pre-publication cold check inside scorer custody (custodian principal only; non-custodian → 601) (§35.8) | 601, 614, 344 |
@@ -11222,4 +11222,6 @@
   4. *commit:* let manifest_digest hash the canonical sealed window seed-and-key manifest. Publish only the
      blinded commitment C_seed = BLAKE3("FPLINE-GYM-SEED-V1" ‖ manifest_digest ‖ nonce) and the independently
-     blinded truth commitment (§35.4) in the preregistration, with an RFC 3161 receipt and the frozen release test
-     (§33.6). The pairing map stays sealed until retirement;
+     blinded exogenous-truth commitment C_exog_truth = BLAKE3("FPLINE-GYM-EXOG-TRUTH-V1" ‖ nonce_exog ‖
+     exogenous_window_truth_manifest_digest) in the preregistration, with an RFC 3161 receipt and the frozen release
+     test (§33.6). Each episode later emits its own independently blinded per-episode `truth_commitment` at close
+     (§35.4) so receipts cannot be correlated across arms or runs. The pairing map stays sealed until retirement;
@@ -11244,1 +11244,1 @@
-| `truth_commitment` | BLAKE3("FPLINE-GYM-TRUTH-V1" ‖ independent fresh 256-bit blinding nonce ‖ canonical truth digest). The raw digest and opening stay in custody until authorized post-retirement replay (§35.8). |
+| `truth_commitment` | Per-episode BLAKE3("FPLINE-GYM-TRUTH-V1" ‖ fresh per-episode 256-bit blinding nonce ‖ episode realized truth digest), computed at episode close (distinct from step 4's pre-run `C_exog_truth`, so receipts across arms/runs share no hash). Raw digests and nonces stay in custody until authorized post-retirement replay (§35.8). |
@@ -11249,1 +11249,2 @@
 | `revealed_seed` | Paired-window seed-and-key manifest and nonces, opened to authorized replay once the release is retired (§35.3 step 7); empty until then |
+| `revealed_truth_opening` | `{exog_truth_nonce, exogenous_window_truth_manifest_digest, episode_truth_nonce, episode_realized_truth_digest}` opened with the offline bundle after retirement so offline verification checks both `C_exog_truth` and `truth_commitment`; empty until then |
@@ -11311,1 +11311,1 @@
-| `fpline gym verify <bundle>` | Before rank publication, cold-check the sealed manifest in custody with cache off. Re-derive episode columns, cross-arm and cross-run joins, qualification and adjudication receipts and the proposed §33.6 disposition; keep the exact-rational LP re-solve for rank inputs (R4 §5.1). One ended episode can verify internally with a sibling still open; whole-release verification remains pending. Record the verified disposition and retire the sharing set atomically (§35.3) before opening the offline bundle. The offline verifier checks and replays the same manifest, confirming the retirement receipt binds the manifest and disposition and every opening matches the original commitment. A missing input or mismatch is 614 and withholds or voids the dependent rank. GATE-GYM-REPLAY-01 requires 100% of rank-feeding cases to re-derive in both stages at §30.7's C0/C1 tolerances, with the open-sibling fixture exposing no replay material [TARGET]. |
+| `fpline gym verify <bundle>` / `gym verify --sealed-manifest <id>` | Before rank publication, a custodian runs `gym verify --sealed-manifest <id>` (non-custodian → 601) to cold-check the sealed manifest in custody with cache off. Re-derive episode columns, cross-arm and cross-run joins, qualification and adjudication receipts and the proposed §33.6 disposition; keep the exact-rational LP re-solve for rank inputs (R4 §5.1). One ended episode can verify internally with a sibling still open; whole-release verification remains pending. Record the verified disposition and retire the sharing set atomically (§35.3) before opening the offline bundle. Offline `gym verify <bundle>` checks and replays the same manifest, confirming the retirement receipt binds the manifest and disposition and that `revealed_seed` and `revealed_truth_opening` match `C_seed`, `C_exog_truth` and every episode's `truth_commitment`. A missing input or mismatch is 614 and withholds or voids the dependent rank. GATE-GYM-REPLAY-01 requires 100% of rank-feeding cases to re-derive in both stages at §30.7's C0/C1 tolerances, with the open-sibling fixture exposing no replay material [TARGET]. |
```

---

### `R4-agy1-13` — Non-agent Survey `record` verbs leak into MCP clusters under §44.3's hardcoded two-verb rule, alongside broken `§47.8` pointers, missing `survey source check` modes, and `already_prepared` replay scope

- **Classification:** `structural`
- **Confidence:** `high`
- **Category:** `correctness`
- **Plan sections affected:** §19.8.8 (l. 6417), §44.3 (ll. 13135–13137, 13192–13195), §44.4 (l. 13256), §44.5 (ll. 13294–13296), §47.11 (ll. 14112–14113)

#### Analysis & Rationale
Round 3 (`R3-cod2-08`, `R3-cod2-10`) added four Survey rows to §44.3 (ll. 13192–13195) and tightened §47.3/§47.11, introducing four concrete inconsistencies:

1. **Non-agent Survey `record` verbs forced into MCP clusters:** §44.3 (ll. 13136–13137) hardcodes: *"(`none` only for `admin`, except that `mcp_cluster` is also `none` for the **two** `record` verbs reserved to non-agent principals, `gate register` and `open resolve`)."* Yet Round 3's own Survey rows explicitly restrict `survey source harvest <plan>` to the M0 service harvester (`fplined --role harvester`, §47.3 l. 13890, l. 13193), `survey raw register <file>` to *"authorized human acquisition"* (§47.3 l. 13902, l. 13194), and `survey roster register <slot>` to the frozen fallback-roster owner (`§50.10`, l. 13195). Under §44.3's hardcoded "two `record` verbs" rule and `GATE-VERBS-01` (*"every agent-callable verb has a cluster"*), these non-agent acquisition/governance verbs leak into MCP tools for AI agents!
2. **Three broken `§47.8` section pointers:** Round 3 inserted *"Use §47.8 mode and refusal rows"* on `survey source check` (l. 13192), *"with §47.8 refusal rows"* on `survey raw register` (l. 13194), and *"The §47.8 service records a `HarvestRun` receipt under §47.3"* in §19.8.8 (l. 6417). **§47.8 is "The EBB archive"** — the verb table is **§47.11**, the refusal table is **§47.12**, and the harvester service is **§47.3**! (Line 13193 right between them cites `§47.12` and `§47.11` correctly.)
3. **Missing Modes specification for `survey source check <key> --window`:** Line 13192 delegates its Modes column to *"Use §47.8 mode and refusal rows"*, and §47.11 (l. 14112) has **no Modes column**. Because `source check` is a pure `compute` dry-run against `SourceCard` and `AccessTerms` (matching `survey source list`/`show` and `REGISTRIES.md:745`), explicitly specifying `GSL` with §47.12 refusals (`340–345`) closes the dangling contract.
4. **`already_prepared` replay scope in §44.4:** `REGISTRIES.md:798–799` unified the replay tag to `already_prepared` across all keyed verbs, and §47.11 (l. 14113) uses `already_prepared` for `survey source harvest` (class `record`). Yet §44.4 (l. 13256) says *"A **prepare** replay returns `already_prepared` (exit 0)"*, leaving `record` and `admin` replay tags under-specified.

#### Proposed Change
```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -6417,1 +6417,1 @@
-| `fpline survey source harvest <plan>` (plan `pudl-ferc6-xbrl` at a pinned tag, or `ferc.ecollection`) | record → harvest | The §47.8 service records a `HarvestRun` receipt under §47.3, then ingest emits `ff_` rows with vintage and sha256. The schema-hash alarm on drift remains FPLINE-REF-242 (F-B5-12) |
+| `fpline survey source harvest <plan>` (plan `pudl-ferc6-xbrl` at a pinned tag, or `ferc.ecollection`) | record → harvest | The §47.3 harvester service records a `HarvestRun` receipt under §47.3 admission, then ingest emits `ff_` rows with vintage and sha256. The schema-hash alarm on drift remains FPLINE-REF-242 (F-B5-12) |
@@ -13135,3 +13135,4 @@
 (≥ 2, each with command, envelope and exit, validated at its registered stage under GATE-VERBS-01); `mcp_cluster` and `tui_view`
-(`none` only for `admin`, except that `mcp_cluster` is also `none` for the two `record` verbs reserved to non-agent
-principals, `gate register` and `open resolve`). This is §44.3 with ADR-LEAD-03, -05, -06 and -07 [DESIGN].
+(`none` for all `admin` verbs, and `mcp_cluster = none` for every `record` verb reserved to non-agent service,
+human or owner principals: `gate register`, `open resolve`, `survey source harvest`, `survey raw register`, and
+`survey roster register`; agent/MCP dispatch refuses them with 309). This is §44.3 with ADR-LEAD-03, -05, -06 and -07 [DESIGN].
@@ -13192,4 +13192,4 @@
-| `fpline survey source check <key> --window` | compute | none | Use §47.8 mode and refusal rows | §47.3 dry-run admission returns a scoped `HarvestPlan` or typed refusal | M0 (internal) |
-| `fpline survey source harvest <plan>` | record | record → `harvest` | S, L (authenticated harvester); G→305 | §47.3 admission at planning and service dispatch, scoped `HarvestRun` receipt, and §47.12 refusal rows | M0 (internal); M2 agent workbench (§47.11) |
-| `fpline survey raw register <file>` | record | record → `ingest` | S, L (authorized manual intake); G→305 | §47.3 admission before the RawObject is registered, with §47.8 refusal rows | M0 (internal) |
-| `fpline survey roster register <slot>` (freezes a `FallbackRoster`; replaying the same key returns the existing record; a later promotion out of roster order refuses 254); then `roster show <slot>` | record; read | record → roster; none | S, L; G→305 | Part VI §50.10 (OPEN-SYS-GAS-2-FALLBACK) | M0 |
+| `fpline survey source check <key> --window` | compute | none | GSL; §47.12 refusals (`340–345`) | §47.3 dry-run admission returns a scoped `HarvestPlan` or typed refusal (§47.11) | M0 (internal) |
+| `fpline survey source harvest <plan>` (harvester service principal only; no MCP tool) | record | record → `harvest` | S, L (authenticated harvester); G→305 | §47.3 admission at planning and service dispatch, scoped `HarvestRun` receipt, and §47.12 refusal rows (§47.11) | M0 (internal); M2 agent workbench reads admitted records (§47.9) |
+| `fpline survey raw register <file>` (authorized human acquisition only; no MCP tool) | record | record → `ingest` | S, L (authorized manual intake); G→305 | §47.3 admission before the RawObject is registered, with §47.12 refusal rows (§47.11) | M0 (internal) |
+| `fpline survey roster register <slot>` (owner/service principal only; no MCP tool; freezes a `FallbackRoster`; replaying the same key returns the existing record; a later promotion out of roster order refuses 254); then `roster show <slot>` | record; read | record → roster; none | S, L; G→305 | Part VI §50.10 (OPEN-SYS-GAS-2-FALLBACK) | M0 |
@@ -13256,1 +13256,1 @@
-  status reference even after an anchor advance. A prepare replay returns `already_prepared` (exit 0). A changed
+  status reference even after an anchor advance. Any unchanged keyed replay (`prepare`, `record` or `admin`) returns `already_prepared` (exit 0). A changed
@@ -13294,3 +13294,4 @@
   return only an authorized restart when one is eligible. MCP generates read, compute, prepare and eligible record
-  tools. Its dispatch rejects all admin calls and non-agent record calls, including `gate register` and
-  `open resolve` (INV-CORE-05, §45.6). INT-FMCP-001 compares applicable CLI and MCP cases over real transport,
+  tools. Its dispatch rejects all admin calls and non-agent record calls (`gate register`, `open resolve`,
+  `survey source harvest`, `survey raw register`, `survey roster register`) with 309 (INV-CORE-05, §45.6).
+  INT-FMCP-001 compares applicable CLI and MCP cases over real transport,
```

---

### `R4-agy1-14` — Residual post-Round-3 registry/surface drift: `FPLINE-REF-305` and `FPLINE-REF-344` wording in §7.6 and `Q-AGENT-04`/`Q-AGENT-05` recipe-boundary defects in §3

- **Classification:** `marginal`
- **Confidence:** `high`
- **Category:** `correctness`
- **Plan sections affected:** §3 (ll. 728, 751–752), §7.6 (ll. 1982, 1997), §44.3 (l. 13142)

#### Analysis & Rationale
Four small but concrete post-Round-3 specification drifts remain between owning tables and generated registries:
1. **`FPLINE-REF-305 WorldMismatch` scope (§7.6 l. 1982, §44.3 l. 13142):** Both lines define `305` only as *"a key for another world and a gym-only verb outside Gym"*. Yet at least seven non-gym-only verbs emit `305` when invoked in a mode where they are not served: `effect list --awaiting-release` in Shadow (l. 13174), `gate register` / `open resolve` / `survey source harvest` / `survey raw register` / `survey roster register` in Gym (ll. 13162, 13191, 13193–13195), and `gasday swap-audit run` in Live (l. 5425). Widening the §7.6 and §44.3 text to *"a key for another world, or a verb or mode option not served in the active world mode"* keeps `refusals.toml` accurate for fresh agents (`GATE-ROBOT-01`).
2. **`FPLINE-REF-344` stale identifier in §7.6 (l. 1997):** Round 3 broadened `344` (§7.6 l. 2008, §47.5 l. 13950, §47.12 l. 14145) from publication-only to every operation exceeding a transitive grant (acquisition, fit, model-provider transfer, debrief, replay opening, publication), but §7.6's index table (l. 1997) still names it `LicenceBlocksPublication`. `LicenceBlocksPublication` appears only once in the assembled plan (l. 1997), so renaming it to `GrantConditionsExceeded` breaks no cross-references and removes a misleading refusal title.
3. **`Q-AGENT-04` and `Q-AGENT-05` fail `GATE-QST-01` (§3 ll. 751–752):** §3 (l. 730) and `GATE-QST-01` (§52.3 l. 15413) require every `QuestionCard` recipe to contain only real `verbs.toml` verbs and stop at the first `prepare` or `record` step. `Q-AGENT-04` (l. 751) has non-verb placeholder `{noun} {sub} check` AND places `effect status {eff_}` *after* `effect prepare {family}`; `Q-AGENT-05` (l. 752) lists two `prepare`/`record` steps (`gym agent register` then `gym start {task}`).
4. **`question run` class in §3 (l. 728):** Line 728 calls `fpline question list|show|run` *"Three read verbs"*, whereas §44.3 (l. 13177) classifies `question list`/`show` as `read` and `question run` as `compute`.

#### Proposed Change
```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -728,1 +728,1 @@
-Three read verbs use the registry: `fpline question list|show|run`. `question run` pins one authorized anchor for the
+Three verbs use the registry: `fpline question list|show` (`read`) and `question run` (`compute`). `question run` pins one authorized anchor for the
@@ -751,2 +751,2 @@
-| Q-AGENT-04 | Will this effect be accepted, and what must I fix first? | `{noun} {sub} check`; `effect prepare {family}`; `effect status {eff_}` | GSL | 301 SocWall; 302 SessionTainted; 402 FloorRemoval; 7xx legality | §6.4, IW-10 | M1 |
-| Q-AGENT-05 | What does {task} cost, and how will I be scored? | `gym task list`; `gym budget check {task}`; `gym agent register`; `gym start {task}` | G; S, L→305 | 606 BudgetExhausted; 612 RunBeforeCommit | §30, §33 | M1 |
+| Q-AGENT-04 | Will this effect be accepted, and what must I fix first? | `effect check {family}` → stops at `effect prepare {family}` (returning `effect status` after submission) | GSL | 301 SocWall; 302 SessionTainted; 402 FloorRemoval; 7xx legality | §6.4, IW-10 | M1 |
+| Q-AGENT-05 | What does {task} cost, and how will I be scored? | `gym task list`; `gym budget check {task}` → stops at `gym agent register` (next: `gym start {task}`) | G; S, L→305 on `budget check` / `agent register` | 606 BudgetExhausted; 612 RunBeforeCommit | §30, §33 | M1 |
@@ -1982,1 +1982,1 @@
-| 301–309 | `SocWall`, `SessionTainted`, `ShipperConfidential`, `MissingToken`, `WorldMismatch`, `RoleNotHeld`, `FlagAssertion`, `TokenExpiredOrReplayed`, `MintSurface` | §6.3–§6.10. 301 includes conduit disclosure (358.2, 358.6) and an OrgSpec conduit; 305 a key for another world and a gym-only verb outside Gym; 307 asserting or setting a flag's content; 309 an interactive mint or review attempted via MCP, by an agent or outside Live |
+| 301–309 | `SocWall`, `SessionTainted`, `ShipperConfidential`, `MissingToken`, `WorldMismatch`, `RoleNotHeld`, `FlagAssertion`, `TokenExpiredOrReplayed`, `MintSurface` | §6.3–§6.10. 301 includes conduit disclosure (358.2, 358.6) and an OrgSpec conduit; 305 a key for another world, or a verb or mode option not served in the active world mode (including gym-only verbs outside G, harvest/registry-write verbs in G, swap-audit in L, and the release docket in S); 307 asserting or setting a flag's content; 309 an interactive `admin` or non-agent `record` call attempted via MCP, by an agent, or outside its permitted mode |
@@ -1997,1 +1997,1 @@
-| 320 | §12: NonRedistributableCard | 340–347 | §47: 340 TermsUnresolved, 341 RobotsDisallowed, 342 AccessControlPresent, 343 RestrictedClass, 344 LicenceBlocksPublication, 345 HostBudgetExceeded, 346 RealPipelineNamed, 347 CeaseActive | 350 | §14: OperatorDataOutsideLane |
+| 320 | §12: NonRedistributableCard | 340–347 | §47: 340 TermsUnresolved, 341 RobotsDisallowed, 342 AccessControlPresent, 343 RestrictedClass, 344 GrantConditionsExceeded, 345 HostBudgetExceeded, 346 RealPipelineNamed, 347 CeaseActive | 350 | §14: OperatorDataOutsideLane |
@@ -13142,1 +13142,1 @@
-| **Modes** | G Gym, S Shadow, L Live-advisory. All-mode verbs share canonical intent and a tagged result/refusal schema. The lawful outcomes come from §6.3. A gym-only verb outside G refuses with 305 WorldMismatch (ADR-LEAD-05) |
+| **Modes** | G Gym, S Shadow, L Live-advisory. All-mode verbs share canonical intent and a tagged result/refusal schema. The lawful outcomes come from §6.3. A verb or mode option not served in the active world mode (including gym-only verbs outside G) refuses with 305 WorldMismatch (ADR-LEAD-05) |
```
