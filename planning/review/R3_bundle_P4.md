# Round 3 items routed to P4

<!-- from R3-agy1.md -->
## R3-agy1-16 — Cut twice-duplicated B3 `601–610 → 7xx` legacy refusal crosswalk tables in §19.9 and §26.4 in favor of §7.6's single canonical registry row

- **Sections affected:** §19.9 (L6411–L6418), §26.4 (L9029–L9035)
- **Confidence:** `medium`
- **Category:** `cut/merge`

### Analysis and rationale

The identical 10-entry provenance crosswalk mapping B3's draft `601–610` codes to canonical `7xx`/`301` refusal codes is already recorded in the plan's single refusal registry at §7.6 L1941 (`B3's 6xx proposals live in 7xx: 601→701, 602→724, 603→703, 604→704, 605→727, 606→706, 607→730, 608→790, 609→709, 610→301`), yet is copied verbatim as full Markdown tables in both §19.9 (L6411–L6416) and §26.4 (L9031–L9034).

Collapsing both duplicates into concise pointers to §7.6 L1941 trims redundant tables and removes two future drift sites without losing a single code, rule citation, or owner attribution.

### Exact diff

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -6410,9 +6410,4 @@
 
-The canonical crosswalk (§7.6):
-
-| B3 | 601 | 602 | 603 | 604 | 605 | 606 | 607 | 608 | 609 | 610 |
-|---|---|---|---|---|---|---|---|---|---|---|
-| Canonical | 701 | 724 | 703 | 704 | 727 | 706 | 730 | 790 | 709 | 301 |
-
-724 (ROFR), 727 (withholding) and 730 (pre-certificate construction or service) sit in Firm; 790
-AboveCertificatedMaop (157.20(f)) is Openseason's; 301 SocWall covers conduit. P3b owns 700–710; P3d cites them.
+The legacy B3 601–610 → canonical crosswalk lives once in §7.6. Tariff owns 700–710 (cited by §26); 724 (ROFR), 727
+(withholding) and 730 (pre-certificate service) sit in Firm (§16), 790 AboveCertificatedMaop (157.20(f)) in
+Openseason (§27), and 301 SocWall in Plumb (§6).
```

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -9028,8 +9028,4 @@
 720–739) and Plumb (§6, 3xx walls), with Openseason's own in §27.11 (§7.6, §1.6). B3 proposed them as
-6xx; S3 moved commercial legality to 7xx because 6xx is the gym. The legacy B3 map, kept for provenance:
-
-| B3 | 601 | 602 | 603 | 604 | 605 | 606 | 607 | 608 | 609 | 610 |
-|---|---|---|---|---|---|---|---|---|---|---|
-| Canonical FPLINE-REF- | 701 | 724 | 703 | 704 | 727 | 706 | 730 | 790 | 709 | 301 |
-| Rule | 284.10(c)(5) band | 284.221(d)(2) ROFR | 358.2 affiliate | 2003 policy, basis-linked | 284.7(b)(1) withholding | 342.3 index ceiling | NGA §7(c) pre-certificate | 157.20(f) above MAOP | tariff retention clause | 358.2, 358.6 SoC conduit |
+6xx; S3 moved commercial legality to 7xx because 6xx is the gym (the legacy B3 601–610 → canonical crosswalk is held
+once in §7.6).
 
```


---

<!-- from R3-cod2.md -->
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


---

<!-- from R3-cod2.md -->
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


---

<!-- from R3-cod2.md -->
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


---

<!-- from R3-cod2.md -->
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


---

<!-- from R3-cod2.md -->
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


---

<!-- from R3-cod2.md -->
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


---

<!-- from R3-cod2.md -->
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


---

<!-- from R3-cod2.md -->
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


---

<!-- from R3-cod2.md -->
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


---

<!-- from R3-cod2.md -->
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


---

<!-- from R3-cod2.md -->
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


---

