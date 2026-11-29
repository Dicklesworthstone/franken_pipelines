# Round 4 review — cod2

## 1. Self-containment

I ranked the 235 §57 rows by whitespace-delimited words in **Acceptance + Notes**, then by bead ID, and took the first ten. I followed references in the assembled plan and treated an explicitly named upstream output as an available input to the implementation. The test is whether the plan fixes the required behaviour and acceptance evidence for a fresh implementer. Data capture can be part of the bead. BD-154 is checked only for its non-statistics conformance responsibilities.

| Bead and assembled line | Words | Implementable from the plan alone? |
|---|---:|---|
| BD-140, L17214 | 8 | **Yes.** §16.3 gives the state transitions and §16.5 defines the per-segment/day conservation and parent-lineage invariants. §52.3 and §57.2 fix the trial count and logged result. |
| BD-150, L17234 | 8 | **No for the intended acceptance proof.** An implementation that rejects every token passes the literal negative-only gate. The plan needs a verified same-world control and negatives derived from it by changing the world binding. See R4-cod2-05. |
| BD-101, L17142 | 13 | **Yes.** §6.5 lists all ten flags and directs the golden and static checks. §44.2 defines the envelope and §52.3 defines GATE-CORE-02. The test can enumerate the registered schemas and treat a missing field as failure. |
| BD-064, L17055 | 14 | **No for reproducible capture.** §19.8.6 and §51.3 identify the carriers, years and two unresolved cells. The appointed order/accession, appendix/row and source-byte identity for each cell are missing from the plan. The capture needs a manifest that downstream agents can replay. See R4-cod2-06. |
| BD-025, L16980 | 15 | **Yes.** §39.5 gives the projection/rebuild boundary, §40.2 states the eligible pin and §52.4 supplies the integration and deterministic-runtime contract. The KILL-FSQL path is explicit. |
| BD-089, L17110 | 16 | **Yes.** §19.6 and §19.8.6 establish basis, vintage, period and movement scope, and list the ceiling cases and rounding. The bead provides the M0 enum and exact money tolerance. |
| BD-017, L16967 | 17 | **No for a standalone closure.** §38, §43.5 and §47.2 name schema fragments. The bead leaves the minimum compiled registry set and what makes its initial goldens pass implicit. BD-049 owns populating the source catalogue, which a generic “first registries” test could accidentally require already. See R4-cod2-04. |
| BD-122, L17175 | 17 | **No for independent reproduction.** §14.10 gives the signed formula, Dth basis and source types. E104 reports the bound, but supplies no frozen filer-year/tariff/determinant manifest or per-case expected residuals. A cohort can be selected after seeing the results. See R4-cod2-06. |
| BD-154, L17238 | 17 | **Yes for the sampled non-statistics scope.** §30.7 and §30.10 define the step and conformance suite, with a named seeded causality fixture and a defined protocol surface from BD-147. |
| BD-179, L17283 | 17 | **No for a unique closure predicate.** Renaming necessarily moves identity fields. §17.3.7 specifies inverse-mapped comparisons for the scheduler, but the row gives no normalization or equality contract for packet provenance, filer aggregates and per-row retention output. See R4-cod2-07. |

**Result.** Five sufficient, five with a specific implementation or verification gap. These are checks on the plan text. The generated tracker context packs have yet to demonstrate the stronger §57.1 standalone claim.

## 2. Dependencies and orphan scan

Command run from the workspace root, with exit 0:

```sh
python3 -I planning/review/R1-sync-sims/dag_check.py planning/draft/P8_delivery_milestones_beads.md
```

The checked draft matches the R3 P8 snapshot byte for byte. The script found 235 rows, no parse problems or unknown IDs, 583 written edges and 52 import edges (635 total). Both Kahn runs consumed 235/235, with zero cycles, BD-001 as the only root and a longest chain of 44 beads. The milestone closure sizes, excluding their root beads, are 101 / 176 / 197 / 212 / 220 / 222 / 226. M0–M2 had no firewall hits. M3 onward includes BD-145, BD-196 and BD-214 as specified in §57.6. The script checks edges encoded today. §52.3 GATE-GATE-01 must still check gate-stage and future child edges.

I reversed the dependency edges including rule 9, enumerated every bead with zero consumers, and checked §55.1–§55.10 and the named owner lanes. BD-067, BD-068 and BD-069 are also outside the seven acceptance closures. Each feeds another bead.

