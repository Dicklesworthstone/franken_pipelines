# Round 3 plan review · cod1

## Twelve-month operability walk

This is a desk trace of the assembled plan. The Gym fixture is one discovery-lane TRK-CEO-01 company at full workflow scope, with gas and liquids systems, a walled OrgSpec and delegated tier O. Its dated test events are placed on one clock. The Shadow fixture is one ShadowPublic deployment following the public Alliance US gas lane and an eligible SFPP indexed movement for the July branch, with D-12 defaults for keys, the EBB archive and naming. Calendar months below are illustrative scenario months. No example asserts a real event, a measured gate result or an authorized operational action. The Gym run assumes the owner’s applicable admission and an authorized runner. The M2 RegCo subset must separately use its fitted, non-hydraulic lane and enabled branches.

**First Gym stop, month 1.** After `gym start <task>`, `company show <id> --brief` and `company agenda show <id>`, a new quarter's row exposes WF-01 and a next verb. `workflow show WF-01` can describe it. Neither response is required to supply the exact trigger record `workflow run WF-01 --trigger <record>` needs. At this boundary the plan prescribes no refusal or recovery path. Give the fixture a valid trigger and the next hard stop is WF-10's first scheduled cycle without a declared confirmation producer or wait, with 743 the scheduling refusal. See R3-cod1-01, -07.

**First Shadow stop, month 1.** The same agenda-to-run gap occurs for a visible quarter trigger. `effect list --awaiting-release` then refuses 305 by design and `auth mint` would refuse 309. Given a valid trigger and evidentially eligible preparation, the first `Counterfactual{fc_}` can be recorded. It cannot supply actual nominations, confirmations, allocations or bill determinants. §5.3 currently credits that result as prepare completion without specifying which successor waits, from what source, or what reason the caller sees. No public source available in this fixture resolves all those actuals. A 202 on unsupported use, or a typed wait for an eligible observed vintage, is preferable to letting the recipe advance on an `fc_`. See R3-cod1-02.

The rest of the table probes each downstream handoff conditionally, advancing the fixture with eligible observations where the preceding row hit a blocker. Verbs shown without `fpline` are command names from the plan. “No binding” means the plan names the domain event but leaves the canonical verb/family or evidence selector unresolved. For effectful Gym rows, the same release sequence applies unless specified: typed check/prepare → `eff_` → sealed approver via Gym → `SimAct`/applied `rcpt_` at the declared clock. Reads and internal records have no release token. Shadow uses read/evidence and allowed counterfactual records; access 305 and mint 309 remain expected. Codes below mean FPLINE-REF codes.

