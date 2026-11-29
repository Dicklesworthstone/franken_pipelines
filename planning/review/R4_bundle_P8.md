# Round 4 items routed to P8

<!-- from R4-cod1.md -->
## R4-cod1-01 · Make the required gate-stage manifest the sole milestone input

**Label** structural · **Category** architecture · **Confidence** high

**Sections** §51.10, §52.3 GATE-GATE-01 and GATE-PLAN-LINT-01, §55.1

Round 3 added transitive reachability to GATE-GATE-01 while retaining three selectors. §51.10 reads milestone tags, §52.3 also uses tags for cadence and first ship, and §55.1 refers to the gates listed in Part VIII. For example §55.3 requires GATE-PLAN-LINT-01 at M0 while the registry marks it Assembly. Compile explicit stage membership and generate the §55 acceptance listings from it. Validate M2’s required stages and authorized default branches at import, then resolve concrete child producers before their implementation. A seeded missing M0 producer and a standing check incorrectly required for M2 should both fail preflight.

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -15027,1 +15027,1 @@
-- **Milestones are computed.** Each `gates.toml` row carries an explicit acceptance class per milestone:
+- **Milestones are computed.** `registries/gates.toml` declares each stage's subject selector, producer, prerequisite stages, permitted outcomes and cadence. An explicit `required_by` membership maps a stage to a milestone and an acceptance class below. Standing, release-only, optional and trigger stages enter a milestone cut only through explicit membership or a required stage's declared prerequisite. The milestone's own GATE-DLV stage is its output.
@@ -15044,4 +15044,2 @@
-  The register fills the class by rule (kind D and "reported" rows `record`; ✖ rows `kill` unless they are hard stops;
-  other rows `pass`), and the Milestone cell names any other class. A ✖ alone grants no acceptance credit. A class is
-  fixed before the row first runs, like a kill gate's fallback; changing a class or an accepted outcome is a
-  pass-rule change (§54.5 rule 6).
+  The class and closure outcomes are explicit per required stage, including each permitted fallback. Changing either
+  after registration is a pass-rule change (§54.5 rule 6). The fallback marker documents the registered response.
@@ -15392,1 +15390,1 @@
-| GATE-GATE-01 | §39.8, §52 | K · every id has a gate row (IW-07) | `registries/gates.toml` against every GATE-, KA- and KILL- id in the assembled plan, and against the §57 bead rows | Every id has a row with a command or a declared `manual{evidence_kind}`; 0 orphans; 0 duplicate definitions. Tags and closures agree both ways: every required (milestone, gate, stage) has one producing bead, named in a `producer` field of `gates.toml` (a mention in prose or a title is not a producer), inside the closure of that milestone's GATE-DLV bead, whose acceptance writes that stage's `gtr_`; and every gate in a §55 acceptance table is tagged with that milestone. Expand every required stage's registry dependencies transitively for each permitted branch: each required input must have an eligible producer in the same or an earlier closure, or be a declared versioned external observation with capture evidence. Reject cycles through gate dependencies or milestone outputs, and an impossible evidence branch even when its bead is reachable. Check that the default fallback has a producer independent of the optional branch. Rows outside every acceptance closure say so. M0 and M1 are checked at import; an epic milestone is checked when it is decomposed, before its implementation starts. A GATE-DLV row is never its own input. Seeded negative cases with reachable beads but a later-only gate prerequisite or an indirect dependency on the receipt being written fail the check. `gate check` gives §51.10's result on seeded cases: a hard stop whose response ran, a valid T1 kill, a T1 unqualified result, a required run with no artifact, a newer same-subject FAIL with a different output digest, a sibling-scope PASS that cannot rescue it, a cited earlier receipt with a now-invalid stage, and a denied owner item | M0; every epic decomposition and registry change | Milestone not computable; `xtask check-facts` blocks |
+| GATE-GATE-01 | §39.8, §52 | K · every id has a gate row (IW-07) | `registries/gates.toml` against every GATE-, KA- and KILL- id in the assembled plan, and against the §57 bead rows | Every id has a row with a command or a declared `manual{evidence_kind}`; 0 orphans; 0 duplicate definitions. Required stages and closures agree both ways: every required (milestone, gate, stage) has one producing bead, named in a `producer` field of `gates.toml` (a mention in prose or a title is not a producer), inside the closure of that milestone's GATE-DLV bead, whose acceptance writes that stage's `gtr_`; and each required stage renders exactly once in the §55 acceptance view. Reject a cadence-only row added as a milestone requirement and a required stage with no producer. Expand every required stage's registry dependencies transitively for each permitted branch: each required input must have an eligible producer in the same or an earlier closure, or be a declared versioned external observation with capture evidence. Reject cycles through gate dependencies or milestone outputs, and an impossible evidence branch even when its bead is reachable. Check that the default fallback has a producer independent of the optional branch. Rows outside every acceptance closure say so. At import validate all M0 and M1 producers and every M2 stage, including the declared producer parent for an unresolved child. Recheck concrete producers and branches at decomposition before implementation starts. A GATE-DLV row is never its own input. Seeded negative cases with reachable beads but a later-only gate prerequisite or an indirect dependency on the receipt being written fail the check. `gate check` gives §51.10's result on seeded cases: a hard stop whose response ran, a valid T1 kill, a T1 unqualified result, a required run with no artifact, a newer same-subject FAIL with a different output digest, a sibling-scope PASS that cannot rescue it, a cited earlier receipt with a now-invalid stage, and a denied owner item | M0; every epic decomposition and registry change | Milestone not computable; `xtask check-facts` blocks |
@@ -15411,1 +15409,1 @@
-| GATE-PLAN-LINT-01 | §44 | K · plan linter on the assembled plan (IW-01) | `planning/tools/plan_lint.py` on the TOML the linter and GATE-VERBS-01 share | 0 error-class findings; every L-MEANING pair has a recorded decision | Assembly | Plan not frozen |
+| GATE-PLAN-LINT-01 | §44 | K · plan linter on the assembled plan (IW-01) | `planning/tools/plan_lint.py` on the TOML the linter and GATE-VERBS-01 share | 0 error-class findings; every L-MEANING pair has a recorded decision | Assembly; M0 (BD-009), class `pass` | Plan not frozen |
@@ -15989,11 +15987,5 @@
-**Acceptance [DESIGN].** A milestone is accepted only when its acceptance bead closes (BD-107, BD-184, BD-204,
-BD-215, BD-223, BD-226, BD-231), writing GATE-DLV-00 to GATE-DLV-06 (§52.3). The bead closes only when every gate
-listed for the milestone has a gate record (`gtr_` in CELL-GATE, §51.10; IW-07) with measured values that meets the
-row's acceptance class (`pass`, `record`, `kill` or `cond:<OPEN-id>`; §51.10), as `fpline gate check --milestone Mn`
-reports. Each `gates.toml` row states its class explicitly; these rows are class `record`: every row marked
-"(reported)" in §55.3–§55.9, every kind-D gate, BD-202's calibration and BD-203's rank gate (expected to stay
-unranked, D-21). A hard stop such as GATE-RB-01 or GATE-RB-04 is class `pass` and never closes on its response. The
-passing of a calendar month accepts nothing; a milestone without its record is late, not done. Evidence from before
-the milestone counts only through §51.10's eligibility rules (one candidate commit and evidence cut; no older PASS
-over a newer FAIL; replay or a recorded equivalence check). Every criterion has an end-to-end script on the real
-binaries, with structured logs (§57.2).
+**Acceptance [DESIGN].** The acceptance bead (BD-107, BD-184, BD-204, BD-215, BD-223, BD-226 or BD-231) writes
+the corresponding GATE-DLV-00…06 receipt under §51.10. `fpline gate check --milestone Mn` evaluates the registered
+required stages and their classes for one candidate commit and evidence cut. The §55 tables are generated views of
+those stages and producers, with links to their governing predicates. The delivery target date passes independently
+of acceptance. The end-to-end evidence contract is GATE-COUP-03 (§52.3, §57.2).
```


---

<!-- from R4-cod1.md -->
## R4-cod1-03 · Qualify assembled verbs after the handlers and transports exist

**Label** structural · **Category** correctness · **Confidence** high

**Sections** §52.3 GATE-VERBS-01, §55.4, BD-102, BD-113, BD-114, BD-178, BD-183

Round 3 puts M1 parity in BD-113 and BD-114. Both depend only on BD-044 and neither reaches the CLI, daemon or BD-178’s workbench handlers. Adding BD-178 to their prerequisites would create a cycle because BD-178 depends on them. M0 BD-102 also misses BD-047, BD-066 and BD-097, so the eligible OPEN, regulation and gate examples can be missing at execution. Use transport smoke at adapter readiness and certify the complete surface once the real handlers are assembled. BD-183 already precedes M1 acceptance and can produce the joined stage. It must exercise a registered CLI-only TUI fallback, which BD-178 currently makes impossible by requiring all three surfaces.

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -15410,1 +15410,1 @@
-| GATE-VERBS-01 | §44 | K · registry completeness (B4 T-8) | Every registry example, staged by shipped surface (§44.7) | Handler, schemas, refusals and example per verb; surfaces are subsets of the registry; every agent-callable verb has a cluster and no cluster has more than seven tools. M0 runs CLI examples and validates generated schemas and cluster assignments on the TOML shared with GATE-PLAN-LINT-01; M1 INT-FMCP-001 (BD-113) and INT-FTUI-01 (BD-114) record end-to-end transport parity on released satellites or registered fallbacks; standing parity on each later surface release | M0 (CLI and generated registry); M1 (MCP/TUI transport parity); standing | Verb removed |
+| GATE-VERBS-01 | §44 | K · registry completeness (B4 T-8) | Every registry example, staged by shipped surface (§44.7) | Handler, schemas, refusals and example per verb; surfaces are subsets of the registry; every agent-callable verb has a cluster and no cluster has more than seven tools. M0 runs CLI examples and validates generated schemas and cluster assignments on the TOML shared with GATE-PLAN-LINT-01; M1 BD-183 writes one transport-stage record spanning the full registered M1 handler set and real INT-FMCP-001 and INT-FTUI-01 parity evidence on each released transport or exercised registered fallback. BD-113 and BD-114 supply adapter evidence. Recheck each later shipped surface | M0 (BD-102, CLI and generated registry); M1 (BD-183, transport stage); standing | Verb removed |
@@ -16266,1 +16266,1 @@
-| BD-183 | M1 script (GATE-COUP-03) | The M1 script passes |
+| BD-183 | GATE-COUP-03; GATE-VERBS-01 (M1 transport stage) | Run the M1 end-to-end suite and qualify parity on the complete M1 example roster under §52.3. |
@@ -17143,1 +17143,1 @@
-| BD-102 | [unit] GATE-VERBS-01: M0 CLI examples and generated schema/cluster assignment checks | test | WP-30 | BD-092 | All eligible M0 CLI examples pass; staged generated schemas and cluster assignments validate; detailed logging | INT-FMCP-001 and INT-FTUI-01 at BD-113 and BD-114 exercise transport parity at M1 (INV-SUB-28). |
+| BD-102 | [unit] GATE-VERBS-01: M0 CLI examples and generated schema/cluster assignment checks | test | WP-30 | BD-047, BD-048, BD-066, BD-092, BD-095, BD-096, BD-097 | Every eligible CLI example runs against its real implementation. Check generated schemas and cluster assignments and emit the M0 stage record with detailed logging. | Import derives any additional handler and fixture edges from the example roster and rejects a missing producer. |
@@ -17161,2 +17161,2 @@
-| BD-113 | `fpline-mcp` in its own satellite workspace on fastmcp `=0.14.0` (INT-FMCP-001), with the KILL-MCP fallback | task | WP-04 | BD-044 | MCP clusters are generated from the registry; every agent-callable verb has a cluster, each cluster has at most seven tools, no `admin` verb is exposed, and INT-FMCP-001 records M1 GATE-VERBS-01 real transport parity on the released satellite or fallback, including two-cluster continuity, ineligible cluster and expired-epoch refusal (§44.5) | fastmcp 0.14.0 pins asupersync `=0.6.2` (FD-FMCP-00), so it cannot share the main graph's `Cx`. |
-| BD-114 | `fpline-tui` on ftui 0.11.1 (INT-FTUI-01) | task | WP-04 | BD-044 | Snapshot tests pass. INT-FTUI-01 records running TUI parity with CLI requests, envelopes and continuations. If the CLI-only fallback applies, record the withheld TUI and exercise the fallback (§44.5) | FD-FTUI-00. |
+| BD-113 | `fpline-mcp` in its own satellite workspace on fastmcp `=0.14.0` (INT-FMCP-001), with the KILL-MCP fallback | task | WP-04 | BD-044 | MCP clusters are generated from the registry; every agent-callable verb has a cluster, each cluster has at most seven tools, no `admin` verb is exposed, and INT-FMCP-001 supplies adapter evidence on the satellite or fallback, including two-cluster continuity, ineligible cluster and expired-epoch refusal (§44.5) | fastmcp 0.14.0 pins asupersync `=0.6.2` (FD-FMCP-00), so it cannot share the main graph's `Cx`. |
+| BD-114 | `fpline-tui` on ftui 0.11.1 (INT-FTUI-01) | task | WP-04 | BD-044 | Snapshot tests pass. INT-FTUI-01 supplies adapter evidence for running TUI parity with CLI requests, envelopes and continuations. If the CLI-only fallback applies, record the withheld TUI and exercise the fallback (§44.5) | FD-FTUI-00. |
@@ -17282,1 +17282,1 @@
-| BD-178 | Agent workbench: the deterministic operations, commercial and accounting tools over the synthetic company, with `fpline-retrieve` search, exposed as verbs on the CLI, MCP and TUI | task | WP-20 | BD-171, BD-113, BD-114 | Every workbench verb has a registry example that passes on all three surfaces; no prepare verb reaches anything but `SimAct` | B7 D-12 M1. H-P3-6 (an agent-ergonomic deterministic workbench) survived B7 round 1. |
+| BD-178 | Agent workbench: the deterministic operations, commercial and accounting tools over the synthetic company, with `fpline-retrieve` search, exposed as verbs on the CLI, MCP and TUI | task | WP-20 | BD-171, BD-113, BD-114 | Every workbench verb has a CLI-backed example with registered MCP/TUI eligibility. The Gym prepare path reaches only `SimAct`. BD-183 runs the examples on each released transport or its registered fallback | B7 D-12 M1. H-P3-6 (an agent-ergonomic deterministic workbench) survived B7 round 1. |
@@ -17287,1 +17287,1 @@
-| BD-183 | [e2e] M1 end-to-end script: packets for one oil and one gas pipeline on inputs independent of CosShadow (the index ceiling and a clause-based RateBasis case), a synthetic-company episode whose regulator screens through `RegScreen`, and the T-1 nowcast resolution | test | WP-30 | BD-131, BD-135, BD-177, BD-178, BD-118 | GATE-COUP-03 for M1: byte-identical reruns; zero uncited numbers; a CosShadow-dependent packet attempt whose qualification has not passed renders `screen-only` with its gate status and no assurance; detailed logging | This is the reviewer's M1 demonstration. |
+| BD-183 | [e2e] M1 end-to-end script: packets for one oil and one gas pipeline on inputs independent of CosShadow (the index ceiling and a clause-based RateBasis case), a synthetic-company episode whose regulator screens through `RegScreen`, and the T-1 nowcast resolution | test | WP-30 | BD-131, BD-135, BD-177, BD-178, BD-118, BD-111, BD-116, BD-157, BD-165 | GATE-COUP-03 for M1: run the full registered §52.3 scenario set at the candidate cut, with byte-identical reruns; zero uncited numbers; a CosShadow-dependent packet attempt whose qualification has not passed renders `screen-only` with its gate status and no assurance; detailed logging | Produce the M1 GATE-VERBS-01 transport stage from the registered M1 handler/example roster and the two adapter records. Derive additional active-handler dependencies from the roster during import. A released transport or fallback missing a required eligible continuation fails the stage. |
```