| Terminal bead | Milestone acceptance and consumer |
|---|---|
| BD-056 | Outside every acceptance closure by §55.10. Its conditional consumer is a caller using the approved keyed input path. The default refusal is part of the client contract. |
| BD-070 | Outside every acceptance closure. §50.4 assigns the probe to OPEN-DATA-9 under OPEN-EBB-HARVEST. BD-070 should send its archive result to that decision without treating history depth as new boundary qualification. See R4-cod2-09. |
| BD-071 | Outside every acceptance closure. GATE-DATA-04 consumes archive health evidence in the optional lane. BD-103 explicitly assigns the EBB parser's fuzz check here, but BD-071 does not require it. See R4-cod2-08. |
| BD-225 | Outside every base closure. The separate partner intake/release in §55.8 consumes its GATE-OT-01 PASS. BD-226 can record a pending, unsigned or unqualified partner without waiting on BD-225. |
| BD-228 | Outside M6 acceptance. §55.9 consumes its publication disposition. No assessment of its publication criteria here. |
| BD-231 | M6 acceptance root. Its output is the GATE-DLV-06 receipt. |

**Result.** Five graph sinks outside milestone closures, all with a named optional consumer or disposition. Zero unexplained orphans and one missing optional acceptance assertion. The new BD-235 has an explicit consumer in BD-204. Keeping its input edge to BD-097 alone is correct for a dated verdict that can list unfinished demonstrations.

## 3. Architectural justification

I drew eight without replacement using Python `random.Random(4).sample(pool, 8)`, where `pool` was the sorted union of D IDs in §D and FINAL with D-21–D-26 and D-33 excluded (35 candidates). I checked the effective decision and its owning plan sections for a paragraph of reasoning.

| Draw | Why and where | Result |
|---|---|---|
| D-16 | §13.10 explains why length tracking rounds at diameter changes, why fixed-point parcels avoid mesh smearing, and why continuous water-hammer solving is too costly for normal steps. | Pass |
| D-20 | FINAL D-20 and §35.1–§35.3 explain why a source-reading agent with an observable seed defeats in-process custody, and why truth, scorer and entropy require a process boundary. | Pass |
| D-07 | §8.1 explains why the evidence order cannot represent a regulator act and why giving contractual MDQ a forecast-style uncertainty term would misrepresent the act. | Pass |
| D-32 | §D D-32 gives the name-collision failure faced by an installing agent. §42.1 explains the distinct accounting and authority-log names, including the failure mode in the worked sibling. FINAL D-20 records the B7 name recheck. | Pass |
| D-42 | §27.1 relates route and cost overruns to downside in the build multiple. §§27.5 and 27.9 explain why approvals, diligence and who keeps each synergy matter to the decision. These are stated motivations with source evidence and explicit hypotheses. | Pass |
| D-05 | §6.10 explains the conduit a common principal would create when transmission context can inform affiliate marketing. It ties functions, memory isolation and approved channels to that failure mode. | Pass |
| D-03 | §6.8 gives the rejected scalar alternative and the concrete loss of a concurrent evaluation or restriction-and-notice duty. §22.10 shows why a model's elective ranking must preserve each source-bound obligation under resource contention. | Pass |
| D-36 | §16.3 derives the local conservation check from the right tree and distinguishes path entitlement from segment capacity. §§17.3.2 and 17.3.7 explain cycle-specific scheduling and why nondiscrimination is a relational check. | Pass |

**Result.** Eight of eight have a paragraph of why in the plan. No §D change is proposed.

## 4. Steady state

I diffed each matching Part in `planning/draft/.assembly-r2/` and `planning/draft/.assembly-r3/` with `diff -U 2`. The assembled plan matches the R3 assembled snapshot (SHA-256 `1536f55e6b7e1e1b56f08855e44256c9a2cfd018a3b7b20b0463433117c42309`). Counts below include all physical lines in Part diffs, including blank lines and history. The classification describes the non-statistics change in the Part. A changed executable predicate, authority path, record identity, producer or acceptance branch is structural. A synchronized mirror, index or historical note is marginal.

