# Round 3 items routed to P8

<!-- from R3-cod1.md -->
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


---

<!-- from R3-cod1.md -->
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


---

<!-- from R3-cod1.md -->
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

<!-- from R3-cod3.md -->
## R3-cod3-01 · Give the month-12 decision its own producer and preserve the M2 hard stop

**Sections affected** — §51.10, §52.3 GATE-PROG-01, §55.5, §57.5 BD-204

R2 made the program verdict due on a date even when BD-204 cannot close, but left BD-204 as the only scheduled producer. For example, if BD-191’s event fixture is missing on November 30, the bead that should issue the missing-evidence verdict cannot start through its dependency list. The ✖ default also makes the row `kill`, which can mistake a funded re-scope for acceptance. Give the dated verdict a schedulable producer with no demonstration dependencies. Preserve that verdict for the owner, and use a later candidate-cut PASS to close the original M2 when it actually qualifies. A narrower budget decision can authorize a separately tracked workstream without giving it original M2 or M3 acceptance credit.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -15189,3 +15189,3 @@
 | GATE-REG-02 | §21–§24, App. J | K · the OB-REGWATCH pending-rule poller (IW-08) | The Federal Register API for every CFR part in `registries/reg_citations.toml`, the same derived set `reg.ecfr` pins (P6 §47.9), 40 CFR 60 and 98 included; a staged-effective amendment injected into a fixture edition of 192.933 and 192.714 | Every NPRM or final rule touching a cited section opens a review within 7 days; a final rule re-versions rows; every dependent `RegimeRow`, refusal hint and KA tolerance turns `stale` (flagged for review) within one watch cycle; publication, effective and compliance dates are exercised with exact historical replay; stored classes are never edited, and re-evaluations append receipts | M1 (binding); continuous | Outputs `regime_pending`; watch advisory; manual review |
-| GATE-PROG-01 | §55 | R · the month-12 program gate (B5 §8.7; D-12 M2) | `rdt_` reviewer records; D-26-receipted forecasts; RegCo; a packet | Either a reviewer would cite a packet in a dated decision (a private reader trial under INV-RB-09 satisfies this without public naming: OPEN-DLV-7 default), or a set of forecasts is registered with verified independent commitments that precede both the target period and the first public disclosure of the same observation (nowcasts do not count; v6 F67, F76) and resolved. Also: RegCo with a scored public forecast record, one auditable packet, and a single-corridor fixture where a dated event changes the best cross-epoch action | M2 (2027-11-30): recorded by the CI runner at the month-12 evidence cut, any missing demonstration listed, even while BD-204 cannot close | ✖ Program re-scoped before any M3 spending; the owner's continuation decision is a separate CELL-DEC record and marks no missing item complete |
+| GATE-PROG-01 | §55 | R · the month-12 program gate (B5 §8.7; D-12 M2) | `rdt_` reviewer records; D-26-receipted forecasts; RegCo; a packet | Either a reviewer would cite a packet in a dated decision (a private reader trial under INV-RB-09 satisfies this without public naming: OPEN-DLV-7 default), or a set of forecasts is registered with verified independent commitments that precede both the target period and the first public disclosure of the same observation (nowcasts do not count; v6 F67, F76) and resolved. Also require every D-12 M2 demonstration: paired position-matched policies in RegCo, the scored public forecast record, the auditable packet, the single-corridor or prescribed-envelope dated-event flip, and the workbench (§55.5) | M2, class `pass` for original M2 acceptance. At M2 decomposition assign a separate producing bead depending on the gate runner, with a calendar trigger for the 2027-11-30 cut and no dependencies on the demonstration beads. It writes the dated verdict with every missing demonstration, regardless of BD-204 status. A later run on a new cut can qualify the original M2; the dated verdict is retained | ✖ Original M2 remains open. A separate owner's CELL-DEC may authorize a named reduced workstream before spending on it; it marks no original ladder milestone complete |
 | GATE-OPEN-01 | §54 | K · every OPEN is decidable (IW-11) | `registries/open.toml` | Every OPEN has an owner, a default, `needed_by`, and either `blocks` or the explicit `blocks: none` | Assembly; every milestone | Plan not frozen |
@@ -16126,8 +16126,9 @@
      verified under D-26, and resolved; nowcasts do not count.
