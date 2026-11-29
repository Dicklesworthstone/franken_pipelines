# Round 2 items routed to P1

<!-- from R2-agy1.md -->
### `R2-agy1-01` — Fix the broken `workflow run` / `wfr_` lifecycle: step correlation, multi-step resumption, closing predicates, and per-lane visibility

- **Plan sections affected:** Part V §44.3 (lines 12693, 12705–12713, 12718, 12721); companion sync in Part I §5.3 (lines 1136–1142)
- **Category:** `architecture`
- **Confidence:** `high`

#### Analysis and rationale
Round 1 introduced `WorkflowCard`s (`WF-01`..`WF-09`), `workflow run`, `wfr_` projections, and `company agenda show` as the backbone for autonomous end-to-end company execution (`GATE-WF-01`, `GATE-ROBOT-02`). As written, the mechanism breaks on four concrete points as soon as any multi-step workflow runs past step 1:

1. **Multi-step resumption is impossible.** Both §5.3 (line 1138) and §44.3 (line 12706) say `workflow run <WF-id> --trigger <record>` *"stops at the first `prepare` or `record` step"*. Every multi-step card (`WF-01`..`WF-09`) has 3–10 sequential `prepare`/`record` steps. Calling `workflow run` again after step 1 finishes will still stop at step 1 unless `workflow run` projects the current `wfr_` state at the pinned anchor and advances from the first **incomplete** step in the caller's lane.
2. **No correlation linkage from downstream `prepare`/`record` writes back to `wfr_`.** Both §5.3 (line 1140) and §44.3 (line 12718) make `wfr_` *"a projection of the authority log keyed by `(WF-id, trigger record)`"*. Yet downstream `prepare` and `record` verbs carry no optional `workflow_ref` (`{wf_id, trigger_id, step_id}`) binding in their body. When two workflows run concurrently on the same system or contract (e.g., two overlapping ILI discovery clocks on one segment in `WF-03`, or two rate events / contract expiries in `WF-02`/`WF-04`), the log projector cannot unambiguously tell which prepared effect or record satisfies step *k* of which `wfr_`.
3. **Missing read verbs and zombie open runs.** §44.3 line 12693 provides only `workflow list` (cards), `workflow show <WF-id>` (card definition), and `workflow run`. There is no `workflow status <wfr_>` or `workflow list --open` to inspect active runs directly, and no explicit do-nothing / declined closing predicate (e.g., a `red_` screen below threshold in `WF-02`, or a declined acquisition in `WF-07`). Without a closing rule for declined triggers, rejected opportunities stay in `company agenda show` forever as zombie open `wfr_` rows.
4. **Missing per-lane filtering on multi-principal `wfr_` projections.** `WF-01`, `WF-03`, `WF-05`, and `WF-07` span multiple principals (`TF commercial`, `TF rates`, `controller`, `chair`, `capital`). Under `INV-SUB-32`, projecting a `wfr_` for one principal must filter steps and clocks behind the caller's walls so restricted steps never leak counts, content, or timing across functions.