| Part | Hunks | Added / removed | Class | Basis |
|---|---:|---:|---|---|
| P0 | 2 | 5 / 3 | marginal | Indexes ReaderTrial and records the scoped precedence of existing lead rulings. |
| P1 | 9 | 91 / 68 | structural | Trigger and occurrence identity, step readiness, shared origins and dated committing branches turn the cards into an execution contract. |
| P2 | 34 | 175 / 119 | structural | Stable request versus effect digests, atomic information-request successor, authenticated posting visibility and authorized Shadow outcomes change state transitions. |
| P3a | 12 | 39 / 24 | structural | Valve choking and fuel integration change computed results. Gate aliases and appendix links are marginal mirrors. |
| P3b | 20 | 83 / 63 | structural | Stage-wide firm protection, agreement-grain billing, PPA and ratecase/action semantics change scheduling or committed records. |
| P3c | 12 | 76 / 52 | structural | Floor-trigger and edition handling plus deterministic fixture and reporting-volume corrections change required outcomes. |
| P3d | 18 | 73 / 32 | structural | Separates authenticated filing acts from drafts and binds close/capital actions to independently evidenced outcomes. |
| P4 | 26 | 74 / 76 | structural | Durable step/resume, scoped aliases and retired-release replay change externally visible behaviour despite a small net line decrease. |
| P5 | 18 | 138 / 85 | structural | Operation families, typed workflow handoffs, docket affordances and cross-cluster transport binding change the executable interface. |
| P6 | 23 | 103 / 85 | structural | Harvest admission, scope-bearing records and supported availability intervals change which data can enter or be used. |
| P7 | 37 | 96 / 82 | structural | Subject-bound gate proofs, invalidation, stage and fallback checks change what can qualify. |
| P8 | 51 | 125 / 107 | structural | BD-235, independent stage producers and unqualified-partner fallback change the closure paths. |
| P9 | 22 | 115 / 51 | marginal | Technical mirror corrections, worked-example synchronization and H.8 history. The corresponding executable contracts live in the owning Parts. |
| **Total** | **284** | **1,193 / 847** | **11 structural, 2 marginal** | Part-level classification. |

**Operability trace.** I checked the owners against the corresponding R3 dispositions and the sync report. The static happy path now has an entitled starter from `company agenda show`, a version-pinned occurrence, a bounded run, lifecycle status and authority-dependent continuation. WF-04 renewal/turnback and WF-02 ratecase use separate authenticated disposition and effective evidence. WF-05 sanction, WF-07 offer and WF-09 disposition likewise distinguish their own receipts from in-service, closing or authorization evidence. WF-08 uses separate draft and act evidence. WF-10 binds the agreement for each bill and preserves the independent close and PPA path. Shadow can navigate a visible `wfr_` or `eff_` and an observed, counterfactual or analysis-only branch. The round-3 fixtures cover wrong receipts, repeat triggers and delayed effectiveness. A direct domain submission that omits the origin, an eligible rejected-effect retry, and some docket/record handoffs still require the repairs below. This was a static document trace.

**Verdict.** Non-statistics steady state remains open. The R3 diff changes executable or acceptance semantics across most Parts, and R4 still finds structural gaps in dispatch, retry and verification. H.9's unchanged high-level outline is compatible with that verdict. D-21–D-26, D-33 and AM-01–AM-35 remain in the assigned statistics lane.

## Ranked changes

Proposed mechanisms are [DESIGN]. Proposed test criteria are [TARGET].

### R4-cod2-01 — Bind the workflow origin at the domain write boundary

**Classification** structural · **Category** architecture · **Confidence** high

**Affected sections** §5.3, §6.4, §44.4 and §52.3 GATE-WF-01

