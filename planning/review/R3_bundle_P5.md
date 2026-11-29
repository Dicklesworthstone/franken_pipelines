# Round 3 items routed to P5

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
### R3-cod1-06 · Return an actionable disposition from workflow status and the release docket

**Sections affected** — §44.3 recipe boundaries, §44.7 GATE-WF-01.

R2 gives stale-witness flags and `InfoRequested` successors, and the docket includes both states. But `workflow run` still says to return the first unfinished prepare. After a successful prepare that receives an information request, submitting the same body only deduplicates, and substituting evidence at g0 is 560. The only safe repair is a new authorized preparation through the atomically superseding g+1 edge, or a withdrawal. Make the continuation state-specific. Use mode-scoped wait actions and avoid disclosing approval queues.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -13018,3 +13018,7 @@
-milestone and an unbounded result. On exhaustion or at a boundary, a run returns its blocked dependencies, the pinned
-anchor and one typed continuation. GATE-QST-01 and -02 cover a `record` step before a `prepare`, an `admin` step, an
-anchor moving mid-recipe and an expected domain refusal.
+milestone and an unbounded result. At a write boundary use the visible lifecycle state. With no preparation, return
+its eligible check or prepare action. For a current preparation, return the status action and a wait-for-visible-outcome
+reason. `InfoRequested` returns the typed questions and an eligible evidence or superseding-prepare action with
+`--supersede <old-key>` and g+1 under §6.4. A stale witness returns the 561 refresh path. A lost ACK returns reconcile.
+The release docket uses those same continuation objects for each visible effect. GATE-WF-01 exercises these states
+across reconnect, including a decline, a still-open floor clock and a stale g0 replay. GATE-QST-01 and -02 cover write
+barriers, an admin step, an anchor moving mid-recipe and an expected domain refusal.
```

**Confidence** — high.  
**Category** — ergonomics.


---

<!-- from R3-cod1.md -->
### R3-cod1-08 · Key and authorize the bill at service-agreement grain

**Sections affected** — §44.3 billing verb, §19.3, KA-TRF-01, BD-126.

R2's `Bill` and its key are at `(system, sa_, month)`, yet the public command takes system, shipper and month. Two agreements for one shipper in one month can have unequal reservation charges, credit terms and vintages. Either a hidden tiebreak bills the wrong agreement or the prepare cannot infer the key. Require the agreement at `prepare`, validate the shipper/scope against the same object, and exercise a correction to only one agreement. This also gives the WF-10 bound continuation its missing input.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -12995,1 +12995,1 @@
-| `fpline tariff bill prepare --system <s> --shipper <id> --month <month>` | prepare | effect → `bill` (`EFFECT-TRF-BILL`) | GSL | §19.3 | M1 |
+| `fpline tariff bill prepare --system <s> --shipper <id> --agreement <sa_> --month <month>` | prepare | effect → `bill` (`EFFECT-TRF-BILL`), one slot per system, service agreement and month | GSL | §19.3. Verify shipper, scope and determinant vintages against the named agreement before authorizing prepare. KA-TRF-01 exercises two agreements for one shipper and a PPA superseding just one agreement's bill | M1 |
```

**Confidence** — high.  
**Category** — correctness.


---

<!-- from R3-cod1.md -->
### R3-cod1-12 · Split MCP tools below the noun and preserve the session at the handoff

**Sections affected** — §44.5, INT-FMCP-001, BD-113.

