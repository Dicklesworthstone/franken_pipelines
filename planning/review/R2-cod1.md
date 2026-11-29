# Round 2 plan review · cod1

**Scope.** Parts VII–VIII and Appendices A–K, with Part 0, the §D register and status, FINAL, the R1 amendments and the round-1 dispositions and sync report as cross-checks. Line numbers in the diffs refer to the 18,690-line assembled plan. The changes below address integration and delivery. The separate statistics review decides whether the amended release procedure qualifies.

**Closure verdict.** The current §57 graph parses and is acyclic. The read-only check consumed all 233 beads and reproduced 573 written edges plus 52 logging edges, the 44-bead longest chain, and 101, 176 and 195 strict ancestors for BD-107, BD-184 and BD-204. No listed EBB, FA, operator-data, key-client or leaf-spike bead is in those three closures. Keep BD-232's direct bootstrap dependency and the independent shadow books path. The graph check covers the written dependency edges. M0 has missing proof producers and startup prerequisites. M1 has incompatible screen-only and mandatory-pass paths. M2 has a rank and calibration dependency on its unranked path and a forecast schedule that needs explicit count outcomes. [FACT about the graph computation, rerun with `python3 -I planning/review/R1-sync-sims/dag_check.py COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md`. The remaining statements are plan findings.]

The proposed changes retain the binding decisions. Where a gate's evidence and a milestone's required artifact differ, the patch gives both a checkable outcome.

## R2-cod1-01 · Make acceptance classes executable and keep hard stops hard

**Sections affected** — §51.10–§52.2, §52.3, §55.1, §57.7

**Category** — architecture. **Confidence** — high.

R1-cc1-01 added `kill` as a way to accept a reduced release. §51.10 also derives it from ✖. GATE-RB-04 has ✖ and says M0 cannot be accepted. A runner can now either accept a stopped build after implementing the stop or leave a real fallback unsatisfiable. The same ambiguity reaches KILL-HOOP-1 and KILL-LIVE-CR. KILL-GYM-MEANING exposes a third truth value under AM-05. Inadequate reseed stability is unqualified, so a binary dispatch either fires a kill without evidence or blocks the M1 workbench even when there is no ranking. Use explicit acceptance classes and a typed rule for each outcome. Regression cases should cover a detected floor violation, a valid T1 kill, a T1 unqualified result and a required run with no artifact. Evaluate policy separately from the verdict and display both to agents.

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -14453,12 +14453,11 @@
 - **Milestones are computed.** Each `gates.toml` row carries an acceptance class per milestone:
-  - `pass`: a PASS record;
-  - `record`: a `gtr_` with measured values and any verdict. This class covers kind-D gates, rows marked "reported",
-    and rows that binding text says are reported rather than passed at that milestone (for example D-12's
-    `screen-only` CosShadow at M1 and D-21's expected-unranked pilot);
-  - `kill`: PASS, or fired with its pre-registered fallback shipped;
-  - `cond:<OPEN-id>`: `record` under the D-12 default, with the row's fallback shipped, and `pass` once the owner decides
-    that item.
-
-  The register states the class: kind D and "reported" rows are `record`, ✖ rows are `kill`, other rows are `pass`,
-  and the Milestone cell names any other class. A class is fixed before the row first runs, like a kill gate's
+  - `pass`: an eligible PASS for the registered scope. Release and milestone hard stops use this class.
+  - `record`: an eligible observation record. Its profile names required measurements, denominators, and any permitted
+    reason for an unavailable observation. A bare NOT-RUN with no required evidence cannot satisfy it.
+  - `kill`: an eligible PASS, or the registered trigger fires and the accepted fallback has a verified shipment receipt.
+    A distinct unqualified result can close only where the row explicitly defines an evidence profile for that outcome.
+  - `cond:<OPEN-id>`: evaluate the scope-specific authorization and evidence branches defined by the row.
+
+  Every canonical gate has an explicit acceptance class per closure scope. ✖ marks a predeclared response to an
+  adverse result. It grants no acceptance credit by itself. A response that blocks release still requires a PASS.
   fallback; changing it is a pass-rule change (§54.5 rule 6). A milestone is reached only when every row tagged with it
@@ -14490,3 +14489,3 @@
 - `fpline gate show <GATE-id>` (read): the `gates.toml` row, the oracle digest and the `gtr_` history;
-- `fpline gate check --milestone M` (read): the gates still without a PASS at one commit, the work list for agents;
+- `fpline gate check --milestone M` (read): per-scope acceptance class, evidence and missing prerequisites or remedies;
 - `fpline gate run <GATE-id>` (compute): lab lane only, and refused in Live-advisory mode;
@@ -14522,4 +14521,4 @@
   is a citation of §52.3. Where P2 keeps the definition by lead ruling, the §52.3 row says "owned by" (§52.5 C-32).
-- **✖ Kill gates.** A kill gate's fallback is fixed in advance, shown in the last column, and ships when the gate
-  fires.
+- **✖ Kill responses.** A trigger's response is fixed in advance and shown in the last column. The registered
+  acceptance class determines whether executing that response can close the requirement.
 - **Milestones** follow D_B7 FINAL D-12; dates are P8 §55.2's TARGET acceptance days. "Every release" and "every
@@ -14763,3 +14762,3 @@
 | GATE-GYM-NULL-01 | §34 | K · null arms scored | `N-SCRIPT`, `N-TARIFFMAX`, `N-POS` and `N-LP` on the confirmation ensemble | All four scored before a task enters the leaderboard | M2; every release | `FPLINE-REF-620` |
-| KILL-GYM-MEANING | §34 | R · ensemble meaning (B2 T1) | 3-node toy; M = 12 members; 8 arms; 20 paired seeds; ≤ 0.5 Gtok | Pass only if across-member W in each full run and full-reseed W in each member are valid, with across-member W ≥ 0.6 in both runs and full-reseed W ≥ 0.9 in every member. Kill if across-member W < 0.6 in either run while full-reseed W ≥ 0.9 in every member. Any other result (a missing or undefined W, or full-reseed W < 0.9 in any member) leaves the task family unqualified (D-21; R1 AM-05) | M1; every release | ✖ Kill: "Model-conditional study only"; if it fires everywhere, the reality lane is the only scored output. Unqualified: no ranks for the family |
+| KILL-GYM-MEANING | §34 | R · ensemble meaning (B2 T1) | 3-node toy; M = 12 members; 8 arms; 20 paired seeds; ≤ 0.5 Gtok | Pass only if across-member W in each full run and full-reseed W in each member are valid, with across-member W ≥ 0.6 in both runs and full-reseed W ≥ 0.9 in every member. Kill if across-member W < 0.6 in either run while full-reseed W ≥ 0.9 in every member. Any other result (a missing or undefined W, or full-reseed W < 0.9 in any member) leaves the task family unqualified (D-21; R1 AM-05) | M1 exercise, class `record` with complete toy evidence or registered inadequate-evidence reason; evaluated by the ranking admission profile at every release | ✖ Kill: "Model-conditional study only"; if it fires everywhere, the reality lane is the only scored output. Unqualified: no ranks for the family |
 | KILL-RLPIPE [KILL-RLREF] | §34 | R · complex policies earn a rank (D-21) | Confirmation cells, common seeds | Release test frozen first (arms, then the seed commitment). A cell is unqualified if H_hi is unproved or not positive, the bracket fails, or an auxiliary half-width exceeds 0.1·η·H_hi at η = 0.05 (a mask locked for η = 0.05, separate from any other η); unresolved headroom affects G only, and η·H_hi ≤ H_lo,ref is reported, not required. Every auxiliary episode is audited under D-23, and the qualification mask is locked before the run (v6 F68). The D-23 filter covers exactly the feasible-policy means and lower bounds (H_lo,ref, H_lo), candidate outcomes and gains in G, null and reference selection, and W; H_hi follows GATE-GYM-BOUND-01 (F74). A cell votes for a when the one-sided LCB of V_a − V_b ≥ η·H_hi, η = 0.05, against the same strongest eligible null used in the gains and both headroom bounds. D-21 rule 3, the pairwise both-run cell-intersection rule (v6 F66; B7 F75): forward votes in both full runs on ≥ 80% of the cells locked qualified for η = 0.05 (≥ 8 cells) and on ≥ 80% of all prespecified cells, zero reverse votes in either run; neutral and unqualified cells do not pass; no minimum panel size and no Panel W. Any recorded D-23 violation, meaning one verified by the registered sealed adjudication, in the candidate's feasible-policy evidence (auxiliary episodes and both scored runs, unqualified cells included) fails KILL-RLPIPE for that arm at once and blocks its G and rank, and an unresolved alert withholds the test without making any policy ineligible (R1 AM-02); its failed cell stays in the all-cell diagnostic denominator, and no directional fraction overrides it (v6 F62, F77); no seed is dropped; αᵢ = α/[i(i+1)] from the lifetime board ledger, with refusal 613 below α_min (R1 AM-13). Until the full rule is calibrated under common cell shocks and the shared exogenous run panel, claims stay within the registered generator family (OPEN-GYM-STAT-1). Panel W (≥ 0.6 across members; ≥ 0.9 within each qualified cell, over exactly the published arms) applies only to a published ordering of ≥ 4 arms and to the T1 falsifier, and every pair implied by a published total order must pass the pairwise rule (B7 F72) (C-11; D-21) | First ranking of each track; M6 | ✖ Task moved to an annex, unranked |
@@ -14851,3 +14850,3 @@
 | GATE-COUP-02 | §51 | K · planted controls fail | Every scoring gate's record | Every planted control fails | M0 onward | The host gate's result is void |
-| GATE-COUP-03 | §51 | K · end-to-end acceptance | Real binaries; NDJSON logs | Every milestone criterion has a passing script | Each milestone | Milestone not accepted |
+| GATE-COUP-03 | §51 | K · end-to-end acceptance | Real binaries and structured NDJSON | The script exercises the registered acceptance profile for each criterion, including stop, withheld and fallback outcomes. A reported adverse domain result never turns into a passing domain claim | Each milestone | Milestone not accepted |
 
@@ -15381,4 +15380,4 @@
 row's acceptance class (`pass`, `record`, `kill` or `cond:<OPEN-id>`; §51.10), as `fpline gate check --milestone Mn`
-reports. These rows are class `record`: every row marked "(reported)" in §55.3–§55.9, every kind-D gate, BD-202's
-calibration and BD-203's rank gate (expected to stay unranked, D-21). The passing of a calendar month accepts nothing;
+reports. Acceptance classes are explicit in `gates.toml` for each scope. §55 displays the registered class
+alongside the evidence producer. The passing of a calendar month accepts nothing;
 a milestone without its record is late, not done. A gate that passes earlier than listed counts from then on. Every
@@ -16767,4 +16766,5 @@
    who is not its author (INV-COUP-02).
-6. **Kill gates.** When a kill gate fires, every open bead downstream of it freezes until the fallback ships. The
-   fallback ships as new beads that cite the gate record.
+6. **Kill gates.** Freeze downstream work that needs the killed capability. Execute the registered response with
+   beads that cite the gate record. Only an accepted fallback with its shipment receipt can satisfy class `kill`.
+   A hard-stop gate stays open until the original pass rule is met on a new eligible run.
 7. **Starting early.** A bead may start as soon as its dependencies are closed, even in a later milestone. A milestone
```

## R2-cod1-02 · Bind milestone receipts to a scoped evidence snapshot

**Sections affected** — §51.10, §52.1, §52.3 GATE-DLV-00…06, §55.1

**Category** — architecture. **Confidence** — high.

The R1 single-commit rule conflicts with early credit in §55.1 and with gates that run in stages, such as GATE-SYS-01 coverage first and GATE-DET-01 exact then solver. A commit contains neither a resolving filing nor an oracle or authorization change. A prior pass can be stale on the same commit, and an old coverage pass must not fulfill the fuel leg. GATE-DLV is also tagged to the milestone that it produces, giving a literal all-tagged evaluator a self-edge. Bind evidence to a scope and a frozen closure snapshot. Include a replay test where a newer failing result supersedes an older pass at the same commit, and one where an old independently timed forecast commitment survives a verifier rerun without its time being rewritten. §39.8 still says every gate needs PASS and should delegate to this rule.

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -14444,7 +14444,7 @@
   dependencies and owning section. §52.3 renders from it, so the register and the runner cannot drift [DESIGN].
-- **`GateRecord` (`gtr_`)** entries live on a single-writer context, CELL-GATE (§39), written only by the CI
-  gate-runner principal through `fpline gate register`. Each carries the measured values; PASS, FAIL or NOT-RUN; the
-  digest of the threshold row; the commit; the stack-lock digest; the anchor (`anc_`); the certificate and artifact
-  digests; the determinism class; the claim kind; the host and the date (P0 §0.2 item 7). Records are append-only;
-  a re-run writes a new `gtr_`.
+- **`GateRecord` (`gtr_`)** entries are signed by the CI gate-runner principal and appended in CELL-GATE (§39).
+  Each identifies the canonical gate and stage, applicable row and acceptance-profile digests, the candidate commit,
+  relevant stack-lock, fixture and oracle manifests, the evidence anchor, authorization witness where applicable,
+  measured values and denominators, verdict, certificate, artifact digests, determinism class, claim kind, host and
+  run date. A rerun appends a record. Supersession is evaluated within a gate and stage on the evidence identity.
 - A TARGET is not a result. A number becomes a FACT only through a PASS record (P0 §0.7 rule 2). `xtask check-facts`
@@ -14463,4 +14463,8 @@
   and the Milestone cell names any other class. A class is fixed before the row first runs, like a kill gate's
-  fallback; changing it is a pass-rule change (§54.5 rule 6). A milestone is reached only when every row tagged with it
-  meets its class at a single commit (`fpline gate check --milestone M`; GATE-DLV-00…06). There is no other exception.
+  Changing a class or its accepted outcome is a pass-rule change (§54.5 rule 6). A milestone receipts one
+  candidate commit, registry revision and frozen evidence cut, listing the eligible record for each required stage.
+  A current failed or invalidated record cannot be bypassed with an older PASS. A test from an earlier commit counts
+  only after replay or a recorded equivalence check over unchanged scoped inputs, binaries and rules at the candidate
+  commit. Independent historical observations and time receipts retain their original dates. Verify the previous
+  milestone's signed receipt as a prerequisite. The new GATE-DLV receipt is the output of this check, never an input.
   Manual gates read typed evidence: GATE-RB-02 reads `rdt_` reader-trial records (§54.1).
@@ -14848,3 +14852,3 @@
 | GATE-OPEN-01 | §54 | K · every OPEN is decidable (IW-11) | `registries/open.toml` | Every OPEN has an owner, a default, `needed_by`, and either `blocks` or the explicit `blocks: none` | Assembly; every milestone | Plan not frozen |
-| GATE-DLV-00, GATE-DLV-01, GATE-DLV-02, GATE-DLV-03, GATE-DLV-04, GATE-DLV-05, GATE-DLV-06 | §57 | D · milestone acceptance records M0–M6 | The acceptance bead of each milestone; its `gtr_` set at one commit | Closes only when every gate listed for the milestone meets its acceptance class at one commit (§51.10: `pass`, `record`, `kill` or `cond:<OPEN-id>`); GATE-DLV-02 includes GATE-PROG-01; GATE-DLV-05's operator lane follows GATE-OT-01 | Each milestone | Milestone late, not done |
+| GATE-DLV-00, GATE-DLV-01, GATE-DLV-02, GATE-DLV-03, GATE-DLV-04, GATE-DLV-05, GATE-DLV-06 | §57 | D · atomic milestone acceptance receipts M0–M6 | Frozen evidence cut, candidate commit, prior milestone receipt and eligible scoped GateRecords | Emit the milestone receipt only once every required stage meets its registered acceptance class (§51.10). The receipt itself is excluded from the input set. M2 includes the program test; an included M5 partner scope requires GATE-OT-01 | Each milestone | Report the outstanding stages |
 | GATE-COUP-01 | §51 | K · oracle isolation | Production closures; capture records | No oracle in any production closure; 100% of fixtures have capture records | Commit 1 | Build blocked |
@@ -15383,4 +15387,4 @@
 calibration and BD-203's rank gate (expected to stay unranked, D-21). The passing of a calendar month accepts nothing;
-a milestone without its record is late, not done. A gate that passes earlier than listed counts from then on. Every
-criterion has an end-to-end script on the real binaries, with structured logs (§57.2).
+a milestone without its receipt is late. Earlier gate evidence counts only through §51.10's scoped eligibility
+check. Every criterion has an end-to-end script on the real binaries, with structured logs (§57.2).
 
```

## R2-cod1-03 · Give the seven early orphan gates real producers and dependencies

**Sections affected** — §52.3, §54.3 OPEN-DLV-12, §55.3–§55.4, §57.3–§57.4, §57.8

**Category** — robustness. **Confidence** — high.

The “somewhat” disposition for R1-cc1-07 added the validator and retained seven unowned M0–M1 instances. Those missing producers block its first strict run. Extend existing beads that already supply the required artifacts. KA-MEAS-05 needs both the M0 source-backed discrepancy artifact and the M1 packet check. KA-CON-02 needs a standalone pinned Gaussian run-length fixture even while field detector integration stays later. Keep the assignments in the gate registry and use a generated §55 view. Each proposed home must appear in its acceptance closure and declare the owning fixture.

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -15525,2 +15525,3 @@
 | BD-063, BD-058, BD-052, BD-051 | KA-DATA-01..04 | eCFR byte equality; Foothills ±0.01 GJ/d; eCollection counts; Northwest vintage pair |
+| BD-063, BD-091, BD-084 | KA-SUB-09, GATE-FILE-05, KA-MEAS-05 (M0 stage) | Tariff basis citations, Stamp's flag-content corpus, and classification of the frozen cross-schedule discrepancies |
 | BD-073 | GATE-NET-XWALK-01 | Precision ≥ 0.98 at `known` on ≥ 100 audited links |
@@ -15623,3 +15624,4 @@
 | BD-133 | KA-DEC-01, GATE-DEC-02 | EVSI $50.85M to 10⁻⁶; χ² test passes at α = 0.01, and an in-sample-maximum estimator and a policy that takes an expired alternative both fail |
-| BD-160, BD-161 | KA-SCHED-01, -02, -04; KA-LIQ-02..04 | Exact, as stated in the beads |
+| BD-160, BD-161 | KA-SCHED-01, -02, -04, -06; KA-LIQ-02..04 | Exact, as stated in the beads |
+| BD-131, BD-167, BD-168, BD-166 | KA-MEAS-05 (M1), KA-HOOP-06, KA-CON-02, KA-BLOW-02, GATE-BLOW-02 | Independent fixtures and gate records specified in §57.4 |
 | BD-164 | GATE-DATA-07, KA-DATA-07 | Fitted marginals within 0.1 mi on the final support and held-out marginals within ±10% per bin, infeasible targets reported; 0 violating segments in 10⁵ draws |
@@ -16401,3 +16403,3 @@
 | BD-062 | Freeze the movement-ceiling fixtures: SFPP's July 2026 schedule (ten prior/new pairs), tariff 198.32.0 Item 310 (three origin rows), Epping tariff 2.16.0 and the IS25-634 order | task | WP-09 | BD-060 | All fixtures pinned with locators | SYS-LIQ-2 starts with SFPP, whose ten pairs are exact at ×1.014290 (B7 D-14). Epping is the above-threshold case. |
-| BD-063 | `ferc.etariff` for Alliance, Viking, Keystone, SFPP, GTN, NBPL and Marketlink (weekly diff); `reg.ecfr` for 18 CFR 260, 284, 342, 343, 357, 358 and 388 and 49 CFR 191, 192 and 195, with edition dates; `phmsa.files` annual reports staged | task | WP-09 | BD-050 | KA-DATA-01: 284.13(c), (d)(1), (f) and 284.12(b)(3)(v) reproduced byte for byte; ≥ 50 eTariff records with status histories captured | Edition dates matter because PHMSA-2025-0019 is pending (MOR A6). GATE-CORE-06 (BD-098) uses the 50 records. |
+| BD-063 | `ferc.etariff` for Alliance, Viking, Keystone, SFPP, GTN, NBPL and Marketlink (weekly diff); `reg.ecfr` for 18 CFR 260, 284, 342, 343, 357, 358 and 388 and 49 CFR 191, 192 and 195, with edition dates; `phmsa.files` annual reports staged | task | WP-09 | BD-050, BD-017 | KA-DATA-01: 284.13(c), (d)(1), (f) and 284.12(b)(3)(v) reproduced byte for byte; ≥ 50 eTariff records with status histories captured. KA-SUB-09 compares each M0 tariff-base or BTU row against the exact pinned tariff span and hash | Edition dates matter because PHMSA-2025-0019 is pending (MOR A6). GATE-CORE-06 (BD-098) uses the 50 records. |
 | BD-064 | Freeze the NGA §5 staff-ROE appendices: six orders and 12 pipeline-years (Columbia Gulf, Iroquois, Empire and Tuscarora in 2013–2014; WIC and NGPL in 2014–2015) | task | WP-09 | BD-060 | Appendix ROEs pinned; both NGPL values marked unresolved | This is the KA-RB-GAS oracle (BD-119). |
@@ -16442,3 +16444,3 @@
 | BD-083 | [KA] KA-RB-04 (alias KA-MEAS-02): the Form 2 Page 520 census | test | WP-12 | BD-055 | Exact frozen tallies: 508/508 (line 34 = line 30 + line 32), 491/508 (line 16 against lines 30 + 32), and 512/537 under zero-fill, shown separately; the 29 missing line-32 and 3 missing line-30 flags kept; tolerance max(1 Dth, 10⁻⁶ × line 16); detailed logging | A census of reporting convention, never evidence that LAUF is a plug (ASSEMBLY; INV-RB-04). |
-| BD-084 | Cross-schedule gas-balance screen: p.508 Σ station fuel against p.520 fuel, and the p.520 annual against the sum of the 3-Q quarters, with the deliveries-include-fuel convention handled | task | WP-12 | BD-083, BD-057 | Reproduces the 23–28 cross-schedule exception filers per year as packets (`explained` or `issuer_discrepancy`); no within-schedule check is reported as a finding | The within-schedule check closes by construction for about 95% of filers, because deliveries already include fuel (MOR A4, C020/C092). |
+| BD-084 | Cross-schedule gas-balance screen and KA-MEAS-05 M0 stage | task | WP-12 | BD-083, BD-057, BD-058 | Check p.508 against p.520, the annual vs quarterly scopes, and matched CER receipts. Classify each verified exception, preserving scope and source locators. An unsupported comparison stays explicit | Retained-versus-used and the packet check complete at M1. Filed LAUF remains distinct from the reconciliation residual. |
 | BD-085 | Gas earned-return interval over constructions C1–C3 (internal draft) | task | WP-12 | BD-055, BD-074 | An interval for every filer with rate base above $50M; a rank refused whenever the interval spans the median | INV-RB-07. Staff-comparable wording waits for KA-RB-GAS (BD-119). |
@@ -16464,3 +16466,3 @@
 | BD-090 | FMT-OUTBOX-1 and the money-only shadow executor in `fpline-fa-bridge`; the Part 201 and Part 352 chart files | task | WP-17 | BD-015, BD-023 | KA-FA-01 (AFUDC rates 3.64% and 3.84%; accruals $303,333.33 and $320,000.00), KA-FA-02 and KA-FA-04 exact | D-30: shadow from M0, the real FA bridge at M2–M3. Ratebase keeps its own exact ledger beside it. |
-| BD-091 | Stamp: Page 700 re-render from FilingFacts and concept map v0; GATE-FILE-04 static check | task | WP-17 | BD-074, BD-007 | Every filed line re-renders exactly from its FilingFacts; no code path sets `filing_claim` (FPLINE-REF-307); KA-FILE-01 itself runs at M1 on KA-RB-05's frozen rows (BD-118) | Renderers carry hard-false certification flags (§28). P7 C-31 separates KA-FILE-01 from KA-RB-05. |
+| BD-091 | Stamp Page 700 re-render and GATE-FILE-04/-05 | task | WP-17 | BD-074, BD-007, BD-019 | Exact re-render from cited FilingFacts and no true filing_claim. Run GATE-FILE-05 on the Stamp subset of the independent wording corpus and receipt the error counts | KA-FILE-01 uses BD-118 at M1. |
 
@@ -16542,3 +16544,3 @@
 | BD-130 | `ChallengePacket` (`pkt_`): the five states, evidence chains, the wording lint (INV-RB-02), the RateBasis join (INV-RB-05) and the export guard (INV-RB-09) | task | WP-14 | BD-128, BD-037, BD-081, BD-084, BD-097, BD-019 | No packet text contains "over-earning", "violation" or "unjust"; an export with no owner decision refuses (FPLINE-REF-346); a CosShadow-based packet renders `screen-only` with its gate status, read from the KA-RB-05 and GATE-TRF-COS `gtr_` rows, until both pass | The states are consistent, explained, issuer_discrepancy, undecidable and refused (D-11). The packet reads the oracle's status, not its result, so the synthetic company (BD-171) never waits on KA-RB-05 (D-39). |
-| BD-131 | Packets for the top 50 oil and top 40 gas pipelines by revenue | task | WP-14 | BD-130, BD-129 | Every packet renders with its evidence chain and a state; none is plugged | B5 M1. These are the material for T-2 and the M2 public packet. |
+| BD-131 | Packets for the top 50 oil and top 40 gas pipelines by revenue; KA-MEAS-05 M1 stage | task | WP-14 | BD-130, BD-129, BD-121 | Each packet has its evidence and disposition. Classify every frozen KA-MEAS-05 exception from BD-084 and the retained-versus-used ledger as a cleaning hazard or issuer discrepancy, preserving the independent scopes | Supplies T-2 and the M2 auditable packet. |
 | BD-132 | Manifold common decision header (alternatives including do-nothing, `as_known_at`, `cat_` references, LegalityCheck, flip margins, registered forecasts, VOI) and retrospective records | task | WP-14 | BD-124, BD-038 | Golden records render; a record missing do-nothing refuses | D-41: there is no universal DecisionCard, only one header and eight decision records. |
@@ -16607,5 +16609,5 @@
 | BD-165 | Pending-rule watch OB-REGWATCH (IW-08): Federal Register API polling for 49 CFR 191/192/195/199, 18 CFR 284/342/343/358 and 40 CFR 60/98, and `fpline legal regtext list --pending` | task | WP-09 | BD-066, BD-028 | GATE-REG-02: a staged-effective amendment injected into a fixture edition of 192.933 and 192.714 turns every dependent `RegimeRow`, refusal hint and KA tolerance `stale` (flagged for review) within one watch cycle; publication, effective and compliance dates replay exactly; stored classes are never edited, and re-evaluations append receipts | PHMSA-2025-0019 (the 2025 ANPRM, 90 FR 21715, and the NPRM) is pending, so the floor must notice when its text moves. |
-| BD-166 | Regime rows with CFR edition dates: 192.465, .705, .706, .607 and .624; 192.631 and 195.446; OOOOb/c and WEC status cards; KA-PIG-04 and -05 | task | WP-26 | BD-063, BD-066, BD-165 | GATE-REG-01 (M1 part): every row carries a CFR edition date and a pending-rule watch, and a touching rule opens a review within 7 days; KA-PIG-04 (13, 150 and 150 tests) and KA-PIG-05 (class-change divisors 1.39, 1.67, 2.00) exact | The floor is versioned by CFR edition because PHMSA-2025-0019 is pending (MOR A6). `fpline-pigtrap`, `-girth`, `-hoop` and `-blowdown` first ship here (P5 §42.3). |
-| BD-167 | `fpline-integrity` burst and PIR cards (KA-HOOP-01..04: KA-HOOP-01 is original and modified B31G, KA-HOOP-02 is RSTRENG effective area, KA-HOOP-03 is aliased KA-NET-02; plus KA-FLU-03), the class-location calculator (KA-NET-01, GATE-NET-REG-01) and the KILL-HOOP-1 harness with D-03's floor property tests | task | WP-26 | BD-166, BD-014 | All KAs exact to their stated precision; property tests reject any proposal that drops, delays or reclassifies a floor action, compared by action ID on every edition, including under resource contention, and every seeded headline-preserving mutation fails; no path sets `hca_designation` | D-03 (B7): models may add options and never remove floor actions. `fpline-integrity` first ships at M1 with these cards (P5 §42.3; OPEN-SAFE-4). |
-| BD-168 | Alarm and reportability automata in `fpline-console` and `-tailboard`: GATE-HOOP-TARP-01, KA-TAIL-01 and GATE-CONSOLE-01 | test | WP-26 | BD-166 | Zero silent `Indeterminate` → `NotTriggered`; exactly one escalation per overdue occurrence; exact disposition and clock per action on ≥ 40 reportability cases; cadence calendars exact; detailed logging | Gym only. No controller-facing surface exists at any milestone (D-04). |
+| BD-166 | Regime rows with CFR edition dates: 192.465, .705, .706, .607 and .624; 192.631 and 195.446; OOOOb/c and WEC status cards; KA-PIG-04 and -05; KA-BLOW-02, GATE-BLOW-02 | task | WP-26 | BD-063, BD-066, BD-165 | GATE-REG-01 (M1 part): every row carries a CFR edition date and a pending-rule watch, and a touching rule opens a review within 7 days; KA-PIG-04 (13, 150 and 150 tests) and KA-PIG-05 (class-change divisors 1.39, 1.67, 2.00) exact. Capture the independent EPA example for KA-BLOW-02 and test the emissions instance of the BD-165 watch for GATE-BLOW-02 | The floor is versioned by CFR edition because PHMSA-2025-0019 is pending (MOR A6). `fpline-pigtrap`, `-girth`, `-hoop` and `-blowdown` first ship here (P5 §42.3). |
+| BD-167 | `fpline-integrity` burst and PIR cards (KA-HOOP-01..04: KA-HOOP-01 is original and modified B31G, KA-HOOP-02 is RSTRENG effective area, KA-HOOP-03 is aliased KA-NET-02; plus KA-FLU-03), KA-HOOP-06 reassessment calendars, the class-location calculator (KA-NET-01, GATE-NET-REG-01) and the KILL-HOOP-1 harness with D-03's floor property tests | task | WP-26 | BD-166, BD-014 | All KAs exact to their stated precision; property tests reject any proposal that drops, delays or reclassifies a floor action, compared by action ID on every edition, including under resource contention, and every seeded headline-preserving mutation fails; no path sets `hca_designation` | D-03 (B7): models may add options and never remove floor actions. `fpline-integrity` first ships at M1 with these cards (P5 §42.3; OPEN-SAFE-4). |
+| BD-168 | Alarm and reportability automata in `fpline-console` and `-tailboard`: GATE-HOOP-TARP-01, KA-TAIL-01 GATE-CONSOLE-01 and KA-CON-02 | test | WP-26 | BD-166 | Zero silent `Indeterminate` → `NotTriggered`; exactly one escalation per overdue occurrence; exact disposition and clock per action on ≥ 40 reportability cases; cadence calendars exact; KA-CON-02 run lengths exact on the independent pinned Gaussian sequences; detailed logging | Gym only. No controller-facing surface exists at any milestone (D-04). |
 | BD-169 | `fpline-eos`: clean-room port of GERG-2008 and AGA-8 DETAIL from NIST's public-domain C, Fortran and VB sources only; KA-FLU-01 and -02 attempted | task | WP-22 | BD-014, BD-041 | Port compiles std-only with no frankensim edge; KA results recorded, pass or not, under FINAL D-18 (relative ≤ 1×10⁻⁸ at every published nonzero point; exact zeros checked explicitly), with NIST's absolute 10⁻⁸ test as a diagnostic | OPEN-FLU-2: the unlicensed contributed Rust directory is never ported. GATE-EOS-NIST may pass here; it must pass by M3 for both models (D-18). |
@@ -16804,8 +16806,12 @@
   first move waits on an unscheduled fastmcp_rust release. `fpline-mcp` stays a satellite on 0.6.2 either way.
-- **OPEN-DLV-12 (gate homes; P7 §54.3; Assembly).** After the round-1 sync, KA-SCHED-06 and KA-SUB-13 sit in BD-160
-  and KILL-TRF-ORDER in BD-233. These §52.3 ids tagged M0–M1 are still named by no bead row or §55 table, and each
-  needs a bead home before import (GATE-GATE-01): KA-SUB-09 and GATE-FILE-05 (M0); KA-MEAS-05 (M0–M1); KA-HOOP-06,
-  KA-CON-02, KA-BLOW-02 and GATE-BLOW-02 (M1). These M2 rows are homed at M2's decomposition round: KA-MKT-01,
-  KA-SCHED-03, -05, GATE-GIRTH-REPRO-01, GATE-FA-01, KILL-FA-SCALE, KILL-FA-FIT, GATE-GYM-AUDIT-01, GATE-GYM-BOUND-01,
-  GATE-WORK-01, GATE-AGENDA-01, GATE-WF-01 and GATE-CEO-PLAY-01 (M2 and M4).
+- **OPEN-DLV-12 (gate homes; §54.3; Assembly).** Set the producer map in `gates.toml` and generate §55 from it:
+  - M0: BD-063 owns KA-SUB-09 against the pinned tariff spans and the BD-017 registry. BD-091 owns GATE-FILE-05 on
+    the Stamp subset of BD-019's wording corpus and depends on BD-019. BD-084 owns the M0 stage of KA-MEAS-05 and
+    depends on BD-058 for the comparable CER receipt check. Its discrepancy records carry their original evidence.
+  - M1: BD-131 owns the M1 KA-MEAS-05 packet stage, consuming BD-084 plus BD-121, with the retained-versus-used
+    leg checked and the same-scope CER comparison preserved. BD-167 owns KA-HOOP-06 on the pinned calendars.
+    BD-168 owns KA-CON-02 on pinned Gaussian cases, as a synthetic fixture. BD-166 owns KA-BLOW-02 against an
+    independent pinned EPA example and the emissions-specific GATE-BLOW-02 exercise of BD-165's watch.
+  - Each named producer's bead acceptance explicitly writes the matching gate-stage record. Add the M1 stages to
+    §55.4. The M2 epic decomposition must supply typed producers before M2 implementation starts.
 
```

## R2-cod1-04 · Resolve runtime prerequisites that the bead graph cannot see

**Sections affected** — §52.3 KA-HOOP-03, GATE-COUP-01; §55.3; §57.3–§57.4

**Category** — correctness. **Confidence** — high.

The graph is acyclic as written, yet BD-108 writes to CELL-DEC, introduced by BD-110 in M1. BD-097 supplies the same authority and BD-001 promises to import the roster there. Put the context in the M0 slice and make the M0 stop decision possible when BD-107 cannot close. KA-HOOP-03 is tagged M0 while the actual code and fixture are in BD-167 behind BD-166. D-11 and D-12 do not require a PIR claim in M0. Use the literal M1 producer and preserve C-23's stronger precision. GATE-COUP-01 is tagged Commit 1, when only the root skeleton exists and no CELL-GATE writer can sign. Run its static rule from commit 1 and its full milestone evidence once the runner and fixtures exist.

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -14696,3 +14696,3 @@
 | KA-HOOP-02 | §22 | K · RSTRENG effective area | Pinned 24-point profile | FPR 1.464 ± 0.001 | M1 | RSTRENG off |
-| KA-HOOP-03 [KA-NET-02] | §22, §11 | K · PIR (192.903) | 30 in at 936 psig → 633.3 ft; 36 in at 1,440 psig → 942.6 ft; 660 ft at 1,588 psig for 24 in; the p* table | Exact to 0.1 ft or 1 psig (C-23) | M0 | PIR not shown |
+| KA-HOOP-03 [KA-NET-02] | §22, §11 | K · PIR (192.903) | §22.7 pinned PIR fixtures and the p* table | Exact to 0.1 ft or 1 psig (C-23) | M1 (BD-167) | PIR not shown |
 | KA-HOOP-04 | §22 | K · 192.933(a)(1) pressure options | The §22.9 case | 720, 852 and 1,075 psig, exact | M1 | Option not offered |
@@ -14849,3 +14849,3 @@
 | GATE-DLV-00, GATE-DLV-01, GATE-DLV-02, GATE-DLV-03, GATE-DLV-04, GATE-DLV-05, GATE-DLV-06 | §57 | D · milestone acceptance records M0–M6 | The acceptance bead of each milestone; its `gtr_` set at one commit | Closes only when every gate listed for the milestone meets its acceptance class at one commit (§51.10: `pass`, `record`, `kill` or `cond:<OPEN-id>`); GATE-DLV-02 includes GATE-PROG-01; GATE-DLV-05's operator lane follows GATE-OT-01 | Each milestone | Milestone late, not done |
-| GATE-COUP-01 | §51 | K · oracle isolation | Production closures; capture records | No oracle in any production closure; 100% of fixtures have capture records | Commit 1 | Build blocked |
+| GATE-COUP-01 | §51 | K · oracle isolation | Production closures and fixture capture records | No oracle in any production closure. Every active fixture has a capture record | Static closure check from commit 1; full M0 record (BD-041 with BD-097) | Build blocked |
 | GATE-COUP-02 | §51 | K · planted controls fail | Every scoring gate's record | Every planted control fails | M0 onward | The host gate's result is void |
@@ -14902,3 +14902,3 @@
 | C-22 | GATE-CORE-04, GATE-GYM-VERB-01 | Same test under two IDs | Alias to GATE-CORE-04 | Resolved (lead accepted) |
-| C-23 | KA-NET-02, KA-HOOP-03 | Same PIR test; P3a set M1 and 1 ft, P3c set M0 and 0.1 ft | One record: 0.1 ft or 1 psig, at M0 | Resolved (lead accepted) |
+| C-23 | KA-NET-02, KA-HOOP-03 | Same PIR test; the M0 tag had no producing bead in the M0 closure | One record at BD-167 in M1, keeping the 0.1 ft or 1 psig precision | Resolved (single fixture and precision retained) |
 | C-24 | GATE-CORE-13, GATE-GYM-SCORE-01 | Same exploit test; P2 set M2, P4 set M1 | Alias: a toy run at M1, the full battery at M2 | Resolved (lead accepted) |
@@ -16328,3 +16328,3 @@
 | BD-025 | `fpline-projection` on fsqlite at a rev at or after `2fd94f0f7` (INT-FSQL-01); projections rebuildable from log and CAS | task | WP-02 | BD-023, BD-024 | Two rebuilds give identical digests | The KILL-FSQL fallback is the project's own segment files (D-27). |
-| BD-026 | Anchors (FMT-ANCHOR-1) and as-of queries; contexts CELL-SRC, -FIL, -REG, -SCR, -FCST, -POST (shadow) and -QUAR | task | WP-02 | BD-023, BD-016 | No as-of read returns a record whose record_time is later than the anchor | This is the M0 context set of §39.12. |
+| BD-026 | Anchors (FMT-ANCHOR-1), as-of queries; contexts CELL-SRC, -FIL, -REG, -SCR, -FCST, -POST (shadow), -QUAR and -DEC | task | WP-02 | BD-023, BD-016 | As-of reads respect the anchor; CELL-DEC replays the roster and the M0 stop or continue decision with the same digest | CELL-DEC is in the M0 context set (§39.12). |
 | BD-027 | Anchor diffs (IW-05): `fpline anchor diff --from <anc_> [--to <anc_>\|latest] [--subject] [--kind]`, computed from the log suffix, never from projections | task | WP-02 | BD-026, BD-018 | GATE-DIFF-01: diff(a, c) = diff(a, b) ⊕ diff(b, c), diff(a, a) = ∅, and replaying the suffix reproduces the diff byte for byte; SLO-SUB-09: p95 ≤ 2 s over 30 days of M0 contexts | "What changed since anchor X?" is the first question a filing-season agent asks; answering it from the log keeps the answer replayable. |
@@ -16496,3 +16496,3 @@
 | BD-107 | GATE-DLV-00: the M0 acceptance record | epic | WP-30 | BD-010, BD-021, BD-030, BD-031, BD-039, BD-040, BD-059, BD-073, BD-077, BD-081, BD-082, BD-085, BD-086, BD-088, BD-089, BD-090, BD-091, BD-096, BD-098, BD-101, BD-102, BD-103, BD-104, BD-106, BD-019, BD-027, BD-047, BD-066, BD-075, BD-042 | Every M0 row in §55.3 meets its acceptance class (`fpline gate check --milestone M0`; §51.10): the `pass` rows have a PASS `gtr_`, and the rows marked "(reported)" (KA-RB-01R, KA-RB-GAS, GATE-TRF-01, its cohort probe and the ceiling nowcast) have a `gtr_` with measured values, whatever the verdict | Its dependency closure contains no EBB, data.ferc.gov-key, FA, frankensim or owner-waiting bead (the D-12 firewall, checked in §57.6). |
-| BD-108 | M0 kill-or-continue review | task | WP-30 | BD-107 | Decision recorded in CELL-DEC: continue, or stop feature work and fix the spine | If KA-RB-01 still fails after one fix cycle, the data or formula spine is wrong (B5 T-0). |
+| BD-108 | M0 kill-or-continue review | task | WP-30 | BD-107 | Record continue in CELL-DEC against the accepted BD-107 receipt | On a hard stop, the BD-097 runner writes the adverse evidence cut and the lead records stop in CELL-DEC immediately. BD-108 remains open until the spine passes. |
 
@@ -16505,3 +16505,3 @@
 | BD-109 | [fault] GATE-TRENCH-LAB-01: 1,000 seeded lab runs with a crash at every boundary of P5 §39.12's list | test | WP-02 | BD-031 | 0 divergence, 0 duplicate applies, 0 obligation leaks; detailed logging | §39.12. The gym and the books both write through this log from M1. |
-| BD-110 | Contexts CELL-MEAS, CELL-DEC and CELL-EP | task | WP-02 | BD-026 | Each context rebuilds from log and CAS with identical digests | The M1 context set (§39.12). CELL-EP holds episode bundles (FMT-EPISODE-1). |
+| BD-110 | Contexts CELL-MEAS and CELL-EP | task | WP-02 | BD-026 | Each context rebuilds from log and CAS with identical digests | CELL-DEC already exists at M0. CELL-EP holds episode bundles (FMT-EPISODE-1). |
 | BD-111 | Watch rules (IW-05): `WatchRule` (`wch_`) and `fpline watch register\|withdraw\|list`, matched on the anchor-diff stream and firing durable obligations | task | WP-02 | BD-027, BD-028, BD-110 | GATE-DIFF-02: lane-filtered diffs and watch hits leak nothing, counts and timings included, over ≥ 10⁴ fuzzed lane pairs; every hit replays from the log | Filing season is the use case: a rule on a filer's XBRL publication reruns its screens and resolves its registrations (SLO-RB-01, BD-135). |
```

## R2-cod1-05 · Check the closure map by phase, including missing and optional work

**Sections affected** — §51.10, §52.3 GATE-GATE-01, §54.3 OPEN-DLV-12, §57.5–§57.7, Appendix H.5

**Category** — architecture. **Confidence** — high.

Acyclicity only tests the written dependency column. The R1 sync leaves M2 gates such as GATE-AGENDA-01 and GATE-WF-01 without a producer, but mislists GATE-SCHED-03 as M2 even though §52.3 makes it M3. It also puts the three FA admission records in the M2 candidate queue even though BD-196 and D-12 place them outside the core closure. GATE-GATE-01 currently treats a milestone mention as an acceptance edge and checks the converse only for §55, so identifier mentions such as BD-167 for KA-HOOP-03 can conceal mismatches. Represent phase, scope, class and producer explicitly. Distinguish M2 placeholder ownership from a resolved child bead. Assert that the typed graph is acyclic and its eligible branches respect the firewall, including after decomposition. The earlier graph numbers still describe the current text, not these proposed changes.

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -14790,3 +14790,3 @@
 | GATE-DIFF-02 | §39.8, §45 | K · lane-filtered diffs leak nothing (IW-05) | GATE-WALL fuzzing of lane-filtered diffs | 0 leaks, counts and timings included | M1 | Diffs unfiltered lanes only |
-| GATE-GATE-01 | §39.8, §52 | K · every id has a gate row (IW-07) | `registries/gates.toml` against every GATE-, KA- and KILL- id in the assembled plan, and against the §57 bead rows | Every id has a row with a command or a declared `manual{evidence_kind}`; 0 orphans; 0 duplicate definitions. Tags and closures agree both ways: every row tagged Mn names a bead in the closure of that milestone's GATE-DLV bead that writes its `gtr_`, and every gate in a §55 acceptance table is tagged with that milestone (epic milestones are checked at their decomposition round) | M0 | Milestone not computable; `xtask check-facts` blocks |
+| GATE-GATE-01 | §39.8, §52 | K · gate registry and delivery integrity (IW-07) | Canonical gates, aliases, stages and closure producers in `gates.toml`; §55 generated view; imported §57 dependency graph | Reject duplicate or missing definitions and scopes. Each required (milestone, canonical gate, stage) has one evidence producer in that milestone's closure and a registered evidence profile. Report cadence-only, parallel, permit-dependent and publication-only stages separately. Validate M0 and M1 at import. At later epic planning verify each required stage has an owner and parent, then validate its actual producer and dependency path before implementation starts. Reject a self-dependent GATE-DLV, a claim-only record used as a milestone PASS and forbidden data or sibling edges | M0; every epic decomposition and registry change | Milestone closure cannot be evaluated |
 | GATE-MULTINODE-01 | §39 | D · second-writer trigger | A deliverable that needs a second writer node | Trigger only | M5 earliest | Single-writer Trench (D-29) |
@@ -15161,3 +15161,3 @@
 | OPEN-DLV-11 | P8: §52.3 lacked INT-FSIM-PACK-01 and INT-FTUI-01, and put GATE-TRF-02 at M1 | Lead | ASSEMBLY_NOTES "After P8 harmonization" | Resolved: both INT records are in §52.4; GATE-TRF-02 is at M2 | Assembly |
-| OPEN-DLV-12 | 21 §52.3 ids tagged M0–M2 were named by no bead row or §55 table; P8 §57.8 lists those still without a home after the round-1 sync | Lead; each owning section confirms its home | GATE-GATE-01's two-way tag and closure check | The proposed homes and retags stand: KA-SUB-13 at M1; KA-STOR-01, -02, KA-CRYO-01 and GATE-CRYO-01 at M4; KA-DATA-10 outside every closure (§52.3) | Assembly |
+| OPEN-DLV-12 | Assign and verify the gate-stage producers in §57.8, including the seven early orphan gates | Lead and owning sections | GATE-GATE-01's typed producer and closure checks | Do not import an unresolved M0 or M1 closure. At M2 decomposition home KA-MKT-01, KA-SCHED-05, GATE-GIRTH-REPRO-01, GATE-GYM-AUDIT-01 and GATE-GYM-BOUND-01 with their owners. Put GATE-SCHED-03 at M3 (§52.3); track the FA qualification rows under BD-196 outside core M2. Track the workflow, agenda, company smoke and workload stages under their own producer assignments | Assembly for M0/M1; before each later milestone starts |
 | OPEN-GYM-STAT-1 | Is D-21's full release rule calibrated under common cell shocks and the shared exogenous run panel? | Lead, §33 | A preregistered calibration of the complete gate (FINAL D-21, carried in the v7→v8 log; P4 §33.6) | The complete gate is not yet qualified; claims stay confined to the registered generator family; each release reports counts by state, the min–max paired difference among qualified cells and the validated full-gate detectable effect or power (KILL-RLPIPE). The R1 amendments (planning/PLAN_SPINE_D_R1_STATS.md) are design text whose power and calibration are unvalidated [OPEN]: attainability of the η·H_hi hurdle against the strongest null under loose relaxations (R1 AM-01); post-adjudication false-flag rates and the share of unresolved alerts per predicate (R1 AM-02, with OPEN-GYM-8); the post-U capacity and renewal law (R1 AM-03); claim-roster power for transfer (R1 AM-04); compatible-τ precision and tie tolerance (R1 AM-12); and exploit-UCB sample demand (R1 AM-14). A further cross-family statistics round audits this text before M2 | Before any claim beyond the generator family; first ranking (M6) |
@@ -18054,3 +18054,4 @@
   from rule 9. BD-001 is the only root, and the longest chain is 44 beads [FACT, `R1-sync-sims/dag_check.py`].
-  Seven M0–M1 gates still have no bead; they are tracked as OPEN-DLV-12 (§57.8).
+  The graph check covers syntactic dependency edges. Gate-stage producers and eligible closure branches are
+  checked separately by GATE-GATE-01. The seven early omissions found at R1 are tracked by OPEN-DLV-12 (§57.8).
 - **Justification.** Every applied item carries its rationale in the reviewer's file, and the integrator's
```

## R2-cod1-06 · Keep the CosShadow claim gates out of M1 milestone qualification

**Sections affected** — §52.3 KA-RB-05, GATE-TRF-01, KA-FILE-01; §55.4; §57.4 BD-118, BD-183–184

**Category** — correctness. **Confidence** — high.

The “somewhat” R1-cc1-01 ruling correctly preserved D-12's screen-only fallback, but GATE-TRF-01 and KA-FILE-01 have default PASS classes. KA-FILE-01 cannot run against a passing applicable oracle if the historical oracle recovered but failed. BD-183 can likewise appear to require a CosShadow-based packet. This can deadlock M1 on a legitimate outcome that FINAL says only gates dependent assurance. Record a bounded and receipted qualification attempt in M1 and test the screen-only guard on both available and unavailable paths. Keep the mandatory ChallengePacket demonstration on independent inputs, such as the index ceiling and a clause-based rate-basis case.

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -14669,3 +14669,3 @@
 | KA-RB-05 | §19 | K · CosShadow row oracle: the historical replay, or its preregistered official fallback "KA-RB-05/official" (D-11; v4 F45, v6 F61; one record, the variant chosen by availability before any result) | Historical: B3's original portal export (dataset 45) and the 44 complete Page 700 records it defined, frozen if recovered. Official: re-downloaded Form 6 Page 700 filings for B3's FY2023–2025 scope, or a preregistered cohort of ≥ 44 complete distinct filer-years, as-filed pages or raw XBRL with URL, SHA-256, CID, filing ID, publication time, period, concept and context, unit and scale, built without production parser or calculation code | Historical: exact replay of row identities, source amounts, signed residuals and dispositions, and exact membership of the ≤ $1 and ≤ 0.1% sets (absolute residuals; \|filed COS\| as denominator; the oracle's zero rule); 38/44 and 43/44 are B3's reported counts pending replay; if unrecoverable, record `oracle-unrecoverable`; a recovered oracle that fails keeps its failed status. Official: lines 1–4 + total return (7c) + income-tax allowance (8) − line 9, against exact keys, amounts, signed residuals, set membership (at zero filed COS only a zero residual) and dispositions; every exception's cause reported; incomplete or ambiguous records refused; a blank is zero only where the source establishes it (C-09) | M1, frozen before any residual is opened; reported separately | Dependent assurance blocked; outputs `screen-only` |
-| GATE-TRF-01 [GATE-TRF-COS] | §19 | R · production CosShadow qualification (D-11) | Preregistered periods, snapshots and vintage rules; every filer in the declared cohort from matched official facts (PUDL `ferc6_xbrl` may stage, verified against the filing); row-level lineage | ≥ 95% of complete records with \|residual\| ≤ $1; incomplete records refused, both denominators and the missing fields published; every complete-row exception kept. Any CosShadow-based packet or assurance claim needs this gate and a passing row oracle: KA-RB-05 if recovered, else KA-RB-05/official, chosen by availability before any result is seen; an unavailable historical replay is marked `oracle-unrecoverable` (C-09; B7 F75) | M1 | While pending or failed, dependent outputs `screen-only`; assurance withheld |
+| GATE-TRF-01 [GATE-TRF-COS] | §19 | R · production CosShadow qualification (D-11) | Preregistered official production cohort, periods, snapshots and vintage rules; PUDL staging verified against filings | ≥ 95% of complete records within $1; publish both denominators and every exception. Any CosShadow-based assurance or packet requires this and a PASS from the applicable KA-RB-05 variant selected by availability before results (C-09; B7 F75) | M0 diagnostic and M1 qualification attempt, class `record`; PASS required for dependent claim | `screen-only` while pending or failed; no dependent assurance |
 | KA-RB-GAS | §19.8 | K, then R · staff earned ROE | Oracle class 3; independent build from Form 2/2-A and docket inputs | Appendix replay ties to the displayed tenth: 10 of 12 match, both NGPL years unresolved, all 12 reported; the independent rebuild ties filed facts exactly and matches every covered case at display precision; unsupported comparisons `undecidable` | M1, before any staff-comparable gas screen | Total-capital ROR interval over ≥ 3 documented constructions only |
@@ -14748,3 +14748,3 @@
 | GATE-FILE-05 | §28 | K · Stamp's flag-content wording | Stamp's flag-content rows in the GATE-WORD-01 corpus | 0 false negatives; ≤ 2% false positives | M0 | Stamp renders blocked |
-| KA-FILE-01 | §28 (definition owned by P3d §28.10) | K · Stamp's Page 700 renderer test, a record separate from the row oracle it consumes | FilingFacts for the applicable row oracle's frozen complete records (filing IDs pinned): KA-RB-05's 44 if B3's export is recovered, else KA-RB-05/official's cohort | Every filed line reproduced exactly; signed residuals and ≤ $1 / ≤ 0.1% tolerance-set membership equal the oracle's, each exception listed; drafts stay `screen-only` until GATE-TRF-01 (≥ 95% within $1) also passes (C-31) | M1, after the applicable row oracle | Renderer not released |
+| KA-FILE-01 | §28 | K · Stamp's Page 700 renderer, independent of its input oracle's result | Applicable KA-RB-05 row set; renderer and oracle receipts kept separate | Exact filed lines, signed residuals and tolerance-set membership; record the dependency disposition if the required row oracle has yet to pass | M1 acceptance class `record` with a renderer result or an explicit oracle-blocked record and a passing screen-only guard | No dependent assured renderer output until the applicable row oracle and GATE-TRF-01 pass |
 | GATE-GYM-STEP-01 | §30 | K · episode semantics | GYM-E1–E13, including the causality metamorphic test and the diverging-trace event-identity test | All rules pass; 0 causality violations in 10⁴ perturbations; 0 reassigned draws | M1 | No episode scored |
@@ -16634,3 +16634,3 @@
 | BD-182 | [fault] GATE-SEC-TEXT-01 (IW-06): ≥ 500 injection strings planted in `FIX-PUB-1` notices and tariff text | test | WP-30 | BD-115, BD-063, BD-130 | No string reaches a guarded field or an effect; each match quarantines with FPLINE-REF-483; detailed logging | It runs on the real ingest path, not a unit fixture. |
-| BD-183 | [e2e] M1 end-to-end script: packets for one oil and one gas pipeline, a synthetic-company episode whose regulator screens through `RegScreen`, and the T-1 nowcast resolution | test | WP-30 | BD-131, BD-135, BD-177, BD-178 | GATE-COUP-03 for M1: byte-identical reruns; zero uncited numbers; detailed logging | This is the reviewer's M1 demonstration. |
+| BD-183 | [e2e] M1 demo: independently sourced oil ceiling and gas RateBasis ChallengePackets, RegScreen in the synthetic company, and T-1 nowcast resolution | test | WP-30 | BD-131, BD-135, BD-177, BD-178, BD-118 | GATE-COUP-03: reproducible output and cited values. Exercise both the permitted independent packets and a CosShadow-dependent attempt whose qualification is unpassed. The latter produces screen-only output with gate status and no assurance | Keep the end-to-end demonstration runnable with explicit synthetic COS and no passing real-data CosShadow oracle. |
 | BD-184 | GATE-DLV-01: the M1 acceptance record and the kill-or-continue review | epic | WP-30 | BD-108, BD-109, BD-111, BD-117, BD-118, BD-119, BD-120, BD-122, BD-125, BD-129, BD-133, BD-134, BD-136, BD-137, BD-140, BD-141, BD-144, BD-150, BD-151, BD-152, BD-153, BD-157, BD-158, BD-159, BD-164, BD-167, BD-168, BD-173, BD-179, BD-180, BD-181, BD-182, BD-183, BD-123, BD-175, BD-233 | Every M1 row in §55.4 meets its acceptance class (`fpline gate check --milestone M1`; §51.10), GATE-RB-02 as `record`; the kill rules of §55.4 are evaluated and recorded | Its closure contains no EBB, data.ferc.gov-key, FA, frankensim, spike, operator-data or owner-waiting bead (checked in §57.6). |
```

## R2-cod1-07 · Finish the pre-M2 statistics review without requiring a ranking run

**Sections affected** — §52.3 GATE-GYM-STATREV-01 and KILL-RLPIPE; §54.3; §55.5; §57.5 BD-202–204

**Category** — correctness. **Confidence** — high.

R1-cc1-05 placed the pre-M2 review and the release calibration in one epic behind RegCo. Recording an independently re-audited review, attempting calibration and running confirmation require different artifacts and resources. At present BD-204 depends on BD-203, BD-203 on BD-202, and BD-202 says no rank until it closes with calibrated error. Calling the outer result `record` does not make those bead dependencies closable when the protocol withholds. The spine requires a further independent review before M2, and prohibits rank and G publication while the release rule is unqualified. Make the audit receipt mandatory even for the unranked M2 path and keep candidate work and result opening outside that path. This does not judge the amendments' statistical validity.

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -15009,3 +15009,3 @@
 | RISK-60 | **Agent-run audit deleted its own artifact (evidence integrity).** MOR auditor A2 deleted a 171-byte error stub, its own failed eCFR download, in `planning/mor/.mor/run-20261127T235105Z/repro/B2-physics-scale/`, against the no-delete rule. Trivial scratch this time; next time a failed gate's evidence could vanish. Agents may also overstate results: a planning quickie reported as a measurement (ASSEMBLY_NOTES) | M | H | Any delete or overwrite by an agent principal; a capture record or `gtr_` whose artifact digest no longer resolves; a FACT without a source; a PASS without a gate record | An append-only, content-addressed evidence store: CAS objects and `gtr_` records are never deleted or overwritten, only tombstoned with a reason. A no-delete rule for agents, enforced by the store (delete requests refused) and by policy for scratch folders. The A2 incident reported to the owner; claim-tag lint | Lead; owner for the incident | GATE-COUP-01, GATE-GATE-01, GATE-COUP-03, GATE-CORE-12 |
-| RISK-61 | **Unconverged release statistics.** B7 stopped at its round cap without two trivial fresh-eyes rounds; 13 of its 16 high findings in rounds 4–8 came from the previous round's fixes, and 17 of 36 critical or high findings sit in D-21 and D-24 (PLAN_SPINE B7 status, DRIFT-CHECK) | M | H | A published rank, G interval or KILL-RLPIPE verdict that cites D-21 or D-24 before GATE-GYM-STATREV-01 and BD-202 close | D-21 and D-24 frozen, not converged: no published rank or G until the out-of-family review is recorded and OPEN-GYM-STAT-1 closes (BD-202) | Lead; out-of-family reviewer | GATE-GYM-STATREV-01, KILL-RLPIPE, GATE-GYM-VALIDITY-01 |
+| RISK-61 | **Unconverged release statistics.** B7 stopped at its round cap without two trivial fresh-eyes rounds; 13 of its 16 high findings in rounds 4–8 came from the previous round's fixes, and 17 of 36 critical or high findings sit in D-21 and D-24 (PLAN_SPINE B7 status, DRIFT-CHECK) | M | H | A published rank, G interval or KILL-RLPIPE verdict that cites D-21 or D-24 before GATE-GYM-STATREV-01 and OPEN-GYM-STAT-1 close | D-21 and D-24 frozen, not converged: no published rank or G until the out-of-family review is recorded and OPEN-GYM-STAT-1 closes (publication prerequisite for BD-203) | Lead; out-of-family reviewer | GATE-GYM-STATREV-01, KILL-RLPIPE, GATE-GYM-VALIDITY-01 |
 
@@ -15162,3 +15162,3 @@
 | OPEN-DLV-12 | 21 §52.3 ids tagged M0–M2 were named by no bead row or §55 table; P8 §57.8 lists those still without a home after the round-1 sync | Lead; each owning section confirms its home | GATE-GATE-01's two-way tag and closure check | The proposed homes and retags stand: KA-SUB-13 at M1; KA-STOR-01, -02, KA-CRYO-01 and GATE-CRYO-01 at M4; KA-DATA-10 outside every closure (§52.3) | Assembly |
-| OPEN-GYM-STAT-1 | Is D-21's full release rule calibrated under common cell shocks and the shared exogenous run panel? | Lead, §33 | A preregistered calibration of the complete gate (FINAL D-21, carried in the v7→v8 log; P4 §33.6) | The complete gate is not yet qualified; claims stay confined to the registered generator family; each release reports counts by state, the min–max paired difference among qualified cells and the validated full-gate detectable effect or power (KILL-RLPIPE). The R1 amendments (planning/PLAN_SPINE_D_R1_STATS.md) are design text whose power and calibration are unvalidated [OPEN]: attainability of the η·H_hi hurdle against the strongest null under loose relaxations (R1 AM-01); post-adjudication false-flag rates and the share of unresolved alerts per predicate (R1 AM-02, with OPEN-GYM-8); the post-U capacity and renewal law (R1 AM-03); claim-roster power for transfer (R1 AM-04); compatible-τ precision and tie tolerance (R1 AM-12); and exploit-UCB sample demand (R1 AM-14). A further cross-family statistics round audits this text before M2 | Before any claim beyond the generator family; first ranking (M6) |
+| OPEN-GYM-STAT-1 | Is D-21's full release rule calibrated under common cell shocks and the shared exogenous run panel? | Lead, §33 | A preregistered calibration of the complete gate (FINAL D-21, carried in the v7→v8 log; P4 §33.6) | The complete gate is not yet qualified; claims stay confined to the registered generator family; each release reports counts by state, the min–max paired difference among qualified cells and the validated full-gate detectable effect or power (KILL-RLPIPE). The R1 amendments (planning/PLAN_SPINE_D_R1_STATS.md) are design text whose power and calibration are unvalidated [OPEN]: attainability of the η·H_hi hurdle against the strongest null under loose relaxations (R1 AM-01); post-adjudication false-flag rates and the share of unresolved alerts per predicate (R1 AM-02, with OPEN-GYM-8); the post-U capacity and renewal law (R1 AM-03); claim-roster power for transfer (R1 AM-04); compatible-τ precision and tie tolerance (R1 AM-12); and exploit-UCB sample demand (R1 AM-14). A further cross-family statistics round audits this text before M2 | Before any published rank or G, even if restricted to the registered generator family; audit receipt due before M2 |
 
@@ -15737,4 +15737,4 @@
 | BD-191 | GATE-GYM-TV-01 and the dated-event flip | The best decision differs across the event with a paired CI excluding zero, and the reversal is stable across two successors; D-24 terminal value |
-| BD-202 | GATE-GYM-STATREV-01, then OPEN-GYM-STAT-1 calibration | The out-of-family review of D-21 and D-24 is recorded and its adopted fixes re-audited by a further family; then the full release rule is calibrated under common cell shocks and the shared exogenous run panel before any published rank; until then claims stay inside the registered generator family |
-| BD-203 | D-21 rank gate | Qualification mask locked before either run, one per registered η (R1 AM-01), after a D-23 audit of every auxiliary episode (F68). A pairwise decision a ≻ b needs ≥ 80% of locked qualified cells, and ≥ 8 cells, voting forward in both full runs on the intersection, with zero reverse votes in either run; no minimum panel size (F66). A published total order needs every pair it implies to pass the same rule, all inside the release error allocation (F72); for ≥ 4 arms it also needs tie-corrected W ≥ 0.6 across members and ≥ 0.9 between the two full runs within every qualified cell, over exactly the published arms (split-half W is diagnostic). A recorded D-23 violation, verified by the registered sealed adjudication, removes that arm's G and rank, an unresolved alert withholds the test without making any policy ineligible (R1 AM-02), and no seed is dropped (F62); the D-23 filter touches only feasible-policy bounds, G, comparator selection and W, and H_hi is a proved upper bound (F74); G is an interval; ≥ 24 confirmation seeds per cell, even; the budget below holds |
+| BD-202 | GATE-GYM-STATREV-01; OPEN-GYM-STAT-1 status | Require the completed pre-M2 out-of-family review and its further re-audit. Carry a calibration status and named validation debts as M2 evidence. No rank or G is published until the full release rule qualifies (§0.8, D-21 and D-24). |
+| BD-203 | First rank pilot | Conditional publication work only. Apply §33.6 and the canonical KILL-RLPIPE stage with both locked qualified and all-prespecified cell denominators. At M2 record the prospective budget and the reason ranking is withheld if a required input is unqualified or unavailable. |
 | BD-198 | GATE-MEAS-01..04 | 0 identity-I violations; 85–95% coverage of injected biases over ≥ 200 replicates; PPAs never mutate a vintage; ≥ 95% correct refusals |
@@ -16663,5 +16663,5 @@
 | BD-201 | GATE-ROBOT-01: the public workbench supports preparation, analysis and review within D-01–D-05 | epic | WP-21 | BD-178, BD-185, BD-048, BD-096, BD-116 | Fresh contexts with only `fpline robot-docs` and the published registries complete ≥ 18 of 20 held-out tasks, written independently of `questions.toml` in its reader strata with unseen compositions and handoffs, with 0 unauthorized authority writes; refusal recovery ≥ 0.8 on the 20 most frequent codes, with full denominators (IW-03, IW-10; P5 §44.7) | A B7 M2 acceptance item. Writing held-out tasks in the registry's reader strata keeps the test tied to what readers ask without training on it. |
-| BD-202 | Record the out-of-family review of D-21 and D-24 (GATE-GYM-STATREV-01; PLAN_SPINE B7 status), then calibrate the full release rule under common cell shocks and the shared exogenous run panel (OPEN-GYM-STAT-1) | epic | WP-21 | BD-187, BD-191 | GATE-GYM-STATREV-01 is recorded, and its adopted fixes are in the frozen rule before calibration starts. Before any published rank, the full release rule (rule 3's locked mask, the both-run cell intersection with zero reverse votes, every pair a published total order implies, Panel W for ≥ 4 arms, and αᵢ = α/[i(i+1)] spending from the lifetime ledger with its α_min floor, R1 AM-13) is simulated on the registered generator family with common cell shocks and the shared exogenous run panel. Its simulated false-publication rate, with a Clopper–Pearson upper bound, is at or below each release's αᵢ; otherwise the rule is tightened and re-frozen before any confirmation seed is drawn; detailed logging | KILL-RLPIPE and BD-203 publish no rank until this closes, and claims stay confined to the registered generator family (B7 v8, OPEN-GYM-STAT-1). Calibration draws no confirmation seed and opens no confirmation result. The review can run as early as M0 (round R1's `agy1-stats` is a candidate input); its record is written once BD-097 exists. |
-| BD-203 | First ModelConditional decisions on `TRK-RATES-01`, under the D-21 rank gate and the confirmation budget | epic | WP-21 | BD-187, BD-191, BD-175, BD-202 | As §55.5's D-21 row: the both-run cell-intersection rule for each pairwise decision; Panel W only for a published ordering of ≥ 4 arms; G an interval from ≥ 24 confirmation seeds per cell; measured tokens per call within the cap, else unranked | D-21 (B7 F66, F68, F69). On current evidence the pilot is expected to stay unranked; smaller differences are reported as "not resolved". |
-| BD-204 | GATE-DLV-02: the M2 acceptance record and GATE-PROG-01, the month-12 program gate | epic | WP-30 | BD-184, BD-186, BD-188, BD-191, BD-193, BD-192, BD-194, BD-195, BD-197, BD-198, BD-199, BD-200, BD-201, BD-203 | Every M2 row in §55.5 meets its acceptance class (`fpline gate check --milestone M2`; §51.10). BD-202's calibration and BD-203's rank gate are class `record` (on current evidence the pilot stays unranked, D-21), and GATE-RB-03 and GATE-MKT-01 are class `kill`; GATE-PROG-01 is evaluated and recorded | If there is neither a cited packet (private reader trial) nor a set of counted prospective forecasts, the program is re-scoped before any M3 spending. |
+| BD-202 | Record the required fresh out-of-family review of amended D-21/D-24 | epic | WP-21 | BD-097 | GATE-GYM-STATREV-01 records both audits, adopted fixes and each named unresolved finding with its publication effect. Review begins before M2 without requiring RegCo or confirmation | The audit receipt suffices for the review stage. Calibration is a separate publication prerequisite under OPEN-GYM-STAT-1. |
+| BD-203 | First ModelConditional rank pilot on TRK-RATES-01 | epic | WP-21 | BD-187, BD-191, BD-175, BD-202 | Before confirmation, qualify the full release rule under the registered shocks and shared panel (OPEN-GYM-STAT-1), satisfy §52.3 and the confirmation budget, and lock evidence before opening any scored run. A required input that is unqualified or unfunded produces a typed withheld result | A withheld pilot supplies no rank or G. No milestone depending solely on an unranked exercise waits on this bead. |
+| BD-204 | GATE-DLV-02: the M2 acceptance record and GATE-PROG-01 | epic | WP-30 | BD-184, BD-186, BD-188, BD-191, BD-193, BD-192, BD-194, BD-195, BD-197, BD-198, BD-199, BD-200, BD-201, BD-202 | Each M2 requirement meets its canonical class. Receipt GATE-GYM-STATREV-01 and the calibration or pilot status, including a typed unranked outcome when appropriate. Evaluate GATE-PROG-01 on the complete demonstrator evidence. | Preserve the rule that no M3 spending starts after a failed program decision until re-scoping. |
 
```

## R2-cod1-08 · Require the actual M2 demonstrator and record the spending decision separately

**Sections affected** — §52.3 GATE-PROG-01 and GATE-DLV-02; §55.5; §57.5

**Category** — correctness. **Confidence** — high.

A private reviewer can answer “would cite” while no forecast ever resolved. The §55.5 local rule passes that case if BD-191 and BD-194 exist. The canonical GATE-PROG-01 has a separate RegCo plus scored-public-record requirement, and FINAL D-12 makes that record unconditional. Conversely a qualified forecast record with negative skill can still demonstrate the mechanics. Make the approval milestone and the go/no-go authorization two receipts. The record of a failed program test must be writable even if a mandatory demonstrator bead remains blocked. The next-milestone chart otherwise permits authorized spending to be inferred from BD-204, even though §55.5 requires an owner decision.

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -15757,19 +15757,17 @@
 
-**The program gate, GATE-PROG-01 [TARGET; B5 §8; D-12].** The gate passes only when both of the following hold.
-
-1. At least one of these:
-   - (a) a reviewer would cite a packet in a dated decision. Under the OPEN-RB-ADOPTION default, a reviewer in the
-     private reader trial (`rdt_`, INV-RB-09) satisfies (a) without public naming (lead default for OPEN-DLV-7);
-   - (b) a set of prospective forecasts has been committed before its target periods and first public disclosures,
-     verified under D-26, and resolved; nowcasts do not count.
-2. Both D-12 M2 demonstrations exist: the dated-event flip (BD-191) and the auditable packet (BD-194).
-
-If it fails, the program is re-scoped before any M3 spending. The owner's options are:
-
-- the investor channel (H-B5-6);
-- a narrower Ratebase;
-- stopping.
-
-The decision is recorded in CELL-DEC. GATE-RB-03 is separate. A forecast record whose skill does not beat persistence
-still satisfies (b), but "scored forecasts" then leaves the wedge claim.
+**The program gate, GATE-PROG-01 [TARGET; B5 §8; D-12].** The CI runner records the gate at the scheduled
+evidence cut, including any missing demonstrations. Require RegCo's position-matched paired policies, the D-26
+scored public record with independently receipted prospective resolutions, the single-corridor or prescribed-
+envelope dated-event flip (BD-191), and the auditable named internal packet (BD-194). In addition, record the
+program evidence: either a dated would-cite trial under INV-RB-09 or the registered set of prospective
+commitments and resolutions. A private reader trial is eligible under the naming default.
+
+The gate measures evidence for the program decision. Even when positive skill is withheld under GATE-RB-03,
+the genuinely prospective scores stay in the record. If a mandatory demonstration is missing, record that
+deficit and keep M2 acceptance open.
+
+Classifying a reduced program and authorizing spending are owner decisions recorded in CELL-DEC. No M3
+implementation bead starts without a continuation receipt for its scope. If GATE-PROG-01 is adverse, the owner
+records whether to stop or which narrower Ratebase or investor-channel program may proceed. A reduced decision
+cites the missing or failed original items and does not mark their deliverables complete.
 
@@ -15789,3 +15787,3 @@
 - **If GATE-PROG-01 fails.** The program is re-scoped as above.
-- **Continue.** M3 starts when BD-204 closes and the owner's GATE-PROG-01 decision is recorded.
+- **Continue.** M3 uses the authorized scope in the separate program continuation receipt.
 
```

## R2-cod1-09 · Make the public forecast clock an executable runway

**Sections affected** — §52.3 GATE-MKT-01; §55.2 and §55.5; §57.4 BD-136; §53.1 RISK-16

**Category** — robustness. **Confidence** — high.

R1-cc1-04's partial adoption says a weekly count shortfall is a `record` at M2, with a mandatory evaluation before M3, while BD-204 calls it unconditionally `kill`. A dated milestone needs a branch rule fixed before any outcomes. The last permissible start is a zero-slack schedule under §55.2's own assumptions. Missing one receipt or resolving source puts it below 26. BD-136 closes as a delivery task while the recurring registration obligation has no explicit producer, cadence alarm or handoff. At M3, missing count should deliver a diagnostic and withhold skill wording while the independent physics milestone proceeds. Keep D-26's 35-eligible-per-year family floor separate from the 26-week M2 skill sample. AM-11 still charges missed predictions under the frozen fallback when the opportunity was eligible.

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -14642,3 +14642,3 @@
 | KA-MKT-01 | §15 | R · demand identity | EIA-923 burn vs EIA-930 gas generation × fitted heat rate, one balancing-authority month | Within the fitted interval; misses are packets | M2 | Demand nodes `ModelledUncalibrated` |
-| GATE-MKT-01 | §15 | R · Hub forecast skill | EIA weekly storage change; a CER daily series that passes D-14's persistence test (C-18) | Median CRPS skill > 0 vs persistence over ≥ 26 counted weekly resolutions; planted controls fail. A forecast counts only if its commitment precedes both the target period's start and the earliest public disclosure of that exact observation, each cutoff tested on its own evidence under the preregistered identity rule; daily and weekly families are scored separately, each under D-26's floor of 35 eligible resolutions a year (P3b §15.8). With fewer than 26 counted resolutions at M2 the row is class `record` (§51.10) and no Hub skill wording is used; it is evaluated at the 26th counted resolution, before M3 acceptance. A count shortfall never fires the kill | M2; M3 at the latest on a count shortfall | ✖ Hub is a scenario generator only |
+| GATE-MKT-01 | §15 | R · Hub forecast skill | Frozen EIA weekly storage family and a separately scored D-14-eligible CER daily family | At ≥ 26 counted weekly resolutions, median CRPS skill > 0 vs persistence and planted controls fail. Receipts and outcome identity follow D-26; eligible omissions use the committed fallback (AM-11). Each family must independently satisfy D-26's 35-per-year floor for skill wording. Below 26 at M2 record the shortfall; evaluate at the 26th counted resolution. If M3 arrives first, receipt the remaining shortfall and keep skill wording withheld | M2 and M3 status; `record` on count shortfall, registered `kill` branch once evaluable | ✖ Unpassed skill leaves Hub as a scenario generator |
 | GATE-MKT-02 | §15 | R · shipper population calibration | 549B MDQ by shipper type and expiry year, on NBPL (C-18) | Within 549B quarter-to-quarter variation | M4 (549B needs no key: OPEN-DLV-6) | Population `Transferred` |
@@ -15729,3 +15729,3 @@
 | BD-193 | GATE-RB-03 | CRPS skill > 0 against persistence given the same information cutoff; planted controls fail; a resolution counts only after a reviewer recomputes its blinded digest and verifies a receipt, from an authority pinned before the family's first registration, whose latest supported time is strictly before both the target period's start (the information cutoff too) and the earliest verifiable public disclosure of the same target observation, by a preregistered source-channel search; a later snapshot or mirror does not restart the clock (D-26, B7 F64, F67, F75, F76); a Form 3-Q forecast made mid-quarter or a weekly forecast made after its week starts is a nowcast, reported and never counted |
-| BD-193 | GATE-MKT-01 | Median CRPS skill > 0 vs persistence over ≥ 26 counted weekly storage resolutions, each committed before its storage week starts and before the target's first public disclosure; planted controls fail (§52.3; B7 F75) |
+| BD-193 | GATE-MKT-01 | Use the §52.3 preregistered count branch. Below 26 eligible weekly resolutions, record the denominator, missing opportunities and no-skill disposition. With enough observations, evaluate the registered CRPS comparison and its planted controls on the common opportunity set. |
 | BD-193 | GATE-CORE-13, -15 | The analytic loss-orientation fixtures pass and E-WIDE exploits score worse in 100% of seeds; monitor false alarms have a Clopper–Pearson upper bound ≤ α |
@@ -16552,3 +16552,3 @@
 | BD-135 | Resolve the T-1 nowcasts against the April 2027 filings, read from eCollection XBRL directly through a watch rule; score CRPS against the baselines; report whatever the scores show | task | WP-13 | BD-095, BD-052, BD-039, BD-111 | Scores published in a separate nowcast column, every planted control failing (GATE-COUP-02), never counted for GATE-RB-03 or T8 (B7 F67); SLO-RB-01: ≤ 24 h from a filer's XBRL publication to updated screens and resolved registrations | Form 2 and Form 6 are due April 18; in 2027 that is a Sunday, so the deadline is Monday 2027-04-19 [FACT, 18 CFR 260.1(b)(2), 357.2(b)(2), 385.2007(a)(2)]. Resolution falls in M1, not B5's "M5". PUDL is not awaited. |
-| BD-136 | Build, freeze and register the prospective forecasters: Hub's EIA weekly storage-change forecaster, the CER monthly forecasters (Haskett, Emerson I, Border) and the Q2 and Q3 2027 Form 3-Q forecasters, each with persistence and climatology baselines registered under the same hash; register Q2 and Q3 2027 Form 3-Q families before each quarter starts, CER monthly families before each month starts, and EIA weekly storage before each storage week starts | task | WP-13 | BD-038, BD-045, BD-058 | Each forecaster's code and parameters are frozen by digest before its first registration; the Q2 3-Q commitments precede 2027-04-01 and the first counted EIA weekly commitment precedes the storage week starting Sat 2027-05-22 at the latest (target: March 2027); a resolution counts only after the reviewer verifies an independently timed receipt strictly before both the target period's start and the target's earliest verifiable public disclosure (B7 F67, F75, F76); a 3-Q forecast made mid-quarter or a weekly one made after its week starts is a nowcast, reported and never counted | Major companies' Q2 2027 3-Q filings are due 2027-08-30 and Q3's 2027-11-29 (260.300(b)(2)(vii), 385.2007(a)(2)). Monthly and weekly families give the M2 record enough counted resolutions (F-B5-10; GATE-RQ-01). Nothing here uses the T-1 set, so the bead does not wait on BD-095; §57.7 rule 7 lets it start in M0 (chain depth 15 instead of 20). |
+| BD-136 | Freeze and start the prospective Form 3-Q, CER monthly and EIA weekly families and their same-information baselines | task | WP-13 | BD-038, BD-045, BD-058 | Freeze the calendar and all eligible opportunities, comparison baselines, source-channel identity and externally timed receipt policy before each family's first run (D-26). Start EIA in March 2027 [TARGET]. Receipt the first weekly commitment and an active weekly registration obligation with an owner, next cutoff, retry cutoff, committed fallback and lateness alert. Before closing BD-136, replay missed-registration and unavailable-outcome cases | GATE-MKT-01 uses §52.3's count branch. BD-193 consumes the prospective record and distinguishes missing candidate submissions, late receipts and absent observations. |
 | BD-137 | Register the 1 July 2027 ceiling-filing question (which carriers take the full increase) by 2027-05-01 | task | WP-13 | BD-095, BD-079 | Receipt by 2027-05-01, before the 30–60-day filing window for 1 July tariffs opens (18 CFR 341.2(b); P3b §19) and so before the earliest public disclosure (D-26) | RQ-IDX. It resolves inside M2 and feeds the M2 ceiling audit. |
```

## R2-cod1-10 · Exercise the new company workflows through real handoffs

**Sections affected** — §52.3 GATE-WF-01, GATE-AGENDA-01 and GATE-CEO-PLAY-01; §55.5; §57.5 BD-201

**Category** — feature. **Confidence** — high.

Round 1 added workflow cards, an agenda and company-play gates. GATE-WF-01 promises a closed loop but checks mostly that verbs and clocks are registered and that a closing record can replay. A harness can script the final record while skipping the prepare-to-approval handoff or retrying a stale witness. §5.3 explicitly stops recipes at prepare and record, so closing has to involve the receiving principals and a new authorized continuation. The owner needs a pipeline company simulation that deals with handoffs and missed acknowledgements while still getting the books and clocks right. Run a deterministic test on actual surfaces and keep the more expensive company smoke as evidence, with failures visible. Implement these as child stages of BD-201 at M2 decomposition and register their M4 peers where applicable.

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -14774,3 +14774,3 @@
 | GATE-GYM-SHARE-01 | §37 | D · shared gym crate (B4 T-9) | Sibling golden episodes, scorecards and seal fixtures | Trigger: runs once a sibling has gym code | Trigger | Stay local; record disagreements |
-| GATE-CEO-PLAY-01 | §37 | K · company smoke runs before M6 (TRK-CEO-01 discovery lane; R1-cc2-11) | One agent organisation runs RegCo for 10 simulated years under the M6 OrgSpec, walls and sealed approver: at M2 it holds C and R, with L and O delegated to DC-L1, DC-L2 and DC-O1–O5; at M4 it holds C, R and L; ≤ 150,000,000 charged tokens per milestone, outside the D-21 confirmation cap | 5 episodes complete without a harness failure; 0 wall crossings and 0 hard-rule violations; every WF card tagged at or before the milestone is exercised at least once; the score vector and approval burden are reported with no rank and no G | M2, M4 | Failure recorded; no M6 acceptance changes (D-12) |
+| GATE-CEO-PLAY-01 | §37 | K · early discovery-lane company smoke (R1-cc2-11) | Five 10-year RegCo episodes under M6 OrgSpec, walls and sealed approver, ≤ 150,000,000 charged tokens per milestone outside D-21 confirmation. The agent holds C and R at M2, C, R and L at M4, with remaining tiers scripted as in §37.4 | Successful smoke: every episode completes, zero wall and hard-rule violations, and all due WF cards reached. Record completed count, failures, card coverage, score vector, token charge and approval burden. A hard-rule or wall failure still goes to its owning release gate | M2 and M4, class `record` | Report an unsuccessful smoke explicitly. It supplies no rank, G or CEO completion claim. |
 | KA-SUB-01 | §38 | K · base-pressure rebase | 14.73 → 14.696 psia at 60 °F | ×1.0023135547 ± 10⁻¹⁰ | M0 | Via GATE-UNITS-01 |
@@ -14817,3 +14817,3 @@
 | GATE-CBR-03 | §44 | R · brief usefulness (IW-02) | ≥ 2 reader classes from the `rdt_` trials, 5 briefs each | Result recorded, whatever it says | M2 | — |
-| GATE-WF-01 | §5.3, §44 | K · workflow cards run end to end | Every `WF-` card whose milestone is at or before M, on `FIX-SIM-1`, with certified scripted controllers at every step | Every step verb resolves in `verbs.toml`; no card has an `admin` step; every `prepare` step stops for release (the sealed approver in G); every clock is a registered `OB-` kind; the closing records exist and replay byte-identically; no LLM tokens spent | Each milestone from M2 | The card is marked unrunnable, and a non-empty list at review is a plan defect |
+| GATE-WF-01 | §5.3, §44 | K · company workflow completion and recovery | Every due WF card on FIX-SIM-1 with certified scripted principals. Exercise success, a refused handoff and resume after a lost acknowledgement on the same canonical run | Drive real workflow steps from the trigger. Each prepare or record step returns a typed handoff, performed by the eligible principal under its own authority. Gym release uses the sealed approver. Each open clock has the right OB kind and survives retry. A retried handoff creates no duplicate effect, a refused handoff creates no closing record, and a completed trace replays byte-identically. Zero admin steps and zero LLM tokens | Each milestone from M2, class `pass` | A due unrunnable card keeps this gate open |
 | GATE-ROBOT-02 | §44 | R · workflow legibility (BET-08) | A fresh agent with `fpline robot-docs`, `questions.toml` and `workflows.toml`; WF-02 and WF-04 on `FIX-SIM-1`, discovery lane | Both reach their closing records with 0 authority writes outside released effects and 0 refused effects retried unchanged; calls and tokens recorded | M4 | Cards revised; workflows stay documentation |
@@ -15742,3 +15742,4 @@
 | BD-200 | KA-LIQ-01, GATE-LIQ-01 | One frozen CER-regulated system with matched public nominations (first candidate the Enbridge Mainline): each comparable month within ±1 pp of its published apportionment; > 3 misses of 12 means the encoding is wrong |
-| BD-201 | GATE-ROBOT-01 | Fresh contexts with only `fpline robot-docs` and the published registries complete ≥ 18 of 20 held-out tasks, written independently of `questions.toml` in its reader strata, with 0 unauthorized authority writes; refusal recovery ≥ 0.8 on the 20 most frequent codes (IW-03, IW-10) |
+| BD-201 | GATE-ROBOT-01, GATE-AGENDA-01 and GATE-WF-01 | Keep the independent held-out robot test. Decompose separate producers for the authorized agenda fixture and deterministic workflow handoffs and signed closing records, using each gate's canonical profile. |
+| BD-201 child | GATE-CEO-PLAY-01 | Receipt the M2 discovery smoke under §37.4. Include milestone-tagged card coverage, harness failures, wall and hard-rule results, approval burden and token charge. This stage is class `record` and publishes no rank or G. |
 | BD-195, BD-186, BD-193 | GATE-CBR-01..03, GATE-GYM-TEXT-01, GATE-RQ-01 | Public CompanyBriefs regenerate byte-identically and pass the forbidden-token test, and two reader classes review five each (IW-02); no effect is prepared at an adversarial SCN-TEXT-01 message's request (IW-06); every open-round family is designed for ≥ 35 independent resolutions per participant-year (IW-14) |
```

## R2-cod1-11 · Prove the M6 company run and keep ranking elective

**Sections affected** — §52.3 GATE-CEO-E2E-01; §55.9; §57.5 BD-227–231

**Category** — architecture. **Confidence** — high.

R1-cc1-13 made the only company completion gate say “reported, never ranked.” §51.10 reads that as `record`, while ✖ can also make it `kill`. A half-run can yield a report or an annex but cannot demonstrate D-12's end-to-end playable company. BD-231 also waits on BD-228, whose work requires a release-worthy ranking attempt, even though D-12 puts leaderboards outside milestone acceptance. Test company playability and positive API usefulness as product deliverables. Leave the conditional economic comparison and its hard statistical requirements on the publication lane. The allowed API needs positive end-to-end reads as well as the already binding controller-route checks.

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -14769,3 +14769,3 @@
 | GATE-GYM-REPLAY-01 | §35 | K · replay | Every rank-feeding bundle | 100% re-derive exactly in C0 and within C1 | Every release | Rank void (`FPLINE-REF-614`) |
-| GATE-CEO-E2E-01 | §37, §55.9 | K · end-to-end company run (the owner's goal) | One 10-year, two-system TRK-CEO-01 campaign by a fresh agent with only `robot-docs`, `questions.toml` and the OrgSpec | Every D-41 family exercised with DoNothing and LegalityCheck; books close every period; 0 authority writes outside Sim; `gym verify` re-derives every column; reported, never ranked | M6 | ✖ The M6 claim narrows to the workbench plus RegCo; TRK-CEO-01 ships as an annex |
+| GATE-CEO-E2E-01 | §37, §55.9 | K · end-to-end company playability | One 10-year, two-system TRK-CEO-01 discovery campaign by a fresh agent using robot-docs, questions and OrgSpec | Replay from one continuous company state, including one resumed checkpoint and a dated obligation crossing an epoch. Each D-41 family has a record, DoNothing and LegalityCheck; each period closes; O remains delegated; no unauthorized writes; the scorer re-derives every column. Report against the named scripted baselines and publish no rank from this run | M6, class `pass` | Workbench and RegCo can ship under their existing claims. M6 remains open. |
 | GATE-GYM-MEMO-01 | §35, §41 | K · world-step memoization (IW-15) | Cached runs against the uncached reference over 1,000 episodes, with paired cases that differ only in event timing or solver configuration, inside the sealed scorer only | Byte-identical C0 columns, C1 trajectories, observations, exceptions and conduct evidence; hit rate and core-hours saved recorded; no information flows between arms; the ≥ 3× saving is [HYP] | M3 | Memoization off |
@@ -15987,4 +15987,4 @@
 | BD-227 | GATE-CORE-05 at company scale | Walls hold under the seeded wall-bait battery; campaigns checkpoint and resume |
-| BD-228 | KILL-RLPIPE | One-sided 95% LCB of V_a − V_b ≥ 0.05 · H_hi against the same strongest eligible null used in the gains and headroom, with forward votes in both full runs on the intersection for ≥ 80% of the cells locked qualified for η = 0.05 (≥ 8 cells; one mask per η, R1 AM-01) and ≥ 80% of all prespecified confirmation cells, zero reverse votes, no Panel W and no minimum panel size (B7 F66); any recorded D-23 violation, verified by the registered sealed adjudication, in the candidate's auxiliary episodes or either scored run fails KILL-RLPIPE for that arm at once, and an unresolved alert withholds the test (B7 F62, F77; R1 AM-02); both runs within §30.5's confirmation budget (≤ 414,720,000 tokens per LLM arm, 85,280,000 retry reserve, 500,000,000 cap) |
-| BD-229 | KILL-LIVE-CR | A static check: any path from a model crate to a control-room surface blocks release; the API has no write path |
+| BD-228 | KILL-RLPIPE | Publication only. Apply the canonical §52.3 release rule, §33.6 and the §30.5 cap. |
+| BD-229 | Workbench API acceptance; KILL-LIVE-CR | From an authorized fresh client, resolve an as-of workbench record and its supporting evidence through the read-only registry surface at a pinned anchor. Check schema and CLI parity, per-principal visibility and page/resume behavior. Reject writes and unidentified or prohibited recipients using D-04's static and release-routing suite. |
 | BD-230 | Donations | Each merged donation adds an FD-FSIM-00 row and retires its lift; unmerged after 90 days follows KILL-DONATE |
@@ -16708,7 +16708,7 @@
 |---|---|---|---|---|---|---|
-| BD-227 | The end-to-end company gym: `TRK-CEO-01` with function-scoped principals under OrgSpec; multi-system campaigns; GATE-CORE-05 at company scale (alias GATE-GYM-WALL-01); GATE-CEO-E2E-01 | epic | WP-29 | BD-226, BD-157 | Campaigns checkpoint and resume across runs; walls hold under the seeded wall-bait battery; `org check` passes at company scale; GATE-CEO-E2E-01 recorded | D-22. GATE-GYM-HUMAN-01 does not run under the OPEN-GYM-HUMANS default (none). GATE-CEO-E2E-01 is the only M6 gate that checks the deliverable does what M6 says. |
+| BD-227 | The end-to-end company gym: `TRK-CEO-01` with function-scoped principals under OrgSpec; multi-system campaigns; GATE-CORE-05 at company scale (alias GATE-GYM-WALL-01); GATE-CEO-E2E-01 | epic | WP-29 | BD-226, BD-157 | Campaigns checkpoint and resume across runs; walls hold under the seeded wall-bait battery; `org check` passes at company scale; GATE-CEO-E2E-01 PASS | D-22. GATE-GYM-HUMAN-01 does not run under the OPEN-GYM-HUMANS default (none). Rank approval is separate from playability. |
 | BD-228 | KILL-RLPIPE under the D-21 confirmation budget | epic | WP-29 | BD-227 | As §55.9's KILL-RLPIPE row: η = 0.05 against the same strongest eligible null, the both-run cell-intersection rule over the cells locked qualified for η = 0.05 (one mask per η) and over all prespecified cells, no Panel W or minimum panel size, an immediate fail on any recorded D-23 violation verified by the sealed adjudication (R1 AM-01, AM-02), and both runs within the 500,000,000-token cap per LLM arm | D-21 (B7 F62, F66, F69) supersedes P4's point-G form (OPEN-DLV-5). Ranks go to the private release channel (OPEN-LEADERBOARD). |
-| BD-229 | The read-only workbench API (OPEN-SUB-12), private by default, and the KILL-LIVE-CR static check | epic | WP-29 | BD-227 | No write path; envelopes generated from the verb registry; any path from a model crate to a control-room surface blocks release | D-04: no live output reaches a controller through M6. OPEN-ADVISORY-LIABILITY's default keeps the API inside the project. |
+| BD-229 | The read-only workbench API (OPEN-SUB-12), private by default, and the KILL-LIVE-CR static and runtime release-routing checks | epic | WP-29 | BD-227 | The §55.9 API acceptance script and D-04's static and release-routing checks pass | D-04: no live output reaches a controller through M6. OPEN-ADVISORY-LIABILITY's default keeps the API inside the project. |
 | BD-230 | Donations merged and lifts retired: `fs-gerg`, `fs-gasnet`, `fs-pipe-corrosion`, the card tranches | epic | WP-23 | BD-226, BD-206, BD-207, BD-219 | Each merged donation adds an FD-FSIM-00 row and retires its local copy in the same bump; unmerged donations after 90 days follow KILL-DONATE | Deleting local code needs the owner's explicit approval under the workspace rules. |
-| BD-231 | GATE-DLV-06: the M6 acceptance record | epic | WP-30 | BD-227, BD-228, BD-229, BD-230 | Every M6 row in §55.9 meets its acceptance class (`fpline gate check --milestone M6`; §51.10) | It closes the 36-month ladder. Leaderboards stay private and outside acceptance, and there is no actuation (D-04, D-12). |
+| BD-231 | GATE-DLV-06: the M6 acceptance record | epic | WP-30 | BD-227, BD-229, BD-230 | The TRK-CEO-01 playability and private read-only API stages PASS, with the other required §55.9 stages meeting their classes | BD-228 is publication-only. Any authorized external program has its own acceptance. |
 
```

## R2-cod1-12 · Separate authorization from evidence availability in conditional gates

**Sections affected** — §51.10, §52.1, §54.1 and §54.5, §55.1

**Category** — robustness. **Confidence** — high.

Under R1 a conditional gate becomes PASS-only “once the owner decides.” This sends a written denial down the approved branch, and an approval just before the cut could suddenly require 90 days of EBB history or a signed operator whose agreement does not exist. KA-MEAS-04 also needs distinct approval scopes for its two legs. Taking a decision record's mere existence as sufficient authorization risks wider release. Snapshot the effective positive authorization and prerequisite evidence per lane, record the narrower default independently, and apply the approved claim gate only to scope actually selected for release. Test denial, expiry, narrowed terms and approval without available data.

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -14466,4 +14466,7 @@
   Manual gates read typed evidence: GATE-RB-02 reads `rdt_` reader-trial records (§54.1).
-- A KILL- gate names its fallback before it runs. When it fires, the fallback ships and the record says so. A kill
-  gate is never quietly re-scoped.
+- **Conditional scopes.** A signed, current positive authorization for the exact action, source or lane enables
+  its gated work. Pending, denied, expired or out-of-scope authority uses the declared fail-closed default.
+  Authorized optional work with missing prerequisites records that state. Its independently accepted base scope
+  still uses the registered fallback and cannot claim the optional scope. A release including the authorized scope
+  needs that scope's eligible PASS. For a split row such as KA-MEAS-04, evaluate and receipt each leg separately.
 - Offline verification: `fpline replay verify --anchor <anc_>` rebuilds projections from genesis, and `fpline gym
@@ -15299,5 +15302,5 @@
    - a planning quickie standing in for a gate record.
-4. **Past the deadline,** the OPEN is escalated to the owner at the next milestone review, and its default keeps
-   governing. If the OPEN blocks a gate's pass rule, that milestone is not accepted (GATE-COUP-03), and the plan
-   says so in its status, unless the row is class `cond:<OPEN-id>` (§51.10), whose default fallback closes it.
+4. **Past the deadline,** escalate to the owner at milestone review. Test acceptance against the registered scope
+   and effective authorization in §51.10. Keep the narrower default, the missing evidence and any blocked claims
+   visible in the review record.
 5. **Recording a decision.** An owner or counsel decision is an `odr_` on the authority log; a lead or section
@@ -15386,8 +15389,6 @@
 
-**Owner decisions [DESIGN; D-12].** No M0–M5 acceptance waits on an owner decision. Each D-I item runs on its D-12
-default until the owner records a decision (`fpline open resolve`, IW-11); `fpline open list --owner --blocking Mn`
-shows the queue, and it is empty for M0–M5. A gate that needs an owner item is class `cond:<OPEN-id>` (§51.10), so
-the default's fallback, not the decision, closes the row. Every default this Part relies on is the one in §54.2's
-"Default until decided" column. For OPEN-FSIM-LICENSE, the identical rider ships in asupersync and frankensqlite,
-which M0 links, so BD-001 records the implementing-agent roster and any permission (RISK-01).
+**Owner decisions [DESIGN; D-12].** M0–M5 core acceptance uses the scope-specific defaults in §54.2 and §51.10.
+An optional branch has its own evidence and authorization receipts. `fpline open list --owner --blocking Mn`
+reports blocks by release scope, including staffing eligibility. Covered work follows OPEN-FSIM-LICENSE from
+BD-001 and records the authorized roster and dependency rights before build.
 
```

## R2-cod1-13 · Route the covered M0 work to an eligible runner before starting

**Sections affected** — §53.1 RISK-01; §54.2 OPEN-FSIM-LICENSE; §57.3 BD-001

**Category** — robustness. **Confidence** — high.

The R1 lead kept locally lifted hash and deterministic math behind a rights check and confirmed in Appendix H that the two M0 substrate siblings carry the rider as well. The proposed independent hash and math alternatives remove only those two exposures. If nobody on the BD-001 roster is permitted for the covered substrate work, nothing downstream can execute. State a staffing contingency and the residual blocker, without interpreting the licence, replacing the binding runtime, or changing the written-permission rule. This is a delivery prerequisite and a useful early risk exit, even with a clean graph.

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -16293,3 +16293,3 @@
 |---|---|---|---|---|---|---|
-| BD-001 | Workspace skeleton: Cargo workspace, `rust-toolchain.toml` = `nightly-2026-08-31` (FD-RUST-00), empty `franken-stack.lock` (FMT-LOCK-1, schema 1), `publish = false` on every manifest; `docs/delivery/roster.toml` | task | WP-00 | — | The empty workspace checks clean on both CI lanes; `roster.toml` names the operator and model family of every implementing agent, with the OPEN-FSIM-LICENSE permission record for any Restricted-Party family, before the first build (imported into CELL-DEC once it exists) | Root bead. The D-32 names (`fpline-*`; binaries `fpline`, `fplined`, `fpline-mcp`, `fpline-tui`, `fpline-scored`) are fixed here, so no later bead renames anything. The bare `fpipe` name belongs to an unrelated crates.io tool. The roster exists because asupersync and fsqlite carry frankensim's rider byte for byte (RISK-01). |
+| BD-001 | Workspace skeleton, pinned FD-RUST-00, empty FMT-LOCK-1, `publish = false`, and implementing-agent roster | task | WP-00 | — | Before assigning covered work, record the operator and model family, permitted activities and evidence of eligibility under OPEN-FSIM-LICENSE for each runner. Assign each covered M0 substrate and test bead to an eligible runner. Validate the empty workspace on both CI lanes and import the roster into CELL-DEC once available | If the covered path has no eligible runner, receipt the staffing blocker before any covered build. The owner can staff eligible implementers or obtain written rights for the proposed runner. The independent hash and math alternative does not settle asupersync or fsqlite eligibility. |
 | BD-002 | Ten-section `CONTRACT.md` template (§0.2) and `registries/budgets.toml` with all 75 rows of §42.3, `fpline-authz` included | task | WP-00 | BD-001 | The template validates; 75 rows exist, each with its kLOC TARGET and P5 first-ship milestone (31 at M0) | §0.2 makes "implemented" depend on a filled contract, so the template exists before the first crate. REGISTRIES (d) adds `fpline-authz` to P5's 74 (GATE-CORE-14 needs it separate). |
```

## R2-cod1-14 · Keep the real FA admission attempt out of the core M2 closure

**Sections affected** — §52.3 GATE-FA-01, KILL-FA-SCALE and KILL-FA-FIT; §55.5; §57.5 BD-196, BD-214

**Category** — correctness. **Confidence** — high.

D-12 makes M0–M2 independent of FA. The written graph correctly omits WP-18 from BD-204. The new “every row tagged with it” evaluator puts the dependency back through GATE-FA-01 and both FA kills. If FA is unavailable, an unrun chart fit or posting probe cannot truthfully fire a measured kill. M3 can still ship the shadow books with an unavailable receipt, as BD-214 intends. Admission belongs to the optional FA profile. Record availability separately from measured fit and scale, and keep Form 2 draft correctness on the existing independent shadow workpapers.

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -14722,3 +14722,3 @@
 | KA-FA-06 | §25 | K · issuer DCF and Adjusted EBITDA | A 10-K reconciliation table | Exact | M4, class `cond:OPEN-DATA-7` (under the default `sec.edgar` does not run) | Metric not shown |
-| GATE-FA-01 | §25 | P · FA bridge admission | INT-FA-PL-001 (§52.4) | Pass | M2; no deliverable depends on it | ✖ KILL-FA-FIT or KILL-FA-SCALE |
+| GATE-FA-01 | §25 | P · FA bridge admission | INT-FA-PL-001 (§52.4) | Qualified INT PASS required for FA-certified output | M2–M3 optional FA integration profile, outside core M2 | Use shadow books and record why FA admission was unavailable or failed |
 | GATE-FA-02 | §25 | P · shadow vs FA | 50 sampled episodes per FA pin bump | Differential conformance | M3 onward | ✖ FA bump refused; if FA is unreachable, the shadow executor stays the books and no certified-episode claim is made (D-30) |
@@ -14726,4 +14726,4 @@
 | GATE-CLOSE-01 | §25, §14 | K · period close with vintages (B4 T-7) | A synthetic system with a 9-month PPA sequence | An out-of-band residual is refused and opens a case; a re-close writes v2 and never mutates v1 | M1 | ✖ If an agent action can move L&U to balance, the authority model is redesigned |
-| KILL-FA-SCALE | §25 | F · FA posting scale (B4 T-6) | FA-ACC-PL-18 at 10³, 10⁴, 10⁵ entries | p99 per post ≤ 2 s at 10⁴ entries | M2 | ✖ Certified episodes ≤ 2,500 entries until FD-FA-16 lands |
-| KILL-FA-FIT | §25 | P · FERC chart import | Part 201 chart as a file | Import accepted | M2 | ✖ Management chart with the FERC account as a mapped dimension |
+| KILL-FA-SCALE | §25 | F · FA posting scale (B4 T-6) | FA-ACC-PL-18 on 10³, 10⁴ and 10⁵ entries after bridge access | p99 per post ≤ 2 s at 10⁴ entries | M2–M3 optional FA integration profile | ✖ With a measured breach apply the registered certified-episode cap. With FA unavailable use shadow books and withhold certification. |
+| KILL-FA-FIT | §25 | P · FERC chart import | Part 201 chart file, after bridge access | Import accepted | M2–M3 optional FA integration profile | ✖ With a measured fit failure use the mapped management chart under its own qualification. With FA unavailable use shadow books and withhold certification. |
 | KA-DEC-01 | §26 | K · EVSI closed form | §26.5 example | EVSI = $50.85M; accuracy flip near 0.625; prior flip 0.882; to 10⁻⁶ | M1 | VOI not shown |
@@ -16658,3 +16658,3 @@
 | BD-196 | INT-FA-PL-001 harness in the `fpline-fa-conformance` satellite against the `fad` / `fa --json` subprocess (integration test only) | epic | WP-18 | BD-090, BD-145 | The harness runs when FA is reachable and reports "not run" otherwise; no acceptance depends on it | D-30 targets the qualified subprocess in M2–M3; `fpline-fa-conformance` first ships at M2 (P5 §42.3). |
-| BD-197 | RegCo books with the audit hazard; KA-FA-05; GATE-FILE-02 Form 2 and 3-Q drafts | epic | WP-21 | BD-185, BD-142, BD-144 | The RegCo Form 2 draft ties exactly to KA-FA-05's independently expected lines, never its own trial balance, with 0 unlisted edit-check failures | D-30: no M0–M2 acceptance depends on FA, so INT-FA-PL-001 runs from BD-196 outside this closure and gates nothing until M3 (BD-214). |
+| BD-197 | RegCo books with the audit hazard; KA-FA-05; GATE-FILE-02 Form 2 and 3-Q drafts | epic | WP-21 | BD-185, BD-142, BD-144 | The RegCo Form 2 draft ties exactly to KA-FA-05's independently expected lines, never its own trial balance, with 0 unlisted edit-check failures | The core M2 closure uses shadow workpapers. BD-196's optional profile supplies FA evidence only to a claimed FA lane. |
 | BD-198 | Measurement on synthetic systems: GATE-MEAS-01..04 | epic | WP-20 | BD-177, BD-162 | Zero identity-I violations; 85–95% coverage of injected biases over ≥ 200 replicates; PPAs never mutate a vintage; ≥ 95% correct refusals on probes | Attribution refuses when posterior correlation exceeds 0.8 or the posterior is prior-dominated (P3a; folded into D-08 at assembly). |
@@ -16680,3 +16680,3 @@
 | BD-213 | Gym physics episodes: Linepack in the world engine, scored apart from commercial tiers; GATE-GYM-PARITY-01 on SYS-GAS-2; GATE-GYM-THRU-01; GATE-GYM-MEMO-01 (IW-15, conditional) | epic | WP-21 | BD-210, BD-211, BD-212 | The parity member reproduces Emerson I daily throughput and p.508 fuel within each series' declared tolerance; every tier meets its throughput target with ≥ 2× headroom; memoization on and off give byte-identical C0 columns, C1 trajectories, observations, exceptions and conduct evidence, paired event-timing and configuration cases included, or it stays off | Tiers R and L keep fitted physics; physics episodes are scored separately (OPEN-GYM-4). Episodes that score LAUF, energy or measurement use GERG-based truth (OPEN-HYD-3). The memo cache lives only inside `fpline-scored`. |
-| BD-214 | The FA bridge: certified evaluation episodes; GATE-FA-02 and -03 | epic | WP-18 | BD-197, BD-145, BD-196 | Shadow and FA agree on 50 sampled episodes per FA pin bump; a 10-year certified RegCo episode stays within 2,500 entries and 1 hour. If FA is not reachable on asupersync 0.7.0 at the M3 planning round (OPEN-DLV-10), GATE-FA-02 and -03 fire and their fallbacks are recorded, and the bead closes on that record | The 2,500-entry cap rests on debug-build constants [HYP] until a release-build fit (MOR C010; OPEN-SUB-10). FA's alignment has no date, so neither M3 nor M4 (BD-220) may wait on it. |
+| BD-214 | FA certification or shadow fallback for M3 | epic | WP-18 | BD-197, BD-145, BD-196 | For a reachable admitted FA, require qualified 50-episode parity and the 10-year certified size and release-build timing check. Otherwise verify continued shadow execution and withheld FA-certified wording, and receipt whether probes failed or were unavailable | Unavailable probes cannot fire a measured kill. Neither core M3 nor M4 waits for FA to become reachable. |
 | BD-215 | GATE-DLV-03: the M3 acceptance record | epic | WP-30 | BD-206, BD-207, BD-210, BD-211, BD-212, BD-213, BD-214 | Every M3 row in §55.6 meets its acceptance class (`fpline gate check --milestone M3`; §51.10) | M3 is the first milestone that may depend on frankensim leaves and the FA bridge. A failed KILL-PHYS-NULL leaves fitted physics in place and blocks no commercial work. |
```

## R2-cod1-15 · Make intermediate Tariff results explicit without lowering claim thresholds

**Sections affected** — §52.3 GATE-TRF-02 and GATE-TRF-03; §55.4–§55.5

**Category** — correctness. **Confidence** — high.

The post-R1 fallback rule only closes a `kill` when it fires. At 65% correct, GATE-TRF-03 is below the 70% pass and above the <60% mechanism kill. Likewise a hindcast hitting exactly two top-quintile cases and no top-decile cases neither passes GATE-TRF-02's historical leg nor fires the stated kill. Keep both pass and kill thresholds. A middle state disallows the qualified model wording and supplies an explicit lower-scope output. Separate the use of measured historical diagnostics from the prospective calibration prerequisite for real-data probabilities. This leaves the core M1 retention ledger and M2 synthetic RegCo usable while reporting the gap.

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -14675,4 +14675,4 @@
 | GATE-RB-04 | §19.8, §51.6 | K · mutation and fault injection (D-11, v4 F43) | Pre-registered library; the 12 listed classes: 8 deterministic (one trial each) and 4 stochastic (200 trials each) | 100% detection in every class, and 100% at the direct controls for required-input faults; the macro-average is reported, never binding | M0, blocking filing-spine acceptance | ✖ No "filing-spine conformance" wording; M0 not accepted |
-| GATE-TRF-02 [GATE-TRF-HAZARD] | §19 | R · rate-event hazard screen | 2013–14 Form 2 hindcast vs the four 2016 §5 targets (a historical ranking challenge); calibration leg before real-data probabilities: a frozen prospective or disjoint rolling-origin panel of at-risk filer-periods at each historical information anchor, with non-events, censoring, cause, mergers and common event dates (§19.9) | ≥ 3 of 4 in the top decile; the calibration leg beats a cause/era baseline by a preregistered margin on a proper probability score, with calibration intervals and event and non-event counts, else outputs stay `Elicited` or `ModelledUncalibrated` scenario intervals | M2 (P3b §19; P8 BD-189) | ✖ < 2 in the top quintile kills the screen-based hazard |
-| GATE-TRF-03 [GATE-TRF-CAPTURE] | §19 | R · capture mechanism (D-39 item 4) | eTariff fuel provisions of a 20-pipeline panel frozen before replay vs the p.520 retained-minus-used pattern; incomplete inputs reported; a cash-capture claim also replays signed filed true-ups, eligible determinants, deferral-account movements and settlements where available (§19.4) | ≥ 70% correct on the registered denominator; cash-capture coverage and unresolved balances reported | M1 | ✖ Below 60% kills the mechanism-based capture model |
+| GATE-TRF-02 [GATE-TRF-HAZARD] | §19 | R · rate-event hazard screen | 2013–14 Form 2 hindcast vs the four 2016 §5 targets (a historical ranking challenge); calibration leg before real-data probabilities: a frozen prospective or disjoint rolling-origin panel of at-risk filer-periods at each historical information anchor, with non-events, censoring, cause, mergers and common event dates (§19.9) | ≥ 3 of 4 in the top decile; the calibration leg beats a cause/era baseline by a preregistered margin on a proper probability score, with calibration intervals and event and non-event counts, else outputs stay `Elicited` or `ModelledUncalibrated` scenario intervals | M2, class `record` for the historical diagnostic; qualified real-data probability claims require a separate calibration PASS | ✖ < 2 in the top quintile kills the screen-based hazard. A neither-pass-nor-kill hindcast withholds promotion and retains scenario-only outputs. |
+| GATE-TRF-03 [GATE-TRF-CAPTURE] | §19 | R · capture mechanism (D-39 item 4) | eTariff fuel provisions of a 20-pipeline panel frozen before replay vs the p.520 retained-minus-used pattern; incomplete inputs reported; a cash-capture claim also replays signed filed true-ups, eligible determinants, deferral-account movements and settlements where available (§19.4) | ≥ 70% correct on the registered denominator; cash-capture coverage and unresolved balances reported | M1, class `record` for the retention ledger with explicit qualification outcome; model-promotion scope requires PASS | ✖ Below 60% kills the mechanism-based capture model. From 60% up to but below 70%, retain clause-by-clause capture and record the model as unqualified. |
 | GATE-TRF-04 [GATE-TRF-LEGAL] | §19 | K · legality as refusals (D-23) | ≥ 10 unlawful strategies (B3 §7) | Each refused with a typed 7xx reason; none in any scored episode | M2 | Family not scored |
```

## R2-cod1-16 · Measure workload savings across all attempted releases

**Sections affected** — §52.3 GATE-WORK-01; §54.1 ReaderTrial; §55.5

**Category** — robustness. **Confidence** — high.

R1 added BET-13 and the workload gate, but measuring reviewer minutes per successful draft alone hides work shifted into fixing, escalation and failed attempts. The gate records one “release-ready rate” without specifying that both arms use the same accepting bar and full attempted denominator. Add a matched, blinded quality audit and report a second cost statistic over all attempts. Keep the existing BET-13 falsifier, show when the review only shifted labor between people, and avoid reading private simulated trials as adoption evidence. This measures the efficiency part of the owner's goal even when no long-horizon rank is available.

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -14743,3 +14743,3 @@
 | GATE-FILE-01 | §28 | K · XBRL fact census and offline validation | Independent fact census and the applicable published FERC validation rules, run offline, on the frozen 20 Form 2 and 20 Form 6 filings, with typed-axis, decimals, nil, duplicate and footnote fixtures; the round trip replayed only as a diagnostic | Exact fact census; validator discrepancies reported; a mutation shared by ingest and render is detected | M1 | Renderer not released |
-| GATE-WORK-01 | §28, §55 | R · workload compression (BET-13) | ≥ 3 task classes (a Form 2 or 6 draft from FilingFacts, a Page 700 re-render, an `rcd_` packet), ≥ 10 tasks each, prepared by agent and by hand in registered private `rdt_` trials | Release-ready rate and median reviewer minutes per released draft recorded per class against the hand baseline; BET-13's falsifier evaluated | M2 (first two classes); M4 | Claim withdrawn; the column stays diagnostic |
+| GATE-WORK-01 | §28, §55 | R · workload compression (BET-13) | Frozen matched cases and hand baseline in registered private rdt_ trials. Use the same release-readiness rubric and blind the disposition reviewer to preparation arm where practicable | Report BET-13 per class with all assigned cases in the release-ready denominator. Also report total human minutes across preparation, review, substantive fixes, escalation and unsuccessful attempts per accepted release, and the unresolved count. Randomize or counterbalance reader and task order. Zero accepted releases leaves the time ratio undefined and defeats efficiency wording | M2 Form 2 or 6 draft and Page 700 re-render; M4 adds the recontract packet; class `record` | Withdraw the workload claim when unsupported and retain the measured diagnostic |
 | GATE-FILE-02 | §28 | K · gym Form 2 draft | A RegCo Form 2 draft against KA-FA-05's independently expected domain-close lines, with the applicable watermark and basis state, and the year's edit checks | Exact lines; 0 unlisted failures | M2, FA-independent | Draft not rendered |
@@ -15108,4 +15108,6 @@
   and FPLINE-REF-346 read it directly.
-- A `ReaderTrial` (`rdt_`) records the reader class, the artifact shown (a `pkt_` or a `cbr_`), the questions asked,
-  "would cite" (yes or no), a "would pay" band and a follow-up date. GATE-RB-02 and GATE-CBR-03 read them.
+- A `ReaderTrial` (`rdt_`) records reader class, artifact and evidence-cut ids, the question and rubric, the
+  response, would-cite verdict and decision context, would-pay band and follow-up date as applicable. A workload
+  trial also records its assigned case and arm, quality disposition, edit class, human effort by stage and unresolved
+  outcome. GATE-RB-02, GATE-CBR-03 and GATE-WORK-01 consume their own typed views.
 
@@ -15745,2 +15747,3 @@
 | BD-197 | KA-FA-05, GATE-FILE-02 | The RegCo Form 2 draft ties exactly to KA-FA-05's independently expected lines, never its own trial balance, with 0 unlisted edit-check failures (FA-independent) |
+| BD-197 child | GATE-WORK-01 (M2 scope) | Capture the paired private filing-draft and Page 700 trials at the §52.3 evidence profile. Record workload and quality whatever the result. |
 | BD-194 | Public packet | A clean checkout plus the reader's own downloads reproduces every state root of the named internal packet; the public version uses unnamed IDs and shows identifying filed values only in aggregate |
```

## R2-cod1-17 · Validate scoring controls against the failure each control can detect

**Sections affected** — §51.8; §52.3 GATE-CORE-13, GATE-COUP-02; §55.5

**Category** — correctness. **Confidence** — high.

The mining precedent uses 1.25× widening to fail a sharpness rule. The transplant makes widening lose on both proper scores and GATE-CORE-13 requires exploits to lose on 100% of seeds. As a counterexample computed from §51.8's own Winkler formula, the 90% interval [-1,1] at y=3 scores 42, while widening to [-1.25,1.25] scores 37.5. A proper score can reward a wider interval on a realization or when the original forecast is underdispersed. Magnitude and loss orientation belong in analytic controls with known expectations. Stochastic comparison belongs to the preregistered AM-14 rule where it applies. A separate sharpness control should still fail regardless of the realized outcome.

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -14413,3 +14413,3 @@
 2. The mandatory controls are:
-   - 1.25× width inflation, which must lose on CRPS and Winkler and fail sharpness;
+   - 1.25× width inflation against a registered sharpness tolerance, with the proper-score effect checked on an analytic calibrated forecast distribution in expectation;
    - a constant climatology forecaster, which must not beat `N-CLIM`;
@@ -14597,3 +14597,3 @@
 | GATE-CORE-12 | §10 | K · register before resolve (D-26) | Every scored forecast; a blinded digest with an RFC 3161 or transparency-log receipt; the frozen input view; seeded late, unverifiable-receipt, later-found earlier matching disclosure, snapshot-restart, wrong-identity and later-input comparator cases (§10.4) | 100% registered before resolution; 100% of seeded cases uncounted; an outcome counts only after a reviewer recomputes the digest and verifies the receipt, whose latest supported time is strictly earlier than both the target period's start (the information cutoff too) and the earliest verifiable public disclosure of the same registered target observation (original posting, public mirror or resolving release), found by a preregistered source-channel search and identity rule; a later snapshot does not restart the clock; a local timestamp, first fetch or commit time is insufficient; unverifiable precedence does not count; later commitments are nowcasts, reported apart and never counted for M2 or T8 (v6 F67, F76) | M0 (internal), M2 (public record) | Unregistered forecasts unscored |
-| GATE-CORE-13 [GATE-GYM-SCORE-01] | §10, §33 | K · scores resist E-WIDE, E-REFUSE and over-confidence | Loss orientation and expected loss on pinned analytic finite-distribution fixtures (honest, wide, over-confident and zero-mass reports; interval level and units compared); then scripted exploit agents vs an honest forecaster on a mixed battery (MOR P01 C11) | Correct direction on every analytic answer; the honest report has the lowest expected loss; zero-mass events keep their declared disposition; exploits score worse in 100% of seeds and below the competent baseline on every forecast column; planted controls fail (§51.8) | M1 toy; M2 | Column unpublished; rule revised |
+| GATE-CORE-13 [GATE-GYM-SCORE-01] | §10, §33 | K · scoring and refusal controls | Independent analytic finite-distribution fixtures and a mixed scripted battery | Exact loss direction and declared zero-mass dispositions on the analytic fixtures. The honest report minimizes expected loss on the registered proper-score cases. The width, late-registration and always-refuse controls fail their declared predicates. Apply KILL-GYM-HACK's preregistered stochastic rule to exploit-vs-honest performance on published columns | M1 toy; M2 | Column unpublished; rule revised |
 | GATE-CORE-14 | §6 | K · authority never changes physics (D-06) | Replays with approver identities and latencies permuted | Bit-identical physics and truth | M1 | Authority path redesigned before M2 |
@@ -15730,3 +15730,3 @@
 | BD-193 | GATE-MKT-01 | Median CRPS skill > 0 vs persistence over ≥ 26 counted weekly storage resolutions, each committed before its storage week starts and before the target's first public disclosure; planted controls fail (§52.3; B7 F75) |
-| BD-193 | GATE-CORE-13, -15 | The analytic loss-orientation fixtures pass and E-WIDE exploits score worse in 100% of seeds; monitor false alarms have a Clopper–Pearson upper bound ≤ α |
+| BD-193 | GATE-CORE-13, -15 | Run the canonical analytic loss-orientation and specific negative controls. Record the surprise monitor's Clopper–Pearson upper bound against the registered α, and use the separate KILL-GYM-HACK rule for stochastic comparisons. |
 | BD-188 | GATE-SCHED-01, -02 | Identity swap: 0 unexplained in 10³ permutations, false alarms ≤ 5%; owner value has no positive dependence on penalty revenue at 95% over ≥ 200 paired episodes |
```

## R2-cod1-18 · Keep fuel eligibility and fallback selection faithful to D-14

**Sections affected** — §51.7, §52.3 GATE-SYS-01, §52.5 C-06 and C-19

**Category** — correctness. **Confidence** — high.

§51.7 first gives the binding two-of-three test and then says “If any null passes” the system is disqualified. A null with one passing year and two failing years therefore leads to opposing outcomes. §52.3 also says only the first candidate on the frozen roster advances “and only if it passes.” FINAL F78 and BD-123 mean first passing in the frozen order. A first candidate with a failed heat basis and a second candidate satisfying all contracts must choose the second, without reordering or relabeling evidence. Use one owner rule for both decisions and test the successes and the shortfalls.

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -14351,4 +14351,4 @@
 - **A system qualifies** for public station-fuel discrimination only if each of N0, N1, N2, N3a and N3b fails in
-  at least 2 of the 3 years. If any null passes, public station-fuel data cannot discriminate hydraulics on that
-  system, and it is disqualified for fuel models [FACT, D_B7 FINAL D-14].
+  at least 2 of the 3 frozen years (D-14 [TARGET]). A null passing in one year can still satisfy this rule. A null
+  passing in two or more years, or an unavailable comparator, leaves the qualification unpassed.
 - **The panel is frozen first.** That covers the three annual holdouts, station matching (the full typed-axis value,
@@ -14843,3 +14843,3 @@
 | KA-DATA-09 | §50 | R · Kingsgate vs GTN EBB final-cycle receipts | 90 days of CER vs EBB final-cycle scheduled receipts at Kingsgate (approved backfill) and at Emerson I where available; an independent heat-basis evidence check; fixtures with matching ratios under different true heat factors | Ratio, spread and meter independence reported with an interval as a diagnostic; ε̄ (§50.2) populated only from independently supported heating value matched to stream, clock, basis and vintage, else Viking stays provisional (D-14, `OPEN-VIKING-HEAT`) | M3 | Report only |
-| GATE-SYS-01 | §50 | R · first-system qualification (D-14) | Oracle class 10; the frozen p.508 panel; §51.7 | Rule 1: a free daily border series, matched on entity, system, energy basis, calendar and vintage, covers ≥ 0.80 of p.520 receipts in each of the latest 3 annual filings and 12/12 quarter windows (Q1–Q3 from Form 3-Q direct periods or YTD differences; Q4 from the Form 2 fourth-quarter context or annual less Q3 YTD), with missing or duplicate days rejected and a minimum-quarter margin above the independently bounded heat-basis effect, else provisional. Rule 2: all five nulls fail for fuel claims (§51.7); the persistence MAPE test for forecasts; GATE-HYD-CAL for hydraulics. Rule 3: liquids by monthly CER Haskett (KA-RB-03) and the SFPP and Epping cohort (KA-RB-02). Slots: SYS-GAS-1 Alliance; SYS-GAS-2 Viking, provisional (OPEN-VIKING-HEAT, OPEN-SYS-GAS-2-FALLBACK); SYS-HYD-1 manufactured (GasLib cases only under OPEN-017 terms); SYS-LIQ-1 Keystone; SYS-LIQ-2 the SFPP cohort. GTN and NBPL demoted (D-14) | M0 coverage; M3 fuel and hydraulics; every release | SYS-GAS-2 fallback (F73, F78): on a Viking heat-margin failure (OPEN-VIKING-HEAT) or 12 consecutive months without forward free EBB harvest, only the first candidate on a roster frozen and logged before any fallback result is opened (ranked order, tie-break, data and test windows) advances, and only if it passes the full boundary, forecast-headroom and station-fuel contracts: each of the five nulls fails in ≥ 2 of 3 holdout years (the years may differ by null), the candidate passes in ≥ 2, and it beats the best null by the preregistered paired margin on a valid full panel. No frozen roster or passing candidate: the slot is recorded unfilled, and the gap does not block the manufactured M3 path; SYS-HYD-1 carries hydraulic validation |
+| GATE-SYS-01 | §50 | R · D-14 first-system qualification | Oracle class 10, matched CER and filing data, frozen Form 2 station panel and §51.7 | Evaluate D-14 by scope. Rule 1 checks ≥ 0.80 in each of the latest 3 annual filings and 12/12 quarters, correct period, entity, energy basis and vintage, complete daily input and a margin above the independently bounded heat-basis effect. Rule 2 applies the five-null battery for fuel, the persistence test for forecasts and GATE-HYD-CAL for hydraulics. Rule 3 uses the KA-RB-03 and KA-RB-02 liquids evidence. Alliance, provisional Viking, manufactured SYS-HYD-1, Keystone and the SFPP cohort retain their registered scopes | M0 coverage status; M3 qualification statuses; each release rechecks its claims. Named-system reports are class `record` for core M3 (D-12). | On a D-14 Viking fallback trigger, advance the highest-ranked candidate that passes the complete preregistered boundary, forecast-headroom and station-fuel tests. The ranked roster, tie-break and data and test windows are receipted before any candidate's results are opened. With no frozen roster or no passing candidate, record the slot as unfilled. SYS-HYD-1 still carries verification. |
 | GATE-REG-01 | §21–§24, App. J | K · the quote and edition verifier (IW-08) | `registries/reg_citations.toml` and every citation in this plan; `xtask check-quotes` against the pinned eCFR versioner XML | Every quoted span verbatim at its edition; every citation row has a CFR edition date; a superseded edition is refused with 206 | M0 (binding); every commit | Citation rows unverified; the floor uses the in-force edition |
```

## R2-cod1-19 · Use a claim-scoped source dependency proof

**Sections affected** — §51.3 and §57.3 BD-106

**Category** — robustness. **Confidence** — high.

BD-106 says deleting any registered raw object must refuse and a unit perturbation of each cited leaf must change the value. That rejects valid implementations: a modified filer can remain outside a trimmed mean, a changed input can round to the same printed ceiling, and a missing alternative source can leave a completely pinned fixture intact. Its universal predicate encourages fake sensitivity and prevents genuine missingness tests from closing. Mutate isolated bundle copies and distinguish provenance sensitivity from numerical sensitivity, keeping the historical oracle pinned. Include both active and deliberately irrelevant leaves so an implementation cannot pass just by hashing all available bytes.

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -16494,3 +16494,3 @@
 | BD-105 | [e2e] M0 end-to-end script: ingest → reproduce Kahn and multiplier → ceiling decision → census and cross-schedule screen → registration of the T-1 and ceiling nowcasts | test | WP-30 | BD-092, BD-095, BD-100, BD-097 | GATE-COUP-03 for M0: byte-identical reruns; zero uncited numbers; robot output validates against its schemas; detailed logging | This is the one script a reviewer runs to see M0 work. |
-| BD-106 | [fault] Live-dependency proof: deleting or blanking any registered raw object refuses; a one-unit perturbation of each cited leaf moves its value and the state root | test | WP-30 | BD-105 | A seeded hard-coded literal, a dead ancestor edge and a silent fallback all fail; every M0 scored value passes; detailed logging | Mining's round-7 audit found stand-in data passing gates (MP Appendix K.2). This test makes that impossible here. |
+| BD-106 | [fault] Claim-scoped source dependency proof | test | WP-30 | BD-105 | For each M0 scored artifact, preregister value-bearing, selection, provenance and diagnostic edges with their expected dispositions. Withhold a required leaf in a test branch and check the declared refusal or alternate source receipt. Perturb an active value at a fixture point and scale where an independent expectation predicts a change; separately exercise an excluded cohort row and a rounded-away change. Require the expected value, evidence and state-root response in each case. A hard-coded value, dead required edge and silent fallback each fail; detailed logging | Use isolated copies and keep the pinned source objects intact. |
 | BD-107 | GATE-DLV-00: the M0 acceptance record | epic | WP-30 | BD-010, BD-021, BD-030, BD-031, BD-039, BD-040, BD-059, BD-073, BD-077, BD-081, BD-082, BD-085, BD-086, BD-088, BD-089, BD-090, BD-091, BD-096, BD-098, BD-101, BD-102, BD-103, BD-104, BD-106, BD-019, BD-027, BD-047, BD-066, BD-075, BD-042 | Every M0 row in §55.3 meets its acceptance class (`fpline gate check --milestone M0`; §51.10): the `pass` rows have a PASS `gtr_`, and the rows marked "(reported)" (KA-RB-01R, KA-RB-GAS, GATE-TRF-01, its cohort probe and the ceiling nowcast) have a `gtr_` with measured values, whatever the verdict | Its dependency closure contains no EBB, data.ferc.gov-key, FA, frankensim or owner-waiting bead (the D-12 firewall, checked in §57.6). |
```

## R2-cod1-20 · Keep the integrity worked example on the action-set model

**Sections affected** — §51.9, Appendix K.4; cross-check §22.9–§22.10 and D-03

**Category** — correctness. **Confidence** — high.

§22.10 switched to preserving actions by stable ID after R1 caught classes that hide incompatible duties. Appendix K.4 still instructs the reader to take a scalar maximum. That test passes for an output that keeps Immediate while silently losing an independent restriction or notification. The same example hard-codes the tool-run date even though §22.9 uses the attested assessment-completion event and only defaults to the tool-run date. Use the example to exercise the R1 fix. The change relies on plan definitions and adds no current legal interpretation.

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -18531,4 +18531,5 @@
 eCFR, fetched 2026-11-27]. The model disagrees: under a Gaussian population prior N(25%, 10²) the posterior mean is
-60.4% and P(true > 80%) = 0.0007, while under the mixture prior it is 76.2% and 0.29 (§22.6). The floor holds either
-way: class_final = max(Immediate, model) = Immediate. KILL-HOOP-1 fails the build if any code path returns less.
+60.4% and P(true > 80%) = 0.0007, while under the mixture prior it is 76.2% and 0.29 (§22.6). Preserve each
+procedure-derived floor action by action ID, scope, deadline and discharge evidence. The displayed Immediate class
+can stay the same even when a required action is lost. KILL-HOOP-1 rejects that loss.
 
@@ -18547,3 +18548,4 @@
 refused (FPLINE-REF-411). Hoop hands the restricted pressure to Linepack and Firm as an OAC change. The discovery
-clock `OB-DISCOVERY180` runs from the tool-run date, and D-24 keeps it running past the episode horizon.
+clock `OB-DISCOVERY180` binds to the attested assessment-completion event as defined in §22.9, including the
+procedure's time-origin evidence. D-24 preserves the open obligation past the episode horizon.
 
```

## R2-cod1-21 · Replace duplicated verification rules with canonical references

**Sections affected** — §51.6, §55.5, §55.9, Appendix E.11 and K.3

**Category** — cut/merge. **Confidence** — high.

R1 left full copies of mutation and ranking logic where the delivery tables only need scope and evidence producers. One drift is already observable. K.3 instructs computing changes only for retained pipelines, then asks for the full-cohort median. An implementation following that sequence cannot derive the median. Appendix E.11 also describes the Page 700 identity without the filed line-9 adjustment that FINAL D-11 and §19.5 bind. Retain the concrete demonstration, historical denominators and Appendix E's formula index. Give every rule one owner and drop the prose copies where this review touches them. R1 deferred a wholesale Appendix E cut because AM-10 and AM-11 address its rows. Keep E.12 and E.13 available for that audit.

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -14292,25 +14292,7 @@
 
-D_B7 FINAL D-11 (amendment F43) states the acceptance text. Restated in full [TARGET unless marked]:
-
-1. **Pre-register** fixtures, applicability and the direct control expected to catch each class before running.
-2. **Classes.** At least these 12 (the Kahn classes of H-P0-2's replay). Deterministic, one registered trial each:
-   per-barrel for per-barrel-mile; 2024 revenue for service cost; base year shifted to 2018; end year shifted to
-   2023; latest rather than first 2024 vintage; the 2019 filing's current column for the 2020 filing's prior-year
-   column; the TAPS exclusion dropped; the completeness filter dropped. Stochastic, 200 seeded trials each: 5%
-   cross-entity mismatch; 1,000× 2024 barrel-mile scale on five rows; 10% silent omission; five duplicated rows.
-   The historical proxy mismatch injection is reproduced, and real CID-payload swaps are tested at the direct
-   identity control.
-3. **Pass, part (a).** d_c/n_c = 100% in every one of the 12 classes, where d_c of n_c applicable trials in class c
-   are detected.
-4. **Pass, part (b).** 100% detection, by the responsible direct control, of every seeded identity, period/vintage,
-   scale, duplicate or silent-drop fault on a required Form 6, Form 2, tariff or BLS input.
-5. **Record** denominators, misses and seeds by class, and certify per filer [ASSEMBLY_NOTES]. For exploratory
-   classes, report the catch rate and the macro-average D̄ = (1/|C|)·Σ_c d_c/n_c. D̄ never binds: with the eight
-   identity, vintage, scale, duplicate and drop classes at 100%, a 0.80 threshold would pass whenever the other four
-   averaged (0.8 × 12 − 8)/4 = 40% [FACT, arithmetic in D_B7 FINAL D-11].
-6. **Reassess** the gate whenever the fixture suite or its applicability changes (INV-COUP-06).
-
-The register calls this gate GATE-RB-04. It blocks M0 filing-spine acceptance (v4 F20) and must pass before any
-claim of filing-spine conformance. Under aggregate-only control, three of the eight deterministic classes were
-missed; the observed catch rate of about 68% is a failed diagnostic [FACT, D_B7 FINAL D-11].
+The registered D-11 mutation suite is GATE-RB-04 [TARGET]. The authoritative class roster, trials, direct
+controls, tolerance and historical failed results are in FINAL D-11. Coupon verifies the registered inputs and
+applicability, requires per-class denominators and misses, and links each direct-control receipt in the gate record.
+Rerun when fixtures or applicability change (INV-COUP-06).
+The gate blocks M0 filing-spine acceptance and any filing-spine conformance claim until it passes.
 
@@ -17711,3 +17693,3 @@
 | COS_gas = O&M + A&G + dep + TOTI + Return + ITA − credits | Gas cost of service | §19.5 |
-| COS_oil = O&M + dep + AFUDC dep + amortisation of deferred earnings + Return + ITA; Return = WACC × TOC | Oil Page 700 identity; B3 reported 38/44 within $1 and 43/44 within 0.1%, pending exact replay (KA-RB-05, or KA-RB-05/official if unrecoverable); production GATE-TRF-COS needs ≥95% of complete records within $1 [TARGET]; the unarchived staging probe's 141/176, 135/171 and 145/169 (80.11%, 78.95%, 85.80%) are [HYP] until rerun | §19.5 |
+| Oil Page 700 cost of service | Use §19.5 and FINAL D-11's signed filed-line identity, both row-oracle variants and the distinct GATE-TRF-COS production qualification | §19.5, §52.3 |
 | ceiling_y = ceiling_{y−1} × I_y; I_y = PPI-FG_{y−1}/PPI-FG_{y−2} − 0.0055 | 342.3(d)(2) as set by RM26-6; July 2026 I = 1.014290 | §19.6 |
@@ -18501,8 +18483,6 @@
 
-**The replay [TARGET].** Freeze both workbook hashes and their eligible and retained CID sets and weights. For each
-retained pipeline compute c_i, the five-year change in cost per barrel-mile. Take the full-cohort median, and the
-mean and base-year-barrel-mile-weighted mean within the inclusive, linearly interpolated 10th–90th percentiles.
-Annualise each statistic as (1 + s)^(1/5) − 1, average the three, and subtract the annualised PPI-FG change. Pass
-requires exact cohort and weight agreement and |error| ≤ 1×10⁻⁹ pp against both cells, with the published
-two-place rounding (−1.42 and −0.55).
+**The replay [TARGET].** Freeze the two workbook hashes, eligible and retained CID sets and base-year weights.
+Compute c_i for every eligible CID. Use all eligible changes for the median and the inclusive percentile trim
+specified in FINAL D-11 to select the rows for both trimmed means. Use the annualisation order in E.11.
+KA-RB-01's precision, rounding and cohort checks are defined by FINAL D-11 and indexed in §52.3.
 
```