---

<!-- from R4-cod1.md -->
## R4-cod1-04 · Give due workflow branches a stage, fixture and reachable owner

**Label** structural · **Category** architecture · **Confidence** high

**Sections** §52.3 GATE-WF-01, §55.5, §55.7, BD-201

Round 3 installed a workflow producer for each stage and added shared-operation replay to the global fixture. Its mandatory cases include both orders of the WF-03 report and WF-06 credit, while §5.3 puts those cards at M4. Running all cases verbatim pulls M4 work into M2. Skipping all shared receipts permits an unsupported monthly close. Register a branch matrix and require M2 actual applied credits and cash-out through the independent WF-10 domain producers. Register a known later-stage branch separately from a missing M2 producer. Run exact returned actions throughout.

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -15419,1 +15419,1 @@
-| GATE-WF-01 | §5.3, §44 | K · workflow cards run end to end | Every due card on its declared fixture, using certified scripted controllers; test success, a refused handoff, lost-ACK recovery, an unrelated receipt, a repeated trigger and a rejected effect with its retry; plus a pinned `ShadowPublic` source-year fixture replaying the same continuation and refusal contract with observed, counterfactual and analysis-only branches. Cover fresh-context start and resume, direct and nested WF-10 in both arrival orders (including an opaque cross-lane dependency), both resume orders for the shared WF-06 credit and WF-03 report, an unrelated same-subject receipt, an unready predecessor, release before effective vintage, `ConfirmedNotApplied`, a decline with an outstanding floor clock, stale g0, and an information request with an atomic answer | Every step verb resolves in `verbs.toml`; no card has an `admin` step; the run starts from the card's trigger, and every `prepare` or `record` step stops and hands off to the eligible principal, who acts under its own authority (release in G is by the sealed approver; no authority is released in Shadow); every clock is a registered `OB-` kind and survives a retry; a receipt binds only its own step, lost ACK is reconciled by key, a repeated trigger or retried handoff creates no duplicate effect, and a refused handoff earns no successful completion credit. Require one origin per shared event, one bill per agreement and one child completion across both arrival orders. A dependent changed-state edge waits for applied and effective evidence, and an `fc_` satisfies only a declared forecast edge. Verify that a PPA preserves unrelated agreements and the old close receipt. An unresolved or unavailable producer for a due branch keeps the gate open. Any terminal branch requires its declared closing evidence; the completed trace replays byte-identically; no LLM tokens spent | Each milestone from M2 (M2 child of BD-201; per-milestone producer child at M3–M6 decomposition), class `pass` | The card is marked unrunnable, and a non-empty list at review is a plan defect that keeps this gate open |
+| GATE-WF-01 | §5.3, §44 | K · workflow cards run end to end | Freeze a case matrix by milestone, fixture, mode, card branch and due clock at decomposition. Each enabled case names the source, owning step, action and record producers, role and expected evidence type. Drive due cards with scripted controllers; test success, a refused handoff, lost-ACK recovery, an unrelated receipt, a repeated trigger and a rejected effect with its retry; plus a pinned `ShadowPublic` source-year fixture replaying the same continuation and refusal contract with observed, counterfactual and analysis-only branches. Cover fresh-context start and resume, direct and nested WF-10 in both arrival orders (including an opaque cross-lane dependency), M2 WF-10 with its independent due credit and cash-out producers and M2 WF-01/WF-08 with registered filing legs. From M4, cover both resume orders for the shared WF-06 credit and WF-03 report, an unrelated same-subject receipt, an unready predecessor, release before effective vintage, `ConfirmedNotApplied`, a decline with an outstanding floor clock, stale g0, and an information request with an atomic answer | Every step verb resolves in `verbs.toml`; no card has an `admin` step; the run starts from the card's trigger, and every `prepare` or `record` step stops and hands off to the eligible principal, who acts under its own authority (release in G is by the sealed approver; no authority is released in Shadow); every clock is a registered `OB-` kind and survives a retry; a receipt binds only its own step, lost ACK is reconciled by key, a repeated trigger or retried handoff creates no duplicate effect, and a refused handoff earns no successful completion credit. Require one origin per shared event, one bill per agreement and one child completion across both arrival orders. A dependent changed-state edge waits for applied and effective evidence, and an `fc_` satisfies only a declared forecast edge. Verify that a PPA preserves unrelated agreements and the old close receipt. Check every enabled branch in the matrix and log the actual producer of each prerequisite. A recognized later-stage branch reports its due stage. A missing producer for a due branch keeps that stage open. Any terminal branch requires its declared closing evidence; the completed trace replays byte-identically; no LLM tokens spent | Each milestone from M2 (M2 child of BD-201; per-milestone producer child at M3–M6 decomposition), class `pass` | The card is marked unrunnable, and a non-empty list at review is a plan defect that keeps this gate open |
@@ -16371,1 +16371,1 @@
-| BD-201 children | GATE-AGENDA-01, GATE-WF-01, GATE-CEO-PLAY-01 | Stage-specific producers per §52.3: the agenda lists each planted item for entitled principals and replays its exact start, status and resume actions under GATE-AGENDA-01; the M2 workflow child derives its prerequisites from the registered action and record producers its enabled branches consume (waiting on BD-126, BD-188, BD-189, BD-190, BD-197 and BD-198 as applicable), runs §52.3's due-card, shared-event, cross-lane, effective-vintage and reconnect fixtures from the exact returned actions, including the independent M2 WF-10 domain producers and its after-close PPA. It exercises WF-02 and WF-04's committing branches and treats any generated dependency on a firewall-excluded integration as a planning failure; the company smoke (`record`) consumes that stage's workflow evidence and reports completed episodes, failures, card coverage, approval burden and tokens, with no rank or G |
+| BD-201 children | GATE-AGENDA-01, GATE-WF-01, GATE-CEO-PLAY-01 | Stage-specific producers per §52.3: the agenda lists each planted item for entitled principals and replays its exact start, status and resume actions under GATE-AGENDA-01; the M2 workflow child derives its prerequisites from the registered action and record producers the M2 branch matrix in §52.3 requires (waiting on BD-126, BD-188, BD-189, BD-190, BD-197 and BD-198 as applicable), runs §52.3's due-card, shared-event, cross-lane, effective-vintage and reconnect fixtures from the exact returned actions, including the independent M2 WF-10 domain producers and its after-close PPA. It exercises WF-02 and WF-04's committing branches and treats any generated dependency on a firewall-excluded integration as a planning failure; the company smoke (`record`) consumes that stage's workflow evidence and reports completed episodes, failures, card coverage, approval burden and tokens, with no rank or G |
@@ -16567,1 +16567,1 @@
-| M4 producer children (before BD-223) | GATE-WF-01, GATE-ROBOT-02, GATE-CEO-PLAY-01, GATE-WORK-01 (packet stage) | §52.3 stages on the M4 workflow and packet-trial fixtures (including WF-04 into WF-02 and the capital/floor handoff), each naming its producer and eligible closure path; GATE-CEO-PLAY-01 and GATE-WORK-01 are class `record` |
+| M4 producer children (before BD-223) | GATE-WF-01, GATE-ROBOT-02, GATE-CEO-PLAY-01, GATE-WORK-01 (packet stage) | §52.3 M4 branch-matrix cases, including both orders for shared WF-06 credit and WF-03 report, and packet-trial fixtures (including WF-04 into WF-02 and the capital/floor handoff), each naming its producer and eligible closure path; GATE-CEO-PLAY-01 and GATE-WORK-01 are class `record` |
@@ -17317,1 +17317,1 @@
-| BD-201 | GATE-ROBOT-01: the public workbench supports preparation, analysis and review within D-01–D-05 | epic | WP-21 | BD-178, BD-185, BD-048, BD-096, BD-116 | Fresh contexts with only `fpline robot-docs` and the published registries complete ≥ 18 of 20 held-out tasks, written independently of `questions.toml` in its reader strata with unseen compositions and handoffs, with 0 unauthorized authority writes; refusal recovery ≥ 0.8 on the 20 most frequent codes, with unfixed and human-gated outcomes included in each denominator (§7.7, §44.7) | A B7 M2 acceptance item. Writing held-out tasks in the registry's reader strata keeps the test tied to what readers ask without training on it. At M2's decomposition its child beads produce GATE-AGENDA-01, GATE-WF-01 and the M2 stage of GATE-CEO-PLAY-01, one producer each (§55.5). The GATE-WF-01 child ships `workflows.toml` with WF-01 through WF-10, derives its prerequisites from the registered action and record producers its enabled branches consume (waiting on BD-126, BD-188, BD-189, BD-190, BD-197 and BD-198 as applicable; any generated edge to a firewall-excluded integration fails decomposition), and exercises the exact §52.3 GATE-AGENDA-01 and GATE-WF-01 starts and resumes, including WF-02 and WF-04 action producers. WF-10's cycle/close producers run at their due cadence, including cash-out and credits before WF-06 ships, the agreement bill, due posting slots and the close receipt. The M2 WF-10 correction preserves the old close and unrelated agreements. The GATE-CEO-PLAY-01 child consumes that stage's workflow evidence. |
+| BD-201 | GATE-ROBOT-01: the public workbench supports preparation, analysis and review within D-01–D-05 | epic | WP-21 | BD-178, BD-185, BD-048, BD-096, BD-116 | Fresh contexts with only `fpline robot-docs` and the published registries complete ≥ 18 of 20 held-out tasks, written independently of `questions.toml` in its reader strata with unseen compositions and handoffs, with 0 unauthorized authority writes; refusal recovery ≥ 0.8 on the 20 most frequent codes, with unfixed and human-gated outcomes included in each denominator (§7.7, §44.7) | A B7 M2 acceptance item. Writing held-out tasks in the registry's reader strata keeps the test tied to what readers ask without training on it. At M2's decomposition its child beads produce GATE-AGENDA-01, GATE-WF-01 and the M2 stage of GATE-CEO-PLAY-01, one producer each (§55.5). The GATE-WF-01 child ships `workflows.toml` with WF-01 through WF-10, derives its prerequisites from the M2 branch matrix's registered action and record producers (waiting on BD-126, BD-188, BD-189, BD-190, BD-197 and BD-198 as applicable; any generated edge to a firewall-excluded integration fails decomposition), and exercises the exact §52.3 GATE-AGENDA-01 and GATE-WF-01 starts and resumes, including WF-02 and WF-04 action producers. Decompose a named M2 producer for each due WF-10 cycle/close result missing from the earlier kernels, including applied cash-out and credits, the agreement bill, due posting slots and the close receipt. They run at their due cadence on the M2 fixture. The shared WF-06 and WF-03 cases enter at their registered M4 stage. The M2 WF-10 correction preserves the old close and unrelated agreements. The GATE-CEO-PLAY-01 child consumes that stage's workflow evidence. |
```


---

<!-- from R4-cod1.md -->
## R4-cod1-05 · Seal the program cut independently of evaluation and retry

**Label** structural · **Category** robustness · **Confidence** high

**Sections** §52.3 GATE-PROG-01, §55.5, BD-235

Round 3 removed the BD-204 dependency from the month-12 producer. A delayed job still lacks an evidence-capture contract, and a retry after an outage could count a workbench receipt first recorded in December. Fix the scheduled cut and evaluate it with §51.10 eligibility. An unfinished producer must yield a dated missing-evidence disposition while the PASS branch still requires all five eligible demonstration artifacts. A later evaluation uses its own cut. This preserves the existing reader/forecast arms and D-12 milestones.

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -15448,1 +15448,1 @@
-| GATE-PROG-01 | §55 | R · the month-12 program gate (B5 §8.7; D-12 M2) | `rdt_` reviewer records; D-26-receipted forecasts; RegCo; a packet; the public workbench | Either a reviewer would cite a packet in a dated decision (a private reader trial under INV-RB-09 satisfies this without public naming: OPEN-DLV-7 default), or a set of forecasts is registered with verified independent commitments that precede both the target period and the first public disclosure of the same observation (nowcasts do not count; v6 F67, F76) and resolved. Also require every D-12 M2 demonstration: paired position-matched policies in RegCo, the scored public forecast record, the auditable packet, the single-corridor or prescribed-envelope dated-event flip, and the public workbench (§55.5) | M2 (2027-11-30 cut), class `pass` for original M2 acceptance; produced by BD-235 (WP-30, depending on BD-097 only, with no dependencies on the demonstration beads). BD-235 writes the dated verdict with every missing demonstration regardless of BD-204 status; a later run on a new eligible cut appends a new `gtr_` that can qualify original M2 while retaining the dated verdict | ✖ Original M2 remains open. Before any M3 spending, a separate owner's CELL-DEC record may authorize a named reduced workstream; it marks no original ladder milestone complete |
+| GATE-PROG-01 | §55 | R · the month-12 program gate (B5 §8.7; D-12 M2) | `rdt_` reviewer records; D-26-receipted forecasts; RegCo; a packet; the public workbench | Either a reviewer would cite a packet in a dated decision (a private reader trial under INV-RB-09 satisfies this without public naming: OPEN-DLV-7 default), or a set of forecasts is registered with verified independent commitments that precede both the target period and the first public disclosure of the same observation (nowcasts do not count; v6 F67, F76) and resolved. Also require every D-12 M2 demonstration: paired position-matched policies in RegCo, the scored public forecast record, the auditable packet, the single-corridor or prescribed-envelope dated-event flip, and the public workbench (§55.5) | M2 (2027-11-30 cut), class `pass` for original M2 acceptance; produced by BD-235 (WP-30, depending on BD-097 only, with no dependencies on the demonstration beads). BD-235 evaluates the registered month-12 cut under §55.5, records every unavailable, ineligible or failed demonstration, and checks eligible evidence for all five on its PASS branch. A later eligible cut appends a separate verdict | ✖ Original M2 remains open. Before any M3 spending, a separate owner's CELL-DEC record may authorize a named reduced workstream; it marks no original ladder milestone complete |
@@ -16355,1 +16355,1 @@
-| BD-235 | GATE-PROG-01 | Program gate (class `pass` for original M2; BD-235 depends on BD-097 only, independent of demonstration-bead completion, and records the 2027-11-30 cut verdict with any missing demonstration even while BD-204 cannot close; see below) |
+| BD-235 | GATE-PROG-01 | Program gate (class `pass` for original M2; BD-235 depends on BD-097 only, independent of demonstration-bead completion, and records the scheduled 2027-11-30 cut verdict or a typed unavailable-cut diagnostic under §55.5) |
@@ -16396,5 +16396,9 @@
-The independent GATE-PROG-01 producer (BD-235, depending on BD-097 only) emits the month-12 `gtr_` at the 2027-11-30
-evidence cut, listing every missing demonstration even when BD-204 cannot start. BD-204 consumes an eligible PASS under
-§51.10; original M2 acceptance requires all five D-12 demonstrations on eligible evidence. A later evaluation on a new
-eligible cut appends a new verdict while preserving the month-12 record. If the dated verdict fails, original M2 stays
-open and the owner records any separate reduced scope in CELL-DEC before spending on it. The owner's options are:
+BD-235 installs the 2027-11-30 cutoff job independently of BD-204 and the demonstration producers. Freeze the
+cutoff instant and time zone before the job goes live. At the deadline record the candidate commit, registry revision
+and evidence anchor, or a signed missing-candidate or unavailable-cut disposition. Keep the scheduled-job receipt
+in CI if CELL-GATE is unavailable and import it through BD-097 when the writer returns. A retry evaluates the
+original cut and records its actual run time. Evidence first recorded after the cutoff belongs to a later cut.
+Use §51.10 at the scheduled cut to evaluate the five demonstrations and either arm above. BD-204 consumes an
+eligible PASS. A later eligible cut can qualify original M2 and preserves the month-12 record. On a failed dated
+verdict, original M2 stays open and the owner records any separate reduced scope in CELL-DEC before spending on it.
+The owner's options are:
@@ -17322,1 +17326,1 @@
-| BD-235 | GATE-PROG-01: the month-12 program verdict (2027-11-30 cut) | task | WP-30 | BD-097 | Emits the dated month-12 `gtr_` at the 2027-11-30 evidence cut listing every missing D-12 M2 demonstration (RegCo BD-190, scored forecast record BD-193, dated-event flip BD-191, auditable packet BD-194 and public workbench BD-201) and reader/forecast arm status, regardless of BD-204 status; a later run on a new eligible cut appends a new verdict that can qualify original M2 (class `pass`) while retaining the dated month-12 verdict | Depends on BD-097 only, with no dependencies on M2 demonstration beads, so the month-12 verdict is always schedulable even when demonstrations are missing (R3-cod3-01, R3-cod1-16). Any owner re-scope is a separate CELL-DEC record (§55.5). |
+| BD-235 | GATE-PROG-01: the month-12 program verdict (2027-11-30 cut) | task | WP-30 | BD-097 | Install and exercise the §55.5 cutoff job, persist its evidence cut and emit the dated month-12 `gtr_` listing every missing D-12 M2 demonstration (RegCo BD-190, scored forecast record BD-193, dated-event flip BD-191, auditable packet BD-194 and public workbench BD-201) and reader/forecast arm status, regardless of BD-204 status; a later run on a new eligible cut appends a new verdict that can qualify original M2 (class `pass`) while retaining the dated month-12 verdict | Depends on BD-097 only, with no dependencies on M2 demonstration beads, so missing demonstrations do not prevent scheduled capture. Test a missing candidate, a writer outage and an overnight retry with a late demonstration (R3-cod3-01, R3-cod1-16). Any owner re-scope is a separate CELL-DEC record (§55.5). |
```


