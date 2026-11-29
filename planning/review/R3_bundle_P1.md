# Round 3 items routed to P1

<!-- from R3-cod1.md -->
### R3-cod1-01 · Give the agenda a runnable trigger

**Sections affected** — §3 Q-AGENT-07, §44.3 agenda, GATE-AGENDA-01.

At the first quarter turn, an entitled caller can read `company agenda show` and get WF-01 plus a next verb; `workflow show WF-01` only shows the card. `workflow run` requires `--trigger <record>`, and neither the quarter-start anchor nor the appropriate occurrence is bound in the documented agenda response. Cycle and month triggers have the same problem. An integration fixture handed the trigger out of band can pass the current agenda test. Let each owning clock or source project a stable, authorized trigger reference, then test running the returned action as-is from a fresh session. The reference must survive source revision and projection rebuild.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -752,1 +752,1 @@
-| Q-AGENT-07 | What must I decide or prepare next, by when, and what is at stake? | `company agenda show {id} --horizon {h}`; then the row's `next_action` (`workflow show {WF-id}` or the step's verb) | GSL | 281 AssertedVoi; 610 TruthWorldTool (in G) | §44.3, §5.3 | M2 |
+| Q-AGENT-07 | What must I decide or prepare next, by when, and what is at stake? | `company agenda show {id} --horizon {h}` → submit its eligible typed continuation, including `workflow run <WF-id> --trigger <record>` with the returned trigger binding | GSL | 281 AssertedVoi; 610 TruthWorldTool (in G) | §44.3, §5.3 | M2 |
@@ -13028,1 +13028,1 @@
-| **Agenda** | `company agenda show`: one read, per principal, of what is due. Sources: CompanyBrief B4 and B8, `obligation list --live`, `stamp calendar show`, open `wfr_` runs and Hoop clocks. Each row gives the due date and its legal source; the deadline class (floor or statutory clock, contractual window, or discretionary); the D-41 family and WF-id; the next verb; and value at stake as an interval from that family's EV matrix, labelled "value at stake", never VOI (D-37). Order: floor and statutory clocks first, by due date, never re-ranked by value (D-03); then everything else by the interval's lower bound. Built behind the caller's walls (D-05; INV-SUB-32), and on BeliefWorld only in G | GATE-AGENDA-01 (M2) |
+| **Agenda** | `company agenda show` joins CompanyBrief B4/B8, `obligation list --live`, Stamp, workflow triggers and open runs, and Hoop clocks for the caller. Each visible row binds the subject, due date and its source, deadline class, D-41 family when applicable, and WF id, with a typed occurrence reference from the owning record or registered clock. An enabled, unopened occurrence returns `workflow run` with its `--trigger` bound. An open run returns its authorized resume or status action. For a visible blocked item, return its reason, authorized dependency and any eligible continuation. A `workflow show` link is documentation. Value is an interval labelled “value at stake” (D-37). Floor and statutory clocks sort first by due date (D-03), then the remaining rows by the value interval's lower bound, with stable occurrence tie-breaks. Use caller-visible evidence and BeliefWorld in G | GATE-AGENDA-01 (M2). Exercise the returned start and resume actions in a fresh context, including a quarter anchor, a cycle clock and an amended trigger |
```

**Confidence** — high.  
**Category** — architecture.


---

<!-- from R3-cod1.md -->
### R3-cod1-02 · Keep Shadow counterfactuals out of actuals and give them a status path

**Sections affected** — §5.3 WorkflowRun completion, §44.3 release docket, GATE-WF-01.

§6.3 ends Shadow prepare on `Counterfactual{fc_}`. R2 then lets that registration complete a workflow `prepare` step. At WF-10 the next scheduler needs actual eligible confirmations, and later allocation needs a supported measurement. A workflow can report progress while neither predecessor exists. The same problem recurs with WF-04 rights, WF-08 filing acts and WF-09 authorization. A caller checking the release docket correctly receives 305, but the workbench needs a typed path from its own visible run to the counterfactual or missing source. Bind separate observed and counterfactual outputs per branch. This implements the existing no-minter boundary.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -1161,3 +1161,8 @@
-  occurrence. A step is done only on its declared evidence, bound to the occurrence and step by `workflow_ref`, subject
-  and version: a `record` step needs its accepted typed record, and a `prepare` step needs its release or
-  reconciliation receipt (§6.4; in Shadow, its registered counterfactual), so a prepared draft alone is not progress.
+  occurrence. The declared completion evidence binds occurrence, step, subject and version. A `record` step needs its accepted
+  typed record and a `prepare` step needs the declared mode-specific outcome. In Shadow an `fc_` receipt completes
+  only a branch step declared to register a counterfactual. A successor that needs an actual confirmation, allocation,
+  right, filing act or other observed outcome waits for its independently sourced record at an eligible vintage.
+  Each card declares its supported Shadow analysis and registration steps, the source and vintage policy for observed
+  steps, and a typed blocked or withheld disposition when those inputs are unavailable (for example 202). A missing
+  trigger stays absent or explicitly unobservable under the caller's source coverage. Shadow records and waits confer
+  no release authority. The conformance fixture checks that an `fc_` never advances an observed or applied edge.
@@ -12988,1 +12993,1 @@
-| `fpline effect list --awaiting-release [--family] [--since <anc_>]` (the release docket: the caller-visible prepared and `InfoRequested` effects, grouped by family, each with its diff against the last released analogue and its `witness_stale` flag; in G built on BeliefWorld for the preparer, an in-wall superior or the `AgentOfficer` holding the role, never showing approver state (INV-GYM-06); in L each still needs its own `auth mint`; BET-13) | read | none | G, L; S→305 | §6, §45.6 | M1 (G), M2 (L) |
+| `fpline effect list --awaiting-release [--family] [--since <anc_>]` (caller-visible `Prepared` and `InfoRequested` effects, with last released analogue and `witness_stale`; in G only the permitted BeliefWorld view for preparer, in-wall superior or eligible `AgentOfficer`; in L each effect needs its own `auth mint`) | read | none | G, L; S→305, with an eligible `workflow status <wfr_>` or `effect status <eff_\|key>` continuation when that reference is already visible. The status result links an admitted `fc_` and its observable source policy. With no authorized reference, return the no-minter reason and the company agenda read when the company is bound | §6, §45.6 | M1 (G), M2 (L) |
```

