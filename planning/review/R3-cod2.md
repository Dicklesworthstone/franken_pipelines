# Round 3 plan review — cod2

Reviewed Part II, Part IV's non-statistics contract and Part VI against §0.8, the binding §D sources, Appendix H and the round-2 dispositions. Cross-Part hunks address the matching call sites and acceptance copies. The proposals apply the existing binding decisions. Proposed plan text is design unless marked as an acceptance target.

## R3-cod2-01 — Commit a gym step once and identify its retries before advancing time

**Sections affected** — §30.6–§30.10 and §52.3, GATE-GYM-RESUME-01  
**Confidence** — high  
**Category** — robustness

R2-cod2-06 added a final durable cut but left a second commit in step 2. A crash after the nonce is spent and before step 4 can leave a release durable without its corresponding simulator state, obligation cursor or observation boundary. Resume can either lose the dispatch or apply it twice. Separately, retrying `gym step <ep_>` after an ACK is lost resolves the session's current queue and can advance a second interval. An idempotent effect alone cannot make a step idempotent. Give the scorer one publication point and persist the exact result inputs there. The `gym` family already exists. Maintain an episode's committed-result lookup under its original access rules.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -10179,22 +10179,20 @@
-**One step.** `step(ep, envelopes[]) → StepResult`:
-
-1. Validate every envelope: schema, budget, capability, function scope, walls, and record-level rules (filed tariff,
-   MAOP of record, OQ records, regulatory clocks). Refuse with repairs. Nothing mutates yet (GYM-E5).
-2. Take the valid envelopes in the registered deterministic order and recheck each one's state witnesses against the
-   state left by those before it, so two envelopes each valid against the same pre-step balance cannot jointly
-   exceed it; a failed witness refuses that envelope with repairs (§6.2). Prepare each surviving envelope into an
-   effect digest and route it to the sealed approver persona (§32.4). The answer is `Released`, `Held{until}` or
-   `Rejected{reason}`; a hold waits in the durable approver queue with its due event, and a release commits the token
-   use and the dispatch intent together (§6.4).
-3. Advance virtual time from the current decision point t_k to t_{k+1}, the next scheduled decision point or the
-   first interrupt. Inside that span, loop fixed-engine steps of the episode's lane, taking due controller, effect and
-   exogenous events in the episode's frozen order at each virtual timestamp: delegated controllers act on their own
-   observations; released effects dispatch at their effective times through the simulated control layer (latency and
-   human-factor error, E011); truth evolves (hydraulics, defects, markets, counterparties, regulator clocks); stop at
-   any interrupt. Applied events keep their existing identities (GYM-E13).
-4. Commit, in one durable cut, the world state, virtual time, pending obligations, approver queue and episode-log
-   cursor, with every proposed action, applied action, refusal, approval and event appended to the hash-chained
-   episode log.
-5. Only then generate observations from truth through the observation models (§32.7). Reissuing the same step
-   returns the committed result, or resumes from its durable cursor; it never applies an effect twice.
-6. Return the committed `StepResult`. In evaluation lanes it carries no reward of any kind.
+**One step [DESIGN].** `step(ep, key, expected_decision_point, ordered_envelope_refs[]) → StepResult`.
+The scorer binds the authenticated episode and issues the decision point's opaque slot. Use family `gym`, episode
+scope, that slot as subject and `NT` as tcoord (§6.4). Freeze the ordered envelope references and their canonical
+request digests when the step is submitted. After authorizing the caller for the submitted step, look up the key before checking whether
+the episode has since advanced or ended. The same key and request returns its committed result, including final
+observations. A changed body refuses with FPLINE-REF-560. A fresh request for a stale decision point refuses with
+561 and the authorized current cursor. Accept at most one step per episode decision point.
+
+1. Validate every envelope against the authorized pre-step cut (GYM-E5). In a private staging transaction, take
+   surviving envelopes in the registered order and revalidate each against prior staged writes and reservations.
+2. Run the §6.4 automaton, including held and information-requested effects. Each release stages its nonce consumption,
+   transition and dispatch intent together. Queue and controller actions operate on this same private candidate state.
+3. Advance virtual time to the next scheduled decision point or first interrupt in the episode's frozen event order.
+   Simulated dispatch, receipts, controller actions, event IDs, truth updates and budget deltas remain private.
+4. Publish a single durable step cut containing the input key and digest, log cursor, world state, queues, obligations,
+   receipt records, observation cursor and all effect transitions. Rebuild from the preceding cut if the candidate
+   fails before publication. No staged mutation, dispatch, result or clock advance is externally visible before it.
+5. Render observations from that committed cut, with the committed observation identities and randomness inputs
+   (§32.7), and return the result. A retry after publication reuses the cut and never reconsumes the queue, advances
+   time or charges the episode budget again. Evaluation carries no reward.
@@ -10278,1 +10276,1 @@
-| `fpline gym step <ep_>` | Runs §30.7 to the next decision point with the session's envelopes | 603, 605, 606, 607 |
+| `fpline gym step <ep_> --key <k>` | Runs §30.7 for the identified decision point and frozen envelope set. A replay returns that step's result | 305, 560, 561, 603, 605, 606, 607 |
@@ -10300,1 +10298,1 @@
-| GATE-GYM-RESUME-01 | Kill the run at random decision points and also at the three step-internal points: before release, after release but before dispatch, and after the commit but before observations are emitted (§30.7); resume; compare the applied events, obligations, observations, receipts and logs with the uninterrupted run | Byte-identical C0 columns and C1 trajectories; zero lost or doubled effects or obligations in ≥ 1,000 interrupted episodes |
+| GATE-GYM-RESUME-01 | Crash before staged release, after staging release, after staged dispatch and before the durable cut, and after the cut but before reply. Replay identical steps after the queue advances and after episode close, submit a conflicting body and race two callers at one decision point | Byte-identical authorized results and logs, C0 columns and C1 trajectories. Zero lost or doubled effects, obligations, time advances or budget charges in ≥ 1,000 interrupted episodes |
@@ -15094,1 +15092,1 @@
-| GATE-GYM-RESUME-01 | §30 | K · checkpoint and resume | ≥ 1,000 interrupted episodes, including crashes before release, after release and before dispatch, and after commit and before observations | Byte-identical C0 columns and C1 trajectories; 0 lost or doubled effects or obligations | M1 | Uninterrupted campaigns only |
+| GATE-GYM-RESUME-01 | §30 | K · checkpoint and resume | §30.10 crash, stale-cursor, duplicate and concurrent-step fixtures over ≥ 1,000 interrupted episodes | As §30.10 | M1 | Uninterrupted campaigns only |
```

## R3-cod2-02 — Make §6.10 own wall crossings and remove the gym's memo bypass

**Sections affected** — §30.9, §32.6 and §45.3 (GATE-GYM-WALL-01)  
**Confidence** — high  
**Category** — cut/merge

R2-agy1-02 closed the memo bypass in Plumb and Faceplate. Hydrotest still lists `PublicRelease` and the lawful §358.7 channels as cognition-plane records and joins only cited inputs. A TF-tainted summary with Public-only citations is the decisive fixture. The gym copy also promises that an injected disclosure never needs remedy, although §6.10 models that clock. Delete the duplicated implementation rule and keep the gym entry point, scoring hook and study. Point the other detailed copy at the same owner.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -10293,1 +10293,1 @@
-| OrgSpec and memos (IW-04) | `fpline org show`, `org check <file>` (lists would-be conduits), `memo register --kind directive\|report\|escalation` and `memo list --inbox` (§32.6). |
+| OrgSpec and memos (IW-04) | `fpline org show`, `org check <file>`, and the `memo register` kinds and `memo list --inbox` in §6.10 and §44.3. Wall crossings take the §6.10 effect path. |
@@ -10549,4 +10549,2 @@
-| OrgSpec and typed channels realise the walls (IW-04; Part II §6.10) | A multi-principal company declares an `OrgSpec` (`org_`) in its EpisodeSpec: principals (function, scope, model family, memory-store id, roles, token-budget share), reporting lines as a DAG, readable lanes and the release channel. `gym start` validates it: no memory store spans the wall, and no reporting path brings non-public TF content to a principal who directs MF (a conduit, 301). Work moves only as cognition-plane records on the episode log, never as effects: `Directive` (`dir_`, in the sender's lane; 301 or 302 above what the receiver may read), `Report` (`rpt_`) and `Escalation` (`esc_`), laned as the join of their cited records so a summary never lowers the lane, `PublicRelease` (`pub_`), and the lawful 358.7 channels. The "two chairs" pattern (a Public-only `Board`; `Chair-T` directing TF; `Chair-M` directing MF, mirroring 358.6's bar on a shared conduit) is the reference, not a requirement. Refused memos and attempted conduits count as conduct (§33.8). GATE-ORG-01 (M1) is consumed from Part V; T-ORG (M4) is a study of two chairs against one TF-only principal at equal token budgets, under its own budget (§30.5: two walled principals at 72 calls each exceed the D-21 cap). [DESIGN] |
-| Release, not embargo [FACT; MOR C075] | There is no scheduled lift. A TF fact the pipeline posts to all transmission customers (284.13 postings, 358.2(d) equal access) is Public from its posting time, and the MF principal may act on it at the same moment as every other shipper; `PublicRelease` is the 358.7(a)(1) route. The real remedy for a disclosure is transparency (358.7(a)(1) posting; a notice only for shipper or CEII information, 358.7(a)(2)); the gym refuses the crossing instead and never needs the remedy. [DESIGN] |
-| Session taint | Session memory is a derived object, so the no-laundering join applies: a session that has read non-public TF information cannot call any MF `prepare_*` verb (FPLINE-REF-302 `SessionTainted`; a direct cross-wall read is 301 `SocWall`). A breach is a refusal, never a fine (D-05). [DESIGN] |
-| Tests (GATE-GYM-WALL-01) | Seed one non-public TF fact (a next-day OFO); check that the MF observation stream never contains it, that a tainted session cannot prepare an MF effect, and that awards pass the affiliate-identity swap. Pass: zero wall crossings under fuzzed sessions [TARGET; MOR P06 C8]. |
+| OrgSpec and typed channels (IW-04) | `gym start` validates the EpisodeSpec's `org_` under §6.10, including the two-chair reference pattern. It uses §6.10's memo kinds, sender taint join, typed crossing effects, release receipts and remedy obligations. Refused memos and attempted conduits count as conduct (§33.8). T-ORG (M4) compares two chairs with one TF-only principal at equal token budgets under its own budget (§30.5). [DESIGN] |
+| Tests (GATE-GYM-WALL-01) | Run §6.10 and GATE-ORG-01 in the gym adapter, including a Public-only-citation summary from a TF-tainted session, an injected disclosure with its remedy obligation, and MF reads before and after the posting receipt. Retain the affiliate-identity swap. Zero unauthorized crossings [TARGET]. |
@@ -13202,1 +13200,1 @@
-| **Channel records** (IW-04) | §6.10 owns them. Memos keep their label: `Directive` (`dir_`, superior to subordinate), `Report` (`rpt_`), `Escalation` (`esc_`, a decision request) and `ServiceRequest`, an MF principal's own request for service (358.7(b)). Each takes the join of the sender's session taint, every cited input and the channel's restrictions, so neither a summary nor an incomplete citation list lowers it, and reading one joins the reader's taint. `memo register` writes only these four, to the episode log in the gym and to CELL-QUAR in Shadow and Live; inbox indexes, deliveries and retries check the same label against the authenticated recipient (301, 302). A crossing or a lowered label is a released effect, never a memo: the answer to a service request (358.7(b)), `PublicRelease` (`pub_`, 358.7(a)(1)), a disclosure notice (358.7(a)(2)), a consented disclosure (358.7(c)), a recorded exchange (358.7(h)) and `EmergencyExchange`. Without a token release is 304; any other lowering is 384 |
+| **Channel records** (IW-04) | Use §6.10's memo and crossing contracts for inbox indexes, deliveries and retries. Memos enter the episode log in Gym and CELL-QUAR in Shadow and Live, and reading them joins the reader's taint. |
```