| Month and workflow | Gym actor path and durable outputs | ShadowPublic path, bound or missing | Gate and refusal exercised |
|---|---|---|---|
| 1, start and agenda | `org check <file>`, `gym budget check <task>`, `gym agent register --agent <digest>`, `gym start <task>` → `ep_`; `world show`, `robot-docs`, `company show <id> --brief` → `cbr_`; `company agenda show <id>` → visible clock and due records; `workflow run WF-01 --trigger <record>` needs the agenda binding | `world show`, `company show <id> --brief`, `company agenda show <id>` at pinned public anchor. Same missing occurrence binding for new rows; no Gym start | GATE-ORG-01, GATE-AGENDA-01, GATE-CBR-01/-02, GATE-WF-01. 301 conduit, 606 over budget, 612 unfrozen arm, 610 truth handle, 305 Gym start in Shadow |
| 1 and each due gas day/month, WF-10 | `gasday nomination prepare` → `nom_` (`nom`); wait for eligible confirmation (no binding) → `gasday schedule prepare` (`sched`) → applied `sch_`. Following lane flow and measurement, `gasday allocation prepare` (`alloc`) → `alc_`; `prover balance-close prepare` (`close`) on the period; `gasday imbalance show` → `imb_`, cash-out write binding missing. `tariff true-up prepare` (`trueup`) → due `tup_`; `tariff bill prepare` (`bill`) → `bil_`; `books close status` → pending `books slot prepare` (`fa.<slot_kind>`) as applicable, then closed-period evidence | With no archive, the deployment can see supported filings and CER boundary volumes. An eligible prepare registers `fc_`. A boundary volume supplies neither point-right confirmation nor a measured point allocation. Stop those branches with held evidence; do not manufacture `alc_`, `tup_`, `bil_` or a close | GATE-SCHED-01, KA-SCHED-04/-06, GATE-CORE-08/-11, KA-TRF-01/-02, GATE-CLOSE-01 and GATE-WF-01. 743 without confirmation, 740 priority, 101 allocation residual, 102 close imbalance, 710 skipped due true-up, 202 unsupported actual |
| 1, release docket; 9, resume | `effect list --awaiting-release` → visible `eff_`; `effect status <eff_>` after prepare, through `InfoRequested`, `Released` and applied evidence. A response needs the original effect key plus `--supersede` and a new body/generation. Lost ACK → `effect reconcile <key>` and check receipt. `gym start <task> --resume <ckpt>` restores the due clock; `workflow status <wfr_>` reads the resumed run | Docket 305, no minter. `effect status <eff_\|key>` is the lifecycle read for a caller-visible handle. An `fc_` with unobservable resolving evidence stays pending/withheld under its source policy | GATE-CHECK-01, GATE-TRENCH-LAB-01, GATE-GYM-RESUME-01, GATE-WF-01. 561 stale witness, 560 changed body on same key, 505/exit 9 unknown delivery, 621 checkpoint mismatch; 309 for attempted Shadow mint |
| 2, WF-06 cold snap | `gasday ofo prepare` (`ofo`, `EFFECT-OFO-POST`) → `ofo_` and notice obligation; disclosed critical notice and curtailment evidence lead to force-majeure and reservation-credit records. `gasday penalty-pool show` reads `pcp_`; `gasday imbalance show` reads `imb_`; reuse committed cash-out and credit results at WF-10, then update the `red_` hazard. Notice/credit/force-majeure continuation bindings missing | A supported OFO forecast can be registered as `fc_`; no operator command or receipt. Filings/CER cannot stand in for the missing notices, curtailment and shipper credit evidence | KA-SCHED-03, GATE-SCHED-02, GATE-WF-01. 746 OFO criteria absent, 744 retained net penalties, 202 for missing source, 304 if release attempted without token |
| 3, WF-04 expiry | `firm event list` → `pev_`; `firm right show`, `firm rofr check`, `firm renewal-value run` and `forecast register` → evidenced right, eligibility, turnback `fc_`; `manifold record run --family <recontract>` → `rcd_` draft. No committing binding for renewal or turnback. An effective right receipt goes to next WF-02. `firm release prepare` is the distinct `caprel` effect for eligible capacity; it does not renew the right | Join keyless customer index/549B and eTariff on eligible vintages. Unknown ROFR term or outcome stays unknown. A counterfactual renewal and an observed public `cr_` vintage travel on distinct evidence edges | KA-CAP-01, GATE-CAP-02, GATE-ROBOT-02. 724/725 ROFR refusal/ineligibility, 106 oversubscription, 221 missing vintage policy. No typed continuation for the committing edge |
| 3, 6, 9, 12, WF-01 quarter turns | `company show --brief`, `company agenda show`, eligible weekly `firm`/credit actions or delegated causes; consume every monthly WF-10 close and route actual `pev_` to WF-04. `manifold record run --family <rate>` → quarter `red_`; `stamp calendar show` → due form, `stamp draft prepare` → `drf_`; matching persona `SimAct`/`dsa_` records filing; `memo register --kind report` → same-lane memo | Brief, filed quarter and calendar read, reconciled public screen; retain unavailable close and negotiated/affiliate data states. A re-rendered draft or later filing can be cited with its own vintage; only actual filed evidence can close the observation leg | GATE-WF-01, GATE-CORE-05, GATE-FILE-02. 301 out-of-lane memo, 208 future-vintage input, 795 draft-as-filed. Q4 applicability and actor-facing filing wait missing |
| 4, WF-08 annual filing season | `stamp calendar show` → period/form obligation; `books close status` → annual close; `stamp draft prepare <form> --period <p>` → `drf_` with gaps/edit checks; `stamp xbrl run` exercises validation. `dsa_` and persona `SimAct` on the matched act, separately. The July index routes to WF-02 | `filing get <ff_> --as-of <anc_>`, `stamp draft diff` and eligible re-render; observed filed `ff_` at its vintage. No direct agent call to human-only `stamp act register`. A missing form remains a sourced gap | GATE-FILE-01/-02, KA-FA-05 and GATE-WF-01. 795 draft as filed, 797 unmapped taxonomy, 208 for later vintage |
| 5, WF-03 integrity and recovery | `pigtrap ili register` → `IliRun`; `hoop classification run`, `hoop assessment-plan run`, `tailboard feasibility check` → floor IDs/actions, due clock and resource result. `hoop dig-order prepare` and `tailboard schedule prepare` use the existing effects. Fund through `igp_`/`cpg_`, then `books slot prepare`, `rcl_` and report evidence → next `red_`. Exact funding and RecoveryLink handoff binding missing. Keep the original floor clock alive on shortfall | `girth profile show` can return public evidence, including unobservable fields. Source doesn't supply this run's ILI features, operator floor inputs, funding or recovery timing. Restrict to supportable public profile/screen and wait or refuse individual unsupported steps | KILL-HOOP-1, GATE-TRF-05, GATE-WF-01. 402 floor removal, 413 resource/OQ infeasible, 412 basis substitution, 202 absent operator evidence; GEN gates qualify rankings |
| 6, WF-02 gas rate event | `tariff band show`, `tariff cos run`, `tariff hazard run` + effective WF-04 receipt → `red_` via `manifold record run --family <rate>` / `tariff ratecase prepare` (`ratecase`). Exercise §4 filing branch with `stamp draft prepare`, `dsa_`/`SimAct`; the dossier waits for regulator docket act, refund `rfd_` if applicable, and compliance filing. §5 response/settlement takes its own observed order or no-action branch | Filed eTariff/order and public `LegalFact` vintage from `filing get`; `ratebase screen run` yields screen evidence. Prepare ends as `fc_`; wait for a later published docket, without installing a tariff. In-scope CosShadow assurances need row/production qualification | GATE-ROBOT-02, GATE-CORE-07, GATE-TRF-04, KA-RB-05/GATE-TRF-01 (qualified CosShadow). 222 suspended as final, 272 missing basis, 708 refund unpaid, 307 tariff-effectiveness assertion |
| 7, WF-02 indexed oil | `tariff ceiling run --movement <id> --index-year <year>` → `oic_`; `ratebase screen run` → separate PCT screen; actual modeled disposition uses the scenario's order evidence | Same compute and source keys, `filing get` for filed tariff/order. `packet prepare --kind ratebase` is an internal `pkt_` record; tie or missing basis remains undecidable | KA-RB-02, GATE-RB-01/-04, GATE-WF-01. 272 missing basis, 706 ceiling breach in a proposed action, 346 unauthorized naming |
| 8, WF-05 open season | `openseason option run`, `openseason stage run`, `openseason regime show`, `openseason program run` → `xop_`, `oss_`, `rgc_`, `cpg_`, proposed `fid_`; partner precedents and `stamp draft prepare` → application `drf_`. Observe certificate; require separate sanctioned FID before construction draws and observable in-service before initial rates. Exact sanction and applied-record bindings missing | Public certificate/order `ff_` and dated `LegalFact` via `filing get`; register a forecast with `forecast register` where eligible. Private precedents, internal FID and draws are unavailable | GATE-OSN-REGIME, GATE-CAPX-01, GATE-WF-01. 289 missing regime chain, 288 uncontracted EBITDA, 730 service before certificate; advance by observed `rgc_` only |
| 9, PPA and resumed WF-10 | In-window correction opens `OB-PPA`; `effect prepare ppa` → new allocation evidence; replay `prover balance-close prepare`, any affected `tariff true-up prepare`, `tariff bill prepare`, and `books slot prepare` for the adjustment. Old accounting close remains inspectable. Two agreements share the shipper, so the current bill verb cannot choose the intended key from its arguments | Compare observed filed vintages and keep the counterfactual delta distinct. PPA-level determinants are absent, so record the blocked branch | GATE-CORE-11, KA-TRF-01/-02, GATE-CLOSE-01 and GATE-WF-01. 108 in-place editing, 560 conflict on changed body, 505 lost acknowledgement; window guard in §14.6/§19.2 |
| 10, WF-07 acquisition | `company show --brief --as-of <anc_>` → `cbr_`; `dealroom case register` → frozen `aqc_`; `dealroom diligence run`, `dealroom value run` → gaps and value; `manifold record run --family <acquisition>` → draft `acq_`. Authority-controlled bid, verified close, integration and postings precede `company diff`. No binding for the committing bid or close/merge evidence selector | Announcement-known case and public diligence; observed close if disclosed; a forecast carries no evidence of a private books or crosswalk merger | GATE-CAPX-02, GATE-WF-01. 291 amended as-known case, 282 hindsight, 286 absent capture, 792 unapproved certificate transfer where required |
| 11, WF-09 decline | `manifold record run --family <abandonment>` and `openseason program run` → proposed `abn_` and financing; `stamp draft prepare` for applicable application; observe disposition and only then apply the chosen action, `books slot prepare` for ARO, successor `red_` and `rcd_` inputs. Committing action binding missing; pending approval keeps its obligations | Public observable application/order with `filing get`, optional matched counterfactual `fc_`. applicable authorization and dated execution are required before the LRS or ARO change | GATE-WF-01, GATE-CLOSE-01 and §27.10 floor and abandonment checks. 793 unauthorized abandonment, 794 stranded right, 402 affected floor removal |
| 12, continuity and next-cycle decisions | `company agenda show`, `obligation list --live`, `workflow list --open`, `workflow status <wfr_>`, `books close status`; carry pending construction, filings and other typed deadlines through checkpoint and verify the evidence chain with `gym verify <bundle>` under its access policy | `anchor diff`, `workflow status`, `effect status`, eligible `forecast resolve <fc_>` on its registered source and vintage; nonobservable outcomes remain recorded as such. CI reads `gate check --milestone M2` and separately emits the scheduled program review | GATE-CEO-PLAY-01, GATE-CEO-E2E-01, GATE-CORE-12, GATE-PROG-01. 208 lookahead, 608 late forecast, 614 replay mismatch. A missing demonstration is a blocked milestone, with a dated program verdict still due |