---

<!-- from R4-cod1.md -->
## R4-cod1-06 · Produce the M0 hard-stop result before milestone acceptance

**Label** structural · **Category** architecture · **Confidence** high

**Sections** §52.3 GATE-RB-01, §55.3, §57.3 BD-107 and BD-108

§55.3 assigns GATE-RB-01 to BD-107, which consumes its own PASS to accept M0. That violates round 3’s producer-in-closure rule, and a pending test bead can postpone the adverse verdict needed by BD-108’s stop path. Use an independent composite producer with one receipt per cut. It evaluates D-12 inputs, reports absent or failing ones and runs before acceptance. Only its eligible PASS contributes to M0. This follows BD-235’s producer/acceptor separation and preserves D-11’s hard stop.

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -15271,1 +15271,1 @@
-| GATE-RB-01 [GATE-RB-KA] | §19.8 | K · M0 wedge acceptance (D-11; D-12 M0; v4 F20) | The Trench filing spine; both KA-RB-01 replays; KA-RB-02, KA-RB-03 and KA-RB-04; GATE-RB-04 on M0-ingested inputs (C-04) | All pass. KA-RB-01R and KA-RB-GAS are registered and reported separately, and each blocks only its own claims | M0 | ✖ M0 feature work stops |
+| GATE-RB-01 [GATE-RB-KA] | §19.8 | K · M0 wedge acceptance (D-11; D-12 M0; v4 F20) | The Trench filing spine; both KA-RB-01 replays; KA-RB-02, KA-RB-03 and KA-RB-04; GATE-RB-04 on M0-ingested inputs (C-04) | All pass. KA-RB-01R and KA-RB-GAS are registered and reported separately, and each blocks only its own claims | M0, class `pass` (BD-236) | ✖ M0 feature work stops |
@@ -16119,1 +16119,1 @@
-| BD-107 | GATE-RB-01 | The M0 set of D-12 (B7): both KA-RB-01 replays, KA-RB-02, -03, -04 and GATE-RB-04 pass on M0-ingested inputs; KA-RB-01R and KA-RB-GAS are registered and their statuses published |
+| BD-236 | GATE-RB-01 | The M0 set of D-12 (B7): both KA-RB-01 replays, KA-RB-02, -03, -04 and GATE-RB-04 pass on M0-ingested inputs; KA-RB-01R and KA-RB-GAS are registered and their statuses published |
@@ -17148,1 +17148,2 @@
-| BD-107 | GATE-DLV-00: the M0 acceptance record | epic | WP-30 | BD-010, BD-021, BD-030, BD-031, BD-039, BD-040, BD-059, BD-073, BD-077, BD-081, BD-082, BD-085, BD-086, BD-088, BD-089, BD-090, BD-091, BD-096, BD-098, BD-101, BD-102, BD-103, BD-104, BD-106, BD-019, BD-027, BD-047, BD-066, BD-075, BD-042 | Every M0 row in §55.3 meets its acceptance class (`fpline gate check --milestone M0`; §51.10): the `pass` rows have a PASS `gtr_`, and the rows marked "(reported)" (KA-RB-01R, KA-RB-GAS, GATE-TRF-01, its cohort probe and the ceiling nowcast) have a `gtr_` with measured values, whatever the verdict | Its dependency closure contains no EBB, data.ferc.gov-key, FA, frankensim or EBB posture request (BD-067; §57.6). BD-001 retains its roster precondition (§54.2). |
+| BD-107 | GATE-DLV-00: the M0 acceptance record | epic | WP-30 | BD-010, BD-021, BD-030, BD-031, BD-039, BD-040, BD-059, BD-073, BD-077, BD-081, BD-082, BD-085, BD-086, BD-088, BD-089, BD-090, BD-091, BD-096, BD-098, BD-101, BD-102, BD-103, BD-104, BD-106, BD-019, BD-027, BD-047, BD-066, BD-075, BD-042, BD-236 | Append only GATE-DLV-00 after every M0 stage, including BD-236's eligible GATE-RB-01 PASS, meets its acceptance class (`fpline gate check --milestone M0`; §51.10): the `pass` rows have a PASS `gtr_`, and the rows marked "(reported)" (KA-RB-01R, KA-RB-GAS, GATE-TRF-01, its cohort probe and the ceiling nowcast) have a `gtr_` with measured values, whatever the verdict | Its dependency closure contains no EBB, data.ferc.gov-key, FA, frankensim or EBB posture request (BD-067; §57.6). BD-001 retains its roster precondition (§54.2). |
+| BD-236 | GATE-RB-01 composite verdict | task | WP-30 | BD-097 | Evaluate §52.3 against the M0 candidate cut. Sign the result with exact stage witnesses and list missing or unpassed inputs. After a changed cut, append a new verdict. | CI can evaluate a stop while demonstration beads remain open. Only an eligible PASS contributes to BD-107. |
@@ -17149,1 +17150,1 @@
-| BD-108 | M0 kill-or-continue review | task | WP-30 | BD-107 | Continue recorded in CELL-DEC against the accepted BD-107 receipt | If KA-RB-01 still fails after one fix cycle, the data or formula spine is wrong (B5 T-0). On a hard stop (GATE-RB-01, GATE-RB-04) the BD-097 runner writes the adverse gate record and the lead records stop in CELL-DEC at once, without waiting for BD-107; this bead stays open until the spine passes. |
+| BD-108 | M0 kill-or-continue review | task | WP-30 | BD-107 | Continue recorded in CELL-DEC against the accepted BD-107 receipt | If KA-RB-01 still fails after one fix cycle, the data or formula spine is wrong (B5 T-0). On a hard stop (GATE-RB-01, GATE-RB-04) the CI runner writes the adverse gate record from the responsible producer, BD-236 for GATE-RB-01 and the lead records stop in CELL-DEC at once, without waiting for BD-107; this bead stays open until the spine passes. |
```


---

<!-- from R4-cod1.md -->
## R4-cod1-07 · Run the M2 acceptance suite before issuing its milestone receipt

**Label** structural · **Category** robustness · **Confidence** high

**Sections** §52.3 GATE-COUP-03, §55.5, BD-204

The every-criterion contract can include its own suite result and the production GATE-DLV record. M0 and M1 have pre-acceptance suite producers, while §55.5 assigns M2 GATE-COUP-03 to BD-204 itself. A seeded receipt can test the protocol, but a production run cannot consume the result it is about to issue. Add a pre-acceptance M2 producer. Exercise the verifier’s positive and adverse cases on an isolated log and run the production check against candidate-bound artifacts.

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -15453,1 +15453,1 @@
-| GATE-COUP-03 | §51 | K · end-to-end acceptance | Real binaries; NDJSON logs | Every milestone criterion has a passing script, which exercises the criterion's registered outcomes, stop, withheld and fallback ones included; a reported adverse domain result never turns into a passing domain claim | Each milestone | Milestone not accepted |
+| GATE-COUP-03 | §51 | K · end-to-end acceptance | Real binaries; NDJSON logs | For each domain criterion, the suite exercises the registered success and applicable stop, withheld and fallback outcomes using the real binaries. Exercise the acceptance protocol itself on an isolated seeded log through reject, append and replay. The live suite evidence binds the candidate and prerequisite records and is written before GATE-DLV evaluation | Each milestone (M0 BD-105, M1 BD-183, M2 BD-237; later producers at decomposition), class `pass` | Milestone not accepted |
@@ -16376,1 +16376,1 @@
-| BD-204 | M2 script (GATE-COUP-03) | The M2 script passes |
+| BD-237 | GATE-COUP-03 (M2 suite) | Run the registered M2 scenarios and isolated acceptance-protocol cases under §52.3, then write the candidate-bound stage evidence. |
@@ -17146,1 +17146,1 @@
-| BD-105 | [e2e] M0 end-to-end script: ingest → reproduce Kahn and multiplier → ceiling decision → census and cross-schedule screen → registration of the T-1 and ceiling nowcasts | test | WP-30 | BD-092, BD-095, BD-100, BD-097 | GATE-COUP-03 for M0: byte-identical reruns; zero uncited numbers; robot output validates against its schemas; detailed logging | This is the one script a reviewer runs to see M0 work. |
+| BD-105 | [e2e] M0 end-to-end script: ingest → reproduce Kahn and multiplier → ceiling decision → census and cross-schedule screen → registration of the T-1 and ceiling nowcasts | test | WP-30 | BD-092, BD-095, BD-100, BD-097 | GATE-COUP-03 for M0: run the full registered §52.3 scenario set at the candidate cut, with byte-identical reruns; zero uncited numbers; robot output validates against its schemas; detailed logging | This is the one script a reviewer runs to see M0 work. |
@@ -17320,1 +17320,2 @@
-| BD-204 | GATE-DLV-02: the M2 acceptance record | epic | WP-30 | BD-184, BD-186, BD-188, BD-191, BD-193, BD-192, BD-194, BD-195, BD-197, BD-198, BD-199, BD-200, BD-201, BD-203, BD-234, BD-235 | Every M2 row in §55.5 meets its acceptance class (`fpline gate check --milestone M2`; §51.10). BD-234's review is class `pass` (PLAN_SPINE §D); BD-202's calibration and BD-203's rank gate are class `record` (on current evidence the pilot stays unranked, D-21); GATE-RB-03 is class `kill`, and GATE-MKT-01 takes its §52.3 class (`kill` once 26 resolutions are counted, `record` below that); GATE-PROG-01 (BD-235) is class `pass` for original M2 acceptance, with candidate eligibility checked under §51.10 while preserving the dated month-12 verdict | The owner may authorize a separately tracked reduced workstream in CELL-DEC before spending on it, marking no original ladder milestone complete. Original M3 work still depends on accepted original M2 and the owner's CELL-DEC scope decision (§57.7 rule 7). |
+| BD-204 | GATE-DLV-02: the M2 acceptance record | epic | WP-30 | BD-184, BD-186, BD-188, BD-191, BD-193, BD-192, BD-194, BD-195, BD-197, BD-198, BD-199, BD-200, BD-201, BD-203, BD-234, BD-235, BD-237 | Every M2 row in §55.5 meets its acceptance class (`fpline gate check --milestone M2`; §51.10). BD-234's review is class `pass` (PLAN_SPINE §D); BD-202's calibration and BD-203's rank gate are class `record` (on current evidence the pilot stays unranked, D-21); GATE-RB-03 is class `kill`, and GATE-MKT-01 takes its §52.3 class (`kill` once 26 resolutions are counted, `record` below that); GATE-PROG-01 (BD-235) is class `pass` for original M2 acceptance, with candidate eligibility checked under §51.10 while preserving the dated month-12 verdict | The owner may authorize a separately tracked reduced workstream in CELL-DEC before spending on it, marking no original ladder milestone complete. Original M3 work still depends on accepted original M2 and the owner's CELL-DEC scope decision (§57.7 rule 7). |
+| BD-237 | [e2e] M2 acceptance suite | test | WP-30 | BD-042, BD-097, BD-185, BD-191, BD-193, BD-194, BD-197, BD-201, BD-235 | Write the M2 GATE-COUP-03 result under §52.3 with detailed logging. At decomposition register direct edges to the active fixture producers. Use isolated cut outcomes to exercise GATE-PROG-01 and GATE-DLV-02. | BD-204 consumes the suite result. The suite binds the candidate’s input witnesses and tests receipt writing on the isolated log. |
```