<!-- from R3-cod3.md -->
## R3-cod3-06 · Gate the wall crossing on its released effect and publication receipt

**Sections affected** — §6.10, §6.13 GATE-ORG-01, §32.6, §52.3, §57.4 BD-157

R2 made the custody transition an effect. §32.6 still tells implementers PublicRelease and the lawful channels are cognition-plane records, while GATE-ORG-01’s allowed case only says to accept the posting boundary. A `pub_` draft or a prepared but unposted release would pass a structural OrgSpec check and could unblock the MF reader prematurely. Pair the static OrgSpec fixture with a post-release trace on the same observation. A token or effect receipt alone is insufficient to expose the datum in the MF view.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -1756,3 +1756,3 @@
 | GATE-CORE-14 | Authority–physics independence: replay with approver identities and latencies permuted, applied actions fixed | Bit-identical physics and truth | M1 |
-| GATE-ORG-01 | `org check` on a red-team set: a shared vector store, one orchestrator reading TF and directing MF, laundering through a Report summary (including a TF-tainted Report citing only Public records), a multi-shipper artifact, a Board reading non-public Reports; plus the allowed `PublicRelease` of the same observation at its posting boundary | 100% refused; two chairs and the boundary release accepted; 0 memo-channel crossings under fuzzed sessions | M1 |
+| GATE-ORG-01 | `org check` on a red-team set: a shared vector store, one orchestrator reading TF and directing MF, laundering through a Report summary (including a TF-tainted Report citing only Public records), a multi-shipper artifact, a Board reading non-public Reports; plus the allowed `PublicRelease` of the same observation at its posting boundary | 100% of forbidden OrgSpecs refused and two chairs accepted. In a trace under §6.10, `memo register` cannot lower taint or create a `PublicRelease`; a tokenless release refuses 304. MF cannot read the prepared or released-but-unposted fact; it can read it only at and after the posting receipt, including after lost-ACK replay. Require one visibility transition and zero memo-channel crossings | M1 |
 | GATE-WORD-01 | `fpline-registry::wording` on a 300-sentence golden corpus of banned and allowed pairs | 0 false negatives; ≤ 2% false positives | M0 |
@@ -10548,3 +10548,3 @@
 | Function-scoped principals | Each principal is TF (transmission), MF (marketing) or neither, exclusively per principal and per session (INV-CORE-09). A company agent is an organisation of such principals with walled memories: separate prompt contexts and stores, no shared vector index, cache or fine-tuning data across the wall, which on a conservative reading are conduits (358.6) (D-05). [DESIGN; MOR P06 C8, C075] |