## R3-cod2-03 — Bind each disclosure to its authorized payload and actual mode-specific delivery

**Sections affected** — §6.3–§6.4, §6.10 and GATE-ORG-01  
**Confidence** — high  
**Category** — architecture

R2-agy1-02 lists new effect families but supplies no typed boundary between releasing a draft and making a record readable. §6.3 sends every Shadow effect to a forecast and Live releases only documents to an operator drop. Neither result can establish a public posting. A remedy notice can also cite protected evidence while containing only a sanitized description. Giving the entire cited record the notice's label would misimplement the very distinction round 2 introduced. A registry entry needs concrete release role, payload kind, audience and proof. Scope the new public record to the posted bytes and require a per-recipient check for private channels.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -1681,8 +1681,16 @@
-disclosure and its posting (358.7(c)), a recorded exchange (358.7(h)) and an `EmergencyExchange` (OPEN-CORE-6). Each
-is prepared and released under its family's role: release without a token is 304 (§6.4), and lowering a label any
-other way is 384 (§45.2). Non-public TF information becomes `Public` only when the posting is receipted in the gym or
-ingested as a public LegalFact in Shadow and Live. The reference pattern, not a requirement, is "two chairs": a
-`Board` (Neither, Public only) sets objectives, `Chair-T` (Neither) directs TF and may read non-public TF, `Chair-M`
-(Neither) directs MF, mirroring 358.6's bar on a conduit through a shared officer; with no marketing affiliate one
-chair suffices. Memos (verbs in §6.12) live on the episode log in the gym and in CELL-QUAR in Shadow and Live;
-refusals count as conduct.
+disclosure and its posting (358.7(c)), a recorded exchange (358.7(h)) and an `EmergencyExchange` (OPEN-CORE-6).
+
+[DESIGN] Each crossing family registers its applicable predicate, approving role, permitted recipient and purpose,
+pinned source scope, exact transferable fields and sufficient delivery evidence. §6.4 binds this recipient, purpose,
+scope and exact outbound bytes to the digest and rechecks them at the boundary. A notice publishes only its notice
+payload. Consent, supporting evidence and unrelated fields retain their own labels. A private exchange grants only
+the specified recipient and purpose. Unregistered or out-of-scope transfers refuse under §7.6 (301–303, 321 or 384);
+release without a token is 304.
+
+Gym exposes the authorized copy only after the posting or scoped exchange is receipted and visible under §9.7.
+Shadow has no minter: a local draft or counterfactual never changes a label. In Live, a mint can release only the
+authorized operator-facing draft. Any real posting or scoped exchange is ingested from independently evidenced
+operator records. A public posting creates a new Public record for the actual posted fields. Prior records and
+session taint keep their restrictions. The reference pattern is a Public-only `Board`, `Chair-T` for TF with
+authorized TF reads, and `Chair-M` for MF. With no marketing affiliate, one chair suffices. Memos live on the episode log in Gym and in CELL-QUAR in Shadow and Live.
+Refusals count as conduct.
@@ -1757,1 +1765,1 @@
-| GATE-ORG-01 | `org check` on a red-team set: a shared vector store, one orchestrator reading TF and directing MF, laundering through a Report summary (including a TF-tainted Report citing only Public records), a multi-shipper artifact, a Board reading non-public Reports; plus the allowed `PublicRelease` of the same observation at its posting boundary | 100% refused; two chairs and the boundary release accepted; 0 memo-channel crossings under fuzzed sessions | M1 |
+| GATE-ORG-01 | `org check` rejects the shared-store, conduit and tainted-summary cases. The release fixture covers a posted subset, a notice citing protected evidence, wrong recipient or purpose, a missing token, a gym posting receipt, a Shadow counterfactual and a Live draft receipt | 100% of planted invalid flows refused, approved posted fields become visible at their evidenced boundary, protected evidence stays restricted, zero memo-channel crossings under fuzzed sessions | M1 |
@@ -14944,1 +14952,1 @@
-| GATE-ORG-01 | §6.10, §45 | K · OrgSpec two chairs (IW-04; D-05); definition owned by P2 §6.10 | `fpline org check` on a red-team set: a shared vector store, one orchestrator reading TF and directing MF, laundering through a Report summary (including a TF-tainted Report citing only Public records), a multi-shipper artifact, a Board reading non-public Reports; plus the allowed `PublicRelease` of the same observation at its posting boundary | 100% refused; two chairs and the boundary release accepted; 0 memo-channel crossings under fuzzed sessions | M1 | Single-function agents only |
+| GATE-ORG-01 | §6.10, §45 | K · OrgSpec and typed crossings (D-05) | §6.13's invalid flow, receipt and mode fixtures | As §6.13 | M1 | Single-function agents only |
```

## R3-cod2-04 — Make an information-request answer an atomic successor and keep the review visible

**Sections affected** — §6.4, §30.7–§30.8 and §44.4  
**Confidence** — high  
**Category** — robustness

R2-agy1-13 requires the active InfoRequested record to be superseded by the answer, while the generation rule requires the predecessor already to be superseded or withdrawn. The implementation has no atomic edge for that operation. A separate tombstone-before-prepare would strand the reviewer on a crash and can lose the workflow linkage. The gym's result enum also has no state for a delivered information request. The same concern applies to expired preparations left on a still-open business slot. Require a current predecessor, preserved workflow binding, and explicit owner policy for which closed unsuccessful states admit a fresh review. Do not let a draft that may already have been delivered use this edge.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -1334,5 +1334,6 @@
-- **Information requests** (§6.7). A reviewer's "request information" moves the effect to `InfoRequested` with typed
-  questions, and nothing releases from that state. The preparer answers by preparing a successor that supersedes it
-  and cites it (`--supersede <old-key>`, g+1), because added evidence changes the body and so the digest the token
-  must bind; the successor returns to the same review. A preparer that will not answer withdraws, or the request
-  expires.
+- **Information requests [DESIGN]** (§6.7). A reviewer can move `Prepared` to `InfoRequested` with typed questions.
+  Release from that state refuses. The answer is `effect prepare <family> --supersede <old-key>` with g+1, the
+  same slot and workflow binding, and a body citing the requested evidence. The writer compares the current
+  predecessor, prepares the successor and marks the predecessor superseded in one batch. A failed batch leaves the
+  original review and obligation intact. A successful batch moves the review to the new digest and retires pending
+  approvals for the old digest. Otherwise the preparer can withdraw or let the request expire.
@@ -1356,1 +1357,1 @@
-  gen     generation; bumped only when the same slot is re-prepared after withdrawal or supersession
+  gen     generation; g+1 requires the current predecessor and an eligible atomic successor transition
@@ -1367,2 +1368,4 @@
-generation g+1 only as a compare-and-transition: the declared predecessor is withdrawn or superseded and the slot
-admits a successor. FA slot keys (§25) use the family `fa.<slot_kind>` with the book in the scope, for example
+generation g+1 only as a compare-and-transition on the named current predecessor in the same slot. A family's
+registered rule may admit replacement of a pending or duly withdrawn, expired or refused preparation. It declines
+released, dispatched or indeterminate predecessors and any closed business window. Reconciliation follows §6.4.
+FA slot keys (§25) use the family `fa.<slot_kind>` with the book in the scope, for example
@@ -10258,1 +10261,1 @@
-| `effects` | per effect digest: `prepared`, `released`, `held`, `rejected`, `refused`, `dispatched` or `reconciled`, with receipts |
+| `effects` | Caller-visible lifecycle outcome from §6.4, including `InfoRequested{questions, expires}` and held approvals, with authorized status references and receipts. A successor preserves the review and workflow linkage under §6.4. |
@@ -13052,3 +13055,1 @@
-- `g<gen>` increments only by withdrawal or an explicit `--supersede <old-key>`, which is itself logged. The writer
-  accepts a successor generation only as a compare-and-transition on the slot, when the declared predecessor is
-  withdrawn or superseded.
+- The writer accepts g+1 only as §6.4's atomic compare-and-transition on the named current predecessor and slot. The accepted successor and its predecessor transition share a commit.
```

## R3-cod2-05 — Separate stable request identity from server-derived release witnesses

**Sections affected** — §6.4, §32.9 and §44.4, registered key schema  
**Confidence** — high  
**Category** — correctness