Round 3 gives each shared event one domain key and requires its workflow origin in the evidence selector, but §6.4 makes the origin optional on an ordinary domain call. A scheduler can prepare the WF-10 cycle under its canonical key before anyone runs the card. The resulting receipt has no origin. On resume, the card cannot consume it and submitting the same key with an origin produces 560. The direct-vs-nested card tests both start inside the recipe and can miss this case. The owning handler must bind an origin before hashing, using the same slot resolver whether callers arrived through the agenda, CLI, MCP or an allowed delegate. Keep §6.4 as the owner of request normalization.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -1415,4 +1415,8 @@ §6.4 — workflow origin in the canonical request
-An optional `workflow_ref: {wf_id, occurrence, step_id}` in a `prepare` or `record` request names the registered
-owner of the operation and has no key slot. Calls triggered directly or nested under a parent reuse the canonical
-child occurrence, reference and key (§5.3). The parent consumes the child's declared evidence only as entitled.
-Changing the owning reference under the same key is 560.
+Every `prepare` or `record` for a workflow-owned operation binds one canonical `workflow_ref: {wf_id, occurrence, step_id}`.
+The registered domain handler resolves it from the authorized operation slot, including its stable dated occurrence,
+before admitting a request. Direct and nested invocations and permitted delegates use the same resolver. A supplied
+reference must match the registered origin. On replay use the origin frozen at admission, then compare the canonical
+request digest. An omitted reference can be filled only when the resolver proves a unique authorized origin. Otherwise
+return a blocked dependency and any authorized bound continuation before claiming the key. Calls for standalone slots
+may omit the reference. Downstream consumers read the origin and receipt only as entitled (§5.3). A changed owning
+reference under the same key is 560. The reference has no extra key slot.
@@ -15419,1 +15423,1 @@ §52.3 — GATE-WF-01 shared-origin fixture
-| GATE-WF-01 | §5.3, §44 | K · workflow cards run end to end | Every due card on its declared fixture, using certified scripted controllers; test success, a refused handoff, lost-ACK recovery, an unrelated receipt, a repeated trigger and a rejected effect with its retry; plus a pinned `ShadowPublic` source-year fixture replaying the same continuation and refusal contract with observed, counterfactual and analysis-only branches. Cover fresh-context start and resume, direct and nested WF-10 in both arrival orders (including an opaque cross-lane dependency), both resume orders for the shared WF-06 credit and WF-03 report, an unrelated same-subject receipt, an unready predecessor, release before effective vintage, `ConfirmedNotApplied`, a decline with an outstanding floor clock, stale g0, and an information request with an atomic answer | Every step verb resolves in `verbs.toml`; no card has an `admin` step; the run starts from the card's trigger, and every `prepare` or `record` step stops and hands off to the eligible principal, who acts under its own authority (release in G is by the sealed approver; no authority is released in Shadow); every clock is a registered `OB-` kind and survives a retry; a receipt binds only its own step, lost ACK is reconciled by key, a repeated trigger or retried handoff creates no duplicate effect, and a refused handoff earns no successful completion credit. Require one origin per shared event, one bill per agreement and one child completion across both arrival orders. A dependent changed-state edge waits for applied and effective evidence, and an `fc_` satisfies only a declared forecast edge. Verify that a PPA preserves unrelated agreements and the old close receipt. An unresolved or unavailable producer for a due branch keeps the gate open. Any terminal branch requires its declared closing evidence; the completed trace replays byte-identically; no LLM tokens spent | Each milestone from M2 (M2 child of BD-201; per-milestone producer child at M3–M6 decomposition), class `pass` | The card is marked unrunnable, and a non-empty list at review is a plan defect that keeps this gate open |
+| GATE-WF-01 | §5.3, §44 | K · workflow cards run end to end | Every due card on its declared fixture, using certified scripted controllers; test success, a refused handoff, lost-ACK recovery, an unrelated receipt, a repeated trigger and a rejected effect with its retry; plus a pinned `ShadowPublic` source-year fixture replaying the same continuation and refusal contract with observed, counterfactual and analysis-only branches. Cover fresh-context start and resume, direct and nested WF-10 in both arrival orders (including an opaque cross-lane dependency), both resume orders for the shared WF-06 credit and WF-03 report, an entitled direct domain prepare without a workflow reference before card resume (one bound origin and receipt), an ambiguous direct call (unclaimed key), an unrelated same-subject receipt, an unready predecessor, release before effective vintage, `ConfirmedNotApplied`, a decline with an outstanding floor clock, stale g0, and an information request with an atomic answer | Every step verb resolves in `verbs.toml`; no card has an `admin` step; the run starts from the card's trigger, and every `prepare` or `record` step stops and hands off to the eligible principal, who acts under its own authority (release in G is by the sealed approver; no authority is released in Shadow); every clock is a registered `OB-` kind and survives a retry; a receipt binds only its own step, lost ACK is reconciled by key, a repeated trigger or retried handoff creates no duplicate effect, and a refused handoff earns no successful completion credit. Require one origin per shared event, one bill per agreement and one child completion across both arrival orders. A dependent changed-state edge waits for applied and effective evidence, and an `fc_` satisfies only a declared forecast edge. Verify that a PPA preserves unrelated agreements and the old close receipt. An unresolved or unavailable producer for a due branch keeps the gate open. Any terminal branch requires its declared closing evidence; the completed trace replays byte-identically; no LLM tokens spent | Each milestone from M2 (M2 child of BD-201; per-milestone producer child at M3–M6 decomposition), class `pass` | The card is marked unrunnable, and a non-empty list at review is a plan defect that keeps this gate open |
```

### R4-cod2-02 — Define the retry edge for a rejected preparation

**Classification** structural · **Category** correctness · **Confidence** high

**Affected sections** §6.4 and the §5.3/§44.3 continuations exercised by GATE-WF-01

GATE-WF-01 now requires a rejected effect and retry. Same-key replay correctly returns the rejected status, but the owning successor rule omits Rejected. Incrementing the generation without an eligible writer transition also fails. For a request rejected before release, a family can explicitly allow a changed submission after remediation while preserving the old rejection and its obligations. This gives the fixture an executable path and preserves the need for reconciliation after any dispatch.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -1407,4 +1407,9 @@ §6.4 — predecessor policy
-A successor requires the named current predecessor in the same slot and an atomic compare-and-transition. A
-family's registered policy can permit replacing a pending, withdrawn, expired or refused preparation in an open
-business window. A released, dispatched, receipted or indeterminate predecessor cannot take this edge. Use
-reconciliation or a separately keyed compensating effect where applicable. FA slot keys (§25) use the family `fa.<slot_kind>` with the book in the scope, for example
+A successor requires the named current predecessor in the same slot and an atomic compare-and-transition. A
+family's registered policy can permit replacing a pending, withdrawn, expired or refused preparation in an open
+business window. It may also permit replacement of a `Rejected` preparation when the registered rejection
+disposition allows remediation, the repaired inputs are supplied, and the writer verifies there was no release or
+dispatch intent. Atomically preserve the rejection evidence and open obligations and admit the newly reviewed g+1
+submission under the same workflow origin. A permanent rejection may close only its declared terminal branch.
+A previously released, dispatched, receipted or indeterminate predecessor, including `ConfirmedNotApplied` after a
+release, requires its declared reconciliation or separately keyed repair path. FA slot keys (§25) use the family
+`fa.<slot_kind>` with the book in the scope, for example
```