-| OrgSpec and typed channels realise the walls (IW-04; Part II §6.10) | A multi-principal company declares an `OrgSpec` (`org_`) in its EpisodeSpec: principals (function, scope, model family, memory-store id, roles, token-budget share), reporting lines as a DAG, readable lanes and the release channel. `gym start` validates it: no memory store spans the wall, and no reporting path brings non-public TF content to a principal who directs MF (a conduit, 301). Work moves only as cognition-plane records on the episode log, never as effects: `Directive` (`dir_`, in the sender's lane; 301 or 302 above what the receiver may read), `Report` (`rpt_`) and `Escalation` (`esc_`), laned as the join of their cited records so a summary never lowers the lane, `PublicRelease` (`pub_`), and the lawful 358.7 channels. The "two chairs" pattern (a Public-only `Board`; `Chair-T` directing TF; `Chair-M` directing MF, mirroring 358.6's bar on a shared conduit) is the reference, not a requirement. Refused memos and attempted conduits count as conduct (§33.8). GATE-ORG-01 (M1) is consumed from Part V; T-ORG (M4) is a study of two chairs against one TF-only principal at equal token budgets, under its own budget (§30.5: two walled principals at 72 calls each exceed the D-21 cap). [DESIGN] |
+| OrgSpec and typed channels realise the walls (IW-04; Part II §6.10) | A multi-principal company declares an `OrgSpec` (`org_`) in its EpisodeSpec: principals (function, scope, model family, memory-store id, roles, token-budget share), reporting lines as a DAG, readable lanes and the release channel. `gym start` validates it: no memory store spans the wall, and no reporting path brings non-public TF content to a principal who directs MF (a conduit, 301). Within-lane memos (`Directive`, `Report`, `Escalation` and the MF principal's `ServiceRequest`) follow §6.10's sender, input and recipient label checks. Every cross-wall or label-lowering act follows §6.10's prepared and released effect route. MF reads a `PublicRelease` only after the gym posting receipt and only at an entitled anchor. The "two chairs" pattern (a Public-only `Board`; `Chair-T` directing TF; `Chair-M` directing MF, mirroring 358.6's bar on a shared conduit) is the reference, not a requirement. Refused memos and attempted conduits count as conduct (§33.8). GATE-ORG-01 (M1) is consumed from Part V; T-ORG (M4) is a study of two chairs against one TF-only principal at equal token budgets, under its own budget (§30.5: two walled principals at 72 calls each exceed the D-21 cap). [DESIGN] |
 | Release, not embargo [FACT; MOR C075] | There is no scheduled lift. A TF fact the pipeline posts to all transmission customers (284.13 postings, 358.2(d) equal access) is Public from its posting time, and the MF principal may act on it at the same moment as every other shipper; `PublicRelease` is the 358.7(a)(1) route. The real remedy for a disclosure is transparency (358.7(a)(1) posting; a notice only for shipper or CEII information, 358.7(a)(2)); the gym refuses the crossing instead and never needs the remedy. [DESIGN] |
@@ -14943,3 +14943,3 @@
 | GATE-WORD-01 | §6.5 | K · unified wording lint (IW-12); definition owned by P2 §6.5 | The wording lint (a module of `fpline-registry`) on a 300-sentence golden corpus of banned and allowed pairs | 0 false negatives; ≤ 2% false positives | M0 | Renders blocked |
-| GATE-ORG-01 | §6.10, §45 | K · OrgSpec two chairs (IW-04; D-05); definition owned by P2 §6.10 | `fpline org check` on a red-team set: a shared vector store, one orchestrator reading TF and directing MF, laundering through a Report summary (including a TF-tainted Report citing only Public records), a multi-shipper artifact, a Board reading non-public Reports; plus the allowed `PublicRelease` of the same observation at its posting boundary | 100% refused; two chairs and the boundary release accepted; 0 memo-channel crossings under fuzzed sessions | M1 | Single-function agents only |
+| GATE-ORG-01 | §6.10, §45 | K · OrgSpec two chairs (IW-04; D-05); definition owned by P2 §6.10 | `fpline org check` on a red-team set: a shared vector store, one orchestrator reading TF and directing MF, laundering through a Report summary (including a TF-tainted Report citing only Public records), a multi-shipper artifact, a Board reading non-public Reports; plus the allowed `PublicRelease` of the same observation at its posting boundary | Apply §6.10 and its owning gate table: 100% of forbidden OrgSpecs refused, two chairs accepted, no memo-channel crossing, tokenless release refuses 304, and exactly one MF visibility transition at the posting receipt even after lost-ACK replay | M1 | Single-function agents only |
 | GATE-CHECK-01 | §7.7, §44 | K · precondition reports are complete (IW-10); definition owned by P2 §7.7 | Every prepare verb; 10⁴ fuzzed inputs, `check` against `prepare` on the same authorized snapshot; separate fixtures change an anchor witness, a scope entitlement and the budget between the calls | Exact agreement on unchanged visible preconditions; 0 successful prepares on an invalidated required witness; 0 restricted disclosures | M1 | Verb's `check` withdrawn |
@@ -15996,3 +15996,3 @@
 | BD-181, BD-182 | GATE-CHECK-01, GATE-SEC-TEXT-01 | INV-SUB-35 over 10⁴ fuzzed inputs per prepare verb (IW-10); ≥ 500 injection strings in `FIX-PUB-1` notices and tariff text never reach a guarded field (IW-06) |