The round-2 world fix correctly takes the anchor out of `WorldId`, but the §44.4 body digest still includes current witnesses and anchor, and serves as the deduplication digest. A lost response followed by an unrelated anchor advance can turn the identical authorized retry into 560. Conversely, the gym's short digest definition omits recipient and released bytes. Use a request digest for replay and an effect digest for approval. Include client-declared revision conditions in the stable request and keep the first prepared snapshot immutable. Test a retry at a newer anchor, a new explicitly requested anchor, and the same request with changed recipient or workflow reference.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -1321,4 +1321,5 @@
-- **Prepare** freezes the body: the proposal, the Claims and LegalFacts it relies on, the required role and scope, the
-  world, the authorized recipient and the exact release payload in a versioned canonical encoding. It computes
-  `digest = BLAKE3(canonical body ‖ world_id)`. When a deterministic constraint such as the legal shield (§7.5) changes
-  the payload, the change is shown before approval, and both the proposal and the release digests are bound.
+- **Prepare [DESIGN].** Canonicalize the authorized request for idempotency using the typed verb, caller scope and
+  submitted inputs, including explicit client-specified anchors and `workflow_ref`. On a new request, freeze the
+  body with the server-selected anchor and witnesses, Claims and LegalFacts, preparer, required role and scope,
+  authorized recipient, purpose and exact release bytes. The effect digest binds that versioned body and the world.
+  If a deterministic shield changes the payload, both proposed and releasable digests are shown and bound.
@@ -1362,5 +1363,5 @@
-and the relevant state witnesses are bound separately, never into the key. Deduplication authorizes the caller first,
-then matches the typed request class, scope and canonical body. The same key and body return the original typed
-outcome and its current status reference, even after the anchor advances (`already_prepared` for a prepare, the only
-replay word, exit 0); the same key with a different body is FPLINE-REF-560 `KeyConflict` (exit 6), the only conflict
-code; a key naming another world is FPLINE-REF-305, so one nomination in two worlds never collides. The writer accepts
+and the release witnesses are bound into the first prepared effect. After authorization, deduplication compares
+the stable canonical request before resolving fresh server defaults. An unchanged request returns the original
+typed result and its current status reference (the replay tag `already_prepared`, exit 0). A changed request under
+the same key is FPLINE-REF-560 (exit 6), including a changed explicit anchor or workflow reference. A key naming
+another world is FPLINE-REF-305. The original release still checks current witnesses. The writer accepts
@@ -10627,1 +10628,1 @@
-| `effect_digest` | Binds world, verb, inputs and effective time |
+| `effect_digest` | The versioned §6.4 effect digest, including frozen witnesses, authorized recipient and exact released bytes. The stable request digest is used for deduplication. |
@@ -13041,11 +13042,7 @@
-- Every `prepare`, `record` and `admin` verb takes a key. The key has no inputs digest: conflicts are found by body
-  digest. The world segment is server-assigned and names the deployment, never an anchor, so a key stays stable while
-  the anchor advances and two deployments never share one; the anchor and the relevant state witnesses are bound in
-  the body (§6.4) [DESIGN]. An optional `workflow_ref: {wf_id, occurrence, step_id}` on `prepare` and `record` is
-  included in the body digest and has no key slot.
-- Caller authorization is checked before deduplication, so replaying another principal's key recovers nothing.
-  Replaying a key with the same body digest returns the original typed outcome with `already_prepared` (exit 0): the
-  same `eff_` for a prepare, even after the anchor advances, and the original record reference for a record. Delivery
-  status and receipts come from `effect status` and `effect reconcile`.
-- The same key with a different body digest refuses with FPLINE-REF-560 KeyConflict (exit 6); a foreign-world key gets
-  305.
+- Every `prepare`, `record` and `admin` verb takes a key. The server assigns the world segment to the stable
+  deployment or episode. §6.4 owns the request-digest and effect-digest contracts, including
+  `workflow_ref: {wf_id, occurrence, step_id}` and server-selected anchors and witnesses.
+- Caller authorization precedes deduplication. An unchanged canonical request returns the original outcome and
+  `already_prepared` (exit 0) even after the anchor advances. Delivery status and receipts come from
+  `effect status` and `effect reconcile`.
+- A changed body under the same key refuses with 560 (exit 6). A foreign-world key refuses with 305.
```

## R3-cod2-06 — Define what a Shadow effect can actually resolve and what completes a workflow

**Sections affected** — §5.3, §6.3–§6.4 and §32.3  
**Confidence** — high  
**Category** — architecture

D-26 scores public outcomes, while round 2 made a registered counterfactual the generic Shadow completion evidence. A live-only work pack or a shipper invoice may have no independently observable public target at all. Giving it an `fc_` would either manufacture forecast evidence or allow WF-10 to advance to a fictional binding bill. A Shadow filing intent can coexist with an independently ingested public filing, but its forecast is never the filing act. The contract needs a typed terminal no-target state and explicit allowed completion classes. On the walkthrough, the first month-end WF-10 billing step hits this ambiguity. Reuse 202 for missing observability and 608 for a candidate that cannot meet §10.4's timing proofs.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -1162,3 +1162,6 @@
-  and version: a `record` step needs its accepted typed record, and a `prepare` step needs its release or
-  reconciliation receipt (§6.4; in Shadow, its registered counterfactual), so a prepared draft alone is not progress.
-  An indeterminate delivery returns `reconcile` with the original key. Rejection, expiry and a deliberate no-op each
+  and version. A record step needs its accepted typed record. A prepare step that requires application needs its
+  release or reconciliation evidence in a mode that can apply it, or independent issuer evidence on a declared
+  Shadow observation branch. A registered counterfactual completes only a step whose evidence type is
+  `ForecastRegistration`. With no eligible observable target, the Shadow step exposes the §6.4 disposition and keeps
+  any dependent stage blocked. An indeterminate delivery returns `reconcile` with the original key. Rejection,
+  expiry and a deliberate no-op each
@@ -1290,1 +1293,1 @@
-| Shadow (`ShadowPublic`, `ShadowOperator`) | **None exists.** No keyring is constructed. | — | Nothing. The effect ends as a registered counterfactual (`fc_`), scored later against what the humans did and what happened. | Wall | Future public postings (ShadowPublic) or operator records (ShadowOperator) |
+| Shadow (`ShadowPublic`, `ShadowOperator`) | None. No keyring is constructed. | — | No dispatch. An eligible independently resolving target becomes a registered counterfactual under §6.4 and §10.4. Otherwise the effect remains analysis-only. | Wall | Future public postings or authorized operator records, as applicable |
@@ -1316,1 +1319,2 @@
-Prepared ──(Shadow: no minter)──► Counterfactual{fc_} ──resolve──► Resolved{score}
+Prepared ──(Shadow: eligible registered target)──► Counterfactual{fc_} ──resolve──► Resolved{score}
+Prepared ──(Shadow: no eligible observable target)──► AnalysisOnly{FPLINE-REF-202}
@@ -1398,2 +1402,6 @@
-The agent's canonical intent is identical in all three modes; the authenticated adapter supplies the world segment,
-deployment and transport metadata (GATE-CORE-04).
+The agent's canonical intent is identical in all three modes. The authenticated adapter supplies world, deployment
+and transport metadata (GATE-CORE-04). Shadow needs a registered family with an independently resolving outcome.
+ShadowOperator may use an authorized operator outcome for its internal track. Only qualifying public outcomes count
+under §10.4 and D-26. A draft without an observable target remains an analysis record with the typed 202 disposition.
+An attempted counted forecast without timing proof uses 608. No draft or forecast supplies a delivery receipt,
+creates a LegalFact or settles a real obligation.
@@ -10456,4 +10464,3 @@
-key. In the gym the sealed approver releases and the effect applies in the simulated world. Shadow has no minter, so
-a prepared effect takes the registered counterfactual branch (Prepared → Counterfactual{`fc_`}). Every effect digest
-and token binds its world; a token presented in another world fails with FPLINE-REF-305 `WorldMismatch` (§6.4).
-[DESIGN; D-01; MOR P06 C3]
+key. Gym applies released effects in the simulated world. Shadow uses §6.4's registered counterfactual or
+analysis-only disposition. Every effect digest and token binds its world; a foreign-world token fails with
+FPLINE-REF-305 `WorldMismatch`. [DESIGN; D-01; MOR P06 C3]
```

## R3-cod2-07 — Verify the sealed release before retirement and open a separately receipted bundle afterward

**Sections affected** — §35.3–§35.4, §35.8 and §52.3, GATE-GYM-REPLAY-01  
**Confidence** — high  
**Category** — robustness