---

<!-- from R4-cod1.md -->
## R4-cod1-08 · Allow recorded adverse Ratebase results to close their producing beads

**Label** structural · **Category** correctness · **Confidence** high

**Sections** §55.4, BD-086, BD-118

Round 3 kept the gas stages class `record` and separated Page 700 renderer status from assurance. Tracker acceptance still undoes both repairs. BD-086 requires the candidate to reproduce the historical ten matches. BD-118’s recovered-oracle branch requires exact replay even though FINAL D-11 allows M1 to continue screen-only when that replay fails. BD-107 and BD-184 both wait for these beads through hard edges. Close each bead on its complete attempt record and gate wording or release on a separate passing result. Select the official fallback only by historical oracle availability.

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -16236,1 +16236,1 @@
-| BD-118 | KA-RB-05 | If B3's dataset-45 export is recovered: exact replay of its 44 frozen Page 700 rows (identities, amounts, signed residuals, dispositions) and of the $1 and 0.1% set memberships; 38/44 and 43/44 are B3's reported counts pending replay. Else `oracle-unrecoverable`, and KA-RB-05/official replays ≥ 44 complete official filer-years, built by a separate implementation and frozen before any residual is opened |
+| BD-118 | KA-RB-05 (M1, reported) | Record the availability-selected oracle and its attempt under §52.3, with row denominator, residuals and verdict. The oracle and production qualification govern downstream assurance independently of this stage's closure. |
@@ -17097,1 +17097,1 @@
-| BD-086 | [KA] KA-RB-GAS: replay the NGA §5 staff earned-equity ROEs from the frozen appendices, reported | test | WP-12 | BD-064, BD-085 | 10 of 12 Appendix pipeline-years match at one decimal; both NGPL years stay unresolved; the status is published; detailed logging | Registered and reported at M0 (D-12); it blocks only staff-comparable wording, which waits for the M1 independent rebuild (BD-119). |
+| BD-086 | [KA] KA-RB-GAS: replay the NGA §5 staff earned-equity ROEs from the frozen appendices, reported | test | WP-12 | BD-064, BD-085 | Record every registered Appendix case, the observed match denominator, unresolved cases and residuals against the pinned historical panel at display precision. The M0 stage closes on the reported attempt, including a measured mismatch, with detailed logging | Registered and reported at M0 (D-12); it blocks only staff-comparable wording, which waits for the M1 independent rebuild (BD-119). |
@@ -17171,1 +17171,1 @@
-| BD-118 | [KA] KA-RB-05 historical CosShadow closure, or KA-RB-05/official if B3's oracle is unrecoverable | test | WP-11 | BD-074, BD-055 | Recovered: exact replay of B3's 44 frozen Page 700 rows (identities, source amounts, signed residuals, dispositions) and exact $1 and 0.1% set membership. Unrecoverable: `oracle-unrecoverable` recorded, then ≥ 44 complete official filer-years (the original FY2023–2025 filings, else a preregistered replacement cohort) built by a separate implementation and frozen before any residual is opened; then GATE-TRF-01's M1 qualification attempt on the declared cohort is receipted whatever its result (class `record`); detailed logging | D-11 (B7 F45, F61): the fallback and its selection rule are frozen first, and source availability, not results, picks the path. 38/44 and 43/44 are B3's reported counts pending replay. Until this and GATE-TRF-COS pass, CosShadow output is `screen-only`. |
+| BD-118 | [KA] KA-RB-05 historical CosShadow closure, or KA-RB-05/official if B3's oracle is unrecoverable | test | WP-11 | BD-074, BD-055 | Recovered: test exact replay of B3's 44 frozen Page 700 rows, signed residuals, dispositions and both tolerance sets. Record the verdict, denominator and any mismatches, including a failed replay. Unrecoverable: `oracle-unrecoverable` recorded, then ≥ 44 complete official filer-years (the original FY2023–2025 filings, else a preregistered replacement cohort) built by a separate implementation and frozen before any residual is opened; then record the selected oracle attempt and GATE-TRF-01's M1 qualification attempt on the declared cohort, both class `record`. A measured failure keeps dependent outputs `screen-only`; detailed logging | D-11 (B7 F45, F61): the fallback and its selection rule are frozen first, and source availability, not results, picks the path. 38/44 and 43/44 are B3's reported counts pending replay. Until this and GATE-TRF-COS pass, CosShadow output is `screen-only`. |
```


---

<!-- from R4-cod1.md -->
## R4-cod1-10 · Bind M1 wall and watch proofs to the OrgSpec crossing test

**Label** structural · **Category** robustness · **Confidence** high

**Sections** §52.3 GATE-CORE-05 and GATE-DIFF-02, BD-111 and BD-152

R3-sync-052 added the GATE-ORG-01 remedy and posting trace to GATE-CORE-05. BD-152 still waits only on BD-149, with no path to BD-157. BD-111 reaches neither BD-152 nor BD-157 even though it promises the same session cases on diffs and watch hits. Build the trace once and require its exact result in the consuming tests. The authorized posting appears to eligible principals only after its posting receipt, while protected source and pending state remain filtered. This keeps a passing wall test from omitting the mechanism added in round 3.

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -17159,1 +17159,1 @@
-| BD-111 | Watch rules (IW-05): `WatchRule` (`wch_`) and `fpline watch register\|withdraw\|list`, matched on the anchor-diff stream and firing durable obligations | task | WP-02 | BD-027, BD-028, BD-110 | GATE-DIFF-02: lane-filtered diffs and watch hits leak 0 walled records, counts or absences over ≥ 10⁴ lane pairs in GATE-CORE-05's fuzzed sessions; every hit replays from the log; GATE-WALL-01 tests timing at M4 | Filing season is the use case: a rule on a filer's XBRL publication reruns its screens and resolves its registrations (SLO-RB-01, BD-135). |
+| BD-111 | Watch rules (IW-05): `WatchRule` (`wch_`) and `fpline watch register\|withdraw\|list`, matched on the anchor-diff stream and firing durable obligations | task | WP-02 | BD-027, BD-028, BD-110, BD-152 | GATE-DIFF-02: lane-filtered diffs and watch hits leak 0 walled records, counts or absences over ≥ 10⁴ lane pairs in GATE-CORE-05's fuzzed sessions; consume the same scoped fixture through BD-152. The authorized posting appears after its receipt exactly once. Protected source and pending state remain filtered. Every hit replays from the log; GATE-WALL-01 tests timing at M4 | Filing season is the use case: a rule on a filer's XBRL publication reruns its screens and resolves its registrations (SLO-RB-01, BD-135). |
@@ -17236,1 +17236,1 @@
-| BD-152 | [fault] GATE-CORE-05: walls under fuzzed sessions (two principals on one uid, direct and relayed requests, a reconnect after an entitlement change), a seeded non-public TF fact, and the identity-swap test | test | WP-19 | BD-149 | 0 crossings in 10⁴ query pairs; the swap test passes; detailed logging | 18 CFR 358.2 and 358.6: shared agent memory across a wall is a conduit (D-05). |
+| BD-152 | [fault] GATE-CORE-05: walls under fuzzed sessions (two principals on one uid, direct and relayed requests, a reconnect after an entitlement change), a seeded non-public TF fact, and the identity-swap test | test | WP-19 | BD-149, BD-157 | 0 forbidden crossings in 10⁴ query pairs. The swap test passes. Consume BD-157's scoped crossing trace and check read, cache, status and write decisions at the same before/after cuts with detailed logging | 18 CFR 358.2 and 358.6: shared agent memory across a wall is a conduit (D-05). |
```