**Confidence** — high.  
**Category** — correctness.


---

<!-- from R3-cod1.md -->
### R3-cod1-03 · Let overlapping cards consume one committed business event

**Sections affected** — §5.3 workflow reference rules, §44.3 registry handoff, §44.4 idempotency, GATE-WF-01.

The R2 occurrence binding catches an unrelated receipt, but a January cash-out or credit shared by WF-06 and WF-10 can have one domain key and two `workflow_ref`s. The same issue occurs when the WF-03 report feeds WF-08. After the first prepare, the second run must either remain open or cause 560. Giving it another generation risks a second business event. Keep one originating write and cite its admitted result from the downstream card, using an explicit predecessor selector. Test both orders of resume while rejecting an unrelated receipt for the same company.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -1156,3 +1156,6 @@
-  `admin` step. The `next_action` carries `workflow_ref: {wf_id, occurrence, step_id}` in the request body, never in
-  the `fpline1:` key (§44.4); preparing the same key under another `workflow_ref` changes the body and is
-  FPLINE-REF-560 (§6.4). A later invocation sees later receipts only at a fresh authorized anchor.
+  `admin` step. An originating write carries `workflow_ref: {wf_id, occurrence, step_id}` in its body and uses the
+  domain key (§44.4). Shared events designate one originating step and have declared evidence-read edges from the
+  other runs. The consumer checks the authorized receipt and originating step, world, subject, business period and
+  relevant vintage. It does not prepare again, change the origin body or claim a second effect. CI tests the WF-06
+  credit or cash-out consumed by WF-10 and the WF-03 report input consumed by WF-08 in both resume orders, with an
+  unrelated same-subject receipt denied completion.
@@ -13044,2 +13047,2 @@
-  the body (§6.4) [DESIGN]. An optional `workflow_ref: {wf_id, occurrence, step_id}` on `prepare` and `record` is
-  included in the body digest and has no key slot.
+  the body (§6.4) [DESIGN]. An optional originating `workflow_ref: {wf_id, occurrence, step_id}` on `prepare` or
+  `record` is in the body digest and has no key slot. A consuming card reads the origin's evidence under §5.3.
```

**Confidence** — high.  
**Category** — correctness.


---

<!-- from R3-cod1.md -->
### R3-cod1-04 · Schedule only enabled steps whose predecessors have closed

**Sections affected** — §5.3 WorkflowRun and §44.3 recipe execution.

R2's first unfinished step in the caller's lane can be a successor of an unfinished step in another lane. Consider a controller arriving while measurement is waiting for the source needed by WF-10. An implementation that scans only the controller's lane offers an invalid bill or close. An implementation that waits but returns a raw hidden step leaks the dependency. Also, a recipe can be re-entered at a fresh anchor after an unrelated change. It needs to recover predecessor outputs from accepted records or rerun pure steps, without changing the evidence for a released decision. Distinguish a wait, a repairable block and an evidenced terminal branch.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -1151,5 +1151,6 @@
-- `workflow` is a declared utility noun with the verbs `list`, `show`, `status` and `run` (§44.3). `workflow list
-  --open` lists the caller's open runs and `workflow status <wfr_>` shows one; both are reads. `fpline workflow run
-  <WF-id> --trigger <record>` behaves like `question run` (§3). Each invocation pins one authorized anchor, reprojects
-  the run there, and starts from the first unfinished step in the caller's lane. It runs the read and compute steps,
-  stops at the first unfinished `prepare` or `record` step and returns that step as a `next_action`, and never runs an
+- `workflow list --open` and `workflow status <wfr_>` read the caller's projected runs (§44.3). `fpline workflow
+  run <WF-id> --trigger <record>` pins a fresh authorized anchor and chooses the first enabled, unfinished step
+  in the caller's lane whose declared predecessors have eligible evidence. Earlier read and compute bindings are
+  rebuilt from the pinned cut and the accepted predecessor references. A blocked run names the visible reason
+  and an eligible continuation, or the disclosure-safe external dependency under INV-SUB-32. A `prepare` or
+  `record` step is returned as a `next_action` for its eligible principal. The recipe never runs an
@@ -13013,4 +13014,2 @@
-`workflow run` starts from the run's first unfinished step visible to the caller at that anchor (§5.3), and its
-`next_action` carries `workflow_ref: {wf_id, occurrence, step_id}` in the request body, never in the key (§44.4), so
-the projection binds the resulting record or receipt to that step even when runs overlap on one subject. A workflow's
-release points are the minter's acts, never steps it runs. CI compiles each card's argument and result bindings
+The §5.3 WorkflowRun projection determines readiness, origin evidence, dependency visibility and continuation.
+A workflow's release points follow §6.3 and remain outside recipe execution. CI compiles each card's predicates, argument and result bindings
```