Binding `workflow_ref` in the request body (not the idempotency key, preserving §44.4's slot grammar), advancing from the first incomplete step, adding `workflow status <wfr_>` / `workflow list --open`, adding explicit do-nothing/superseded closing predicates, and specifying `INV-SUB-32` lane filtering makes `WF-01`..`WF-09`, `company agenda show`, `GATE-WF-01`, and `GATE-ROBOT-02` executable end-to-end.

#### Proposed diff

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -1136,7 +1136,12 @@
 - `workflow` is a declared utility noun with the verbs `list`, `show` and `run` (§44.3). `fpline workflow run
   <WF-id> --trigger <record>` behaves like `question run` (§3): it runs the read and compute steps at one pinned
-  anchor, stops at the first `prepare` or `record` step and returns that step as a `next_action`, and never runs an
-  `admin` step.
+  anchor from the first incomplete step visible to the caller, stops at the first incomplete `prepare` or `record`
+  step and returns that step as a `next_action` carrying `workflow_ref: {wf_id, trigger_id, step_id}` in its body
+  (never in the idempotency key), and never runs an `admin` step.
 - A `WorkflowRun` (`wfr_`) is a projection of the authority log keyed by (WF-id, trigger record). It shows the done,
   pending and blocked steps and the clocks still running, and it is never an authority object. In the gym it is built
-  from BeliefWorld only.
+  from BeliefWorld only. Projections filter steps and clocks behind the caller's walls (INV-SUB-32), rendering steps
+  owned outside the caller's lane as opaque external dependencies without leaking restricted counts or timings. Every
+  card declares both action-closing records and explicit declined/do-nothing or superseded closing records so a
+  trigger that closes without action leaves the open agenda cleanly.
@@ -12693,1 +12693,1 @@
-| `fpline workflow list [--milestone] [--reader]`; `workflow show <WF-id>`; then `workflow run <WF-id> --trigger <record>` | read; compute | none | GSL | §5.3, §44.3 | M2 |
+| `fpline workflow list [--milestone] [--reader] [--open]`; `workflow show <WF-id>`; `workflow status <wfr_>`; then `workflow run <WF-id> --trigger <record>` | read; compute | none | GSL | §5.3, §44.3 | M2 |
@@ -12705,4 +12705,6 @@
 **Recipe execution [DESIGN].** `question run` and `workflow run` pin one authorized anchor and run only the declared
 read and side-effect-free compute steps, under the caller's principal, walls and budget (D-05). Each stops at the first
-`prepare` or `record` step and returns it as a typed `next_action` with its preconditions, and never runs an `admin`
+incomplete `prepare` or `record` step in the caller's lane and returns it as a typed `next_action` with its
+preconditions (for `workflow run`, binding `workflow_ref: {wf_id, trigger_id, step_id}` in the request body so the
+log projector correlates multi-step concurrent runs without altering the `fpline1:` key), and never runs an `admin`
 step, so an effect or a record always needs the caller's own call and minting stays human (D-01). A workflow's release
@@ -12718,1 +12718,1 @@
-| **Workflows** (§5.3) | `registries/workflows.toml` holds `WorkflowCard`s: trigger kinds, ordered steps (verb, slot bindings, principal role, D-41 record, clock source), release points, closing records, null path, milestone and fixture. `workflow run` follows the recipe rule above; `wfr_` is a projection of the authority log, never an authority object. CI checks every step verb against `verbs.toml` and every clock against the `OB-` kinds | GATE-WF-01 (each milestone from M2); GATE-ROBOT-02 (M4) |
+| **Workflows** (§5.3) | `registries/workflows.toml` holds `WorkflowCard`s: trigger kinds, ordered steps (verb, slot bindings, principal role, D-41 record, clock source), release points, closing records (including explicit declined/do-nothing and superseded outcomes), null path, milestone and fixture. `workflow run` projects `wfr_` at the pinned anchor, runs from the first incomplete visible step, and emits a `workflow_ref`-linked `next_action`; `wfr_` is a lane-filtered projection of the authority log (INV-SUB-32), never an authority object. CI checks every step verb against `verbs.toml` and every clock against the `OB-` kinds | GATE-WF-01 (each milestone from M2); GATE-ROBOT-02 (M4) |
```

---


---

<!-- from R2-cc1.md -->
## R2-cc1-07: No WorkflowCard runs the daily and monthly operating cycle

**Sections affected:** §5.3, the WorkflowCards table (l. 1129), and Appendix H (l. 17969).

**The gap.** WF-01 to WF-09 cover a quarter, rate events, integrity, recontracting, expansion, cold snaps, M&A, filings and decline. The most frequent loop of a pipeline company has no card. That loop runs:
1. nominate and schedule each cycle (§17.3);
2. flow (§13, §23);
3. allocate at commit (§14.6) and close the period with vintages (§14.7);
4. cash out imbalances (§17.3.5);
5. true up the trackers (§19.4);
6. bill (§19.3);
7. close the books (§25);
8. re-enter at allocation when a PPA lands after close.

WF-01 compresses all of this into "monthly `books close` and cash-out". With no card, GATE-WF-01 never runs this chain, and TRK-CEO-01's company cannot show that its revenue line ties to its schedules.

The verbs mostly exist:
- `gasday nomination|schedule|allocation prepare`;
- `gasday imbalance show`;
- `prover balance-close prepare`;
- `books close status`.

Billing and the true-up are added by R2-cc1-03, so this card depends on it. The row follows R2-cod2-01's card grammar.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -1129,1 +1129,2 @@
-| WF-09 | Decline to idle, convert or abandon | `SCN-DECLINE-01` draws, an uneconomic segment, or a conversion offer | `abn_` → §7(b) application draft → ARO in Ledger → depreciation and economic-life proposal in the next `red_` → affected contracts in `rcd_` [DESIGN] | Capital, TF rates, TF commercial | `abn_`; `red_`; ARO postings | M4 [TARGET] |
+| WF-09 | Decline to idle, convert or abandon | `SCN-DECLINE-01` draws, an uneconomic segment, or a conversion offer | `abn_` → §7(b) application draft → ARO in Ledger → depreciation and economic-life proposal in the next `red_` → affected contracts in `rcd_` [DESIGN] | Capital, TF rates, TF commercial | `abn_`; `red_`; ARO postings | M4 [TARGET] |
+| WF-10 | Gas day to invoice | Each gas day's cycle clock; month end; a PPA after close | `gasday nomination prepare` → `gasday schedule prepare` per cycle (§17.3.2) → flow under Console (§23) → `gasday allocation prepare` with Identity I at commit (§14.6) → `prover balance-close prepare` (§14.7) → `gasday imbalance show` and cash-out (§17.3.5) → `tariff tracker true-up prepare` (§19.4) → `tariff bill prepare` (§19.3) → `books close status` (§25); a PPA re-enters at allocation and supersedes the bill with a signed delta [DESIGN] | Scheduler, measurement, TF commercial, controller | binding `alc_`; `imb_`; `tup_`; `bil_`; a closed period | M2, RegCo; Timely-only on the synthetic company at M1 [TARGET] |
@@ -17969,1 +17970,1 @@
-- **Part I, §5.3.** WorkflowCards WF-01 to -09 give the company's recurring work end to end, together with
+- **Part I, §5.3.** WorkflowCards WF-01 to -10 give the company's recurring work end to end, together with
```

**Confidence:** medium. The gap is clear; whether the card should be one or split into daily and monthly cards is a judgment.
**Category:** feature.

---


---

<!-- from R2-cod2.md -->
## R2-cod2-01 · Resume workflows from reconciled step receipts

**Sections affected** §5.3, with registry and acceptance mirrors in §44.3, §44.7 and §52.3 (plan lines 1112–1113, 1140–1142, 1146–1148).

Round 1 gave `workflow run` a first-write barrier and a projection keyed by a trigger, but never defined which durable event satisfies each step. A retry after `prepare` or after a lost acknowledgement can return the same write, mistake someone else's receipt for progress, or advance from a draft that was never applied. A pinned anchor is an invocation boundary. The next invocation needs a fresh, authorized anchor to see a later receipt. The new `record` verb class can also commit typed registrations and memos, so the GATE-ROBOT-02 wording about all authority writes being released effects would reject valid workflow runs. Use existing Trench witnesses, keys and receipts. Test an unrelated receipt, lost ACK, repeat trigger, rejected effect and successful retry under different principals.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -1112,2 +1112,2 @@
-- ordered steps, each giving the registry verb and its slot bindings, the principal role that runs it, the D-41 record
-  it opens or closes, and the source of its clock;
+- ordered steps with a stable step id, verb and typed bindings, owning principal role, predecessor and result references,
+  clock source, and required completion evidence; conditional branches name their predicate and terminal disposition;
@@ -1140,3 +1140,9 @@
-- A `WorkflowRun` (`wfr_`) is a projection of the authority log keyed by (WF-id, trigger record). It shows the done,
-  pending and blocked steps and the clocks still running, and it is never an authority object. In the gym it is built
-  from BeliefWorld only.
+- A `WorkflowRun` (`wfr_`) is rebuilt from the authority log and keyed by world, company, card version and stable
+  trigger occurrence. The trigger pins the card version, and revisions update evidence for the same occurrence.
+  Each invocation pins one authorized
+  anchor and selects the first eligible unfinished step. A later invocation reprojects at a fresh authorized anchor.
+  Progress is derived from records bound to the occurrence and step by their subject, version and receipt: a `record`
+  needs its accepted typed record, and a `prepare` needs the declared release or reconciliation receipt (§6.4).
+  An unresolved delivery returns reconciliation with the original key. Rejection, expiry and a deliberate no-op have
+  explicit dispositions. Only the declared branch's closing records satisfy the card. The projection grants no authority;
+  every principal sees only its authorized slice, and in the gym that slice is built from BeliefWorld.
@@ -1146,3 +1152,5 @@
-- GATE-WF-01 (each milestone from M2: every card due by then runs end to end on `FIX-SIM-1` with certified scripted
-  controllers at every step, spending no LLM tokens) and GATE-ROBOT-02 (M4: a fresh agent carries WF-02 and WF-04 to
-  their closing records) test the cards (§44.7, §52.3) [TARGET].
+- GATE-WF-01 runs every due card on its declared fixture with certified scripted controllers and checks replay,
+  typed write barriers, receipt binding, lost-ACK recovery and the closing evidence of each declared fixture branch.
+  GATE-ROBOT-02 at M4 requires a fresh agent to carry WF-02 and WF-04 to closure with zero unauthorized writes or
+  unchanged retries of refused effects. Explicit authorized `record` calls and released effects use their own receipts.
+  Both are [TARGET] gates (§44.7, §52.3).
```

**Confidence** high  
**Category** architecture


---

<!-- from R2-cod2.md -->
## R2-cod2-02 · Route rate events by jurisdiction and disposition

**Sections affected** §5.3 WF-02 and §19.6/§28.2 references (plan lines 1122).

The new card routes a gas §5 order, a complaint, a settlement comeback and an oil index movement through the same §4 gas test period, refund and settled-state chain. Even within the §4 path, §19.6 and NS-07 distinguish staying, suspension, refund, hearing and settlement. Forcing the chain on all cases teaches the agent to manufacture filings and refunds and makes the workflow gate impossible to interpret. Keep one card and use the owning docket and tariff automata to drive its branch. Exercise a prospective-only §5 disposition, a stayed §4 proposal, a §4 refund case and an indexed oil movement.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -1122,1 +1122,1 @@
-| WF-02 | Rate event, trigger to settlement | DC-R1's earned-return threshold, a §5 order or complaint, a settlement comeback date, or the 1 July index | `red_` → CosShadow interval (§19.7.1) → test period (154.303) → cost of service and rate design → §4 filing-package draft (§28.2) → suspension, then effective subject to refund → settlement with the shipper personas, or hearing → `rfd_` refunds with interest (154.501) → compliance filing → a `Settled` `RC-` state whose moratorium end becomes a `pev_` (§19.6) [DESIGN] | TF rates, chair; regulator and shipper personas in G | `red_` outcome; the `RC-` record's final or settled state; `rfd_`; `dsa_` | M2 with the filing package as a recorded effect; M4 with its rendered draft [TARGET] |
+| WF-02 | Rate event to disposition | DC-R1 threshold, §5 order or complaint, settlement comeback, or 1 July index | Select the rate basis and jurisdiction (§19.6). Gas: `red_` compares file, respond, settle or stay as applicable. A chosen §4 filing enters the gas test-period, design and docket path; suspension, refund exposure, actual `rfd_` and compliance filing follow the docket state. A §5 case follows its own response and prospective disposition. Settlement opens a `pev_` only for an applicable comeback. Oil: run the ceiling and separate PCT screen and record the basis and dated action under the oil lane. [DESIGN] | TF rates, chair; regulator and shipper personas in G | `red_` outcome or oil movement screen, plus the chosen branch's docket, filing or no-action evidence | M2 synthetic gas decision and docket fixture; M4 applicable rendered packages and oil branch [TARGET] |
```

**Confidence** high  
**Category** correctness


---

<!-- from R2-cod2.md -->
## R2-cod2-03 · Prove the recontracting receipt changes the next rate decision

**Sections affected** §5.1 NS-06, §5.3 WF-04 and §37.4 (plan lines 1012–1016, 1124).

The Part I disposition for R1-cod1-07 explicitly left out reconciling the renewal receipt into the next rate review because WF-02 owns that chain. WF-04 ends at a capacity-right update and WF-02 names no dependency on that update, so both cards can pass separately while rates still use the expired position. The M2 scripted fixture can demonstrate the handoff on the existing single corridor, and the M4 smoke run can exercise it across scoped principals. The same test also distinguishes take-up, turnback and unresolved renewal instead of forcing a ROFR match or a short-term sale.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -1012,5 +1012,6 @@
-  cross-epoch action (B7 FINAL D-12). A dated expiry of the same kind on `FIX-SIM-1` runs as WF-04 under GATE-WF-01:
-  the expiry is found, a named synthetic function owns the `rcd_` with its acceptance deadline, RateBasis and capture
-  clause, the chosen renewal or turnback is prepared and compared with doing nothing, and a paused run resumes with the
-  same outstanding decision, deadline and obligations. A fresh agent carries WF-04 at M4 (GATE-ROBOT-02). A renewal
-  that changes branched flows invokes at least the qualified steady limit (B7 FINAL D-15).
+  cross-epoch action (B7 FINAL D-12). The scripted `FIX-SIM-1` workflow finds the expiry, assigns the `rcd_` owner and
+  deadline, cites RateBasis and capture, and compares the chosen action with doing nothing. Resume preserves the same
+  obligations. The reconciled WF-04 capacity-right vintage enters a later WF-02 rate review on the same company log;
+  the review changes the declared input and refuses to use a stale or unresolved right. At M4 a fresh agent exercises
+  the handoff with role-scoped views (GATE-ROBOT-02). A renewal that changes branched flows invokes at least the qualified
+  steady limit (B7 FINAL D-15).
@@ -1124,1 +1125,1 @@
-| WF-04 | Expiry to recontract | A `pev_` expiry, ROFR or evergreen window (§16.4) | B4 position events → turnback forecast → `rcd_` → ROFR match (284.221(d)) → `stp_` for unsold capacity → the posted customer index (284.13(c)) [DESIGN] | TF commercial | `rcd_`; capacity-right updates | M2 fixture (NS-06); M4 case book [TARGET] |
+| WF-04 | Expiry to recontract | A `pev_` expiry, ROFR or evergreen window (§16.4) | B4 position events → turnback forecast → `rcd_` → resolve the eligible renewal, match, rollover or turnback → reconcile the capacity-right vintage → feed that vintage to the next applicable WF-02 review; prepare `stp_` only for eligible unsold capacity and update the applicable customer index [DESIGN] | TF commercial, TF rates at handoff | `rcd_`; capacity-right receipt; next review cites that receipt or records the pending dependency | M2 fixture (NS-06); M4 case book [TARGET] |
```

**Confidence** high  
**Category** feature


---

<!-- from R2-cod2.md -->
## R2-cod2-04 · Require real workflow closure evidence at each milestone

**Sections affected** §5.3 WF-01, WF-05, WF-07, WF-08, WF-09 and workflow substitution rule (plan lines 1121, 1143–1144).

The R1 placeholder rule converts a missing record type, a missing scenario and a missing renderer into the same kind of 'recorded effect'. A missing scenario cannot trigger a card, and an authority-free placeholder cannot establish a RecoveryLink, filing dispatch or deal close. WF-01 also treats `dsa_` as a `SimAct`, although §28 evidence and §6.3 simulated authority are different records. Define branch-level coverage and use the mode's actual evidence. Apply this distinction to permission-granted and no-action branches before those branches can affect the company's books.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -1121,1 +1121,1 @@
-| WF-01 | A quarter in the life | Quarter-start anchor | `company show --brief` → `company agenda show` → weekly C-tier work (posting and `stp_`, credit) → monthly `books close` and cash-out → `rcd_` for every expiry or ROFR window in the next 12 months → the `red_` screen at quarter end → Form 3-Q draft → Report memos to the chair [DESIGN] | TF commercial, TF rates, controller, chair | `drf_` 3-Q and its `dsa_` (in G a `SimAct`); a closed period; memos | M2, RegCo [TARGET] |
+| WF-01 | A quarter in the life | Quarter-start anchor | `company show --brief` → `company agenda show` → weekly C-tier work (posting and `stp_`, credit) → monthly `books close` and cash-out → triage expiries and ROFR windows into WF-04 → the `red_` screen at quarter end → eligible Form 3-Q step → Report memos to the chair [DESIGN] | TF commercial, TF rates, financial controller, chair | Closed period and memos; Form 3-Q draft and its dispatch evidence when the renderer is available, with a separate `SimAct` for a released simulated filing | M2 RegCo commercial/book rehearsal; filing closure when its renderer is due [TARGET] |
@@ -1143,2 +1143,7 @@
-- A step whose record or renderer is not yet built (the §4, §7(b) and §7(c) filing drafts, `rcl_`, SCN-DECLINE-01)
-  stays a recorded effect with no rendered draft, and the card still runs.
+- A fixture and acceptance contract names the enabled branches at each milestone. A versioned simulated filing intent
+  may exercise a docket transition before its renderer ships, with a separate `SimAct` on release. It earns only the
+  declared intent-stage credit. Missing record types, triggers and required renderers stay blocked, with the dependency
+  and due milestone visible. Draft, dispatch evidence and simulation authority are separate records. For WF-05, WF-07
+  and WF-09, declined, lapsed, denied and deferred decisions close on their actual disposition, with construction,
+  integration, abandonment and postings contingent on the corresponding committed events. WF-08 tests each enabled form
+  at its own renderer milestone and routes the July index to WF-02.
```

**Confidence** high  
**Category** robustness


---

<!-- from R2-cod2.md -->
## R2-cod2-12 · Exercise workflows against one company's shared resources

**Sections affected** §5.3 WF-03, §37.4 GATE-CEO-PLAY-01, with §19.7.3, §25 and §27.8 (plan lines 1123, 11100).

R1 accepted a company smoke run, but its requirement to exercise every card once still allows isolated card fixtures or independently funded decisions. That misses the owner's question: whether contract, capital and integrity choices compete for the same cash, financing, people and time over many years. §27 already models the hard leverage covenant and scarce cash. A shared fixture should also let the financing decision see the difference between paying for mandatory work and later, uncertain recovery. Start with one cross-card collision in the M4 smoke contract, using existing records and no ranking requirement.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -1123,1 +1123,1 @@
-| WF-03 | Integrity finding to recovery | An ILI report or a discovery clock (192.933, 195.452) | Pigtrap and Girth evidence → Hoop floor actions (DC-L1; add-only, D-03) → `igp_` → `cpg_` funding → the capitalize-or-expense split (§25) → `rcl_` RecoveryLink (§19.7.3) → PHMSA annual-report draft → the next `red_` carries the spend [DESIGN] | TF integrity, controller, TF rates | `igp_`; `rcl_`; `drf_`; postings | M4, after GATE-HOOP-GEN-01/-02 [TARGET] |
+| WF-03 | Integrity finding to recovery | ILI report or discovery clock (192.933, 195.452) | Pigtrap/Girth → reserve and schedule the Hoop floor (D-03) → `igp_` and `cpg_` funding → capitalize or expense on the booked vintage (§25) → `rcl_` with timing, beneficiary and legal basis (§19.7.3) → applicable annual-report draft and next `red_`. A resource shortfall escalates; prospective recovery never substitutes for funding or releases a floor obligation. [DESIGN] | TF integrity, financial controller, TF rates | `igp_`; postings; `rcl_` or explicit pending/unrecoverable status; applicable report evidence | M4; integrity ranks require the separate GEN gates [TARGET] |
@@ -11100,1 +11100,5 @@
-- every WF card tagged at or before the milestone is exercised at least once;
+- Every due WF card reaches its declared fixture disposition at least once. At M4 also replay one uninterrupted company
+  chain in which a refund or turnback reduces available financing before a mandatory integrity action and an elective
+  FID compete for the same capital (§25, §27.8). Preserve the floor and its clock, apply the dated cash and credit
+  constraints to the elective action, carry the recovery uncertainty to the next rate review, and close the books
+  from the same receipts. Use the M2 expiry-to-rate handoff as the smaller fixture (NS-06).
```

**Confidence** high  
**Category** feature


---

<!-- from R2-cod2.md -->
## R2-cod2-14 · Fix the gym recipe and mode-parity copies

**Sections affected** §3 and §32.2–§32.3, aligned with §6.3–§6.4 and GATE-CORE-04 (plan lines 719–721, 10252–10254, 10258–10260).

R1-cod1-08 corrected NS-11 and the authority core. The gym still requires byte-identical wire calls even though the trusted adapter must bind world-specific keys. It also says every effect is released, including in Shadow where no minter exists. Separately, §3 says minting stays human-only without its live qualifier. Use the existing shared lifecycle and alias the test to GATE-CORE-04. The authority routing needs to be taught consistently because this is the agent's normal entry point.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -719,3 +719,3 @@
-preconditions. CI rejects a recipe that contains an `admin` step. An effect or a record therefore always needs an
-explicit call by the caller, and minting stays human-only (D-01). Recipes run under the caller's principal, walls and
-budget (D-05) [DESIGN].
+preconditions. CI rejects a recipe that contains an `admin` step. The caller explicitly invokes each `prepare` or
+`record`; the mode's release rules are in §6.3. Recipes run under the caller's principal, walls and budget (D-05).
+[DESIGN]
@@ -10252,3 +10252,3 @@
-GATE-GYM-VERB-01 runs one scripted agent against `Sim{Auto}`, `Sim{SimHuman}` and `ShadowPublic`: verb calls must be
-byte-identical; only outcomes differ [TARGET; MOR P06 C3]. End-to-end autonomy is true in simulation and safe in
-reality because only the minter changes. [DESIGN]
+GATE-GYM-VERB-01 is the gym alias of GATE-CORE-04. It compares canonical intent and result/refusal schemas
+across the registered adapters, after trusted world and deployment fields are bound and normalized (§6.3–§6.4).
+Minter, simulated actuation and clock follow the table above. [DESIGN; TARGET]
@@ -10258,3 +10258,3 @@
-Every effect in every world follows Proposed → Prepared → Released(token) → Dispatched → Observed/Reconciled. Every
-effect digest and token binds its world; presenting a gym token to a non-gym effect fails with FPLINE-REF-305
-`WorldMismatch` (§6). [DESIGN; MOR P06 C3]
+Use the common effect automaton in §6.4. Gym release applies in the simulated world; Shadow effects take the
+registered counterfactual branch because Shadow has no minter. Effect digests and tokens bind their world; a token
+presented in another world fails with FPLINE-REF-305 `WorldMismatch`. [DESIGN; D-01]
```

**Confidence** high  
**Category** correctness


---

<!-- from R2-cod2.md -->
## R2-cod2-17 · Measure reviewer effort over every assigned draft

**Sections affected** §2 BET-13 and its test in GATE-WORK-01 (§52.3) (plan lines 701).

The release-ready rate and timing metric adopted in R1 can reward an arm that sends only easy drafts to final review, or makes reviewers spend time on rejects that disappear from the time denominator. Shadow also has no release token, so a Shadow approval cannot stand in for actual release. Compare the same preregistered tasks through a common, blinded acceptance standard and count reviewer effort from triage through the last allowed attempt. Keep the existing half-time and release-ready targets. Require coverage parity with the hand arm before claiming savings.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -701,1 +701,1 @@
-| BET-13 | **Prepare-and-release compresses the work.** Agent-prepared drafts of recurring regulatory, commercial and accounting work reach release with much less human time than the same work prepared by hand [HYP]. | In registered private reader trials and Shadow round trips, the release-ready rate (drafts released with no substantive edit in the `dsa_` diff) is below 0.5, or median reviewer minutes per released draft are not below 0.5× the hand baseline on the same tasks [TARGET]. The baseline tasks and reviewers are fixed in the registered `rdt_` trial before any agent draft is seen. | GATE-WORK-01 | M2 (Form 2 or 6 drafts, Page 700); M4 (packets) |
+| BET-13 | **Prepare-and-release compresses the work.** Agent-prepared recurring drafts reach the acceptance standard with much less human time than hand drafts [HYP]. | Pair every preregistered task with its hand control and randomly order blinded review. The bet fails if fewer than 0.5 of all assigned agent tasks are release-ready without substantive edits, the agent's completion rate at the common acceptance standard is below the hand arm's, or median total reviewer minutes per assigned task are not below 0.5× the hand arm [TARGET]. Count triage, correction, rejection, retries and time to the common cap for timeouts. Shadow records reviewer disposition and edit diff as trial evidence; actual releases require their own authority and dispatch records. | GATE-WORK-01 | M2 (Form 2 or 6 drafts, Page 700); M4 (packets) |
```

**Confidence** high  
**Category** changed-feature


---

<!-- from R2-cod2.md -->
## R2-cod2-20 · Point thesis summaries to the amended integrity and transfer rules

**Sections affected** §1.4 finding 5 and §2 BET-07/BET-12 (plan lines 561–566, 695, 700).

The sync updated NS-05 and §31.4 for AM-12 but left BET-12's generic point τ trigger, so a reader can withdraw integrity ranks in the registered inconclusive zone. The thesis's generic eight-agent transfer claim also invites benchmark padding after AM-04, and BET-07 turns a six-month inconclusive window into a lifetime ban. Put the full qualification criteria and the disposition in the owning gates.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -561,6 +561,3 @@
-- **A validity coefficient caps every transfer sentence.** Spearman ρ between gym and real-lane forecast ranks on
-  matched questions must reach ρ ≥ 0.5, with a lower 90% bound above zero, over at least eight agents [TARGET]. At
-  eight agents the interval binds hardest: about 0.672 in the Bonett–Wright illustration, and ρ = 0.5 first passes at
-  14 agents [HYP; D-26 sizing]. Even then, transfer wording is allowed only for that forecast family. Management,
-  operational and integrity policies stay conditional on the simulated worlds [TARGET; B7 FINAL D-26;
-  GATE-GYM-VALIDITY-01].
+- **The reality lane qualifies transfer wording for matched forecast families.** GATE-GYM-VALIDITY-01 uses only the
+  frozen candidate roster under D-26 and R1 AM-04 (§36.5); reference-only arms do not enter the claim. Management,
+  operations and integrity results stay conditional on their simulated worlds. [DESIGN]
@@ -695,1 +692,1 @@
-| BET-07 | **Some gym skill transfers, and we can say how much.** Gym forecast ranks predict real-lane forecast ranks on matched questions (D-26). | After six months of prospective registrations, every matched family has ρ < 0.5 or a lower 90% bound ≤ 0, so no transfer wording is ever allowed. | GATE-GYM-VALIDITY-01 | M4 |
+| BET-07 | **Some gym forecast skill transfers, and we can say how much.** Gym forecast ranks predict real-lane forecast ranks on matched questions (D-26). | If no eligible family clears its registered T8 contract (§36.5), withhold transfer wording for that window. Report an inconclusive panel separately from evidence against the preregistered effect. | GATE-GYM-VALIDITY-01 | M4 |
@@ -700,1 +697,1 @@
-| BET-12 | **Integrity policy can be ranked, but only model-conditionally.** Calibrated synthetic defect populations rank fixed integrity policies stably across structurally different generators (D-25, D-33). | GEN-01 misses the frozen PHMSA Part F rates by more than ±30% after two calibration rounds, or any pair of qualified generator families has Kendall τ < 0.2 (integrity ranks are withdrawn from every channel), or KILL-HOOP-1 finds any floor violation. | GATE-HOOP-GEN-01; GATE-HOOP-GEN-02; KILL-HOOP-1 | M1 (floor); M4 |
+| BET-12 | **Integrity policy can be ranked, but only model-conditionally.** Calibrated synthetic defect populations rank fixed integrity policies stably across structurally different generators (D-25, D-33). | GEN-01 misses its registered calibration after the allowed rounds, KILL-HOOP-1 finds a floor violation, or the frozen roster fails the GEN-02 compatible-τ rule (§31.4, R1 AM-12). GEN-02's inconclusive and withdrawal dispositions follow the owning rule. | GATE-HOOP-GEN-01; GATE-HOOP-GEN-02; KILL-HOOP-1 | M1 (floor); M4 |
```

**Confidence** high  
**Category** cut/merge


---

<!-- from R2-cod2.md -->
## R2-cod2-21 · Separate buyer interest from the month-12 continuation gate

**Sections affected** §2 BET-02/BET-03 and §55.5 GATE-PROG-01 (plan lines 684–685, 691).

BET-03 predicts external citation, but under the current falsifier it survives with zero reviewer interest whenever a forecast set resolves. The private reader trial tests willingness to cite, a useful signal with a narrower claim. The integrated program gate also requires the cross-epoch decision fixture and auditable packet, which the §2 introduction omits. Name the reader result and actual adoption separately while retaining the forecast arm of the program decision.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -684,2 +684,2 @@
-if it falls, Part III's build order (D-39) and the gym's scoring unit (D-41) are revisited by ADR. BET-02 and BET-03
-together decide the month-12 program gate. All bets are [HYP]; all thresholds are [TARGET].
+if it falls, Part III's build order (D-39) and the gym's scoring unit (D-41) are revisited by ADR. GATE-PROG-01 in §55.5
+owns the month-12 continuation decision. All bets are [HYP] and their thresholds are [TARGET].
@@ -691,1 +691,1 @@
-| BET-03 | **A cited screen has a reader.** Someone outside the project will cite a Ratebase packet in a dated decision (`OPEN-RB-ADOPTION`). | By month 12, no reviewer in the reader trials (private under the D-12 default) would cite a packet in a dated decision, and no counted forecast set has resolved. | GATE-RB-02; GATE-PROG-01 (part 1) | M1–M2 |
+| BET-03 | **A cited screen has a reader.** A reviewer will judge a Ratebase packet worth citing in a dated decision. Actual outside use is tracked under OPEN-RB-ADOPTION. | Apply the GATE-RB-02 reader criterion to the registered private trial. A miss falsifies the reader bet for that trial. A resolved forecast set can satisfy the separate program-gate branch (§55.5). | GATE-RB-02; GATE-PROG-01 (part 1, reader branch) | M1–M2 |
```

**Confidence** high  
**Category** correctness


---

<!-- from R2-cod2.md -->
## R2-cod2-22 · Apply the M0 licence prerequisite in the thesis ladder

**Sections affected** §1.5 ladder summary; §29.2, §54.2 OPEN-001 and Appendix H.3 (plan lines 612–613).

R1 P4 explicitly rejected 'no M0–M2 gate waits' because the licensed asupersync and fsqlite dependencies remain. Appendix H.3 puts OPEN-001(b) before BD-001. The compressed Part I ladder retained a blanket claim that no M0–M5 acceptance waits on the owner, which could send an implementation agent into a covered build on the assumption that dependency independence settled it. Reference the binding owner decision and maintain the separate build dependency firewall.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -612,2 +612,2 @@
-frankensim, FA, an EBB archive or operator data. Each owner-only item runs on a recorded default that never widens what
-the system may do, so no M0–M5 acceptance waits on the owner (D-12).
+frankensim, FA, an EBB archive or operator data. The recorded D-12 defaults apply, including OPEN-001's pre-BD-001
+licence decision and permission requirements for covered use (§54.2).
```

**Confidence** high  
**Category** correctness