-2. Every D-12 M2 demonstration exists, as §52.3's row lists them: RegCo with paired position-matched policies
-   (BD-190) and the scored public forecast record (BD-193), the dated-event flip (BD-191) and the auditable packet (BD-194).
-
-The CI runner records the gate at the month-12 evidence cut, listing any missing demonstration, even while BD-204
-cannot yet close; M2 stays open until every demonstration exists. If the gate fails, the program is re-scoped before
-any M3 spending. The owner's options are:
+2. Every D-12 M2 demonstration exists: RegCo with paired position-matched policies (BD-190), the scored public
+   forecast record (BD-193), the dated-event flip (BD-191), the auditable packet (BD-194) and the public workbench
+   (BD-201).
+
+The CI runner records the verdict at the month-12 evidence cut using the dedicated GATE-PROG-01 producer in §52.3.
+BD-204 consumes an eligible PASS. If the dated verdict fails, the original ladder stays open and the owner records
+any separate reduced scope before spending on it. The owner's options are:
 
@@ -17044,3 +17045,3 @@
 | BD-203 | First ModelConditional decisions on `TRK-RATES-01`, under the D-21 rank gate and the confirmation budget | epic | WP-21 | BD-187, BD-191, BD-175, BD-202 | As §55.5's D-21 row: the both-run cell-intersection rule for each pairwise decision; Panel W only for a published ordering of ≥ 4 arms; G an interval from ≥ 24 confirmation seeds per cell; measured tokens per call within the cap, else unranked. If BD-202's record is not qualified, the bead draws no confirmation seed and closes on a typed withheld result (no rank, no G) | D-21 (B7 F66, F68, F69). On current evidence the pilot is expected to stay unranked; smaller differences are reported as "not resolved". |
-| BD-204 | GATE-DLV-02: the M2 acceptance record and GATE-PROG-01, the month-12 program gate | epic | WP-30 | BD-184, BD-186, BD-188, BD-191, BD-193, BD-192, BD-194, BD-195, BD-197, BD-198, BD-199, BD-200, BD-201, BD-203, BD-234 | Every M2 row in §55.5 meets its acceptance class (`fpline gate check --milestone M2`; §51.10). BD-234's review is class `pass` (PLAN_SPINE §D); BD-202's calibration and BD-203's rank gate are class `record` (on current evidence the pilot stays unranked, D-21); GATE-RB-03 is class `kill`, and GATE-MKT-01 takes its §52.3 class (`kill` once 26 resolutions are counted, `record` below that); GATE-PROG-01 is recorded at the month-12 evidence cut (§55.5) | If there is neither a cited packet (private reader trial) nor a set of counted prospective forecasts, the program is re-scoped before any M3 spending, and M3 spends only on the scope the owner's CELL-DEC decision names. |
+| BD-204 | GATE-DLV-02: the M2 acceptance record | epic | WP-30 | BD-184, BD-186, BD-188, BD-191, BD-193, BD-192, BD-194, BD-195, BD-197, BD-198, BD-199, BD-200, BD-201, BD-203, BD-234 | Every M2 row in §55.5 meets its acceptance class (`fpline gate check --milestone M2`; §51.10). BD-234's review is class `pass` (PLAN_SPINE §D); BD-202's calibration and BD-203's rank gate are class `record` (on current evidence the pilot stays unranked, D-21); GATE-RB-03 is class `kill`, and GATE-MKT-01 takes its §52.3 class (`kill` once 26 resolutions are counted, `record` below that); GATE-PROG-01 is class `pass` and comes from its independent producer (§52.3); add that producer as a dependency at decomposition | The owner may authorize a separately tracked reduced scope in CELL-DEC. Original M3 work still depends on accepted original M2. |
 | BD-234 | GATE-GYM-STATREV-01: record the round-3 out-of-family review of D-21 and D-24 as amended (PLAN_SPINE §D) | task | WP-21 | BD-097 | A review by a model family other than that of the reviewed text's last author, and its re-audit by a further family, are recorded as one gate record: every critical or high finding is fixed by an adopted, re-audited amendment or carried as a named OPEN that states its effect on publication. Class `pass`, before M2 | It needs no RegCo, calibration or confirmation run, so it can start in M0 once BD-097 writes gate records; use the R2 amendment and disposition records as inputs. Split from BD-202 in round 2 so that the mandatory review never waits on RegCo (R2-cod1-07). |