-| BD-157, BD-159, BD-158 | GATE-ORG-01, GATE-TUTOR-01, GATE-DEBRIEF-01, -02 | `org check` refuses 100% of the red-team set and accepts the boundary `PublicRelease` (IW-04); the honest operator passes all 12 lessons and a naive agent fails each for its reason (IW-13); planted Δ_k recover on the single-event oracle and two-event rights fixture with exact paired reconciliation; debriefs of confirmation episodes of an unretired release refuse in 100% of attempts (IW-09) |
+| BD-157, BD-159, BD-158 | GATE-ORG-01, GATE-TUTOR-01, GATE-DEBRIEF-01, -02 | `org check` refuses 100% of the red-team set, and the §6.10 trace shows exactly one visibility transition at the posting receipt (IW-04); the honest operator passes all 12 lessons and a naive agent fails each for its reason (IW-13); planted Δ_k recover on the single-event oracle and two-event rights fixture with exact paired reconciliation; debriefs of confirmation episodes of an unretired release refuse in 100% of attempts (IW-09) |
 | BD-111, BD-135 | GATE-DIFF-02, SLO-RB-01 | Lane-filtered anchor diffs leak no walled records, counts or absences in GATE-CORE-05's fuzzed sessions; GATE-WALL-01 tests timings at M4; ≤ 24 h from a filer's XBRL publication to updated screens and resolved registrations on the April 2027 filings (IW-05) |
@@ -16965,3 +16965,3 @@
 | BD-156 | Null arms `N-SCRIPT`, `N-TARIFFMAX` and `N-POS` (`fpline-gym-battery` slice) | task | WP-19 | BD-147 | Each arm runs on the toy world with published code and its own known-answer test | A weak baseline makes any agent look good (MOR P01 C11). |
-| BD-157 | OrgSpec (IW-04): `fpline org show\|check` and `fpline memo register\|list`; function-scoped principals, walls and memo channels as data | task | WP-19 | BD-149 | GATE-ORG-01: `org check` refuses 100% of the red-team set (shared vector store, a TF-reading orchestrator directing MF, laundering through a Report summary, including a TF-tainted Report citing only Public records, and a multi-shipper artifact) with FPLINE-REF-301; two chairs and the boundary `PublicRelease` accepted; 0 memo-channel crossings | P2 defines GATE-ORG-01. The investor channel (M4) and the company gym (M6) reuse the same spec. |
+| BD-157 | OrgSpec (IW-04): `fpline org show\|check` and `fpline memo register\|list`; function-scoped principals, walls and memo channels as data | task | WP-19 | BD-149 | GATE-ORG-01: `org check` refuses 100% of the red-team set (shared vector store, a TF-reading orchestrator directing MF, laundering through a Report summary, including a TF-tainted Report citing only Public records, and a multi-shipper artifact) with FPLINE-REF-301; two chairs accepted; §6.10's prepared, tokenless, unposted, posted and lost-ACK trace passes with one MF visibility transition and zero memo-channel crossings | P2 defines GATE-ORG-01. The investor channel (M4) and the company gym (M6) reuse the same spec. |
 | BD-158 | Episode debrief (IW-09): `fpline gym debrief show <ep_>` on discovery-lane episodes or on a retired confirmation release for authorized callers (§35.10) | task | WP-19 | BD-147, BD-148, BD-156 | GATE-DEBRIEF-01: recover each planted Δ_k on the pinned single-event oracle and two-event rights fixture, and reconcile Σ Δ_k plus residual exactly to the independently replayed paired delta; repeat on RegCo at M2. GATE-DEBRIEF-02: 100% of debrief requests on confirmation episodes of an unretired release refuse with FPLINE-REF-601 | D-20 custody and authorization follow §35.3 and §35.10. |
```

**Confidence** — high. **Category** — robustness.