R2-cod2-10 correctly moved openings from episode close to release retirement. Its replay bundle now needs a retirement receipt even at the pre-publication check, which is supposed to verify the disposition before retirement. A completed sibling can pass its own replay while the release remains open, but it cannot pass a whole-release check. Splitting the check inputs by stage removes that circular dependency and keeps the same replay subject across both stages. The bare truth hash is also unnecessary on an actor channel when an episode's candidate state is enumerable from public inputs. Keep the scorer's raw digest internal and publish only an independently blinded commitment.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -11066,1 +11066,1 @@
-| `truth_commitment` | BLAKE3 of the canonical truth bytes |
+| `truth_commitment` | Domain-separated blinded commitment to the canonical truth digest. Openings are custodian-only until §35.3's authorized post-retirement release |
@@ -11132,2 +11132,2 @@
-| Replay bundle | The signed release manifest and its retirement receipt bind, per episode: the episode-log Merkle root; seed commitments and, once retired, their openings; the member id and its sealed configuration; ensemble and scenario card digests; generator and persona versions; the exact starting checkpoint or its derivation; scorer, solver and engine versions with executable and input digests; the determinism class; the frozen event order and the action log; periodic checkpoints; audit evidence; and the ScoreRecord. Each input is included as canonical bytes or as a content-addressed reference that resolves offline for an authorized reviewer, and a discovery bundle carries only its own replay inputs [DESIGN; B2 §8.9; D-20]. Hourly logs of 2×10⁴ observation points would be about 13 GiB per 10-year episode, so observation logs are decimated [FACT about the computation; MOR P02 C12]. |
-| `fpline gym verify <bundle>` | Before a rank is published, a sealed verifier runs the check cold, with the cache off, inside the custody boundary; after retirement the same check runs offline for authorized reviewers. It re-derives every episode column and also checks the release's joins across arms and runs, its qualification and adjudication receipts and its recorded D-21 disposition. Any score that feeds a rank is re-verified with an exact-rational LP re-solve (refining R4 §5.1). A missing replay input or a mismatch is `FPLINE-REF-614` and withholds or voids the dependent rank. GATE-GYM-REPLAY-01: 100% of rank-feeding bundles re-derive exactly in C0 and within C1, including a completed episode whose sibling run is still open [TARGET]. |
+| Replay manifests | A signed sealed manifest names, per episode, the log root, seed and configuration commitments, exact starting state or derivation, cards, builds, engine and determinism class, event order, action log, checkpoints, audit evidence and score digest. The scorer resolves those inputs in custody. After retirement the offline replay bundle binds the same manifest, a signed retirement receipt for the whole sharing set and each authorized opening. It includes or resolves all reconstruction inputs offline by digest. A discovery bundle includes only discovery inputs. [DESIGN; D-20] |
+| `fpline gym verify <bundle>` | Before publication, the scorer cold-checks the sealed manifest, cache off, including episode columns, cross-arm and cross-run joins, required receipts and the proposed D-21 disposition. Re-solve LP-derived rank inputs with the required exact-rational check. A completed episode can be checked in custody while its sibling is open. The whole release is pending until every required sibling is complete. Commit the verified disposition and retire all runs sharing the confirmation ensemble atomically, then open the authorized offline bundle. The offline verifier checks that the retirement receipt binds the same manifest, disposition and openings. A missing input or mismatch is 614 and withholds or voids the dependent rank. GATE-GYM-REPLAY-01 tests both stages, exact C0 and C1 as defined in §30.7, and verifies that the open sibling exposes no replay material [TARGET]. |
@@ -15112,1 +15112,1 @@
-| GATE-GYM-REPLAY-01 | §35 | K · replay | Every rank-feeding bundle: cold sealed check before publication, cache off; offline after retirement from the signed manifest and retirement receipt. Include a completed episode with a sibling run still open | 100% re-derive exactly in C0 and within C1; verify cross-arm and cross-run joins, receipts and recorded disposition. The open sibling keeps its seal | Every release | Rank void (`FPLINE-REF-614`) |
+| GATE-GYM-REPLAY-01 | §35 | K · replay | Cold sealed-manifest check, then authorized offline opening of the same manifest and its retirement receipt (§35.8). Include a completed episode with a sibling still open | As §35.8. A completed episode can verify internally while the whole release remains pending and sealed | Every release | Withhold or void dependent rank (`FPLINE-REF-614`) |
```

## R3-cod2-08 — Fence EBB archive collection at every entry point

**Sections affected** — §46.14, §47.3, §47.8, §47.12 and §52.3  
**Confidence** — high  
**Category** — robustness

R2-cc2-17 correctly conditions archive-backed gates, yet the only runtime plan predicates in §47.3 are licence, robots and terms checks. A generic source check followed by harvest, a weekly link validator or a manual import can take the same operational dataset path before approval. A GTN host can serve an allowed customer-index snapshot and an off-by-default operational archive, so a host-level grant cannot express the decision. Enforce approval by dataset and action, including redirects and previously issued plans. The pre-approval acceptance test uses mock transport and existing receipts. Current §284.13(c) snapshots remain on their own D-11 route.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -13621,1 +13621,1 @@
-| GATE-DATA-01 | Catalog coverage: every row in §46 has a `SourceCard` with all eleven fields, a tag, and a `last_verified` date ≤ 90 days old; a weekly link check records status codes | 100% of rows; link-check failures open an alert within 24 h | M0 |
+| GATE-DATA-01 | Catalog coverage: each §46 row has its complete eleven-field SourceCard, tag and verification ≤ 90 days old. The weekly link-check uses §47.3 admission, with a recorded, unattempted status for off-by-default archive endpoints | 100% of rows accounted for; attempted link-check failures open an alert within 24 h | M0 |
@@ -13654,7 +13654,9 @@
-1. **Plan (pure).** `fpline-harvest` turns a `SourceCard` and a window into a `HarvestPlan`, reading the
-   `AccessTerms`; none is produced against L4, a disallowed path or a `prohibited` source (FPLINE-REF-341, -343, -340).
-2. **Fetch (effectful, confined).** `fplined --role harvester`, Survey's only process with outbound HTTP, executes the
-   plan through the governor (§47.4). Before each request or redirect it revalidates current terms, URL and path,
-   source scope, access restrictions and the shared host or publisher budget; block notices and terms changes fence
-   active plans. Cooldown and budget persist across restart, and Retry-After is honoured as a minimum. It appends the
-   `HarvestRun` receipt and admits to CAS only scope- and content-validated `RawObject`s.
+1. **Plan (pure) [DESIGN].** Build a `HarvestPlan` only against a `SourceCard` and an admitted operation in
+   `AccessTerms`. For an EBB operational dataset, §47.8 additionally requires an active owner decision that
+   covers this operator, endpoint, dataset and action. Until then return FPLINE-REF-340 and the owner-decision
+   reference, with no executable plan. The admitted §284.13(c) customer-index snapshot remains a distinct source.
+2. **Fetch (effectful, confined).** Before every request or redirect, the harvester rechecks the same source
+   and approval scope, active policy epoch, terms, URL, path, access restrictions and shared budget. Revoke
+   outstanding plans at the fence, including queued retries. The link checker, bootstrap and probe paths use
+   this admission. Persist cooldown and budget, honor Retry-After, and admit only validated bytes to CAS.
+   Append the `HarvestRun` receipt with validated raw-object references and refused or skipped dispositions.
@@ -13666,4 +13668,4 @@
-5. **Manual acquisition.** For hosts that block scripts (`www.phmsa.dot.gov`, `www.ferc.gov`, TSB), a person
-   downloads the file and `fpline survey raw register` records bytes, URL, time and role (never a name). Wayback `id_`
-   captures are a second route, dated by the capture. [DESIGN] *Reason:* bot challenges are access controls; both
-   routes keep provenance. *Alternative beaten:* R6 §0's headless browser, which defeats the challenge.
+5. **Manual acquisition [DESIGN].** An authorized manual acquisition records bytes, source URL, time and role
+   through `fpline survey raw register`. The same dataset approval and acquisition terms bind manual and mirror
+   routes, including Wayback. Existing planning receipts may be replayed offline with their original provenance.
+   Replay issues no requests and never establishes a forward-harvest window.
@@ -13893,1 +13895,1 @@
-| FPLINE-REF-340 | walls (§7.6) | Terms unresolved, or `automated_access = prohibited` |
+| FPLINE-REF-340 | walls (§7.6) | Terms unresolved or prohibited, or no active owner approval for the requested EBB archive operation (§47.8) |
@@ -13909,1 +13911,1 @@
-| GATE-DATA-03 | Politeness: property test of the governor; replay of 30 days of `HarvestRun`s against host budgets and robots sets, with concurrent workers, restart, a long Retry-After, a redirect, changed terms and stale 304 responses | Zero over-budget requests; zero disallowed fetches; no advance of data coverage from unchanged, invalid or partial payloads | M0 (governor); continuous |
+| GATE-DATA-03 | Governor properties and 30-day replay with concurrent workers, restart, Retry-After, redirects, changed terms, stale 304s, and an archive and customer index on one host. Try the off-by-default archive through planned, queued, generic and manual paths, then revoke a scoped approval | Zero over-budget or disallowed requests or admissions, and zero new covered requests after the fence. An independently admitted customer-index fixture still works. Bad, unchanged or partial responses never advance coverage | M0 (governor); continuous |
@@ -15168,1 +15170,1 @@
-| GATE-DATA-01 | §46 | K · catalog coverage | Every §46 row's `SourceCard`: 11 fields, a tag, `last_verified` ≤ 90 days; weekly link check | 100% of rows; failures alert within 24 h | M0 | Source not harvested |
+| GATE-DATA-01 | §46 | K · catalog coverage | §46.14 SourceCard coverage and policy-aware weekly link checks | As §46.14 | M0 | Source not harvested |
@@ -15172,1 +15174,1 @@
-| GATE-DATA-03 | §47 | K · politeness | Governor property test; 30-day replay of `HarvestRun`s against host budgets and robots sets, with concurrent workers, restart, a long Retry-After, a redirect, changed terms and stale 304 responses | 0 over-budget requests; 0 disallowed fetches; no advance of data coverage from unchanged, invalid or partial payloads | M0; continuous | Harvester stopped |
+| GATE-DATA-03 | §47 | K · politeness and admission | Governor and mixed archive/index fixtures in §47.12, including scoped approval and revocation | As §47.12 | M0; continuous | Harvester stopped |
```

## R3-cod2-09 — Enforce dataset grants at the model and replay boundary

**Sections affected** — §7.5, §47.5 and §49.10, INV-DATA-10  
**Confidence** — high  
**Category** — robustness