**Confidence** — high.  
**Category** — robustness.


---

<!-- from R3-cod1.md -->
### R3-cod1-05 · Use applied evidence at successors and preserve failed dispatches

**Sections affected** — §5.3 step evidence and §44.4 recovery.

A spent token with a dispatch intent is available before the effect takes hold. The R2 phrase 'release or reconciliation receipt' allows a WF-04 renewal at a future effective time to supply a capacity right before it is in force. Delivery can instead reconcile to `ConfirmedNotApplied`. A corrected month can similarly proceed to the bill before the allocation has applied. Require each successor to name its accepted lifecycle state and effective record, and never infer applied state from `Released`. Recovery also needs the original key as a lookup argument, distinct from the authenticated repair invocation's own key where the registry requires one.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -1164,5 +1164,7 @@
-  An indeterminate delivery returns `reconcile` with the original key. Rejection, expiry and a deliberate no-op each
-  have an explicit disposition, and only the taken branch's closing records close the card, so a declined trigger
-  leaves the open agenda. The projection grants no authority. Each principal sees only its authorized slice
-  (INV-SUB-32): a step behind another wall shows as an opaque external dependency, with no count, content or timing.
-  In the gym the projection is built from BeliefWorld only.
+  A step whose successor needs changed state completes on the applied receipt and the effective object or vintage
+  it cites. A release intent leaves that dependency pending through dispatch and delay. Indeterminate delivery has
+  an eligible `effect reconcile <original-key>` continuation under §6.4. `ConfirmedNotApplied`, rejection, expiry
+  and deliberate no-op take only their declared repair or terminal edges. A declined trigger with its closing evidence
+  leaves the open agenda; any surviving `OB-` obligation keeps its identity, deadline and own agenda item.
+  The projection grants no authority. An external dependency behind a wall exposes no restricted count, content or
+  timing (INV-SUB-32). In G the projection uses BeliefWorld only.
@@ -13046,4 +13048,6 @@
-- Caller authorization is checked before deduplication, so replaying another principal's key recovers nothing.
-  Replaying a key with the same body digest returns the original typed outcome with `already_prepared` (exit 0): the
-  same `eff_` for a prepare, even after the anchor advances, and the original record reference for a record. Delivery
-  status and receipts come from `effect status` and `effect reconcile`.
+- Caller authorization precedes deduplication. Same key and immutable body return the original typed outcome
+  (`already_prepared`, exit 0, for a replayed prepare; the original record reference for a record).
+  An authorized caller resolving an unknown delivery uses `effect status <eff_|key>` and, if eligible,
+  `effect reconcile <original-key>` with the target identity unchanged; its own command key follows its registry
+  row. Give bound status and reconcile actions in the exit-9 envelope. A fresh observation anchor is for the read,
+  not a replacement for the request's original body, digest or key.
```

**Confidence** — high.  
**Category** — correctness.


---

<!-- from R3-cod1.md -->
### R3-cod1-07 · Make gas-day handoffs and monthly close separately executable

**Sections affected** — §5.3 WF-01/WF-06/WF-10, §17.3/§17.5, §25 close, BD-201.

The R2 WF-10 recipe goes from nomination to schedule, but §17 refuses a schedule without confirmation (743); the card names no confirmation record source, ready transition or wait for the counterparty cutoff. It also ends with a read, `books close status`, and no path through pending `books slot prepare` work. Daily cycle rows, shipper bills and a period close have different identities. A single occurrence per gas day, if allowed to run the entire chain, can attempt to bill that month on day one; a single monthly occurrence can miss a cycle deadline. Keep WF-10 as one card with declared occurrence kinds and cross-cadence evidence edges. Apply a `tup_` only when the tariff tracker is due, and reuse committed cash-out/crediting evidence from WF-06 when the two overlap.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -1144,1 +1144,1 @@
-| WF-10 | Gas day to invoice | Each gas day's cycle clock; month end; a PPA after close | `gasday nomination prepare` → `gasday schedule prepare` per cycle (§17.3.2) → flow on the episode's lane (§30.3; under Console, §23, where that lane is qualified) → `gasday allocation prepare`, with Identity I at commit (§14.6) → `prover balance-close prepare` (§14.7) → `gasday imbalance show` and cash-out (§17.3.5) → `tariff true-up prepare` (§19.4) → `tariff bill prepare` (§19.3) → `books close status` (§25). A PPA after close re-enters at allocation and supersedes the bill with a signed delta [DESIGN] | TF scheduling, measurement, TF commercial, financial controller | Binding `alc_`; `imb_`; `tup_`; `bil_`; a closed period | M2, RegCo [TARGET] |
+| WF-10 | Gas day to invoice | Cycle clock `(system, gas day, cycle)`; close `(system, period)`; in-window PPA `(point, gas day, correction id)` | Prepare nominations and wait for the confirmed-quantity record or the cycle cutoff under §17.3.2. `gasday schedule prepare` consumes the eligible confirmed quantity for that cycle (743 above or without confirmation). After lane flow and a supported measurement, `gasday allocation prepare` commits Identity I (101). The monthly occurrence reads those vintage-bound receipts, runs `prover balance-close prepare`, and consumes the committed imbalance, cash-out and due crediting records. Apply `tariff true-up prepare` where the tariff tracker clock requires it (710 for a skipped due true-up). Issue `tariff bill prepare` for each eligible service agreement, then use `books close status` and eligible `books slot prepare` until the close certificate commits. A recognized PPA supersedes the affected vintages and follows §25's open-period reversal/replacement or closed-period adjustment path | Nominating and confirming principals, TF scheduling, measurement, TF commercial, financial controller | Cycle confirmations or a sourced terminal branch, schedule and `alc_`; monthly close, money and title receipts (`imb_`, applicable `tup_`, `bil_`); an adjustment or reason for a PPA | M2, RegCo [TARGET] |
```