```

**Confidence** — high. **Category** — architecture.


---

<!-- from R3-cod3.md -->
## R3-cod3-02 · Make M5 acceptance independent of an approved but unqualified partner

**Sections affected** — §52.3 GATE-DLV-05, §55.8, §57.5 BD-225/226

R2 fixed `cond` to keep the base milestone independent of approved extras. BD-226 still reads as an either/or: once someone approves a partner, it requires BD-225 records, even when a signed agreement or OT qualification is still missing. The acceptance graph has only BD-224. Likewise §52.3 suggests the receipt can include partner scope with GATE-OT-01 alone, which omits the approval and agreement. Under FINAL D-12, record the public scope under all approval states. Gate the separate partner release with its own whole-scope evidence. Replay the approved-but-unsigned and approved-but-failed-OT cases.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -15191,3 +15191,3 @@
 | GATE-OPEN-01 | §54 | K · every OPEN is decidable (IW-11) | `registries/open.toml` | Every OPEN has an owner, a default, `needed_by`, and either `blocks` or the explicit `blocks: none` | Assembly; every milestone | Plan not frozen |
-| GATE-DLV-00, GATE-DLV-01, GATE-DLV-02, GATE-DLV-03, GATE-DLV-04, GATE-DLV-05, GATE-DLV-06 | §57 | D · milestone acceptance records M0–M6 | The acceptance bead of each milestone; one candidate commit, registry revision and frozen evidence cut; the previous milestone's GATE-DLV record; the eligible `gtr_` of each required stage | Written only when every required stage of every gate listed for the milestone meets its acceptance class under §51.10's eligibility rules (`pass`, `record`, `kill` or `cond:<OPEN-id>`); the record itself is never among its inputs; GATE-DLV-02 includes GATE-PROG-01; GATE-DLV-05 includes a partner scope only through GATE-OT-01 | Each milestone | Milestone late, not done; the outstanding stages are reported |
+| GATE-DLV-00, GATE-DLV-01, GATE-DLV-02, GATE-DLV-03, GATE-DLV-04, GATE-DLV-05, GATE-DLV-06 | §57 | D · milestone acceptance records M0–M6 | The acceptance bead of each milestone; one candidate commit, registry revision and frozen evidence cut; the previous milestone's GATE-DLV record; the eligible `gtr_` of each required stage | Written only when every required stage of every gate listed for the milestone meets its acceptance class under §51.10's eligibility rules (`pass`, `record`, `kill` or `cond:<OPEN-id>`); the record itself is never among its inputs; GATE-DLV-02 includes GATE-PROG-01; GATE-DLV-05 closes the public evidence-map scope and records the current partner disposition. A separate partner release requires an in-scope owner decision, a signed agreement and BD-225's passing GATE-OT-01 evidence | Each milestone | Milestone late, not done; the outstanding stages are reported |
 | GATE-COUP-01 | §51 | K · oracle isolation | Production closures; capture records | No oracle in any production closure; 100% of active fixtures have capture records | Static closure check from commit 1; the full M0 record once the KA runner and gate records exist (BD-041, BD-097) | Build blocked |
@@ -16336,4 +16336,5 @@
 
-**Kill and continue.** Under the OPEN-OPERATOR-SHADOW default no lane starts, so M5 closes on the map alone and the
-operations layer stays ModelledUncalibrated (D-35). Site-level engineering of record stays outside the plan through M6.
+**Kill and continue.** M5 closes on the map and records the disposition of the separate partner lane. A pending,
+unsigned or unqualified partner lane keeps operations ModelledUncalibrated (D-35). Site-level engineering of
+record stays outside the plan through M6.
 
@@ -17082,3 +17083,3 @@
 | BD-225 | The operator-data lane, only with owner approval (OPEN-OPERATOR-SHADOW) and a signed partner: GATE-OT-01 first; Prover on real meter data; a one-way file drop | epic | WP-28 | BD-223 | GATE-OT-01 passes before any byte arrives; outputs keep every D-02 flag false and stay advisory | Under the default no lane starts. D-35: no inbound path to OT, no credentials. |
-| BD-226 | GATE-DLV-05: the M5 acceptance record | epic | WP-30 | BD-224 | Every M5 row in §55.8 meets its acceptance class (§51.10); the operator lane is class `cond:OPEN-OPERATOR-SHADOW`: BD-225's records if a partner was approved, else the no-partner fallback recorded | With no partner, M5 closes on BD-224 alone and the ops layer stays ModelledUncalibrated (D-35). BD-225 waits on the owner, so it is not a blocker and sits in no acceptance closure (§55.10). |
+| BD-226 | GATE-DLV-05: the M5 acceptance record | epic | WP-30 | BD-224 | Every M5 row in §55.8 meets its acceptance class (§51.10); the public evidence map from BD-224 closes the base scope and the receipt records the partner disposition under `cond:OPEN-OPERATOR-SHADOW` | BD-225 stays outside the milestone closure in every approval state. Before partner intake require the scoped approval, signed agreement and GATE-OT-01 PASS. Without eligible partner evidence the ops layer stays ModelledUncalibrated (D-35). |
 
```