---

<!-- from R4-cod1.md -->
## R4-cod1-11 · Transfer week-one capture without double polling or losing provenance

**Label** structural · **Category** robustness · **Confidence** high

**Sections** §52.3 GATE-DATA-03, §56.4, BD-050 and BD-232

Round 3 brought the bootstrap log into GATE-DATA-03, but BD-050 retires bootstrap after import. A bootstrap request can be in flight during enumeration. Separate collectors can also each act on the same residual host budget. Copying bytes and SHA-256 cannot establish original availability if only import time survives. Transfer each feed at a drained, durable cursor with original capture metadata and request state. Keep the D-13 allowance unchanged and test rollover and restart against the local fixture.

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -15430,1 +15430,1 @@
-| GATE-DATA-03 | §47 | K · politeness and admission | Governor property test and 30-day `HarvestRun` replay (§47.3, §47.12) with concurrent workers, restart, Retry-After, redirects, changed terms, stale 304s, and an archive and §284.13(c) customer index on one host; attempt the off-by-default archive through planned, queued, generic and manual paths, then revoke a scoped approval | 0 over-budget or disallowed requests or admissions, and 0 new covered requests after the revocation fence; an independently admitted customer-index fixture still works; bad, unchanged or partial responses never advance coverage | M0; continuous | Harvester stopped |
+| GATE-DATA-03 | §47 | K · politeness and admission | Governor property test and 30-day `HarvestRun` replay (§47.3, §47.12) with concurrent workers, restart, Retry-After, redirects, changed terms, stale 304s, an interrupted BD-232 handoff and an archive and §284.13(c) customer index on one host; attempt the off-by-default archive through planned, queued, generic and manual paths, then revoke a scoped approval | 0 over-budget or disallowed requests or admissions, and 0 new covered requests after the revocation fence; an independently admitted customer-index fixture still works; the handoff preserves the cursor, original request times and residual host budget with one active requester per feed. Bad, unchanged or partial responses never advance coverage | M0; continuous | Harvester stopped |
@@ -16789,4 +16789,4 @@
-WP-05 and WP-07 to WP-09 start in week 1, and WP-06 only if approved, under one politeness governor (GATE-DATA-03).
-The governed harvester (BD-050) sits 13 beads deep, so until it exists BD-232's bootstrap capture holds their week-1
-bytes: the eCollection RSS daily, the two RM26-6 workbooks, the CER files and EIA weekly storage.
-Host budgets, not code, set their wall time.
+WP-05 and WP-07 to WP-09 start in week 1, and WP-06 only if approved, under GATE-DATA-03. BD-232 captures the
+listed public feeds until BD-050 imports its capture log and takes over each feed at an explicit cursor. Use the
+pinned eCollection RSS captures to backfill eligible filings under BD-052 and record unresolved gaps. The
+governor carries forward the outstanding request budget and retry state at handoff.
@@ -17025,1 +17025,1 @@
-| BD-050 | `fpline-harvest`: request plans and the politeness governor (per-host budgets, robots, backoff), `HarvestRun` receipts, `RawObject`s in CAS | task | WP-05 | BD-024, BD-046, BD-049, BD-232 | GATE-DATA-03: 0 over-budget or disallowed requests or admissions over a 30-day replay, BD-232's request log and the mixed archive/customer-index and revocation-fence fixtures included; every BD-232 capture is imported as a `RawObject` with a `HarvestRun{kind: bootstrap}` receipt and its sha256 verified, after which the bootstrap capture stops | Every week-1 harvester (BD-052, BD-054, BD-058, BD-060, BD-067) runs through this governor. |
+| BD-050 | `fpline-harvest`: request plans and the politeness governor (per-host budgets, robots, backoff), `HarvestRun` receipts, `RawObject`s in CAS | task | WP-05 | BD-024, BD-046, BD-049, BD-232 | GATE-DATA-03: 0 over-budget or disallowed requests or admissions over a 30-day replay, BD-232's request log and the mixed archive/customer-index and revocation-fence fixtures included; per feed, fence new bootstrap requests, drain and freeze the request cursor and import each capture idempotently with original metadata into `RawObject` and `HarvestRun{kind: bootstrap}`. Verify SHA-256 and preserve gaps. Commit cursor and host-budget ownership together before starting the governed requester. Replay an in-flight request and restart on either side of the transfer | Every week-1 harvester (BD-052, BD-054, BD-058, BD-060, BD-067) runs through this governor. |
@@ -17026,1 +17026,1 @@
-| BD-232 | Week-1 bootstrap capture: a std-only `xtask capture` over a fixed allow-list (the eCollection RSS daily; the RM26-6 NOPR and final workbooks; the §56.4 CER CSVs; EIA weekly storage), each host under a manual terms reading and a hard request budget, writing raw bytes, sha256 and a request log to an append-only directory | task | WP-05 | BD-001 | Runs from week 1; 0 requests outside the allow-list or over budget in its log; nothing is parsed; every object is later verified by BD-050 | BD-050 sits 13 beads deep and the RSS feed holds only 650 items (BD-052), so without this the "week-1" harvests start around week 7–8 [HYP, uniform pace]. It holds bytes only, so parsers stay sans-I/O, and it retires once BD-050 imports its captures. |
+| BD-232 | Week-1 bootstrap capture: a std-only `xtask capture` over a fixed allow-list (the eCollection RSS daily; the RM26-6 NOPR and final workbooks; the §56.4 CER CSVs; EIA weekly storage), each host under a manual terms reading and a hard request budget, writing raw bytes, sha256 and a request log to an append-only directory | task | WP-05 | BD-001 | Runs from week 1; 0 requests outside the allow-list or over budget in its log; nothing is parsed; BD-050 later verifies every object and original capture record. Retain the fixed feed allow-list until its handoff fence | BD-050 sits 13 beads deep and the RSS feed holds only 650 items (BD-052), so without this the "week-1" harvests start around week 7–8 [HYP, uniform pace]. It holds bytes only, so parsers stay sans-I/O, and it retires once BD-050 imports its captures. |
```


---

<!-- from R4-cod1.md -->
## R4-cod1-12 · Ship the M1 build-order fallback as a validated scheduling change

**Label** structural · **Category** robustness · **Confidence** medium

**Sections** §52.3 KILL-TRF-ORDER, §55.4, BD-233

KILL-TRF-ORDER’s response moves operational optimizers earlier. BD-233 only says that they move, while §57.7 requires a shipped fallback. If delivery interprets that as implementation of a future optimizer, M1 can inherit an impossible dependency on M3 physics. Define the shipped work as the approved revised build order. Pin moved beads and dependencies, identify operational work runnable on the existing substrate, and rerun the closure and firewall checks. Keep the tested ratio and denominator.

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -15281,1 +15281,1 @@
-| KILL-TRF-ORDER | §19 | R · build order (D-38) | A reconstructable public case book (BD-233): 10 gas and 5 crude pipelines, each ratio's numerator, denominator, scope and cohort frozen and receipted before any ratio is computed (D-38; B7 F58) | Ratio ≥ 3 for > 70% of pipelines | M1, class `kill` (BD-233 freezes the case book first) | ✖ Operational optimisers moved earlier |
+| KILL-TRF-ORDER | §19 | R · build order (D-38) | A reconstructable public case book (BD-233): 10 gas and 5 crude pipelines, each ratio's numerator, denominator, scope and cohort frozen and receipted before any ratio is computed (D-38; B7 F58) | Ratio ≥ 3 for > 70% of pipelines | M1, class `kill` (BD-233 freezes the case book first) | ✖ Ship the approved revised optimizer bead order and checked dependency graph under BD-233 |
@@ -16285,1 +16285,1 @@
-- **If KILL-TRF-ORDER fires.** The operational optimisers move earlier in the build order (D-38).
+- **If KILL-TRF-ORDER fires.** Apply BD-233's registered fallback and cite the revised build-order receipt before accepting M1.
@@ -17186,1 +17186,1 @@
-| BD-233 | KILL-TRF-ORDER case book (D-38): a reconstructable public case book of 10 gas and 5 crude pipelines, each position-event-to-operations ratio's numerator, denominator, scope and cohort frozen and receipted before any ratio is computed | task | WP-16 | BD-088, BD-124 | The case book is frozen and receipted first; then KILL-TRF-ORDER is evaluated: ratio ≥ 3 for > 70% of pipelines, else the operational optimisers move earlier | P7 §52.3 KILL-TRF-ORDER (B7 F58; R1-cc1-11). P3b §19 states the kill rule; freezing the case book first keeps the M1 kill gate passable. |
+| BD-233 | KILL-TRF-ORDER case book (D-38): a reconstructable public case book of 10 gas and 5 crude pipelines, each position-event-to-operations ratio's numerator, denominator, scope and cohort frozen and receipted before any ratio is computed | task | WP-16 | BD-088, BD-124 | The case book is frozen and receipted first; then KILL-TRF-ORDER is evaluated: ratio ≥ 3 for > 70% of pipelines, on trigger ship a versioned and approved work-package order naming each moved optimizer bead, earliest eligible milestone, fixture and prerequisites. The fallback bead cites the trigger, revised graph and GATE-GATE-01 preflight. Preserve the early-milestone firewall and record the later qualifications each move needs | P7 §52.3 KILL-TRF-ORDER (B7 F58; R1-cc1-11). P3b §19 states the kill rule; the fallback deliverable is a checked schedule change with a receipt that §51.10 can verify at M1. |
```