**Checked with no change needed.** Keep Shadow without a minter, M1 Gym docket versus M2 Live docket, per-deployment world keys, the typed `InfoRequested` successor rule, and actor-specific walls. The missing pieces are in Faceplate and workflow composition. Keep the gas rate-event branches and pending WF-04 dependency introduced by round 2, the accepted add-only floor and RecoveryLink evidence contract, and the separate calibration and rank records. The two Supersession statistics files are binding for their named clauses; this review makes no statistics-rule proposal. H.7 and the R2 dispositions for Parts I, V and VIII distinguish shipped editorial changes from the residual defects above.

## Ranked revisions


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

### R3-cod1-11 · Carry integrity work through an unqualified elective-ranking lane

**Sections affected** — §5.3 WF-03, §55.7 and M4 decomposition, §27.1 mirror.

R2's Part I correctly separates workflow runnability from GEN qualification, yet M4 ships `igp_` only after both GEN gates, and §27 repeats that placement. On a fixture with a valid floor action and GEN withheld, the funding plan is now unavailable before the workflow can reserve resources or hand the spend to rates. Move the deterministic floor, funding and recovery path under BD-218 at M4 with KILL-HOOP-1 checks. Keep BD-219's evidence attached to elective ranking claims. The decisive fixture contends for the same constrained resources as FID and has one sourced pending recovery. It must report the shortfall with the obligation still running.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -16279,2 +16279,5 @@
-- **Gym v2.** The capital objects `xop_`, `rgc_`, `cpg_` and `aqc_`, with `igp_` (after GATE-HOOP-GEN-01 and -02,
-  for WF-03), `abn_` and its ARO layers (WF-09) and REFCLASS-GP-01 (scoped, D-42) (L2-03).
+- **Gym v2.** BD-218 delivers `xop_`, `rgc_`, `cpg_`, `aqc_`, `igp_`, `abn_` and its ARO layers, and scoped
+  REFCLASS-GP-01 at M4 (L2-03). WF-03 exercises floor reservation, funding or an escalated shortfall, booked spend
+  and `rcl_` or an evidenced pending/unrecoverable state with GEN unqualified. KILL-HOOP-1 and the §27.8 constraints
+  apply to every branch. BD-219 qualifies integrity ranking under the owning gate rows. Apply this staging in §27's
+  object list when the gates and packages are rendered.
@@ -17070,1 +17073,1 @@
-| BD-218 | Gym v2 with capital: `xop_`, `rgc_`, `cpg_`, `aqc_`; KA-CAPX-01..03; GATE-CAPX-01 and -02; GATE-OSN-REGIME; KILL-OSN-MULT; `TRK-CAPEX-01` | epic | WP-27 | BD-215, BD-216 | Every regime transition carries a cited date and hazards are intervals; realised brownfield multiples above 8× downgrade H-B3-4 | D-42. Expansion cash flows count only for capacity under precedent agreement (INV-TRF-05). |
+| BD-218 | Gym v2 with capital: `xop_`, `rgc_`, `cpg_`, `aqc_`, `igp_` and `abn_`; KA-CAPX-01..03; GATE-CAPX-01 and -02; GATE-OSN-REGIME; KILL-OSN-MULT; `TRK-CAPEX-01` | epic | WP-27 | BD-215, BD-216 | Every regime transition carries a cited date and hazards are intervals; realised brownfield multiples above 8× downgrade H-B3-4; the WF-03 floor/funding/RecoveryLink path passes its deterministic fixture with GEN unqualified | D-42. Expansion cash flows count only for capacity under precedent agreement (INV-TRF-05). |
```

**Confidence** — high.  
**Category** — correctness.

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

### R3-cod1-14 · Wire workflow checks into the later milestone producer graph

**Sections affected** — §55.5 and §55.7, §57.5 BD-201/BD-223/BD-227, GATE-GATE-01.

BD-201's written ancestors include BD-126 but exclude BD-188 (five Gasday cycles), BD-189/190 (rate automata and decision records) and BD-197/198 (RegCo close/drafts and measurement). All are siblings in BD-204's closure, so the workflow child can start before its engines ship. GATE-WF-01 repeats from M2 and GATE-ROBOT-02 and the next CEO smoke are due at M4, but BD-223 closes on §55.7, which has no workflow producer row. The existence of an old stage receipt cannot certify M4 branches. Expand only the relevant child dependencies and compute expected gate-stage producers after expansion. Require producer and closure checks at each stage rather than adding a large lockstep edge to the whole M2 workbench.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -16106,1 +16106,1 @@
-| BD-201 (decomposed at M2) | GATE-AGENDA-01, GATE-WF-01, GATE-CEO-PLAY-01 | As §52.3: the agenda lists each planted item for exactly the entitled principals; each due WF card runs from its trigger through real handoffs, a refused handoff and a resume after a lost acknowledgement, with no duplicate effect; the company smoke is class `record` and reports completed episodes, failures, card coverage, approval burden and tokens, with no rank or G. Each child bead is a separate producer |
+| BD-201 children | GATE-AGENDA-01, GATE-WF-01, GATE-CEO-PLAY-01 | Stage-specific producers per §52.3. At M2 the workflow child waits on BD-188/189/190/197/198 as applicable to its enabled branches; its cash-out/bill path also uses BD-126. The smoke consumes that stage's workflow stage evidence. Derive child prerequisites from the registered action/record producers plus the fixture and gate stage. A generated dependency on a forbidden integration is a planning failure |
@@ -16293,1 +16293,2 @@
-| BD-218 | KA-CAPX-01..03, GATE-CAPX-01, -02, GATE-OSN-REGIME | Hindcast of ≥ 5 expansions as known at FID, reported with the regime chain's Brier score; five `aqc_` reproduce the announced EV and multiple exactly; every regime transition dated and cited |
+| BD-218 | KA-CAPX-01..03, GATE-CAPX-01, -02, GATE-OSN-REGIME | Hindcast of ≥ 5 expansions as known at FID, reported with the regime chain's Brier score; five `aqc_` reproduce the announced EV and multiple exactly; every regime transition dated and cited |
+| M4 producer children, before BD-223 | GATE-WF-01, GATE-ROBOT-02, GATE-CEO-PLAY-01 | §52.3 stages on the published M4 workflow fixtures, including WF-04 into WF-02 and the capital/floor handoff. Each stage names its producer and eligible closure path. |
@@ -17075,1 +17076,1 @@
-| BD-223 | GATE-DLV-04: the M4 acceptance record | epic | WP-30 | BD-216, BD-217, BD-218, BD-219, BD-220, BD-221, BD-222 | Every M4 row in §55.7 meets its acceptance class (`fpline gate check --milestone M4`; §51.10) | The investor channel and more systems enter only as their own gates pass (D-12, B7). |
+| BD-223 | GATE-DLV-04: the M4 acceptance record | epic | WP-30 | BD-216, BD-217, BD-218, BD-219, BD-220, BD-221, BD-222, plus M4 workflow producer children created at decomposition | The registered M4 stages meet their acceptance classes. Publish producer receipts for GATE-WF-01 (new branches), GATE-ROBOT-02 and GATE-CEO-PLAY-01 (record). GATE-GATE-01 checks that each producer depends on the action and record producers its case actually consumes | §55.7 lists these stages. Earlier workflow evidence is eligible only for an unchanged scope under §51.10. Apply the same stage mapping to GATE-WF-01 at M3, M5 and M6. |
```