**Confidence** — high.  
**Category** — architecture.


---

<!-- from R3-cod1.md -->
### R3-cod1-09 · Define the committing action for dated commercial decisions

**Sections affected** — §5.3 WF-02, WF-04, WF-05, WF-07 and WF-09, §44.3 recipe compilation, Parts III §16, §19, §26–§27.

`firm rofr check` and `firm renewal-value run` can identify an eligible renewal. `manifold record run --family` builds a draft. `firm release prepare` creates replacement service on released capacity, which is a different event from renewing the root. No commit binding in WF-04 says which command gives the reconciled right to WF-02. Likewise `openseason stage run` and `dealroom value run` can recommend FID or a bid while the cards presume the approved action and then downstream state. Make owning sections supply a concrete mapping to the existing generic effect interface wherever no named prepare verb exists. Separate verified external orders or deal closes from agent-selected actions. Requiring the map and enabling branches only when its exact family and payload exist catches a real missing producer rather than adding placeholder verbs.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -1147,4 +1147,9 @@
-- A card adds no verb, effect family, authority or decision record; it orders the D-41 records and their clocks. It
-  is not a universal DecisionCard (NONGOAL-007), and it never fixes which alternative a step chooses. *Why:* the
-  first full-chain test otherwise comes at M6 (TRK-CEO-01), where a broken link costs most to find. *Alternative
-  beaten:* leaving chains implicit in the North-Star narratives, which no gate can run.
+- Cards compose existing domain actions and grant no authority [DESIGN; D-41]. Each dated action that changes
+  a right, docket, capital commitment or acquisition/abandonment state names its owning registry verb, effect
+  family and payload schema, signer, key slots, and the applied record and effective-time predicate. Where the
+  domain uses `effect prepare <family>`, the card carries the actual registered family id and typed arguments.
+  A compute-only decision draft is evidence for that request. It cannot satisfy the write or external-observation
+  step. Compile the WF-04 renewal/turnback, WF-02 filing or settlement, WF-05 sanction, WF-07 bid and WF-09 chosen
+  action through these bindings before enabling their branches. Observe certificates, approvals, close and in-service
+  through their own authenticated result sources. CI fails a due branch with a missing family, role, handler or
+  result selector. See NONGOAL-007 for the decision-record boundary.
```

**Confidence** — high.  
**Category** — architecture.


---

<!-- from R3-cod1.md -->
### R3-cod1-10 · Separate a filing draft from the filing event and its calendar

**Sections affected** — §5.3 WF-01/WF-08 and simulation rules, §28.1–§28.2, BD-197.

`stamp draft prepare` writes an internal filing record with edit checks. `stamp act register` is an admin verb for a human filer outside Gym, and in Gym the environment records the persona's `SimAct`. The R2 wording says an unspecified simulated intent can substitute while a missing renderer also blocks. It gives no way to tell which branch is due, which record the persona observes, or why a workflow is waiting after `drf_`. Split the draft and filed predicates. A quarter books close, a due filing, and disclosure of the actual filing are different timestamps. Q4 goes through the applicable annual closure, rather than a recipe that emits a new quarterly draft for literal every quarter. This preserves the document/filing distinction checked by 795.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -1135,1 +1135,1 @@
-| WF-01 | A quarter in the life | Quarter-start anchor | `company show --brief` → `company agenda show` → weekly C-tier work (posting and `stp_`, credit) → each monthly close through WF-10 → expiries and ROFR windows in the next 12 months triaged into WF-04 → the `red_` screen at quarter end → Form 3-Q draft → Report memos to the chair [DESIGN] | TF commercial, TF rates, financial controller, chair | `drf_` 3-Q and its filing act (`dsa_`; in G the approver persona files and a `SimAct` is recorded, §28.1); a closed period; memos | M2, RegCo [TARGET] |
+| WF-01 | A quarter in the life | Quarter-start anchor | `company show --brief` → `company agenda show`; run the dated C-tier work as it arrives and consume each relevant monthly WF-10 close. Trigger WF-04 from each actual window and route matured rate evidence to WF-02. At the period boundary use the Stamp calendar to select the applicable filing leg, then submit `memo register --kind report` to an eligible same-lane chair | TF commercial, TF rates, financial controller, chair | Period-close receipts and report memos; the filing leg tracks the applicable draft and later act separately at their own dates, with annual forms routed through WF-08 | M2, RegCo [TARGET] |
@@ -1142,1 +1142,1 @@
-| WF-08 | Annual filing season | The Stamp calendar (§28.2) and the 1 July index | `stamp calendar show` → the year's close → each renderer's `stamp draft prepare` → edit checks and gap lists → release → `dsa_` [DESIGN] | Financial controller, TF rates, TF integrity | One `drf_` and one `dsa_` per form | M2 for Form 2 and 6 drafts; M3 [TARGET] |
+| WF-08 | Annual filing season | Each applicable obligation in `stamp calendar show`; the July index routes to WF-02 | Consume the year's close for that form and `stamp draft prepare <form> --period <p>` with the eligible vintages, then review edit checks and gaps. Track the filing act separately at its own clock under §28.1 | Financial controller, TF rates, TF integrity; authorized filer or Gym persona owns the act | `drf_` and its edit disposition for the draft leg; the matching `dsa_` with filed vintage, or the separately recorded `SimAct` and its disclosure record for the G act leg | M2 Form 2/6 draft legs where the owning renderer ships; each remaining form and act leg at its §28 milestone [TARGET] |
@@ -1169,7 +1169,8 @@
-- Each fixture names the branches it enables at each milestone. A step whose renderer has not shipped may run as a
-  versioned simulated filing intent: it can move the docket state, its release is a separate `SimAct`, and it earns no
-  draft credit. A step whose record type, trigger or required verb or renderer does not yet exist stays blocked, and
-  the run shows the dependency and its due milestone; that branch does not count toward GATE-WF-01. A draft is never
-  its own filing evidence (§28.1). In WF-05, WF-07 and WF-09 a declined, lapsed, denied or deferred decision closes on
-  that disposition, and construction, integration, abandonment and their postings follow only from the committed
-  events. WF-08 tests each form at its own renderer milestone and routes the 1 July index to WF-02.
+- The card declares the applicable form, branch and stage from §28 and the clock, expected record and producer
+  for each filing leg. A simulated intent stands only for a declared intent leg with its own registered schema,
+  effect and separate SimAct; it earns no `drf_` credit. A missing required producer blocks the due branch; its
+  milestone is returned. A draft can complete preparation and leaves the applicable filing obligation pending.
+  In G the environment records the persona's matched filing act; in S the card can cite a separately ingested filing
+  or a counterfactual, each at its own evidence class. An agent recipe never invokes human-only `stamp act register`.
+  In WF-05, WF-07 and WF-09 a declined, lapsed, denied or deferred choice needs its declared disposition record.
+  Any surviving deadline keeps its obligation, and execution and postings follow only the authorized event.
```