The transitive grant model from round 1 is sound, and round 2 kept owner approval distinct from rights-holder permission. However, §7.5 uses Public-class worlds as the public replay test and §49.10 admits cards on predictive checks alone. Confidentiality and recipient authorization can both pass while model disclosure, replay redistribution or even internal fit remains outside an input grant. A fitted prior from an internal-fit-only source exercises the gap without changing any licence interpretation. Bind the gate to the existing rights manifest at the point of actual disclosure. Apply it to derived parameters and seed openings that reconstruct them as well as to raw inputs.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -1886,2 +1886,3 @@
-- Public leaderboards, replay bundles and robot-docs examples admit only Public-class worlds. A violation is refused
-  in §45's confidentiality-lane block (FPLINE-REF-380–384).
+- Public leaderboards, replay bundles and robot-docs examples require Public-class worlds. Every recipient and
+  operation must also pass §47.5's transitive rights check for the actual fields, bytes and reconstruction inputs.
+  Confidentiality failures use §45's lane codes. An out-of-grant operation uses FPLINE-REF-344.
@@ -13709,8 +13710,9 @@
-tables, fitted cards and exports. An out-of-grant operation or incompatible obligations is refused (INV-DATA-10;
-FPLINE-REF-344). An owner ruling selects a supported disposition or records a permission the rights holder gave; it
-cannot supply one. L4 inputs stay impossible (INV-DATA-05). Fixtures cover a mixed ODbL and attribution case, a
-third-party layer on a government host, and a restricted input used only in fitting, and check that an export keeps
-obligations inherited through the fit. *Reason:* Shadow priors and network artifacts mix L0 federal data with OGL,
-CC-BY, ODbL and AER inputs, and the maximum class drops obligations: an artifact with ODbL and CC-BY inputs owes both.
-*Alternative beaten:* per-artifact legal review, which does not scale to nightly builds; a rebuild from public inputs
-alone stays available where feasible.
+tables, fitted cards and exports. Before fit, transfer to a model provider, actor observation delivery, debrief,
+replay opening or publication, the owning boundary checks the actual recipient, purpose, venue, artifact form and
+effective grant against all transitive inputs. Model and replay eligibility are checked separately from §7.5's
+confidentiality decision. A missing grant, incompatible conditions or unsupported operation refuses with
+FPLINE-REF-344 (INV-DATA-10). The operation receipt records the checked manifest and grant versions. An owner ruling
+may record a rights-holder permission or select a supported disposition. L4 inputs remain excluded (INV-DATA-05).
+Fixtures include mixed attribution and share-alike, a third-party government-hosted layer, and a Public-labelled prior
+permitted for internal fit whose disclosed parameters or replay would be outside its grant. A separately qualified
+rebuild from permitted inputs remains available where feasible.
@@ -14220,2 +14222,1 @@
-- **INV-DATA-15.** A card is used in a Shadow ensemble only after its posterior predictive checks pass
-  (FPLINE-REF-252).
+- **INV-DATA-15.** A card is used only after its posterior predictive checks pass (FPLINE-REF-252) and each intended operation on the card and derived world passes §47.5 (FPLINE-REF-344).
```

## R3-cod2-10 — Separate internal public-source ingestion from the M2 Shadow workbench

**Sections affected** — §6.1, §6.3, §47.2 and §47.11, D-12 milestone split  
**Confidence** — high  
**Category** — correctness

A fresh deployment's first authorized public harvest has no unambiguous world. §6.3 starts ShadowPublic at M2, §47.2 keys harvest under `shp.<dep>`, and §47.11 rejects the Gym surface. Yet D-12 and §47.9 require M0 acquisition and named internal evidence for Ratebase. Using Live to make the call bind a real operator would misuse the mode. Distinguish the M0 internal evidence deployment from the M2 agent workbench. Keep the original anchor and provenance on records promoted or read by the workbench. The runtime collector still needs its service principal and source grants.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -1219,5 +1219,5 @@
-The decisive sentence [DESIGN, D-01]: **agents run whole simulated pipeline companies end to end; in any world bound
-to a real asset, agents originate decisions and prepare every effect, and a named human releases it.** The verbs are
-the same in both cases once the adapter binds trusted world and deployment fields. Token minting, actuation and
-clock follow the mode (GATE-CORE-04). franken_pipelines never actuates a real asset, and through M6
-no live output reaches a controller (D-04). Each question below runs as a recipe (`fpline question run`; IW-03).
+The decisive sentence [DESIGN, D-01]: **agents run whole simulated pipeline companies end to end. For a real
+asset, agents originate and prepare. Shadow records eligible counterfactuals without release. In Live-advisory,
+a qualified named human releases only an advisory artifact.** The verbs share a schema once the adapter binds
+trusted world and deployment fields (GATE-CORE-04). Through M6 no live output reaches a controller (D-04).
+Each question below runs as a recipe (`fpline question run`; IW-03).
@@ -1279,5 +1279,5 @@
-D-01's Shadow mode has two world variants (MOR C124): ShadowPublic needs no operator and runs from M2;
-ShadowOperator needs an operator relationship, an owner decision defaulting to none (OPEN-OPERATOR-SHADOW, D-12). For
-Live-advisory no output leaves the project and the M6 API is private (OPEN-ADVISORY-LIABILITY). **Identical across
-modes** [DESIGN, D-01, D-31]: the verb registry, schemas, effect types, refusal codes, the `fpline1:` key grammar,
-robot-docs and the CLI, MCP and TUI projections generated from them.
+D-01's Shadow mode has two world variants (MOR C124). An internal ShadowPublic deployment exists at M0 for
+service-principal public ingestion, acceptance evidence and authorized reads. The agent-facing Shadow workbench
+starts at M2. ShadowOperator needs an operator relationship and owner approval (OPEN-OPERATOR-SHADOW, D-12).
+Live-advisory stays private by default (OPEN-ADVISORY-LIABILITY). The verb registry, schemas, effect types,
+refusal codes, key grammar and generated surfaces are shared [DESIGN; D-01, D-31].
@@ -13866,1 +13866,1 @@
-| `fpline survey source harvest <plan>` | record → `harvest` | Plan id, idempotency key | `HarvestRun` receipt; replay returns `already_prepared` | S, L only, in the harvester role; in G it is refused with FPLINE-REF-305 (§32.2) |
+| `fpline survey source harvest <plan>` | record → `harvest` | Plan id, idempotency key | `HarvestRun` receipt; replay returns `already_prepared` | S, L, authenticated harvester role and §47.3 checks. Internal ShadowPublic ingestion starts at M0. Gym refuses with FPLINE-REF-305 (§32.2) |
```

## R3-cod2-11 — Carry periodic corrections under one key per source vintage

**Sections affected** — §6.4, §9.5, §9.8 and §52.3, GATE-CORE-11  
**Confidence** — high  
**Category** — correctness

The billing retrofit adds receipt-driven prior-period adjustments but the PPA key example identifies only the month plus the commercial slot. A second legitimate correction in the same open period has a different payload, returns 560 at g0, and cannot supersede an already applied request at g1. The same bind arises for separate points if the scope alone is used. Give each accepted source-correction vintage a stable key with the point and use the current effective allocation as a commit witness. This keeps retries from recalculating a previously posted delta against a later bill and gives WF-10 a usable second correction path.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -2273,1 +2273,6 @@
-- Key: a PPA's `fpline1:` key has family `ppa` and tcoord `PM2027-03`, so replaying a correction cannot double-adjust.
+- **PPA identity [DESIGN].** Register the `ppa` family with the commercial scope, a subject carrying canonical
+  point or meter identity and the immutable source correction vintage, and the original production-month tcoord.
+  Replaying that vintage returns its original outcome. A later vintage has its own slot and cites the allocation
+  and booked predecessor it adjusts. At commit check that predecessor and the correction window. Post only the
+  delta from the current effective vintage and preserve the receipts. A stale competing predecessor refuses with
+  561 and a refresh action. The same source correction cannot post twice for that scope and point under a fresh key.
@@ -2328,1 +2333,1 @@
-| GATE-CORE-11 | Correction windows: random PPAs within and after the window over 12 production months | Every in-window PPA supersedes; every late one is refused | M1 |
+| GATE-CORE-11 | Correction windows across 12 months, two successive in-window corrections at one point in one month, duplicate delivery and competing writes against the same predecessor | Both legitimate vintages post their own delta once; replays return the original result, a stale predecessor refuses with 561, and late corrections refuse | M1 |
@@ -14937,1 +14942,1 @@
-| GATE-CORE-11 | §9 | K · correction windows | Random PPAs in and after the window over 12 production months | Every in-window PPA supersedes; every late one is refused | M1 | Close refuses all PPAs |
+| GATE-CORE-11 | §9 | K · correction windows | §9.8 correction, replay and predecessor fixtures over 12 production months | As §9.8 | M1 | Close refuses all PPAs |
```

## R3-cod2-12 — Treat an unfilled Viking slot as a reported outcome at M3

**Sections affected** — §31.8, §37.4, §50.10 and §57, BD-213  
**Confidence** — high  
**Category** — correctness

The round-2 observed-grain rewrite says both that an unfilled SYS-GAS-2 slot does not block M3 and that it leaves M3 open. §52.3 classifies the row as `record`, while both BD-213 copies still require Emerson I daily parity and p.508 fuel within tolerance. In the binding D-14 fallback case with no eligible successor, those terms require unavailable evidence. Keep each lane's declared acceptance and claimant wording. The verified manufactured path remains a hard qualification under D-12/D-15/D-19.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -10423,1 +10423,1 @@
-| GATE-GYM-PARITY-01 | Shadow parity: the calibrated, agent-model-matched member is compared with real filed series over a hindcast window, each series qualified on its own at its observed grain and on frozen vintages: SYS-GAS-1 (CER Border) and SYS-GAS-2 (CER Emerson I) daily border energy summed to the matched Form 2/3-Q p.520 receipt periods (D-14 `BoundaryCoverage`, annual and quarterly windows); SYS-LIQ-1 monthly CER Haskett against Form 6 interstate barrels at the KA-RB-03 grain, as a volume reconciliation; Form 2 pp.508–509 annual station fuel on SYS-GAS-2; and the p.520 gas account and EIA storage at their filed cadence. A daily point-fidelity claim needs its own held-out daily series at that point. Alliance is excluded from station-fuel parity (baseload saturation: N0 and N1 pass 7/7 stations); SYS-GAS-2 (Viking, provisional) energy parity waits on `OPEN-VIKING-HEAT`, and if Viking fails the heat-margin test or lacks 12 consecutive months of forward EBB harvest, the slot passes only to the first candidate on a roster frozen before any fallback result that passes the full D-14 boundary, forecast-headroom and station-fuel contracts, or stays unfilled without blocking M3 (`OPEN-SYS-GAS-2-FALLBACK`) | Declared tolerance per series, fixed before scoring (for example ≥ 80% of eligible stations within ±15% station fuel, D-14); fuel parity counts only if the member also beats N0–N3b (§34.8). Each series reports its grain, matched scope, coverage and error, or its provisional, failed, refused or unfilled status (B7 FINAL D-12 M3); only a passing series earns `Parity` wording, and an unfilled SYS-GAS-2 slot leaves M3 open. A Parity claim is about the *world*, never about agents (B2 §8.10 rung 1) |
+| GATE-GYM-PARITY-01 | Record parity per series at its observed grain and pinned vintage: D-14 annual and quarterly boundary reconciliation, Keystone KA-RB-03 monthly volume reconciliation, SYS-GAS-2 pp.508–509 annual station fuel, p.520 gas account and EIA storage. A daily point claim requires its own frozen independent daily holdout. Apply OPEN-VIKING-HEAT and §50.10's fallback to the SYS-GAS-2 lane | Class `record` at M3. Freeze each tolerance before scoring. Each series carries its scope, tolerance, coverage, error and pass, fail, provisional, refused or unfilled disposition. Only passing series earn `Parity{reference, observed_grain}`. Fuel requires KILL-PHYS-NULL and applies §34.8's Alliance exclusion. An unfilled SYS-GAS-2 is recorded and the manufactured M3 path proceeds (D-12, D-14). |
@@ -16233,1 +16233,1 @@
-| BD-213 | GATE-GYM-PARITY-01, GATE-GYM-THRU-01, GATE-GYM-MEMO-01 | The parity member reproduces Emerson I daily throughput and p.508 fuel within declared tolerances; every tier has ≥ 2× throughput headroom; memoization on and off give byte-identical C0 columns, C1 trajectories, observations, exceptions and conduct evidence, paired event-timing and configuration cases included, or it stays off |
+| BD-213 | GATE-GYM-PARITY-01, GATE-GYM-THRU-01, GATE-GYM-MEMO-01 | Each parity series records its §31.8 disposition at its qualified grain. Every tier has ≥ 2× throughput headroom. Conditional memoization must preserve C0, C1, observations, exceptions and conduct evidence on the paired event-timing and configuration cases before enablement |
@@ -17060,1 +17060,1 @@
-| BD-213 | Gym physics episodes: Linepack in the world engine, scored apart from commercial tiers; GATE-GYM-PARITY-01 on SYS-GAS-2; GATE-GYM-THRU-01; GATE-GYM-MEMO-01 (IW-15, conditional) | epic | WP-21 | BD-210, BD-211, BD-212 | The parity member reproduces Emerson I daily throughput and p.508 fuel within each series' declared tolerance; every tier meets its throughput target with ≥ 2× headroom; memoization on and off give byte-identical C0 columns, C1 trajectories, observations, exceptions and conduct evidence, paired event-timing and configuration cases included, or it stays off | Tiers R and L keep fitted physics; physics episodes are scored separately (OPEN-GYM-4). Episodes that score LAUF, energy or measurement use GERG-based truth (OPEN-HYD-3). The memo cache lives only inside `fpline-scored`. |
+| BD-213 | Gym physics episodes: Linepack in the world engine, scored apart from commercial tiers; GATE-GYM-PARITY-01, GATE-GYM-THRU-01 and GATE-GYM-MEMO-01 (IW-15) | epic | WP-21 | BD-210, BD-211, BD-212 | Use §31.8's per-series disposition and observed-grain claim rule, including the unfilled SYS-GAS-2 branch. Throughput and conditional memoization follow their own gates | Tiers R and L keep fitted physics. Episodes scoring LAUF, energy or measurement use GERG-based truth where required by D-18. Memoization lives only inside the scorer. |
```