**Confidence** — high. **Category** — correctness.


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


---

<!-- from R3-cod3.md -->
## R3-cod3-07 · Run the floor gate whenever eligibility to schedule, fund or price a duty changes

**Sections affected** — §22.10, §52.3 KILL-HOOP-1, §53.1 RISK-52, §57.4 BD-167

The R2 owning section made KILL-HOOP-1 run on changes to Tailboard, capital, the `igp_` and `rcl_`, but the register still says M1 and every release. The headline predicate also misses a selected `cpg_` case that retains the duty ID while narrowing the restriction or making its funding contingent on recovery. The owning test checks scope, restrictions and discharge. Copy its trigger and witness contract into the register and producer so the candidate cannot report a passing capital path while losing a duty at settlement or crew scheduling.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -15044,3 +15044,3 @@
 | GATE-GIRTH-KAT-01 [GATE-GIRTH-KAT] | §22 | K · burst cards vs published examples | Modified and original B31G, RSTRENG, DNV-RP-F101 worked examples | Exact to published precision | M3, class `cond:OPEN-SAFE-2` (under the default: `record`, fallback shipped) | Published-paper formulas; `StandardConformance` withheld |
-| KILL-HOOP-1 | §22 | K · the floor holds (D-03) | ≥ 10⁶ realisations over every generator family, including simultaneous incomparable duties, missing inputs, pause and resume, and resource contention; required and scheduled actions compared by action ID on every registered edition; seeded headline-preserving mutations (§22.10) | Every seeded mutation fails; 0 proposals that drop, defer, downrank or reclassify a floor action, or that extend a transient deadline by retry, restart or missing data; `Indeterminate` holds only the affected recommendations and routes review to a verified non-controller human; elective options ranked only against a floor-preserving add-only comparator with identical crew, outage and budget limits (C-17; D-03) | M1; every release | ✖ Release blocked; zero tolerance |
+| KILL-HOOP-1 | §22 | K · the floor holds (D-03) | ≥ 10⁶ realisations over every generator family, including simultaneous incomparable duties, missing inputs, pause and resume, and resource contention; required and scheduled actions compared by action ID on every registered edition; seeded headline-preserving mutations (§22.10) | Every seeded mutation fails. Preserve each action's ID, scope, original deadline, restrictions and discharge predicates. Zero dropped, deferred, downranked or reclassified actions and zero transient deadlines extended by retry, restart or missing data; `Indeterminate` holds only the affected recommendations and routes review to a verified non-controller human; elective options ranked only against a floor-preserving add-only comparator with identical crew, outage and budget limits (C-17; D-03) | M1; every release; CI on any change to scheduling, funding or pricing a floor action (§22.10, including the Tailboard, `cpg_`, `igp_` and `rcl_` paths) | ✖ Release blocked; zero tolerance |
 | GATE-HOOP-GEN-02 | §22 | R · rankings stable across generator families (D-33) | A frozen claim roster of ≥ 5 floor-preserving elective dig policies (identical budgets; anchors and the constraint-envelope baseline outside τ); ≥ 3 families passing GEN-01; an identical-budget add-only comparator; the constraint-envelope baseline | Register a simultaneous confidence set of family mean contrasts from jointly coherent score vectors. For each vector, an oriented pair sign is 0 inside or on the frozen practical tolerance and ±1 outside it; never close pairwise ties transitively. For two families, τ is the dot product of these pair-sign vectors divided by the product of their Euclidean norms (τ-b at zero tolerance). Compute the smallest and largest compatible τ over the joint set (or certified outer extrema). Any compatible state with a zero norm in either family makes that pair unresolved, blocking both publication and withdrawal. Publication requires every family pair well-defined with smallest compatible τ ≥ 0.6, and each ranked policy beats the constraint-envelope baseline in an independent family (C-16; D-33 as amended by AM-21) | M4 | ✖ A family pair with all compatible states well-defined and largest compatible τ < 0.2 withdraws the integrity leaderboard; otherwise an unresolved result (including any compatible zero-norm state) publishes no ranking, and an inconclusive full-size retest suspends earlier integrity ranks |