**Confidence** — high.  
**Category** — correctness.


---

<!-- from R3-cod1.md -->
### R3-cod1-17 · Keep workflow execution rules and gate predicates in their owning sections

**Sections affected** — §5.3 gate summary and §44.3 Workflows row, §52.3.

The R2 copies already exhibit logical drift. §5.3 defines branch milestones, evidence and handoff semantics; §44.3 repeats the fields; §44.7 and §52.3 both try to define what passes. Numerous changes here need one synchronization path. Keep the command surface and link in §44, the rule in §5.3 and the single executable authority in §52.3. This permits the runner, robot docs and milestone import to consume one gate contract.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -1177,7 +1177,2 @@
-- GATE-WF-01 (each milestone from M2) runs every due card on its declared fixture with certified scripted controllers
-  at every step, spending no LLM tokens. Each run starts at its declared trigger and hands off each `prepare` or
-  `record` step to an eligible principal. It checks replay, the typed write barriers, receipt binding, lost-ACK
-  recovery, an unrelated receipt, a repeated trigger, a rejected effect and its retry, and the closing evidence of
-  each enabled branch. GATE-ROBOT-02 (M4) requires a fresh agent to carry WF-02 and WF-04 to closure with no write
-  outside its explicit `record` calls and released effects, and no unchanged retry of a refused effect. Both are
-  [TARGET] (§44.7, §52.3).
+- At the registered stages, run the scripted fixtures of GATE-WF-01 and the fresh-agent fixture of GATE-ROBOT-02.
+  The stage, fixtures and pass predicates come from §52.3. Results and summaries cite the matching `gtr_` [DESIGN].
@@ -13025,1 +13020,1 @@
-| **Workflows** (§5.3) | `registries/workflows.toml` holds `WorkflowCard`s: trigger kinds, ordered steps (stable step id, verb, typed slot bindings, principal role, predecessor and result references, D-41 record, clock source and completion evidence), branch predicates and branches enabled per milestone, release points, closing records for acting, declining or doing nothing and for supersession, null path, milestone and fixture. `workflow run` follows the recipe rule above; `wfr_` is a projection of the authority log, never an authority object, built behind the caller's walls: a step owned beyond them shows as an external dependency with no restricted count or timing (INV-SUB-32). CI checks every step verb against `verbs.toml` and every clock against the `OB-` kinds | GATE-WF-01 (each milestone from M2); GATE-ROBOT-02 (M4) |
+| **Workflows** (§5.3) | `registries/workflows.toml` is the executable representation of §5.3. The CLI and MCP render its visible `WorkflowRun` status and typed actions under the shared recipe rules | GATE-WF-01 and GATE-ROBOT-02 (§52.3) |
@@ -13132,2 +13127,2 @@
-| GATE-WF-01 (M2 onward) | Every due card runs from its trigger on its declared fixture, with certified scripted controllers and no LLM tokens spent. Check typed write barriers, receipt binding, lost-ACK recovery, unrelated receipts, repeated triggers, refused effects and retries, and declared closing evidence for each enabled branch. The completed trace replays byte-identically |
-| GATE-ROBOT-02 (M4) | A fresh agent with only `fpline robot-docs`, `questions.toml` and `workflows.toml` carries WF-02 and WF-04 to their closing records on the discovery lane, with 0 unauthorized authority writes and no unchanged retry of a refused effect; its authorized `record` calls and released effects each carry their own receipts |
+| GATE-WF-01 | See §52.3 for the due branch, start, receipt, refusal, handoff and replay predicates |
+| GATE-ROBOT-02 | See §52.3 for the fresh-agent discovery handoff fixture and closure predicates |
```

**Confidence** — high.  
**Category** — cut/merge.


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


---

<!-- from R3-cod3.md -->
## R3-cod3-09 · Separate workload compression evidence by the task classes actually delivered

**Sections affected** — §2 BET-13, §28.10, §52.3 GATE-WORK-01, §54.1, §55.5

R2’s improved trial denominator and paired rubric are worth keeping. The gate demands at least three classes in its evidence cell and names only two at M2. It also says BET-13 passes on the shared rule without saying whether the short M2 set or a pooled score can carry the full claim. For example, two abundant fast re-render classes can bury a later packet class that never produces an accepted artifact. Freeze declared stages with class counts and a common denominator per class, preserve the result of each stage, and publish the bounded evidence when only the early classes qualify.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -710,3 +710,3 @@
 | BET-12 | **Integrity policy can be ranked, but only model-conditionally.** Calibrated synthetic defect populations rank fixed integrity policies stably across structurally different generators (D-25, D-33). | GEN-01 misses the frozen PHMSA Part F rates by more than ±30% after two calibration rounds; or on the frozen claim roster a family pair meets the withdrawal predicate in GATE-HOOP-GEN-02 (§52.3), which withdraws integrity ranks from every channel (GEN-02 as amended by R1 AM-12; §31.4); or KILL-HOOP-1 finds any floor violation. An inconclusive GEN-02 withholds ranks and falsifies nothing. | GATE-HOOP-GEN-01; GATE-HOOP-GEN-02; KILL-HOOP-1 | M1 (floor); M4 |
-| BET-13 | **Prepare-and-release compresses the work.** Agent-prepared drafts of recurring regulatory, commercial and accounting work reach a common acceptance standard with much less human time than the same work prepared by hand [HYP]. | Every preregistered task is paired with its hand control, and reviewers see both blinded, in random order. The bet fails if fewer than 0.5 of all assigned agent tasks are release-ready with no substantive edit, if the agent arm completes fewer tasks at the common standard than the hand arm, or if median total reviewer minutes per assigned task are not below 0.5× the hand arm's [TARGET]. Reviewer time counts triage, correction, rejection and retries, and a timed-out task counts the common cap. The tasks, reviewers and acceptance standard are fixed in the registered `rdt_` trial before any agent draft is seen. A Shadow round trip records the reviewer's disposition and edit diff as trial evidence; an actual release needs its own authority and `dsa_` record. | GATE-WORK-01 | M2 (Form 2 or 6 drafts, Page 700); M4 (packets) |
+| BET-13 | **Prepare-and-release compresses the work.** Agent-prepared drafts of recurring regulatory, commercial and accounting work reach a common acceptance standard with much less human time than the same work prepared by hand [HYP]. | Every preregistered task is paired with its hand control, and reviewers see both blinded, in random order. For each registered task class (§52.3), the class fails if fewer than 0.5 of its assigned agent tasks are release-ready with no substantive edit, if the agent arm completes fewer tasks at the common standard than the hand arm, or if median total reviewer minutes per assigned task are not below 0.5× the hand arm's [TARGET]. Reviewer time counts triage, correction, rejection and retries, and a timed-out task counts the common cap. The tasks, reviewers and acceptance standard are fixed in the registered `rdt_` trial before any agent draft is seen. Only qualified classes may enter a claim. A Shadow round trip records the reviewer's disposition and edit diff as trial evidence; an actual release needs its own authority and `dsa_` record. | GATE-WORK-01 | M2 (Form 2 or 6 drafts, Page 700); M4 (packets) |
 
@@ -15086,3 +15086,3 @@
 | GATE-FILE-01 | §28 | K · XBRL fact census and offline validation | Independent fact census and the applicable published FERC validation rules, run offline, on the frozen 20 Form 2 and 20 Form 6 filings, with typed-axis, decimals, nil, duplicate and footnote fixtures; the round trip replayed only as a diagnostic | Exact fact census; validator discrepancies reported; a mutation shared by ingest and render is detected | M1 | Renderer not released |
-| GATE-WORK-01 | §28, §55 | R · workload compression (BET-13) | ≥ 3 task classes (a Form 2 or 6 draft from FilingFacts, a Page 700 re-render, an `rcd_` packet), ≥ 10 tasks each. Pair every assigned task with its hand control in a private registered `rdt_` trial; reviewers see both arms blinded and in random order under the same release-readiness rubric | BET-13 passes only with ≥ 0.5 of all assigned agent tasks release-ready without substantive edit, at least as many completions as the hand arm at the common standard, and median total reviewer minutes per assigned task below 0.5× the hand arm's. Include triage, correction, rejection, retries and the common timeout cap. Report each class and unresolved outcomes. Shadow supplies trial evidence; actual release requires its own authority and `dsa_` | M2 (first two classes; BD-197 at decomposition); M4; class `record` | Claim withdrawn; the column stays diagnostic |
+| GATE-WORK-01 | §28, §55 | R · workload compression (BET-13) | M2: a Form 2 or 6 draft from FilingFacts and a Page 700 re-render. M4: an `rcd_` packet. Freeze at least 10 assigned pairs per class before any draft is seen. Pair every assigned task with its hand control in a private registered `rdt_` trial; reviewers see both arms blinded and in random order under the same release-readiness rubric | A class qualifies with ≥ 0.5 of its assigned agent tasks release-ready without substantive edit, at least as many completions as the hand arm at the common standard, and median total reviewer minutes per assigned task below 0.5× the hand arm's. A zero hand median gives an undefined time comparison. M2 supports only its qualified classes; a claim covering all three requires all three class results. Include triage, correction, rejection, retries and the common timeout cap. Report each class and unresolved outcome. If an applicable release prerequisite makes a class ineligible to run at the stage cut, record NOT-RUN with the prerequisite and withhold the class result; the stage remains class `record`. Shadow supplies trial evidence; actual release requires its own authority and `dsa_` | M2 (filing-stage record, BD-197 at decomposition); M4 (packet-stage record, producer at M4 decomposition); both class `record` | Claim withdrawn; the column stays diagnostic |
 | GATE-FILE-02 | §28 | K · gym Form 2 draft | A RegCo Form 2 draft against KA-FA-05's independently expected domain-close lines, with the applicable watermark and basis state, and the year's edit checks | Exact lines; 0 unlisted failures | M2, FA-independent | Draft not rendered |
```

**Confidence** — high. **Category** — correctness.