The R2 cap is feasible, but splitting by noun fails when a single noun already exceeds it. §30.9/§44 declare gym task list, budget check, agent register, start, step, delegation prepare, takeover prepare, checkpoint register, close, receipt show, verify and debrief show. Even removing restricted tools can leave a noun oversized. In addition the documented switch does not say how a started episode continues across clusters while maintaining principal, cursor and request identity. Group by explicit subcommand or task, and test real MCP transport in two clusters with separate eligible and ineligible continuations.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -13060,11 +13060,10 @@
-  without one, so the catalogue grows with the registry. The first clusters are `ratebase`, `filings`, `tariff`,
-  `forecast`, `trench` (anchors, obligations, as-of, watches), `governance` (gates, regulation text, OPENs, stack),
-  `company` (company, question, workflow), `authority` (world, principal, wall, effect, org, memo), `gym` (observe and
-  act, inside an episode only) and `doctor`; a cluster that would pass seven tools splits by noun, and each Part III
-  noun joins a named cluster when it ships. Tools are read, compute, `prepare_*` or record only. No `admin` verb is
-  generated (`auth mint`, `repair run`), nor a `record` verb reserved to a non-agent principal (`gate register`,
-  `open resolve`), and the service refuses such a call from an MCP credential at dispatch, so no tool mints or redeems
-  an authority token (INV-CORE-05, §45.6). Each session lists its available verbs, schemas and continuation objects
-  from the same registry as robot-docs, so a client finishes NS-10 from its connected cluster, paging and switching to
-  an eligible cluster, with no CLI escape [DESIGN]. INT-FMCP-001 compares the canonical request, refusal, result and
-  follow-up with the CLI on every example, including a paged result and a prepare boundary. KILL-MCP replaces fastmcp
+  without one. Use stable registry-defined subcommand groups whenever a noun alone exceeds seven, such as Gym
+  enrolment, play and audit. Each tool maps to one cluster and each eligible typed continuation identifies the target
+  cluster and tool from the same registry entry. Cluster selection keeps the authenticated world, principal, epoch
+  and audience binding (§44.5), or returns the scope refusal and any eligible restart. A cursor is valid only for its
+  issuing query and original binding. Handoff carries the canonical request, existing `ep_` or `wfr_` and original
+  key as appropriate. MCP exposes read, compute, prepare and allowed record verbs. Dispatch refuses admin and
+  non-agent record verbs, including `gate register` and `open resolve` (INV-CORE-05, §45.6). INT-FMCP-001 runs a
+  paged or write-barrier continuation through two real clusters under one eligible session, then repeats with a
+  disallowed cluster or expired epoch. Compare the normalized CLI and MCP states, arguments, refusals and fixes.
+  KILL-MCP replaces fastmcp
```

**Confidence** — high.  
**Category** — ergonomics.


---

<!-- from R3-cod1.md -->
### R3-cod1-13 · Stage generated-surface parity at the first runnable transport

**Sections affected** — §44.3 modes, §44.7 GATE-VERBS-01, §55.3–§55.4, BD-102, BD-151.

M0 asks for parity across every generated surface, but there are no real MCP/TUI producers in BD-102's closure. Snapshotting a generated tool descriptor at M0 cannot prove live transport parity. At M1, BD-151 names two Gym variants and Shadow, while its milestone summary says all three modes and the canonical §52.3 includes a Live lab adapter. Also the verb mode rule allows only a refusal difference, while the same intent's `SimAct`, counterfactual and unminted Live draft are valid different outcomes. Stage the tests by shipped transport, retain common schemas and include Live as a lab case without requiring operator access.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -12962,1 +12962,1 @@
-| **Modes** | G Gym, S Shadow, L Live-advisory. A mode difference is only `refused{code}` ("L→408"). A gym-only verb outside G refuses with 305 WorldMismatch (ADR-LEAD-05) |
+| **Modes** | G Gym, S Shadow, L Live-advisory. An all-mode verb shares its canonical intent and tagged result/refusal schema; §6.3 supplies mode-specific lawful outcomes. A gym-only verb outside G refuses with 305 WorldMismatch (ADR-LEAD-05) |
@@ -13127,1 +13127,1 @@
-| GATE-VERBS-01 (M0) | Every registry example passes, with parity across the generated surfaces, on the same TOML the plan linter reads (GATE-PLAN-LINT-01 at assembly). Every agent-callable verb has a cluster, and no cluster has more than seven tools |
+| GATE-VERBS-01 (M0 and each surface's first ship) | M0 runs CLI examples and validates the generated registry, schemas and cluster assignments on the same TOML used by GATE-PLAN-LINT-01. At M1, INT-FMCP-001 and INT-FTUI-01 record end-to-end parity for their applicable examples, on the released satellites or registered fallbacks. Check standing parity on each later surface release, with every agent-callable verb assigned and each cluster capped at seven |
@@ -15871,1 +15871,1 @@
-| BD-010, BD-102, BD-009 | GATE-SCOPE-01, GATE-NAME-01, GATE-VERBS-01, GATE-PLAN-LINT-01 | Every xtask check fails on its seeded violation; every registry example passes on every surface; `plan_lint` reports zero errors in CI (IW-01) |
+| BD-010, BD-102, BD-009 | GATE-SCOPE-01, GATE-NAME-01, GATE-VERBS-01, GATE-PLAN-LINT-01 | Every xtask check fails on its seeded violation; M0 CLI examples pass and generated schemas and assignments validate; MCP/TUI transport parity is staged at M1; `plan_lint` reports zero errors in CI (IW-01) |
@@ -16868,1 +16868,1 @@
-| BD-102 | [unit] GATE-VERBS-01: every registry example on every generated surface | test | WP-30 | BD-092 | All examples pass, with parity across surfaces; detailed logging | INV-SUB-28. |
+| BD-102 | [unit] GATE-VERBS-01: M0 CLI examples and generated schema/assignment checks | test | WP-30 | BD-092 | All eligible M0 CLI examples pass; staged generated schemas and cluster assignment validate; detailed logging | INT-FMCP-001 and INT-FTUI-01 at BD-113 and BD-114 exercise transport parity at M1 (INV-SUB-28). |
@@ -16960,1 +16960,1 @@
-| BD-151 | [meta] GATE-CORE-04: mode parity for one scripted agent replaying one canonical intent across `Sim{Auto}`, `Sim{SimHuman}` and `ShadowPublic` | test | WP-19 | BD-149, BD-092 | Identical normalized arguments and result or refusal schema; only trusted context fields and registered mode-specific outcomes differ; detailed logging | D-01: one action surface, three modes. |
+| BD-151 | [meta] GATE-CORE-04: replay one canonical intent through `Sim{Auto}`, `Sim{SimHuman}`, `ShadowPublic` and the Live-advisory lab adapter | test | WP-19 | BD-149, BD-092 | Identical normalized canonical arguments and shared result/refusal schema. Assert the permitted simulated, counterfactual and unminted live-advisory outcomes and prove actual mint is unavailable to MCP and Shadow; detailed logging | §52.3 and D-01. The Live fixture uses in-process lab authority only. |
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


---

<!-- from R3-cod3.md -->
## R3-cod3-05 · Keep the Canadian temperature oracle out of M0 units acceptance

**Sections affected** — §38, §52.3 GATE-UNITS-01, §55.3, §57.3 BD-021

The M0 units aggregate consumes KA-SUB-06, tagged M3. An implementation either manufactures an early Canadian regulatory qualification or cannot close BD-021. The existing KA-SUB-06 fallback disables those Canadian rows, so the M0 exact-unit slice can close with its other oracles. Require KA-SUB-06 at M3 and before any affected Canadian correction claim. The underlying unit arithmetic and tolerances are unaffected.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -11830,3 +11830,3 @@
 
-- **GATE-UNITS-01 (M0).** KA-SUB-01..06 and 08 pass. Property tests show every exact conversion round-trips within one
+- **GATE-UNITS-01 (M0).** KA-SUB-01..05 and 08 pass. KA-SUB-06 qualifies the Canadian temperature multiplier separately at M3, before any use of that correction in a claim. Property tests show every exact conversion round-trips within one
   unit of the declared scale. `xtask check-claims` finds no public K/E signature taking a bare `f64` for a physical or
@@ -15122,3 +15122,3 @@
 | KA-SUB-04 | §38 | K · gas days and civil dates | `America/Chicago` 2027-03-13 (23 h) and 2027-11-06 (25 h); 1900–2200 table | Exact against the IANA snapshot | M0 | Via GATE-UNITS-01 |
-| KA-SUB-06 | §38 | K · Canadian temperature multiplier | SOR/86-131 s. 38, SI and Imperial | Matches the regulation text | M3 | Canadian rows off |
+| KA-SUB-06 | §38 | K · Canadian temperature multiplier | SOR/86-131 s. 38, SI and Imperial | Matches the regulation text | M3 (BD-212); required before the affected Canadian temperature-corrected output | Canadian rows off |
 | KA-SUB-07 | §38 | K · CRS transforms | EPSG and NADCON5 fixtures (lab-lane PROJ) | Within stated accuracy | M3 | Geometry `estimated` |
@@ -15128,3 +15128,3 @@
 | KA-SUB-13 | §43 | K · allocation exactness | 10⁶ random splits | Exact | M1 (BD-160; no M0 bead allocates) | Commit blocked |
-| GATE-UNITS-01 | §38 | K · units spine | KA-SUB-01…06, 08; round-trip property tests; `xtask check-claims` | Round trips within one unit of the declared scale; no bare `f64` physical or money signature | M0 | Ratebase blocked |
+| GATE-UNITS-01 | §38 | K · units spine | KA-SUB-01…05, 08; round-trip property tests; `xtask check-claims` | Round trips within one unit of the declared scale; no bare `f64` physical or money signature | M0 | Ratebase blocked |
 | GATE-STORE-01 | §39 | K and F · rebuildable projections | Ratebase facts 2020–2025 from log and CAS | Identical digests on two rebuilds, within SLO-SUB-03 on the pinned reference host (OPEN-SUB-4 default); log and projected answers agree on high-scale, negative and out-of-range values, including ordering and range queries across the i64 boundary, with no silent coercion (§39.5) | M0 | ✖ KILL-FSQL path |
@@ -15868,3 +15868,3 @@
 | BD-095, BD-039 | GATE-CORE-12, -16 | 100% of registrations carry a verified external receipt; a forecast counts only if its receipt precedes both the target period's start and the earliest verifiable public disclosure (D-26; every T-1 and ceiling registration is therefore a nowcast, reported and never counted); proper scores match closed forms to 10⁻¹² |
-| BD-021, BD-012 | GATE-UNITS-01, GATE-DET-01 (exact scope) | KA-SUB-01..06 and -08; the `det` digest is identical on both CI lanes |
+| BD-021, BD-012 | GATE-UNITS-01, GATE-DET-01 (exact scope) | KA-SUB-01..05 and -08; the `det` digest is identical on both CI lanes |
 | BD-100 | GATE-STORE-01 | Full Ratebase rebuild in ≤ 10 min (SLO-SUB-03) with identical digests; log and projected answers agree on high-scale, negative and out-of-range values with no silent coercion |
@@ -16231,3 +16231,3 @@
 | BD-211 | KILL-PHYS-NULL, GATE-SYS-01 rule 2 | N0, N1, N2, N3a and N3b each fail ≥ 2 of 3 frozen annual holdouts; the candidate passes ≥ 2 and beats the best null on the paired loss by its margin. M3 needs the lane's record, not a pass |
-| BD-212 | GATE-LIQ, GATE-LIQ-02, KA-MEAS-04 | Parcel amount exact on each declared basis; MoC within 0.5% of Joukowsky; Δt > Δx/a refuses |
+| BD-212 | GATE-LIQ, GATE-LIQ-02, KA-MEAS-04, KA-SUB-06 | KA-SUB-06 matches the pinned regulation text on the SI and Imperial fixtures. Parcel amount exact on each declared basis; MoC within 0.5% of Joukowsky; Δt > Δx/a refuses |
 | BD-213 | GATE-GYM-PARITY-01, GATE-GYM-THRU-01, GATE-GYM-MEMO-01 | The parity member reproduces Emerson I daily throughput and p.508 fuel within declared tolerances; every tier has ≥ 2× throughput headroom; memoization on and off give byte-identical C0 columns, C1 trajectories, observations, exceptions and conduct evidence, paired event-timing and configuration cases included, or it stays off |
@@ -16695,3 +16695,3 @@
 | BD-020 | `fpline-envelope`: FMT-ENV-1 with the ten D-02 flags typed `HardFalse` | task | WP-01 | BD-017, BD-007 | Every schema has a golden test; export fuzzing finds 0 flags that are true or missing | This is the first half of GATE-CORE-02; BD-101 is the second. The tenth flag, `tariff_effectiveness_claim`, closes OPEN-CORE-4 (ADR-LEAD-01). |
-| BD-021 | [unit] GATE-UNITS-01 and the M0 scope of GATE-DET-01 (Exact and `det`) | test | WP-01 | BD-012, BD-014, BD-015, BD-016 | KA-SUB-01..06 and -08 pass; every exact conversion round-trips within one unit of its scale; `check-claims` is clean; detailed logging | The solver scope of GATE-DET-01 belongs to M3 (BD-205). |
+| BD-021 | [unit] GATE-UNITS-01 and the M0 scope of GATE-DET-01 (Exact and `det`) | test | WP-01 | BD-012, BD-014, BD-015, BD-016 | KA-SUB-01..05 and -08 pass; every exact conversion round-trips within one unit of its scale; `check-claims` is clean; detailed logging | The solver scope of GATE-DET-01 belongs to M3 (BD-205). |
 
@@ -17058,3 +17058,3 @@
 | BD-211 | SYS-GAS-2 Viking (provisional) annual fuel-discrimination and daily-forecast lanes: the five-null battery (KILL-PHYS-NULL, GATE-SYS-01 rule 2) on the frozen CER Emerson I series | epic | WP-24 | BD-209, BD-123 | As §52.3: N0, N1, N2, N3a and N3b each fail in ≥ 2 of 3 frozen annual holdouts, and the candidate passes ≥ 2 and beats the best null by its margin, else no fuel or energy fidelity is credited; energy parity waits for OPEN-VIKING-HEAT. M3 needs the lane's recorded status (pass, fail, provisional or refused), not a pass | D-10 and D-14 (B7). This replaces B5 T-6 on GTN, which a run-hours null already passes. If Viking fails the heat test, OPEN-SYS-GAS-2-FALLBACK applies. |
-| BD-212 | Keystone L1 hydraulics, batch tracking, transmix and the L2 event lane; GATE-LIQ, GATE-LIQ-02, KA-MEAS-04 | epic | WP-25 | BD-205, BD-161 | Parcel amount exact on each declared basis; MoC within 0.5% of Joukowsky; Δt > Δx/a refuses; batch arrival compared under plug flow and dispersion with errors reported | D-16. |
+| BD-212 | Keystone L1 hydraulics, batch tracking, transmix and the L2 event lane; GATE-LIQ, GATE-LIQ-02, KA-MEAS-04 and KA-SUB-06 | epic | WP-25 | BD-205, BD-161 | Parcel amount exact on each declared basis; MoC within 0.5% of Joukowsky; Δt > Δx/a refuses; batch arrival compared under plug flow and dispersion with errors reported; KA-SUB-06 matches the pinned text on the SI and Imperial fixtures | D-16. |
 | BD-213 | Gym physics episodes: Linepack in the world engine, scored apart from commercial tiers; GATE-GYM-PARITY-01 on SYS-GAS-2; GATE-GYM-THRU-01; GATE-GYM-MEMO-01 (IW-15, conditional) | epic | WP-21 | BD-210, BD-211, BD-212 | The parity member reproduces Emerson I daily throughput and p.508 fuel within each series' declared tolerance; every tier meets its throughput target with ≥ 2× headroom; memoization on and off give byte-identical C0 columns, C1 trajectories, observations, exceptions and conduct evidence, paired event-timing and configuration cases included, or it stays off | Tiers R and L keep fitted physics; physics episodes are scored separately (OPEN-GYM-4). Episodes that score LAUF, energy or measurement use GERG-based truth (OPEN-HYD-3). The memo cache lives only inside `fpline-scored`. |
```

**Confidence** — high. **Category** — correctness.