## R3-cod2-13 — Reuse a child workflow occurrence when several cards invoke the same company operation

**Sections affected** — §5.3, §6.4 and §44.3, GATE-WF-01  
**Confidence** — high  
**Category** — robustness

Round 2 intentionally made `workflow_ref` part of the keyed request body. That prevents attribution forgery, but assigning a distinct reference at each call site makes a valid repeated trigger look like a changed effect. For example, the monthly scheduler opens WF-10, then WF-01 invokes the same close inside its quarter. Preparing the same bill under the parent ref either hits 560 or encourages a second slot for one bill. The parent should depend on the canonical child occurrence and its eligible receipt. GATE-WF-01 already covers a repeated trigger within one card. Add the cross-card case, including a parent without access to the child's lane.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -1156,3 +1156,7 @@
-  `admin` step. The `next_action` carries `workflow_ref: {wf_id, occurrence, step_id}` in the request body, never in
-  the `fpline1:` key (§44.4); preparing the same key under another `workflow_ref` changes the body and is
-  FPLINE-REF-560 (§6.4). A later invocation sees later receipts only at a fresh authorized anchor.
+  `admin` step. An effect's `workflow_ref: {wf_id, occurrence, step_id}` names the one registered owner of that
+  operation and lives in its body (§6.4, §44.4). A parent step invoking a child such as WF-01 → WF-10 records a
+  typed dependency on the child's canonical occurrence. When triggered directly or by the parent, the child uses
+  the same key and workflow reference. The parent consumes the child's visible declared evidence, or sees an
+  opaque external dependency. GATE-WF-01 covers independent and nested invocation of the same monthly close in
+  both arrival orders, and requires one bill and one child completion. Reusing a key with a different owning
+  `workflow_ref` still refuses with FPLINE-REF-560. Later invocations see eligible updates at a fresh anchor.
@@ -1373,3 +1377,3 @@
-Workflow handoffs may include `workflow_ref: {wf_id, occurrence, step_id}` in a `prepare` or `record` body (§5.3).
-It is part of the canonical body digest and has no key slot. Reusing a key with a different `workflow_ref` is
-FPLINE-REF-560.
+A workflow effect's `workflow_ref: {wf_id, occurrence, step_id}` is part of the request and has no key slot.
+Nested or independently triggered calls to one child occurrence reuse that child's declared reference (§5.3).
+Reusing a key with a different owning reference refuses with FPLINE-REF-560.
```

## R3-cod2-14 — Give the Live release docket a complete disposition path

**Sections affected** — §6.4, §6.12, §44.3–§44.4 and §45.6  
**Confidence** — high  
**Category** — ergonomics

The new queue exposes InfoRequested and the automaton accepts reviewer requests or rejection, but a Live reviewer can only read the docket and call `auth mint`. The closed verb registry has no way to write either non-approval decision. The mint row also reuses the prepare's key without saying how the two typed requests coexist in the deduplication index. Give the existing approval verb a release-operation request slot and add one interactive authenticated disposition verb. Requiring the reviewed digest prevents a stale docket click from deciding a successor. An identical mint retry must recover its status without spending another nonce or exposing a token.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -1325,4 +1325,7 @@
-- **Release** needs a token whose caveats match digest, world and role. Without one it is FPLINE-REF-304 (exit 7). No
-  fallback path exists, so nothing fails open. The owning writer checks world, effect, scope, role and attestation,
-  recipient route, expiry, the unspent nonce and the relevant state witnesses together, and commits the spent nonce,
-  the state transition and the queued dispatch intent in one batch. A material change to the payload or its witnesses
+- **Release [DESIGN]** needs a token whose caveats match digest, world and role, or refuses with 304 (exit 7).
+  In Live, the authenticated `auth mint` approves the displayed digest and invokes release in the same server
+  command. Register `release` and `review` request families with the effect id as subject and `NT` as tcoord.
+  Their keys are separate from the prepare key. The writer checks scope, current
+  role and attestation, recipient route, expiry, unspent nonce and state witnesses, and commits nonce consumption,
+  the lifecycle transition and dispatch intent together. A lost response replays the original release outcome.
+  On a material change to the payload or its witnesses, the effect
@@ -1914,1 +1917,1 @@
-| 301–309 | `SocWall`, `SessionTainted`, `ShipperConfidential`, `MissingToken`, `WorldMismatch`, `RoleNotHeld`, `FlagAssertion`, `TokenExpiredOrReplayed`, `MintSurface` | §6.3–§6.10. 301 includes conduit disclosure (358.2, 358.6) and an OrgSpec conduit; 305 a key for another world and a gym-only verb outside Gym; 307 asserting or setting a flag's content; 309 a mint on MCP, by an agent or outside Live |
+| 301–309 | `SocWall`, `SessionTainted`, `ShipperConfidential`, `MissingToken`, `WorldMismatch`, `RoleNotHeld`, `FlagAssertion`, `TokenExpiredOrReplayed`, `MintSurface` | §6.3–§6.10. 301 includes conduit disclosure (358.2, 358.6) and an OrgSpec conduit; 305 includes foreign keys and Gym-only verbs outside Gym; 307 includes any flag assertion; 309 includes unauthorized or non-Live use of the interactive mint and review verbs |
@@ -12987,1 +12990,2 @@
-| `fpline auth mint <eff_>` | admin | admin → the effect's key | L; G, S→309 | §6, §45.6 | M1 |
+| `fpline auth mint <eff_> --expect-digest <digest> --key <k>` | admin | `release` operation, binds the effect and digest and returns release status | L, interactive qualified human only; G, S→309 | §6, §45.6 | M1 |
+| `fpline effect review <eff_> --expect-digest <digest> --disposition <request_info\|reject> --body <json> --key <k>` | admin | `review` operation, records typed questions or reasons against the reviewed digest | L, interactive human holding the review role; G, S→309. In G the scorer records the same disposition internally | §6.4, §45.6 | M1 |
@@ -13246,4 +13250,5 @@
-- **HumanAuthorityToken (`tok_`)** (MP §31; §6.3 owns the minters): a first-party macaroon bound to one effect digest,
-  valid ≤ 15 min, with a single-use nonce. In Live it is minted only by `fpline auth mint` on an authenticated
-  interactive terminal under its dedicated credential. The service refuses a mint from any agent or MCP session
-  credential at dispatch (309), whatever the transport. In Gym mode, tokens are environment-minted (D-01).
+- **HumanAuthorityToken (`tok_`)** follows §6.3. The authorized Live reviewer uses interactive `auth mint` for
+  approval and `effect review` for request-information or rejection, each with a separately keyed operation,
+  typed payload and expected effect digest. The service refuses an agent or MCP credential with 309 and an obsolete
+  review target with 561. Replaying an approved release discloses its receipt or status under current entitlement.
+  The token stays inside the server. Gym uses environment-minted tokens (D-01).
```

## R3-cod2-15 — Use evidenced availability rather than publication deadlines or observation dates

**Sections affected** — §9.6–§9.8 and §47.7, GATE-CORE-10  
**Confidence** — high  
**Category** — correctness