**Confidence** — high.  
**Category** — architecture.

### R3-cod1-15 · Require a connected year, with evidenced branches and pending balances

**Sections affected** — §5.3 GATE-WF-01, §55.9 GATE-CEO-E2E-01, §57.5 BD-227.

A collection of card fixtures can pass while the same company's balance, rights or due obligations fail to carry from one month or role to the next. M4 adds one connected floor/financing case, but that alone cannot catch prepared-versus-applied joins across quarters. Make the acceptance fixture include a continuous operating year that consumes the agenda, passes real CLI and MCP continuations, and records eligibility, permitted rests and carryovers. This is a composition test for the existing D-12 deliverable. The calendar can leave an approval or construction open across year-end; the retained obligation and its cause are the evidence. Test public mode as recorded observation and refusal, inside the existing firewall.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -16367,1 +16367,1 @@
-| BD-227 | GATE-CEO-E2E-01 | A fresh agent with only `fpline robot-docs`, `questions.toml` and the OrgSpec runs one 10-year, two-system TRK-CEO-01 campaign end to end through the verb registry: every D-41 decision family produces at least one DecisionRecord with DoNothing and its LegalityCheck; the O tier is delegated (D-22); books close every period (GATE-CLOSE-01); the campaign replays from one continuous company state, including one resumed checkpoint and a dated obligation that crosses an epoch; 0 authority writes outside Sim; `fpline gym verify` re-derives every column. Reported against N-SCRIPT and N-LP, never ranked; class `pass` (§52.3) |
+| BD-227 | GATE-CEO-E2E-01 | As §52.3, class `pass`. The existing fresh-agent two-system ten-year run includes one declared continuous twelve-month company trace, scripted at the owning gates from M2 where applicable. Exercise eligible WF-01–10 entry and handoff paths from the agenda and release docket on the same company state, across at least one role handoff and one checkpoint/lost-ACK recovery. Record every due occurrence, closing receipt or still-open disposition and next clock, and verify the next month's balances and the next rate review's right vintage. Include `workflows.toml` with `robot-docs`, `questions.toml` and OrgSpec. At GATE-WF-01 use a pinned ShadowPublic source-year to replay the same continuation/refusal contract with observed and counterfactual branches. No authority is released in Shadow. Keep the qualification, scoring and publication terms of §52.3 |
```

**Confidence** — medium.  
**Category** — robustness.

### R3-cod1-16 · Give the month-12 program verdict a producer outside the completion barrier

**Sections affected** — §55.5 GATE-PROG-01 and §57.5 BD-204, §57.7 early starts, §52.3 producer map.

Round 2 authorizes a month-12 gate record even with missing demonstrations, but the plan still assigns that output to BD-204, a bead with every demonstration as a blocker. Under §57.7 a missing BD-193 or BD-197 prevents the declared producer from starting. Prose says the CI runner records the verdict, but no separately runnable command/producer is assigned. Give the scheduled attempt to a child of BD-097 readiness, with missing evidence a typed input to the attempt. Keep the original month-12 verdict and recompute the acceptance check on the later eligible snapshot rather than carrying a stale PASS over a failure. Also make the owner decision a checked prerequisite at the M3 spending boundary, since early-start rule 7 and M3 task edges otherwise allow activity on BD-204 alone.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -16090,1 +16090,1 @@
-| BD-204 | GATE-PROG-01 | Program gate; see below |
+| BD-204 scheduled review child (depends on BD-097 readiness, independent of demonstration-bead completion) | GATE-PROG-01 | Check the named month-12 evidence cut, including its missing demonstration records. Keep this verdict and the owner's CELL-DEC decision distinct from the candidate's GATE-DLV-02 receipt |
@@ -16130,3 +16130,4 @@
-The CI runner records the gate at the month-12 evidence cut, listing any missing demonstration, even while BD-204
-cannot yet close; M2 stays open until every demonstration exists. If the gate fails, the program is re-scoped before
-any M3 spending. The owner's options are:
+The scheduled gate-runner child emits the month-12 `gtr_` for the frozen cut with any missing demonstration,
+including when BD-204 cannot start. BD-204 consumes the verdict and checks its candidate under §51.10; acceptance
+requires all D-12 demonstrations on eligible evidence. A later evaluation appends a new verdict and preserves the
+month-12 result. On a fail, record the owner's scope decision before any M3 spending. The owner's options are:
@@ -17045,1 +17046,1 @@
-| BD-204 | GATE-DLV-02: the M2 acceptance record and GATE-PROG-01, the month-12 program gate | epic | WP-30 | BD-184, BD-186, BD-188, BD-191, BD-193, BD-192, BD-194, BD-195, BD-197, BD-198, BD-199, BD-200, BD-201, BD-203, BD-234 | Every M2 row in §55.5 meets its acceptance class (`fpline gate check --milestone M2`; §51.10). BD-234's review is class `pass` (PLAN_SPINE §D); BD-202's calibration and BD-203's rank gate are class `record` (on current evidence the pilot stays unranked, D-21); GATE-RB-03 is class `kill`, and GATE-MKT-01 takes its §52.3 class (`kill` once 26 resolutions are counted, `record` below that); GATE-PROG-01 is recorded at the month-12 evidence cut (§55.5) | If there is neither a cited packet (private reader trial) nor a set of counted prospective forecasts, the program is re-scoped before any M3 spending, and M3 spends only on the scope the owner's CELL-DEC decision names. |
+| BD-204 | GATE-DLV-02: the M2 acceptance record | epic | WP-30 | BD-184, BD-186, BD-188, BD-191, BD-193, BD-192, BD-194, BD-195, BD-197, BD-198, BD-199, BD-200, BD-201, BD-203, BD-234 and the scheduled GATE-PROG-01 producer child | Every M2 row in §55.5 meets its acceptance class (`fpline gate check --milestone M2`; §51.10). BD-234's review is class `pass` (PLAN_SPINE §D); BD-202's calibration and BD-203's rank gate are class `record` (on current evidence the pilot stays unranked, D-21); GATE-RB-03 is class `kill`, and GATE-MKT-01 takes its §52.3 class (`kill` once 26 resolutions are counted, `record` below that); GATE-PROG-01's independent month-12 record is retained, with candidate eligibility checked under §51.10 | If there is neither a cited packet (private reader trial) nor a set of counted prospective forecasts, the program is re-scoped before any M3 spending, and M3 spends only on the scope the owner's CELL-DEC decision names. |
@@ -17154,3 +17155,4 @@
-7. **Starting early.** A bead may start as soon as its dependencies are closed, even in a later milestone. A milestone
-   is accepted only through its GATE-DLV bead, which waits for the previous milestone's record (BD-184 waits on
-   BD-108, and BD-204 on BD-184).
+7. **Starting early.** A bead may start as soon as its dependencies close and its registered program authorizations
+   permit the requested scope. For M3 spending the runner also checks the GATE-PROG-01 owner CELL-DEC decision at
+   dispatch; the bounded tracks explicitly outside the ladder follow their own admission rules (§55.10). A milestone
+   is accepted only through its GATE-DLV receipt after the preceding milestone's required record.
```

**Confidence** — high.  
**Category** — robustness.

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