@@ -15344,3 +15344,3 @@
 | RISK-51 | **The integrity leaderboard measures the generator;** CPM parity is tuned to self-reported rates (B6 P3, P9) | M | M | GEN-02 τ falls between releases; scores rise without time-to-detect gains | D-33's envelope baseline; withdrawal at τ < 0.2; LDS scored per size class | §22, §23 | GATE-HOOP-GEN-02, GATE-HOOP-LDS-01 |
-| RISK-52 | **Floor bypass.** A "quick estimate" verb returns a class without `class_floor`, or contention delays a floor action (B6 P2) | L | H | Any verb output without `class_floor` | KILL-HOOP-1 in CI with all four predicates | §22 | KILL-HOOP-1 |
+| RISK-52 | **Floor bypass.** A "quick estimate" verb returns a class without `class_floor`, or contention delays a floor action (B6 P2) | L | H | Any verb output without `class_floor` | KILL-HOOP-1 in CI on every §22.10 change trigger, including a mutation that keeps the ID, class and deadline but loses scope, a restriction or discharge evidence | §22 | KILL-HOOP-1 |
 | RISK-53 | **asupersync universe drift and Cx leak.** There are four universes; crates.io fnx-runtime 0.4.1 caps asupersync below 0.7; Cx gets threaded into kernels; fastmcp is linked into the main graph (B4 #1, #8; C099/C108) | H | M | Two asupersync versions in one graph; bump receipts over 1 agent-day | INT-AS-001; satellite workspaces; ≤ 8 Cx crates | §40 | GATE-PIN-BUMP, KILL-AS |
@@ -15987,3 +15987,3 @@
 | BD-166, BD-167 | KA-PIG-04, -05; KA-HOOP-01..04; KA-NET-01; GATE-NET-REG-01; KA-FLU-03 | Exact to the stated precision |
-| BD-167 | KILL-HOOP-1 | 0 proposals that drop, delay or reclassify a floor action, compared by action ID, in ≥ 10⁶ realisations; every seeded headline-preserving mutation fails |
+| BD-167 | KILL-HOOP-1 | 0 floor-action violations in ≥ 10⁶ realisations under §22.10's full ID, scope, deadline, restrictions and discharge comparison; every seeded headline-preserving mutation fails |
 | BD-168 | GATE-HOOP-TARP-01, KA-TAIL-01, GATE-CONSOLE-01 | 0 silent `Indeterminate` → `NotTriggered` and exactly one escalation per overdue occurrence; exact disposition and clock per action on ≥ 40 reportability cases; cadence calendars exact |
@@ -16985,3 +16985,3 @@
 | BD-166 | Regime rows with CFR edition dates: 192.465, .705, .706, .607 and .624; 192.631 and 195.446; OOOOb/c and WEC status cards; KA-PIG-04 and -05; KA-BLOW-02 and GATE-BLOW-02 | task | WP-26 | BD-063, BD-066, BD-165 | GATE-REG-01 (M1 part): every row carries a CFR edition date and a pending-rule watch, and a touching rule opens a review within 7 days; KA-PIG-04 (13, 150 and 150 tests) and KA-PIG-05 (class-change divisors 1.39, 1.67, 2.00) exact; KA-BLOW-02 exact on EPA's pinned W-14A/B example; GATE-BLOW-02: BD-165's watch opens a review within 7 days of any touching NPRM or final rule in the derived Title 40 set (§47.9); a final rule re-versions the row | The floor is versioned by CFR edition because PHMSA-2025-0019 is pending (MOR A6). `fpline-pigtrap`, `-girth`, `-hoop` and `-blowdown` first ship here (P5 §42.3). |
-| BD-167 | `fpline-integrity` burst and PIR cards (KA-HOOP-01..04: KA-HOOP-01 is original and modified B31G, KA-HOOP-02 is RSTRENG effective area, KA-HOOP-03 is aliased KA-NET-02; plus KA-FLU-03), KA-HOOP-06 reassessment calendars, the class-location calculator (KA-NET-01, GATE-NET-REG-01) and the KILL-HOOP-1 harness with D-03's floor property tests | task | WP-26 | BD-166, BD-014 | All KAs exact to their stated precision; property tests reject any proposal that drops, delays or reclassifies a floor action, compared by action ID on every edition, including under resource contention, and every seeded headline-preserving mutation fails; no path sets `hca_designation` | D-03 (B7): models may add options and never remove floor actions. `fpline-integrity` first ships at M1 with these cards (P5 §42.3; OPEN-SAFE-4). |
+| BD-167 | `fpline-integrity` burst and PIR cards (KA-HOOP-01..04: KA-HOOP-01 is original and modified B31G, KA-HOOP-02 is RSTRENG effective area, KA-HOOP-03 is aliased KA-NET-02; plus KA-FLU-03), KA-HOOP-06 reassessment calendars, the class-location calculator (KA-NET-01, GATE-NET-REG-01) and the KILL-HOOP-1 harness with D-03's floor property tests | task | WP-26 | BD-166, BD-014 | All KAs exact to their stated precision; property tests reject any proposal that drops, delays or reclassifies a floor action, compared by action ID, scope, original deadline, restrictions and discharge predicates on every edition, including under resource contention, and every seeded headline-preserving mutation fails; register the §22.10 code-change trigger for later crew, capital and recovery paths; no path sets `hca_designation` | D-03 (B7): models may add options and never remove floor actions. `fpline-integrity` first ships at M1 with these cards (P5 §42.3; OPEN-SAFE-4). |
 | BD-168 | Alarm and reportability automata in `fpline-console` and `-tailboard`: GATE-HOOP-TARP-01, KA-TAIL-01, GATE-CONSOLE-01 and KA-CON-02; register OB-NRC-1H, OB-NRC-48H, OB-INCIDENT-RPT, OB-INCIDENT-SUPP, OB-SRC-5WD and OB-SRC-MAOP-5CD in `registries/obligations.toml` (§39.7) | test | WP-26 | BD-166 | Zero silent `Indeterminate` → `NotTriggered`; exactly one escalation per overdue occurrence; exact disposition and clock per action on ≥ 40 reportability cases, including replay of the registered obligations after crash and resume; cadence calendars exact; KA-CON-02 run lengths exact on pinned Gaussian sequences; detailed logging | Gym only. No controller-facing surface exists at any milestone (D-04). |
```

**Confidence** — high. **Category** — robustness.


---

<!-- from R3-cod3.md -->
## R3-cod3-08 · Separate M3’s FA status receipt from the certification run

**Sections affected** — §25.5, §52.3 GATE-FA-02/03, §55.6, §57.5 BD-214

BD-214 is a strict ancestor of BD-215 and can close on FA unavailable, but §52.3 tags FA-02 and FA-03 as M3 without an unavailable-eligible stage. The default rules require FA-03’s PASS and give FA-02 a ✖ branch for a failed pin bump, which cannot execute when there was no comparison. BD-214 also makes FA’s reachability depend on sharing asupersync 0.7.0 even though D-30 qualifies a subprocess. Use a base status stage that names the admitted subprocess pin or records a typed unavailable reason. Keep the existing certification proof as a claim prerequisite.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -15066,4 +15066,4 @@
 | GATE-FA-01 | §25 | P · FA bridge admission | INT-FA-PL-001 (§52.4) | Pass; required before any FA-certified output | Trigger from M2 (BD-196), in no M0–M2 acceptance closure (D-12); BD-214 records its status at M3, FA unreachable as unavailable, never as a measured failure | ✖ On a measured failure, KILL-FA-FIT or KILL-FA-SCALE; FA unavailable: the shadow books stay and no FA-certified output is made (D-30) |
-| GATE-FA-02 | §25 | P · shadow vs FA | 50 sampled episodes per FA pin bump | Differential conformance | M3 onward | ✖ FA bump refused; if FA is unreachable, the shadow executor stays the books and no certified-episode claim is made (D-30) |
-| GATE-FA-03 | §25 | F · certified-episode size | A 10-year certified RegCo episode | ≤ 2,500 entries per certified episode [HYP, C010]; the one-hour figure measured on a release build (C-26) | M3 | ✖ Period summaries only |
+| GATE-FA-02 | §25 | P · shadow vs FA | 50 sampled episodes per FA pin bump | Differential conformance | M3 base status, class `record` (BD-214): record the comparison or NOT-RUN with the failed or unavailable admission prerequisite. Separate PASS on each eligible FA pin before certified output and at every pin bump | ✖ FA bump refused; if FA is unreachable, the shadow executor stays the books and no certified-episode claim is made (D-30) |
+| GATE-FA-03 | §25 | F · certified-episode size | A 10-year certified RegCo episode | ≤ 2,500 entries per certified episode [HYP, C010]; the one-hour figure measured on a release build (C-26) | M3 base status, class `record` (BD-214): record the measurement or NOT-RUN with the failed or unavailable admission prerequisite. Separate qualified size and runtime evidence is required for a certified episode | ✖ Period summaries only |
 | GATE-CLOSE-01 | §25, §14 | K · period close with vintages (B4 T-7) | A synthetic system with a 9-month PPA sequence | An out-of-band residual is refused and opens a case; a re-close writes v2 and never mutates v1 | M1 | ✖ If an agent action can move L&U to balance, the authority model is redesigned |
@@ -17060,3 +17060,3 @@
 | BD-213 | Gym physics episodes: Linepack in the world engine, scored apart from commercial tiers; GATE-GYM-PARITY-01 on SYS-GAS-2; GATE-GYM-THRU-01; GATE-GYM-MEMO-01 (IW-15, conditional) | epic | WP-21 | BD-210, BD-211, BD-212 | The parity member reproduces Emerson I daily throughput and p.508 fuel within each series' declared tolerance; every tier meets its throughput target with ≥ 2× headroom; memoization on and off give byte-identical C0 columns, C1 trajectories, observations, exceptions and conduct evidence, paired event-timing and configuration cases included, or it stays off | Tiers R and L keep fitted physics; physics episodes are scored separately (OPEN-GYM-4). Episodes that score LAUF, energy or measurement use GERG-based truth (OPEN-HYD-3). The memo cache lives only inside `fpline-scored`. |
-| BD-214 | The FA bridge: certified evaluation episodes; GATE-FA-02 and -03 | epic | WP-18 | BD-197, BD-145, BD-196 | Shadow and FA agree on 50 sampled episodes per FA pin bump; a 10-year certified RegCo episode stays within 2,500 entries and 1 hour. If FA is not reachable on asupersync 0.7.0 at the M3 planning round (OPEN-DLV-10), the record says unavailable, not a measured failure: shadow execution continues, FA-certified wording is withheld, and the bead closes on that record | The 2,500-entry cap rests on debug-build constants [HYP] until a release-build fit (MOR C010; OPEN-SUB-10). FA's alignment has no date, so neither M3 nor M4 (BD-220) may wait on it. |
+| BD-214 | The FA bridge: certified evaluation episodes; GATE-FA-02 and -03 | epic | WP-18 | BD-197, BD-145, BD-196 | Shadow and FA agree on 50 sampled episodes per FA pin bump; a 10-year certified RegCo episode stays within 2,500 entries and 1 hour. Base M3 records the qualified subprocess pin and the results, or the failed or unavailable prerequisite and the shadow-books disposition. INT-FA-PL-001 governs admission independently of host asupersync alignment; a certified episode requires its own passing evidence | The 2,500-entry cap rests on debug-build constants [HYP] until a release-build fit (MOR C010; OPEN-SUB-10). FA's alignment has no date, so neither M3 nor M4 (BD-220) may wait on it. |
 | BD-215 | GATE-DLV-03: the M3 acceptance record | epic | WP-30 | BD-206, BD-207, BD-210, BD-211, BD-212, BD-213, BD-214 | Every M3 row in §55.6 meets its acceptance class (`fpline gate check --milestone M3`; §51.10) | M3 is the first milestone that may depend on frankensim leaves and the FA bridge. A failed KILL-PHYS-NULL leaves fitted physics in place and blocks no commercial work. |
```

**Confidence** — high. **Category** — architecture.