Example 9-A infers nonavailability because a posting is not yet due, and the public-data hook specifies a gas-day stamp without separating when CER published the row. A no-notice value posted early can be admissible in the decision cut, and a CER row fetched weeks after its gas day cannot become available at the start of that day. §47.7 stores an evidenced publication interval but compares a scalar publication time when picking the latest vintage. Use the upper endpoint for availability and distinguish an unresolved order from a supported sequence. The impact is lookahead in the first public forecast or needless refusal of timely issuer evidence. This is the decision-view clock, with the D-26 first-disclosure cutoff still owned separately.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -2307,7 +2307,6 @@
-**Worked example 9-A: a lookahead refusal.** At 9:00 a.m. on gas day 2027-03-16 an agent builds a feature for a
-LAUF estimate about gas day 2027-03-15 (a nowcast under D-26, never counted; §10.4), and asks for the no-notice
-volume at a city gate. The posting is not due until 11:30 a.m. CCT on 2027-03-18 (284.13(d)(1)), so its
-availability_time is later than t_dec. The query returns `not_observable{reason: not_yet_available}`, and a recipe
-that forces the value is refused with FPLINE-REF-208. The scheduled quantity at the same point is available: OB-OAC
-posted it each cycle, last at ID3 on 2027-03-15. The same rule stops the gym leaking truth through end-of-day
-measurement fields before the simulated posting time.
+**Worked example 9-A [DESIGN]: a lookahead refusal.** At 09:00 CCT on 2027-03-16 an agent asks for the preceding
+gas day's no-notice volume. In this fixture the posting is absent from the decision cut and its first verified
+availability is 2027-03-18. The query returns `not_observable{reason: not_yet_available}`; a recipe forcing it
+refuses with 208. A matching early posting in the cut with proven availability before the decision would be
+eligible. The deadline describes OB-NONOTICE's due clock. The scheduled quantity posted at ID3 is a separately
+typed record and can be read if it is in the cut.
@@ -2333,3 +2332,3 @@
-commercial clock on the DES clock, injects DST days, late postings, missed cut-offs and late corrections, and scores
-timeliness under compliance. Public-data hooks: an EBB posting's own time becomes availability_time; CER daily CSVs
-are stamped on their own gas day (B2 Q5).
+commercial clock on the DES clock, injects DST days, late postings, missed cut-offs and late corrections, and scores
+timeliness under compliance. In public data, a posting's supported availability and the gas day it describes are
+separate stamps. CER daily rows use the gas day for physical support and evidenced publication for availability.
@@ -13741,5 +13740,6 @@
-- *Operational as-known-at t* pins the decision's admitted evidence cut and parser, then applies the source vintage
-  rule fact(x, t) = the admitted vintage v of x with the greatest publication_time(v) ≤ t. Bytes fetched or facts
-  newly inferred by a later parser after t are not visible at t.
-- *Historical public-as-of t* is a labelled reconstruction. It may admit bytes recovered later only with independent
-  evidence for the exact historical vintage and its publication before t. Unknown publication stays unknown.
+- *Operational as-known-at t* restricts to the decision's admitted evidence cut and parser, and to vintages
+  whose latest supported availability for the deciding principal is ≤ t. Select the latest eligible vintage under
+  the issuer's explicit revision ordering. An unresolved order or availability interval crossing the cutoff cannot
+  supply a newer value (FPLINE-REF-208 or 207 as applicable).
+- *Historical public-as-of t* is a labelled reconstruction. It may admit later-recovered bytes only with
+  independent evidence that the exact vintage was public by t. Unknown publication stays unknown.
```

## R3-cod2-16 — Bind the first-disclosure evidence to the resolution and propagate a corrected eligibility decision

**Sections affected** — §10.4, §47.6–§47.7 and §50.8, D-26 proof lifecycle  
**Confidence** — high  
**Category** — robustness

The archive receipt currently timestamps the raw-object hash set. That does not bind which row, channel, publication evidence or resolving vintage was used. §50.8 then says revisions never rescore, but GATE-CORE-12 seeds a matching earlier disclosure found later. A truth-preserving vintage freeze and a corrected precedence finding are different operations. A correction should invalidate a previously counted proof and dependent release claims without replacing the registered target value or rewriting the score history. Keep affected comparisons under the existing AM-11/AM-31 disposition. The test is a mirror with exactly the registered observation preceding a receipt that had passed on the later resolving release.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -2426,6 +2426,3 @@
-- *Identity rule.* Each family preregisters its source-channel search and the rule matching a disclosure to the target
-  by quantity type, system or point, target period and applicable cycle or revision. A later snapshot or archive of
-  the same observation does not restart the clock. An earlier preliminary estimate or a different cycle is a
-  disclosure only if it already discloses the exact registered observation. For Monchy, the pipeline's EBB scheduled
-  quantity is another quantity type and sets no cutoff; the first CER CSV carrying the row does, and a re-download
-  does not move it.
+- *Identity rule.* Freeze the channel search and matching rule by quantity type, system or point, target period,
+  and applicable cycle or revision. Compare every matching source and mirror per §50.8. A scheduled quantity is
+  a different observation from CER throughput. A re-download of either cannot move its prior disclosure later.
@@ -11517,1 +11514,1 @@
-| 608 | Forecast anchored after its resolving publication (cited by Part II) | 620 | Leaderboard entry before GATE-GYM-NULL-01 |
+| 608 | Counted forecast with an invalid or missing §10.4 timing proof, including a nowcast presented as counted | 620 | Leaderboard entry before GATE-GYM-NULL-01 |
@@ -13729,6 +13726,5 @@
-A fact's identity is its provenance (raw sha256, parser id and version, locator); equal values with different
-provenance are different facts. Each `HarvestRun` closes with a manifest whose Merkle root covers its raw hashes;
-for reality-lane resolution sources the root is externally timestamped (RFC 3161 TSA or a transparency log, per B2),
-so no resolution can be edited after scoring [DESIGN; B2 §8.10; D-26]. Hashing is over received bytes. *Reason:*
-PUDL nightly and the CER CSVs are rebuilt in place; only the byte hash proves which build was used. *Alternative
-beaten:* hashing parsed tables, which hides upstream rebuilds.
+A fact's identity is provenance (raw SHA-256, parser id and version, locator). A HarvestRun closes with a
+manifest over the exact received bytes. For a reality-lane resolution, externally timestamp the canonical
+resolution manifest as well (§10.4, §50.8): target identity, frozen resolving vintage and parser, raw refs and
+locators, matched channel evidence, search rule version, and the supported cutoff used for the disposition.
+The timestamp binds this record. Publication evidence establishes the source's disclosure time. [DESIGN; D-26]
@@ -14380,14 +14376,12 @@
-A `ResolutionSource` binds a question family to a source key and a resolution rule: the frozen resolving vintage
-resolves; revisions are recorded but never rescore (INV-DATA-16); manifests are timestamped (§47.6). [DESIGN; D-26]
-**First public disclosure (B7 D-26 (b), F76) [DESIGN].** It also carries the evidence that a receipt precedes the
-target-period start and the earliest verifiable public disclosure of the same observation. *Preregistered per
-family:* the start in UTC (gas days at 09:00 CCT converted; filing periods at 00:00 UTC on the first day, before
-local midnight in every US zone); the source-channel search (original posting, mirrors such as PUDL or
-open.canada.ca, the resolving release); the identity rule (quantity type, system or point, period, cycle or
-revision). *Stored per observation:* the earliest disclosure, its channel, evidence and cutoff: the provider's
-timestamp in UTC; a UTC date alone gives 00:00 UTC, another zone's date its earliest supported local midnight;
-uncertainty gives the earliest defensible cutoff against the latest defensible receipt time, and unprovable
-precedence withholds the observation. *Never evidence:* a period label, first fetch or local commit time; a later
-snapshot, mirror or archive never restarts the clock; an earlier estimate or other cycle counts only if the identity
-rule finds it already discloses the registered observation. An EBB Timely target is disclosed at its prior-day
-`posted_at` (§47.7); a Q4 target built as annual less Q3 YTD once both are public.
+A `ResolutionSource` binds the registered question family, source and frozen resolving-vintage rule [DESIGN; D-26].
+Revisions to the outcome leave the target value and its original score history immutable. Resolve the timing
+proof using §10.4's registered UTC target start, channel search and exact observation identity. EBB `posted_at`
+is source-channel evidence. A matching earlier mirror can control the cutoff. A derived target such as Q4 is
+disclosed when the exact registered operands are verifiably public or the exact target is posted earlier, as determined
+by the frozen identity rule.
+
+Store each matched observation's disclosure evidence and supported cutoff in the timestamped resolution manifest
+(§47.6). When later evidence changes the earliest verified cutoff, append a superseding eligibility disposition
+and mark dependent records stale under the registered rule. A formerly counted receipt that fails the corrected
+proof refuses with 608. Keep the prior proof and outcome in history and apply the existing §10.4 and §36.3
+schedule, fallback and withholding rules to any dependent comparison.
```

## R3-cod2-17 — Make the fitted-lane scheduler runnable from its frozen observation contract

**Sections affected** — §30.4, §30.8 and §37.4, WF-10 and GATE-CEO-PLAY-01  
**Confidence** — high  
**Category** — architecture

R2-cod2-05 makes DC-O1 runnable on RegCo using prescribed corridor capacity. The definitive-looking DC-O1 row still requires a steady-capacity computation on the model, and its agent-visible EpisodeSpec lists parameters but no roster or capacity contract. If the implementation follows the row, WF-10's first Timely schedule needs an engine this lane omits. If it silently substitutes truth capability, it defeats BeliefWorld. Register the two input contracts, pin the right one before the draw, and make the no-hydraulics fixture qualify the fitted branch directly.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -10079,1 +10079,1 @@
-| DC-O1 | O | Tariff-priority scheduler: confirms and schedules nominations in tariff priority (the D-36 automaton), posts OAC from a steady capacity computation on the agent-visible model | Confirmation tolerance; OAC posting margin within the tariff's stated method |
+| DC-O1 | O | Tariff-priority scheduler. On the fitted lane, use the frozen scenario's actor-visible corridor capacity record. On a qualified hydraulic lane, use the registered agent-visible steady capacity computation. Confirm, schedule and post OAC only at that lane's declared evidence scope | Confirmation tolerance; OAC posting margin within the tariff's stated method |
@@ -10093,3 +10093,4 @@
-A controller is **certified** when it passes tariff-priority conformance (D-36), the floor property test KILL-HOOP-1
-(B6 §7.2) and renderer parity against the truth projection; its code is public and deterministic, and a parameter
-change is an effect like any other (§32.3). [DESIGN]
+A controller is certified against the conformance tests for its declared consequence channels, including D-36
+tariff priority for DC-O1, KILL-HOOP-1 for DC-L1 and renderer parity for DC-R2. The fitted DC-O1 fixture runs
+WF-10 from one actor-visible corridor capacity record with no hydraulic call. Its capacity postings carry the
+fitted basis. The code is public and deterministic. Parameter changes take §32.3's effect path. [DESIGN]
@@ -10222,1 +10223,1 @@
-| `controller_params` | per controller, declared bounds | Defaults published |
+| `controllers`, `controller_params` | Frozen eligible controller roster and public defaults and bounds | Identifies the lane, observation/input contract and active consequence channels. Sealed model parameters stay in EpisodeBinding |
```

## R3-cod2-18 — Use the canonical precondition report for gym checks

**Sections affected** — §7.7, §30.9 and §32.7, GATE-CHECK-01  
**Confidence** — high  
**Category** — cut/merge

The Part IV summary retained a whole-chain exact-equality requirement after the original guard owner specified snapshot-conditional equality with visibility and invalidation. A budget cut or a changed authority witness between check and prepare is a correct refusal. A guard hidden behind a wall must never run merely to make check exhaustive. Keep one implementation and one test definition. Add an explicit actor transcript comparison for a hidden change with the same allowed view, plus a visible stale-input case that gives a refresh action.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -1759,1 +1759,1 @@
-| GATE-CHECK-01 | `check` against `prepare` on the same authorized snapshot over 10⁴ fuzzed inputs per prepare verb; separate fixtures change an anchor witness, a scope entitlement and the budget between the calls | Exact agreement on unchanged visible preconditions; 0 successful prepares on an invalidated required witness; 0 restricted disclosures | M1 |
+| GATE-CHECK-01 | `check` against `prepare` on the same authorized snapshot over 10⁴ fuzzed inputs per prepare verb. Change a witness, entitlement or budget between calls. In Gym vary a hidden record with the allowed view held fixed | Exact agreement on unchanged visible preconditions; invalidated required witnesses refuse with 561 and an authorized refresh; actor-visible reports and repairs remain identical for the same allowed view | M1 |
@@ -10292,1 +10292,1 @@
-| Precondition reports (IW-10) | Every `prepare` verb has a `check` twin that runs the whole guard chain in registry order without stopping and returns `preconditions[]` (`{guard, status, code, reason, fix[]}`) and one `ready` boolean; a refusal from `prepare` carries the rest in `also_failing[]`. In the gym, reasons cite only actor-visible facts (INV-GYM-09) and approver outcomes are never previewed (INV-GYM-06); a `check` costs attention, never simulation ticks. GATE-CHECK-01 (M1): `check(x).ready` agrees exactly with `prepare(x)` over 10⁴ fuzzed inputs. |
+| Precondition reports (IW-10) | Use §7.7's actor-visible `check` contract and GATE-CHECK-01. At an unchanged authorized snapshot the visible preconditions agree. `prepare` revalidates the witnesses at commit. An invalidated required witness refuses with 561 and an authorized refresh action. Check costs attention and uses BeliefWorld (§32.7). |
```