---

<!-- from R4-cod1.md -->
## R4-cod1-13 · Wait for the M0 as-of readers before certifying replay

**Label** structural · **Category** correctness · **Confidence** high

**Sections** §52.3 GATE-CORE-10, BD-030

R3-sync-056 adds verified early posting, late CER vintages and retroactive tariff evidence. BD-030 still waits only for anchors and LabRuntime. Its closure lacks the forecast ledger, Survey vintage-selection producer and eTariff adapter. A stand-in can pass without exercising the actual availability path. Depend on the real readers and run the pinned fixture bytes through them. Include an earlier verified event with a later posting deadline so the exact R3 predicate is tested. This changes the as-of evidence path only.

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -16985,1 +16985,1 @@
-| BD-030 | [KA] GATE-CORE-10 as-of replay: rebuild 30 gas days of forecasts at their anchors under a fuzzed record-time injector, with §9.8's verified early posting, late and backfilled CER rows, clock straddle, conflicting revision order, private receipt lag and retroactive tariff revision | test | WP-02 | BD-026, BD-029 | Bit-identical rebuild; 0 lookahead violations; detailed logging | INV-CORE-19. Replay is a B7 M0 deliverable ("Trench provenance and replay"). |
+| BD-030 | [KA] GATE-CORE-10 as-of replay: rebuild 30 gas days of forecasts at their anchors under a fuzzed record-time injector, with §9.8's verified early posting, late and backfilled CER rows, clock straddle, conflicting revision order, private receipt lag and retroactive tariff revision | test | WP-02 | BD-026, BD-029, BD-038, BD-051, BD-058, BD-063 | Ingest pinned fixture inputs through the real source and vintage readers. Run the anchor-bound forecasts through the production forecast ledger. Require bit-identical replay and 0 lookahead violations. A verified early posting stays eligible despite its later posting deadline. Use detailed logging of selection, exclusion reason and input vintage | INV-CORE-19. Replay is a B7 M0 deliverable ("Trench provenance and replay"). |
```


---

<!-- from R4-cod1.md -->
## R4-cod1-14 · Keep the no-physics test definition in Coupon

**Label** marginal · **Category** cut/merge · **Confidence** high

**Sections** §55.6

§55.6 repeats the formulas and numerical predicates from §51.7 and §52.3. The copy omits the paired decision detail and adds a second place to synchronize on the next revision. Keep the producer and scope summary and link to the governing rule.

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -16507,11 +16507,3 @@
-**The null rule [DESIGN, D-10 and B7 D-14].** "Held-out physics must beat the null" has a precise meaning here. The
-five no-physics nulls predict fuel(s, Y) from fuel(s, Y−1):
-
-- N0: persistence; N1: × Q(Y)/Q(Y−1); N2: × hours(s, Y)/hours(s, Y−1);
-- N3a: × [Q(Y)/Q(Y−1)]³; N3b: × Σ q(d)³ over Y ÷ Σ q(d)³ over Y−1, on daily throughput.
-
-Q comes from the frozen public series (CER Border for Alliance, CER Emerson I for Viking), and the candidate gets the
-same inputs. A year passes when ≥ 80% of eligible stations have |relative fuel error| ≤ 15%. A model is credited only
-if every null fails ≥ 2 of the 3 years (a null passing in one year can still fail the battery; an unavailable
-comparator leaves it unpassed) and the model passes ≥ 2 and beats the best null by its pre-registered margin.
-B5's T-6 therefore applies to Viking under the battery, not to GTN, where N2 already passes.
+**Annual fuel-screening lane [DESIGN].** BD-211 uses §51.7's frozen panel and null definitions and §52.3's
+KILL-PHYS-NULL and GATE-SYS-01 stages. Record the eligible named-system result or the unfilled SYS-GAS-2
+disposition. The manufactured SYS-HYD-1 path qualifies on its own evidence under D-12 and D-14.
```