### R4-cod2-03 — Return a callable action at each eligible record and docket handoff

**Classification** structural · **Category** ergonomics · **Confidence** high

**Affected sections** §44.2–§44.5 and §52.3 GATE-WF-01

The generic recipe rule stops for a record, yet the ready-state continuation table offers only check or prepare. A WF-01 report boundary can therefore have two incompatible renderings. The same table treats current preparations as a wait even for an eligible interactive reviewer in the Live release docket. The registry already provides versioned typed actions and an interactive admin surface. Give handoffs an explicit disposition and require the subsequent principal to re-read them under their own session. A fresh agent should be able to wait or resume from that status, without inferring an admin command or passing credentials.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -13211,2 +13211,2 @@ §44.3 — one typed action renderer
-**Effect continuations [DESIGN].** At a workflow write boundary, status and the release docket use the same authorized
-actions based on §6.4's caller-visible state:
+**Workflow and effect continuations [DESIGN].** Workflow boundaries, status and the release docket use one typed
+action renderer (§44.2). Generate a bound invocation only for the active principal's eligible surface and mode.
@@ -13216,2 +13216,4 @@ §44.3 — ready, review and pending states
-| Ready, draft absent | Bound `check` or `prepare` |
-| Current preparation or pending delivery | Authorized status plus a wait-for-visible-outcome reason |
+| Ready `record` step | Bound `record` invocation with its typed input, request key and workflow reference |
+| Ready `prepare` step, draft absent | Bound `check` or `prepare` with its typed input, request key and workflow reference |
+| `Prepared` | Authorized status and a wait-for-review reason for agent callers. The entitled interactive Live reviewer receives the current `eff_`, expected digest and separately bound §6.4 approval or review action after re-reading the docket in their own session. In Gym the sealed environment supplies the disposition |
+| Released or pending delivery | Authorized status plus a wait-for-visible-outcome reason and the eligible workflow resume or status action |
@@ -13225,2 +13227,3 @@ §44.3 — admin stays on the interactive surface
-or eligible `AgentOfficer`, with approver queues hidden (INV-GYM-06). Live approval or review requires §45.6's
-interactive credential. Shadow's 305 returns `workflow status <wfr_>` or `effect status <eff_|key>` only for an
+or eligible `AgentOfficer`, with approver queues hidden (INV-GYM-06). For an entitled interactive Live reviewer,
+render admin actions only in the interactive approval surface under §45.6. Agent CLI and MCP render only the
+authorized wait or status path. Shadow's 305 returns `workflow status <wfr_>` or `effect status <eff_|key>` only for an
```

### R4-cod2-04 — Make each bead's context pack a closed input and acceptance contract

**Classification** structural · **Category** architecture · **Confidence** high

**Affected sections** §57.1, §57.6 and BD-017

The context pack lists gate and registry identifiers, but these are only pointers to inputs such as an oracle accession, schema, comparator or output of a predecessor. It even directs all D IDs to FINAL, which omits binding entries such as D-16 and D-27. BD-017 illustrates the cost: the initial parser can either wait for the complete Survey catalogue produced by its descendant or claim green on a self-selected set of fixtures. Import-time validation should resolve the owning clauses and distinguish existing pinned inputs from typed outputs that named prerequisites will produce. This reduces repeated context in the bead rows and gives an importer a failure condition before work is scheduled.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -16889,6 +16889,8 @@ §57.1 — generated bead context
-- **Notes.** The reason for the bead and the context it needs to stand alone. A bead must be implementable from its
-  row and the files it names, without reading this plan. The importer makes this mechanical (§57.6 step 4): each issue
-  carries a generated context pack with the `gates.toml` row (generated from §52.3) for every gate id the row cites,
-  the FINAL §D entry and change-log row behind every D- and F-id, the REGISTRIES row for every refusal code, verb and
-  crate it names, and §57.2.
-
+- **Notes.** The reason for the bead and the context it needs to stand alone. The importer generates a context
+  pack with the owning gate stage (§52.3), the applicable §D clause resolved under §0.8, referenced registry and
+  section anchors, and §57.2. For each acceptance case include its input role, required schema, fixture locator
+  and digest or the named predecessor output that will supply it, plus the comparator and expected disposition.
+  A capture bead names its source-selection rule and manifest schema. An owner-gated input carries its decision
+  and default path. At import (§57.6 step 4), unresolved required selectors, placeholders with no owning
+  producer, and fixtures that cannot be anchored to a repository artifact or a pinned source block the row.
+
@@ -16967,1 +16969,1 @@ §57.3 — BD-017
-| BD-017 | `fpline-registry` loader and the first registries: units, bases, calendars, tolerances, sources, and skeletons for refusals and verbs | task | WP-01 | BD-013 | `registry-check` green; golden registry tests pass | Registries are data, and the plan's tables render from them (INV-DATA-03). |
+| BD-017 | `fpline-registry` loader and the first registries: units and bases (§38), gas-day calendars (§9), tolerances (§43.5), source schema (§47.2) and empty refusal and verb skeletons (§7.6, §44.3) | task | WP-01 | BD-013 | `registry-check` loads one named golden for each of those seven registries, reproduces its canonical typed output, and rejects a malformed row and duplicate identity with the registry and field reported. Empty skeletons are valid at this stage | The source-schema golden tests the loader. BD-049 populates and checks the full source catalogue. §0.7 defines the generated-table boundary. |
```