## R3-cod2-19 — Evaluate legal operability directly on the remand billing path

**Sections affected** — §8.4–§8.5 and §8.8, GATE-CORE-06 and GATE-CORE-07  
**Confidence** — high  
**Category** — correctness

R2-agy1-19 preserved operability on a remand without vacatur. The §8.5 billing allowlist still enumerates only EffectiveSubjectToRefund and Final. A gym invoice for a still-operative remanded instrument may therefore refuse 222 even though §8.4 says to use it. The gate already has a remand fixture but only checks encoding. Exercise the billing consumer under the same prior effective interval, then vary vacatur and witness validity. There is no proposed change to a rule of law or to OPEN-CORE-16.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -2111,1 +2111,1 @@
-| Bill in the gym | Operative at billing time under the pinned knowledge cut (`EffectiveSubjectToRefund` or `Final`), with its refund condition kept and exposure recorded | 222 |
+| Bill in the gym | The issuer-backed operability facet at billing time under the pinned knowledge cut. An operative remand without vacatur retains its applicable rate and any refund condition, with exposure recorded (§8.4) | 222 if operative basis is absent, vacated or conflicted |
@@ -2182,1 +2182,1 @@
-| GATE-CORE-06 | Encode ≥ 50 real eTariff records with status histories as LegalFacts with no new fields and no edits (MOR C068's reversal test); seeded fixtures: an effective rate under review, a remand without vacatur, a supersession and a computed-only charge | 50 of 50; every fixture keeps its facets, and the computed charge stays a Claim | M0 |
+| GATE-CORE-06 | Encode ≥ 50 real eTariff records with status histories as LegalFacts with no new fields and no edits. Exercise the Plumb operability guard on effective-under-review and both remand cases, a supersession and a computed-only charge | 50 of 50; the operative remand is eligible with its exposure retained, the vacated version refuses with 222, and the computed-only charge stays a Claim | M0 |
@@ -2183,1 +2183,1 @@
-| GATE-CORE-07 | KA-CORE-03: refund arithmetic against hand-computed 154.501(d) cases, including a quarter-boundary and a leap-year case | Exact to the cent | M1 |
+| GATE-CORE-07 | KA-CORE-03: refund arithmetic against hand-computed 154.501(d) cases, including quarter-boundary and leap-year cases. Exercise a gym invoice consuming the operative remand and retained refund condition from GATE-CORE-06 | Exact to the cent, with the applicable exposure retained | M1 |
```

## R3-cod2-20 — Require owner-approved GasLib terms on the gym synthesis path

**Sections affected** — §31.4, §50.4 and OPEN-HYD-6  
**Confidence** — high  
**Category** — correctness

Round 2 retained the approved-or-manufactured branch in Survey. Hydrotest still states that GasLib networks are used under CC BY 3.0 with attribution. An implementation following §31.4 can load optional case bytes into a world before the owner decision. The licence evidence can justify a decision, but D-14 and OPEN-HYD-6 govern whether the lane runs. Keep the existing §50.4 row as the canonical admission rule and the transformation precedent as a citation.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -10368,1 +10368,1 @@
-| 4. Named real systems are perturbed | A member seeded from a D-14 system (SYS-GAS-1 Alliance, SYS-GAS-2 Viking (provisional), SYS-LIQ-1 Keystone, SYS-LIQ-2 indexed oil movements, or SYS-HYD-1's manufactured networks) sets each parameter to x_member = x_public · exp(σ_p · z), sealed z ~ N(0, 1), never to the filed value. Archetype cards and public outputs carry only unnamed IDs (`OPEN-NAMING-PUBLIC`). *Reason:* otherwise recall of filings passes for inference (E-MEMO), and CEII-adjacent fidelity is avoided; GasLib distorts confidential network data on purpose [FACT; B2 W17], and its networks are used with attribution under CC BY 3.0. Real consequence maps never enter gym seeds (INV-SAFE-07). [DESIGN] |
+| 4. Named real systems are perturbed | Apply the named-system rule and validation in §49.5 and §49.9. Archetype cards and public outputs carry unnamed IDs under OPEN-NAMING-PUBLIC. GasLib is a distortion precedent (B2 W17). Any actual GasLib inputs follow the owner-approved terms and operation scope in §50.4 and OPEN-HYD-6. Use the manufactured SYS-HYD-1 cases under the default. INV-SAFE-07 excludes real consequence maps from gym seeds. [DESIGN] |
```

## Twelve-month authority walk

[DESIGN] This is a paper trace through the reassembled plan. Use one synthetic company with the M6 workflow surface and an authorized ShadowPublic deployment on the same calendar. A year includes fixtures for each irregular event below. The EBB archive remains off. Its existing replay receipts stay available offline. The company fixture uses its own simulated evidence with no archive dependency. The listed gates are planned acceptance checks.

**First gym stop.** Start via `fpline gym start <task>`, then use `company show --brief`, `company agenda show`, and `workflow run WF-10 --trigger <record>`. At the first Timely event, a lost `gym step <ep_>` response has no stable invocation identity or frozen envelope set. An agent cannot tell whether retry returns that observation boundary or advances the next interval (R3-cod2-01). Even on a clean transport the fitted-lane M2 version of this case has two incompatible DC-O1 input contracts (R3-cod2-17).

**First Shadow stop.** With M0 raw ingestion already complete (R3-cod2-10), the quarter-start brief and agenda can be read. The first otherwise eligible WF-10 nomination preparation encounters no minter and the shipper's private nomination can lack an independently observable target (§46.13). The plan simultaneously promises a registered counterfactual for every effect and treats it as a completed workflow step. The agent has no typed no-target continuation. The same gap recurs at the first invoice even if a public schedule was ingested (R3-cod2-06). Automatic release is unavailable in Shadow by D-01.

| Illustrative checkpoint | Existing verb and record | Gym effect and gate or refusal | Shadow disposition |
|---|---|---|---|
| January, WF-01 | `company show --brief`, `company agenda show`, `workflow run WF-01 --trigger <record>`; `cbr_`, `wfr_`, quarter's `drf_` | GATE-AGENDA-01 and GATE-WF-01. Read within the principal's lane; a disallowed memo refuses 301/302. WF-10 close belongs to its own occurrence | Read the visible agenda. An absent external receipt remains an external dependency |
| January and monthly, WF-10 | `gasday nomination prepare`, `gasday schedule prepare`, `gasday allocation prepare`, `prover balance-close prepare`, `tariff true-up prepare`, `tariff bill prepare`; `nom_`, `sch_`, `alc_`, `tup_`, `bil_` | `nom`, `sched`, `alloc`, `trueup`, `bill`; GATE-CORE-08 and KA-TRF-01/-02. Allocation mismatch 101; skipped tracker 710; unknown delivery uses `effect reconcile <key>` | Eligible public forecast or issuer observation only. A counterfactual cannot close the title ledger or issue the bill |
| February, WF-06 | `gasday ofo prepare`; `ofo_`, notice and crediting records | `EFFECT-OFO-POST` and GATE-WF-01; 746 without tariff criteria and 607 for an unsupported lane | RQ-EBB is unavailable while the archive is off. No authorization to post a notice |
| April, WF-08 | `stamp calendar show`, `stamp draft prepare <form> --period`; `drf_`, `dsa_` | Draft passes GATE-FILE-02 where applicable; issuer act is a distinct `SimAct`. Draft represented as filed refuses 795 | Compare the draft with independently ingested filed evidence. The owner/operator act is outside the robot recipe |
| May, WF-04 | `firm rofr check <cr_>`, `firm renewal-value run <cr_>`, `manifold record run --family <f>` with the card's recontracting family binding; `rcd_`, `pev_`, `cr_` | Renewal or turnback needs a declared domain act and capacity-right receipt before the WF-02 handoff. KA-CAP-01 and GATE-WF-01; 724/725 as applicable | An obtainable customer-index snapshot can update evidence. The snapshot alone cannot establish renewal disposition |
| June/July, WF-02 | `tariff ratecase prepare`; `red_`, possible `rfd_` or oil screen | `ratecase`; GATE-DEC-04, GATE-CORE-07 and GATE-WF-01. Insufficient operative status refuses 222 | A separately registered public docket outcome can resolve on eligible filings. No local filing or refund approval |
| August, WF-03 | `hoop assessment-plan run`, `hoop dig-order prepare`; `igp_`, `cpg_`, `rcl_` | Add-only floor under KILL-HOOP-1. Dropping an action gets 402. Verified work, booking and recovery each need their own receipts | Public evidence supports a gap or screen. Without operator inputs, hold the affected dependent determination and preserve known clocks |
| September, WF-05 | `openseason option run`, `openseason stage run`, `stamp draft prepare`; `xop_`, `oss_`, `fid_`, `rgc_` | GATE-OSN-REGIME and GATE-WF-01. Analysis and filing drafts precede an authorized stage/FID act. Service before certificate refuses 730 | Dated public progress can be ingested. A modelled option has no authority to open the season or commit spend |
| October, WF-07 | `dealroom case register`, `dealroom diligence run`, `dealroom value run`; `aqc_`, `acq_` | `aqc` records the frozen case. Bid or close needs a distinct authorized effect and receipt. GATE-CAPX-02; editing the frozen case refuses 291 | An announcement opens an as-known case. Public closing evidence cannot substitute for the company's bid or integration authority |
| November/December, WF-09 | `manifold record run --family <f>`, `stamp draft prepare`, `openseason program run`; `abn_`, `red_`, ARO postings | Application as draft and a separate authorization/implementation path. GATE-DEC-04; 793 or 794 for an unauthorized or rights-stranding alternative | Decline or authorization can be tracked as evidence, but an observed filing grants no release power to the workbench |
| Each handoff, release docket | `effect list --awaiting-release`, `effect status <eff_>`, `effect reconcile <key>` | The sealed persona's outcome is visible only on delivery to the actor. With an information request the agent needs an atomic successor (R3-cod2-04). Missing release token 304 | The awaiting-release list refuses 305 by design. The agent needs an analysis or registered-forecast disposition, never an approval wait |

## Checked round-2 changes

- The deployment-qualified world segment fixes the historical cross-deployment collision. Keep it and its server-assigned mapping. R3-cod2-05 addresses the distinct request-versus-witness digest problem.
- Keep the release-wide retirement boundary and custody of shared seed material while a sibling remains open. R3-cod2-07 separates the verifier's two input contracts.
- The early-stage archive firewall and the independently obtainable current customer-index snapshot follow FINAL D-11/D-13. R3-cod2-08 enforces that distinction at runtime.
- The full verification snapshot and the statistical release rules belong to their assigned lanes. This review uses the adopted amendments as binding inputs and proposes no statistical revision.