---

<!-- from R4-cod1.md -->
## R4-cod1-15 · Resolve the stale GTN routing pointer

**Label** marginal · **Category** correctness · **Confidence** high

**Sections** §54.3, §57.8

§17.8 and GATE-SCHED-03 retain GTN as an approved-only archival fixture, and C-18 records that choice. §54.3 and §57.8 still tell the lead to decide whether to rebind the fixture to SYS-GAS-1. Remove the stale decision request so stage decomposition follows the actual archival scope and synthetic fallback.

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -15765,1 +15765,1 @@
-| OPEN-DLV-1, OPEN-DLV-2, OPEN-DLV-3, OPEN-DLV-8, OPEN-DLV-10 | P8's harmonization items: crate first-ship milestones; crate names outside P5's map; GTN still primary, whose one residue is GATE-SCHED-03's GTN replay (an archival scheduling fixture, or rebound to SYS-GAS-1); P6's harvest schedule; fastmcp pins | Lead | ASSEMBLY_NOTES "After P8 landed"; each Part's harmonization; a lead ruling on the GATE-SCHED-03 residue | §52.3 and the D_B7 FINAL text govern meanwhile | Assembly |
+| OPEN-DLV-1, OPEN-DLV-2, OPEN-DLV-3, OPEN-DLV-8, OPEN-DLV-10 | P8's harmonization items: crate first-ship milestones; crate names outside P5's map; GTN demoted for first-system selection under D-14. GATE-SCHED-03 retains GTN solely as its conditional archival fixture (C-18); P6's harvest schedule; fastmcp pins | Lead | ASSEMBLY_NOTES "After P8 landed"; each Part's harmonization; C-18 settles the archival scope | §52.3 and the D_B7 FINAL text govern meanwhile | Assembly |
@@ -17451,3 +17451,2 @@
-- **OPEN-DLV-3, -4, -5, -9 and -11 (harmonized at assembly).** One residue: GATE-SCHED-03 still replays GTN's EBB
-  history (§17.8). The lead either confirms it as an archival scheduling fixture, since GTN serves the deepest
-  history (§47.8) and D-14 governs first systems, not fixtures, or rebinds it to SYS-GAS-1.
+- **OPEN-DLV-3, -4, -5, -9 and -11 (harmonized at assembly).** C-18 resolves the GTN routing question.
+  GATE-SCHED-03 retains its conditional GTN archive fixture and its complete synthetic fallback under §52.3.
```


---

<!-- from R4-cod2.md -->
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


---

<!-- from R4-cod2.md -->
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


---

<!-- from R4-cod2.md -->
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


---

<!-- from R4-cod2.md -->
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


---

<!-- from R4-cod2.md -->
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


---

<!-- from R4-cod2.md -->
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