### R4-cod2-05 — Give the world-binding gate a positive control

**Classification** structural · **Category** robustness · **Confidence** high

**Affected sections** §6.13, §52.3, §55.4 and BD-150

Random, independently assembled triples can fail for unrelated signatures, role, nonce or digest reasons. A verifier that always returns false meets the sole GATE-CORE-03 predicate. Produce eligible pairs first, then change one binding with other witnesses still eligible to verify that the world check is decisive. This tightens the proof of existing INV-CORE-03.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -1820,1 +1820,1 @@ §6.13 — mirror the owning gate
-| GATE-CORE-03 | World binding: random (world, effect, token) triples (MOR C117) | 0 cross-world verifications in 10⁶ cases | M1 |
+| GATE-CORE-03 | World binding and matched controls per §52.3 | §52.3 | M1 |
@@ -15187,1 +15187,1 @@ §52.3 — GATE-CORE-03 owner
-| GATE-CORE-03 | §6 | K · tokens bound to one world | Random (world, effect, token) triples (MOR P06 C3) | 0 cross-world verifications in 10⁶ cases | M1 | Live-advisory minting disabled |
+| GATE-CORE-03 | §6 | K · tokens bound to one world | Seed 10⁶ paired cases starting from admissible matching world/effect/token inputs, including distinct deployments of the same mode. Change the presented world binding alone for each negative, preserving the token, effect and other witnesses. Use fresh cases for stateful checks | All matching controls verify and 0 paired cross-world negatives verify. Log both denominators and the first decisive refusal for each negative | M1 | Live-advisory minting disabled |
@@ -16241,1 +16241,1 @@ §55.4 — acceptance summary
-| BD-150, BD-151, BD-152 | GATE-CORE-03, -04, -05 | 0 cross-world verifications in 10⁶; identical normalized arguments and result or refusal schema with the four GATE-CORE-04 contexts and mode-specific outcomes, including the unminted Live lab state and unavailable mint through Shadow and MCP; 0 wall crossings in 10⁴, the §45.6 session cases included |
+| BD-150, BD-151, BD-152 | GATE-CORE-03, -04, -05 | GATE-CORE-03's paired world-binding controls in §52.3. Also require identical normalized arguments and result or refusal schema with the four GATE-CORE-04 contexts and mode-specific outcomes, including the unminted Live lab state and unavailable mint through Shadow and MCP; 0 wall crossings in 10⁴, the §45.6 session cases included |
@@ -17234,1 +17234,1 @@ §57.4 — BD-150
-| BD-150 | [unit] GATE-CORE-03: world binding over 10⁶ random (world, effect, token) triples | test | WP-19 | BD-149 | 0 cross-world verifications; detailed logging | MOR P06 C3. |
+| BD-150 | [unit] GATE-CORE-03: paired admissible and cross-world inputs | test | WP-19 | BD-149 | Run the §52.3 paired controls with detailed logging per case | Exercise INV-CORE-03 at the verifier boundary. |
```

### R4-cod2-06 — Pin source manifests for the two sampled public-data fixtures

**Classification** structural · **Category** robustness · **Confidence** high

**Affected sections** §19.8.6, §14.10, §51.3, BD-064 and BD-122

The six staff appendices are part of the known answer, so carrier and year alone cannot establish the exact order vintage and row. Similarly, a ±0.65 MMDth envelope does not identify which annual Form 2 facts, tariff determinants or vintage rules reproduced the fuel comparison. Write an independently reviewable fixture manifest during capture, preserve unresolved cells, and replay the same finite cohort in the official comparator. This retains FINAL D-11's cohort and the existing test tolerances.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -17055,1 +17055,1 @@ §57.3 — BD-064 capture
-| BD-064 | Freeze the NGA §5 staff-ROE appendices: six orders and 12 pipeline-years (Columbia Gulf, Iroquois, Empire and Tuscarora in 2013–2014; WIC and NGPL in 2014–2015) | task | WP-09 | BD-060 | Appendix ROEs pinned; both NGPL values marked unresolved | This is the KA-RB-GAS oracle (BD-119). |
+| BD-064 | Freeze the six NGA §5 staff-ROE order appendices and 12 pipeline-years in §19.8.6 | task | WP-09 | BD-060 | Pin an oracle manifest before BD-086 runs. For each pipeline-year include CID, docket, eLibrary accession or equivalent official order locator, order vintage, appendix page/row, source digest, expected displayed ROE or supported unresolved reason. Keep both NGPL years in the denominator as unresolved | The same pinned oracle feeds BD-086's Appendix replay and BD-119's independent filed-input rebuild. See §51.3. |
@@ -17175,1 +17175,1 @@ §57.4 — BD-122 comparison
-| BD-122 | [KA] KA-MEAS-03: fuel retention reproduction for NBPL, GTN and Alliance | test | WP-12 | BD-121 | Within ±0.65 MMDth (E104); detailed logging | It uses filer-reported Dth only and makes no EOS claim (§12.15). |
+| BD-122 | [KA] KA-MEAS-03: fuel retention reproduction for NBPL, GTN and Alliance | test | WP-12 | BD-121 | Before replay, freeze the E104 comparison cohort or report its unresolved inputs. Pin each CID, year, Form 2 p.520 filing vintage and row, applicable tariff clause and determinant vintage, Dth unit, source digest and independently derived expected signed residual. Report matched and missing cases separately. Require complete comparable cases for the claimed reproduction, equality to each pinned signed residual at filed arithmetic precision, and the §52.3 ±0.65 MMDth bound. Detailed logging | Uses §14.10's filed-energy basis. A missing original comparison fixture leaves reproduction unqualified. |
```

### R4-cod2-07 — Specify what the M1 relabeling test compares

**Classification** structural · **Category** correctness · **Confidence** high

**Affected sections** §17.3.7 and §57.4 BD-179

An invariant output requirement and a generic allowance for named changes both misfit a relabeling test. An honestly derived packet will change visible shipper identifiers and may have a new digest. Conversely, technical normalization can hide a change in inputs attributable to a shipper. Specify a projection of the evidence-bearing fields and inverse-map labels. Keep contract order permutations as a separate check. Use §17.3.7 for schedule comparisons so a tariff-relevant attribute is preserved and explicit.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -17283,1 +17283,1 @@ §57.4 — BD-179 metamorphic comparator
-| BD-179 | [meta] M1 metamorphic suite: relabel shippers and permute contract order (RegScreen, packets and the retention ledger must not move); identity swap on the Timely scheduler | test | WP-30 | BD-130, BD-160, BD-171 | Invariant outputs; any change names its transformation; detailed logging | It previews GATE-SCHED-01 (M2) on the Timely-only scheduler. |
+| BD-179 | [meta] M1 metamorphic suite: relabel shippers and permute contract order in RegScreen, packets and the retention ledger. Check identity swap on the Timely scheduler | test | WP-30 | BD-130, BD-160, BD-171 | Freeze the permutations and compare canonical business fields after inverse-mapping the shipper labels. Preserve cited source-row associations, units, amounts, residue signs and dispositions. Under contract-order permutations require the same keyed results. Exercise §17.3.7's equivariance on the Timely scheduler while holding tariff-relevant attributes fixed. Log each transformation and any mismatch by field | This is the Timely-only preview of M2 GATE-SCHED-01. |
```

### R4-cod2-08 — Close the optional archive monitor on the evidence it owns

**Classification** structural · **Category** robustness · **Confidence** high

**Affected sections** §47.12, §52.3 GATE-DATA-04, BD-071 and BD-103

BD-071 is an intentionally optional terminal bead. BD-103 assigns the EBB parser's fuzz target to it, but its row has only monitor and outage acceptance. The §47.12 monitor also requires retention-probe freshness and complete capture of expiring transactional windows. Connect those requirements to the same optional bead and record the parser's acceptance there under FINAL D-12 and D-13.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -14161,1 +14161,1 @@ §47.12 — monitor summary
-| GATE-DATA-04 | EBB archive health: ≥ 99% of expected cycle snapshots per pipeline over 30 days; no missed 90-day transactional window; a `RetentionProbe` per pipeline × dataset no older than 35 days | Monitor only; no M0–M2 gate depends on it (D-13) | Week 1 after approval |
+| GATE-DATA-04 | EBB archive health monitor and fault fixtures as defined in §52.3 | Monitor only (D-13) | Week 1 after approval |
@@ -15434,1 +15434,1 @@ §52.3 — GATE-DATA-04 owner
-| GATE-DATA-04 | §47 | D · EBB archive health (D-13) | Expected cycle snapshots per pipeline | Monitor: ≥ 99% over 30 days, no missed 90-day window (284.13(b) access is 90 days); gates nothing in M0–M2 | From owner approval of OPEN-EBB-HARVEST (default: no collection, probes included) | — |
+| GATE-DATA-04 | §47 | D · EBB archive health (D-13) | Expected cycle snapshots and transactional windows per pipeline, last admitted RetentionProbe per pipeline and dataset, and injected outage/schema-drift cases | Monitor reports ≥ 99% of expected snapshots over 30 days, no missed 90-day window, RetentionProbe age ≤ 35 days, and an alarm for every seeded outage or drift. Before a full admitted window exists, report its coverage and pending status. BD-071 records monitor evidence outside milestone closures | From owner approval of OPEN-EBB-HARVEST (default: no collection, probes included) | — |
@@ -17067,1 +17067,1 @@ §57.3 — BD-071 optional evidence
-| BD-071 | [fault] GATE-DATA-04 archive monitor with injected outages and schema changes | test | WP-06 | BD-069 | ≥ 99% of expected snapshots over 30 days; every injected outage and drift raises an alarm; detailed logging | A monitor only, run if collection is approved; no milestone gate depends on it. |
+| BD-071 | [fault] GATE-DATA-04 archive monitor and the EBB parser's optional fuzz smoke | test | WP-06 | BD-069 | Record the §52.3 archive health and fault outcomes with detailed logging. Exercise the EBB HTML parser's GATE-SEC-01 fuzz smoke on 10⁶ inputs as assigned by BD-103, with its own result | Runs inside the approved archive lane. No milestone gate depends on it. |
```

### R4-cod2-09 — Route the NBPL archive result to its declared owner decision

**Classification** marginal · **Category** correctness · **Confidence** high

**Affected sections** §50.4, §56.4 and BD-070

The optional terminal bead says finding history reopens the system demotion. §50.4 says the demotion stands and distinguishes the archive's scheduled quantities from the independent measurements used by D-14. Give the archive result an explicit consumer in OPEN-EBB-HARVEST and have the bead point to §50.4 for the meaning of the result. This is a correction to the delivery mirror.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -16804,2 +16804,2 @@ §56.4 — archive disposition owner
-  - **NBPL.** One reversal test (OPEN-DATA-9). Buying a three-year archive under 284.12(b)(3)(v) stays an owner
-    question.
+  - **NBPL.** One archive-depth check under OPEN-DATA-9 (§50.4). Any purchase remains a decision under
+    OPEN-DATA-10.
@@ -17066,1 +17066,1 @@ §57.3 — BD-070
-| BD-070 | NBPL reversal test (OPEN-DATA-9): one session on TC eConnects scheduled quantities with a multi-year range | task | WP-06 | BD-067 | Result recorded; if history exists, an owner item re-examines the demotion | NBPL fails D-14 (0/12 quarters) and is kept only for 549B recontracting and position-event modelling (D-38); B3's 51.6% MDQ-expiry estimate is historical and unreplicated (B7 D-14). |
+| BD-070 | NBPL archive-depth check under OPEN-DATA-9, as authorized in OPEN-EBB-HARVEST (§50.4) | task | WP-06 | BD-067 | Record dataset, covered dates and evidence class or access refusal. Append the result as linked evidence for the OPEN-EBB-HARVEST decision for the optional archive lane | Interpret that evidence under §50.4 and FINAL D-14. |
```

### R4-cod2-10 — Record the scope of the steady-state result in H.9

**Classification** marginal · **Category** correctness · **Confidence** high

**Affected sections** Appendix H.9

The history currently uses the persistence of the outline as evidence about convergence. The R3 diff includes new state transitions, operation identities, evidence eligibility and milestone paths. A reader deciding whether to import the plan needs the distinction between retaining the table of contents and having stable implementation contracts. Link the detailed check instead of restating its per-Part counts.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -18915,1 +18915,2 @@ Appendix H.9 — status
-  - Round 3's changes outside statistics were mostly bindings and corrections. They did not restructure the plan.
+  - Round 3 kept the Part outline and changed executable contracts and acceptance paths across Parts.
+    The round-4 cod2 check records remaining structural findings in `planning/review/R4-cod2.md`.
```
