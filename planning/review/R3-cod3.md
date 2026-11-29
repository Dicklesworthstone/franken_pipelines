# Round 3 plan review · cod3

Reviewed Part VII and the non-statistics appendices against their owning sections and the binding sources in §0.8. Appendix H and the R2 dispositions and sync report establish what changed in round 2. The R1 and R2 statistics amendments supply precedence context for the separate statistics review. Each diff is against the assembled 19,198-line plan. Changes that touch the same registry row should be folded together.

Checked with no change proposed. The K.1 closing allocations and OBA difference reproduce from its stated schedule and meter read. K.2's WLS adjustments and three Gaussian posterior outcomes reproduce from its stated variances. K.7's minimum-quarter margin and heat-basis sensitivities reproduce from its given inputs. KA-RB-05 retains the preregistered availability choice and separate production threshold required by FINAL D-11. These checks concern the plan and illustrative arithmetic.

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

## R3-cod3-03 · Bind gate proof to its test subject and invalidate dependants

**Sections affected** — §51.10, §52.3 GATE-GATE-01, §55.1

R2 adds the stage, snapshot, newest-record rule and equivalence check but omits the identity used to determine which results supersede which. Two M3 solver runs can have the same stage and inputs yet test distinct declared targets or active configurations. Conversely a failed rerun can have changed output artifacts by definition. Using only gate and stage lets an unrelated PASS overwrite a scoped failure, while treating 'same evidence' as output-digest equality lets the old PASS survive a real failure. At a later cut a downstream GATE-DLV receipt can also cite an earlier receipt whose required stage has since been invalidated. Persist the scope and input membership separately from outputs and check current eligibility of reused evidence while keeping receipts historically auditable.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -14768,4 +14768,7 @@
   digests; the anchor (`anc_`); any owner decision (`odr_`) it relies on; the certificate and artifact digests; the
-  determinism class; the claim kind; the host and the date (P0 §0.2 item 7). Records are append-only; a re-run
-  writes a new `gtr_`, and the newest record for a gate and stage on the same evidence supersedes older ones.
+  determinism class; the claim kind; the host and the date (P0 §0.2 item 7). Records are append-only. Each identifies
+  the registered test subject and scope, including the applicable cohort, configuration and release leg. Resolve
+  supersession by CELL-GATE sequence within the same gate, stage and test subject lineage, including explicit
+  invalidation and successor links when the evidence or rule changes. Output digests identify the result, never
+  the subject. A narrower or sibling scope cannot supersede the required scope.
 - A TARGET is not a result. A number becomes a FACT only through a PASS record (P0 §0.7 rule 2). `xtask check-facts`
@@ -14797,3 +14800,5 @@
   --milestone M`). Eligibility follows four rules:
-  - a current FAIL or invalidated record is never bypassed with an older PASS;
+  - a current FAIL or invalidation on the required scope bars older PASS records for that scope at the new cut;
+    an ineligible newer run on an unrelated subject has no effect. Resolve each scoped requirement before checking
+    commit equivalence;
   - a record from an earlier commit counts only after a replay, or a recorded equivalence check that its scoped
@@ -14801,3 +14806,5 @@
   - independent historical observations and time receipts keep their original dates (D-26);
-  - the previous milestone's GATE-DLV record is an input; the new one is the output of the check, never an input.
+  - the previous milestone's GATE-DLV record is an input; the new one is the output of the check. The previous
+    receipt stays valid as history at its own cut. When the candidate inherits a prerequisite or releases a claim
+    under that receipt, check the cited stages for current eligibility at the new cut and list any blocked stage.
 
@@ -15133,3 +15140,3 @@
 | GATE-DIFF-02 | §39.8, §45 | K · lane-filtered diffs leak nothing (IW-05) | GATE-CORE-05's fuzzed sessions on lane-filtered diffs | 0 leaks of walled records, counts or absences; timing checked at M4 by GATE-WALL-01 | M1 | Diffs unfiltered lanes only |
-| GATE-GATE-01 | §39.8, §52 | K · every id has a gate row (IW-07) | `registries/gates.toml` against every GATE-, KA- and KILL- id in the assembled plan, and against the §57 bead rows | Every id has a row with a command or a declared `manual{evidence_kind}`; 0 orphans; 0 duplicate definitions. Tags and closures agree both ways: every required (milestone, gate, stage) has one producing bead, named in a `producer` field of `gates.toml` (a mention in prose or a title is not a producer), inside the closure of that milestone's GATE-DLV bead, whose acceptance writes that stage's `gtr_`; and every gate in a §55 acceptance table is tagged with that milestone. Rows outside every acceptance closure say so. M0 and M1 are checked at import; an epic milestone is checked when it is decomposed, before its implementation starts. A GATE-DLV row is never its own input. `gate check` gives §51.10's result on seeded cases: a hard stop whose response ran, a valid T1 kill, a T1 unqualified result, a required run with no artifact, a newer FAIL after an older PASS on one commit, and a denied owner item | M0; every epic decomposition and registry change | Milestone not computable; `xtask check-facts` blocks |
+| GATE-GATE-01 | §39.8, §52 | K · every id has a gate row (IW-07) | `registries/gates.toml` against every GATE-, KA- and KILL- id in the assembled plan, and against the §57 bead rows | Every id has a row with a command or a declared `manual{evidence_kind}`; 0 orphans; 0 duplicate definitions. Tags and closures agree both ways: every required (milestone, gate, stage) has one producing bead, named in a `producer` field of `gates.toml` (a mention in prose or a title is not a producer), inside the closure of that milestone's GATE-DLV bead, whose acceptance writes that stage's `gtr_`; and every gate in a §55 acceptance table is tagged with that milestone. Rows outside every acceptance closure say so. M0 and M1 are checked at import; an epic milestone is checked when it is decomposed, before its implementation starts. A GATE-DLV row is never its own input. `gate check` gives §51.10's result on seeded cases: a hard stop whose response ran, a valid T1 kill, a T1 unqualified result, a required run with no artifact, a newer same-subject FAIL with a different output digest, a sibling-scope PASS that cannot rescue it, a cited earlier receipt with a now-invalid stage, and a denied owner item | M0; every epic decomposition and registry change | Milestone not computable; `xtask check-facts` blocks |
 | GATE-MULTINODE-01 | §39 | D · second-writer trigger | A deliverable that needs a second writer node | Trigger only | M5 earliest | Single-writer Trench (D-29) |
```

**Confidence** — high. **Category** — robustness.

## R3-cod3-04 · Check the acceptance graph through gate prerequisites

**Sections affected** — §51.10, §52.3 GATE-GATE-01

R2’s producer check compares tags against the bead graph. A producer can be reachable while its gate calls a later prerequisite, or while a nested record needs the very GATE-DLV receipt the run is supposed to write. Both checks can return green on the written bead dependencies. Build the validation from the executable stage dependencies as well, exercising the declared alternatives independently. This catches the M0 units problem in the next item and prevents a repeat.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -15133,3 +15133,3 @@
 | GATE-DIFF-02 | §39.8, §45 | K · lane-filtered diffs leak nothing (IW-05) | GATE-CORE-05's fuzzed sessions on lane-filtered diffs | 0 leaks of walled records, counts or absences; timing checked at M4 by GATE-WALL-01 | M1 | Diffs unfiltered lanes only |
-| GATE-GATE-01 | §39.8, §52 | K · every id has a gate row (IW-07) | `registries/gates.toml` against every GATE-, KA- and KILL- id in the assembled plan, and against the §57 bead rows | Every id has a row with a command or a declared `manual{evidence_kind}`; 0 orphans; 0 duplicate definitions. Tags and closures agree both ways: every required (milestone, gate, stage) has one producing bead, named in a `producer` field of `gates.toml` (a mention in prose or a title is not a producer), inside the closure of that milestone's GATE-DLV bead, whose acceptance writes that stage's `gtr_`; and every gate in a §55 acceptance table is tagged with that milestone. Rows outside every acceptance closure say so. M0 and M1 are checked at import; an epic milestone is checked when it is decomposed, before its implementation starts. A GATE-DLV row is never its own input. `gate check` gives §51.10's result on seeded cases: a hard stop whose response ran, a valid T1 kill, a T1 unqualified result, a required run with no artifact, a newer FAIL after an older PASS on one commit, and a denied owner item | M0; every epic decomposition and registry change | Milestone not computable; `xtask check-facts` blocks |
+| GATE-GATE-01 | §39.8, §52 | K · every id has a gate row (IW-07) | `registries/gates.toml` against every GATE-, KA- and KILL- id in the assembled plan, and against the §57 bead rows | Every id has a row with a command or a declared `manual{evidence_kind}`; 0 orphans; 0 duplicate definitions. Tags and closures agree both ways: every required (milestone, gate, stage) has one producing bead, named in a `producer` field of `gates.toml` (a mention in prose or a title is not a producer), inside the closure of that milestone's GATE-DLV bead, whose acceptance writes that stage's `gtr_`; and every gate in a §55 acceptance table is tagged with that milestone. Expand every required stage's registry dependencies transitively for each permitted branch. Each required input must have an eligible producer in the same or an earlier closure, or be a declared versioned external observation with capture evidence. Reject cycles through gate dependencies or milestone outputs, and an impossible evidence branch even when its bead is reachable. Check that the default fallback has a producer independent of the optional branch. Rows outside every acceptance closure say so. M0 and M1 are checked at import; an epic milestone is checked when it is decomposed, before its implementation starts. A fixture with reachable beads but a later-only gate prerequisite or an indirect dependency on the receipt being written fails the check. `gate check` gives §51.10's result on seeded cases: a hard stop whose response ran, a valid T1 kill, a T1 unqualified result, a required run with no artifact, a newer FAIL after an older PASS on one commit, and a denied owner item | M0; every epic decomposition and registry change | Milestone not computable; `xtask check-facts` blocks |
 | GATE-MULTINODE-01 | §39 | D · second-writer trigger | A deliverable that needs a second writer node | Trigger only | M5 earliest | Single-writer Trench (D-29) |
```

**Confidence** — high. **Category** — architecture.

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

## R3-cod3-10 · Tombstone the EBB discovery question and keep the owner posture canonical

**Sections affected** — §46.14, §54.2, §54.4 OPEN-DATA-1 and counts

The Part VI owner text closes the historical availability question and explicitly retains the approval gate. §54.4 resurrects it with a blank default and the unqualified instruction to backfill wherever history is served. An agent following the OPEN register gets a fetch path that violates FINAL D-12 and D-13. Preserve the historical discovery in a tombstone and use the owner posture to resolve any collection request. The counts should use the same generated source as the register.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -15573,3 +15573,2 @@
 | OPEN-SUB-12 | Transport and authentication of the M6 read-only API | Owner, §44 | An ADR | No API, and no write path in any option | M5 | Open |
-| OPEN-DATA-1 | Against D-13's premise: free EBB history exists | Lead; owner for (b) | ASSEMBLY_NOTES | — | M0 | Resolved in part (lead): backfill where the EBB serves history (C008/C093); purchase → OPEN-010 |
 | OPEN-DATA-6 | Licence rulings for L2–L3 inputs (AER, OSM, HIFLD, GEM, LSEG) | Owner | A ruling per source | Internal only (INV-DATA-10) | M2 | Open |
@@ -15607,3 +15606,4 @@
   OPEN-CAP-1 (C-27); OPEN-RB-2 (C-02); OPEN-RB-4 (KA-RB-02); OPEN-SAFE-1 (C-15); OPEN-FA-1 (C-26);
-- by D_B7 FINAL: OPEN-FLU-1 (D-18; C-10); OPEN-HYD-1 (D-19; C-08); OPEN-GYM-4 (D-15, D-19; C-20); OPEN-DATA-2
+- by D_B7 FINAL: OPEN-DATA-1 (§46.14 and D-13; OPEN-EBB-HARVEST governs acquisitions and probes);
+  OPEN-FLU-1 (D-18; C-10); OPEN-HYD-1 (D-19; C-08); OPEN-GYM-4 (D-15, D-19; C-20); OPEN-DATA-2
   and OPEN-DATA-3 (D-14; GATE-SYS-01);
@@ -15612,9 +15612,6 @@
 
-**Counts** [FACT, recounted over the §54.2–§54.4 tables and the closed list]:
-
-- 111 table rows cover 114 distinct primary OPEN IDs: 15 in §54.2, 21 additional in §54.3 and 78 in §54.4.
-  The grouped §54.3 row covers five IDs, and §54.3's OPEN-017 points back to its single canonical owner-queue row.
-  Of the 78 §54.4 rows, 72 are open and 6 are resolved in part. OPEN-021 is resolved in its §54.3 row.
-- The closed list tombstones 32 additional IDs. There are 44 additional IDs used only as aliases, including the
-  named FINAL aliases. Across the tables, closed list and aliases there are 190 distinct OPEN IDs.
+**Counts [DESIGN].**
+
+Render the open, alias and tombstone counts from the same `open.toml` rows and filters as the tables (§0.7).
+An alias or pointer contributes to its canonical row's count only once.
 
```

**Confidence** — high. **Category** — correctness.

## R3-cod3-11 · Evaluate each licence-sensitive operation before internal use as well as export

**Sections affected** — §47.5, §53.1 RISK-07, §54.4 OPEN-DATA-6 and OPEN-NET-1

R2 made licence tags triage metadata and required an operation-specific grant across transitive inputs. The OPEN default 'internal only' and the risk mitigation 'a licence tag on every card; a publication lint' still look like permission to acquire or fit any internal source. A sealed gym run can already consume or disclose an input before any artifact is exported. Reuse §47.5 and fail closed for the unavailable operation. Keep the underlying use decisions per source.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -15299,3 +15299,3 @@
 | RISK-06 | **Standards licensing.** The B31G, B31.8S, API 1163, API MPMS, AGA and GPA texts are copyrighted, which blocks the known-answer tests (B6 P10; OPEN-SAFE-2, OPEN-FLU-3, OPEN-MEAS-2) | H | M | GATE-GIRTH-KAT-01 still waiting on text at M2 | Published-paper formulas; `StandardConformance` withheld; the owner acquires the texts | Owner, §22 | GATE-GIRTH-KAT-01, KA-FLU-05, KA-MEAS-04 |
-| RISK-07 | **Data licences.** ODbL (OSM), LSEG-sourced EIA hub prices, AER shapefiles and GasLib (CC BY 3.0) may end up in sealed or published artifacts (OPEN-NET-1, OPEN-MKT-1, OPEN-DATA-6, OPEN-017) | M | M | A SourceCard without a licence tag; a public artifact that embeds an L2–L3 input | A licence tag on every card; a publication lint per lane | Owner, §46 | GATE-DATA-01 |
+| RISK-07 | **Data licences.** ODbL (OSM), LSEG-sourced EIA hub prices, AER shapefiles and GasLib (CC BY 3.0) may end up in sealed or published artifacts (OPEN-NET-1, OPEN-MKT-1, OPEN-DATA-6, OPEN-017) | M | M | An acquisition, fit, disclosure or export operation has no compatible grant for an input in its transitive provenance | Enforce INV-DATA-10 at each operation under §47.5. Record the affected input, operation and missing or conflicting term and withhold that operation | Owner, §46 | GATE-DATA-01 |
 | RISK-08 | **The EBB door closes.** NAESB R26007, per-site terms of use, rate limits or a CAPTCHA could stop the harvester (F-B5-06; B2 P7) | M | M | 403s or a CAPTCHA; harvester gaps > 7 days; a NAESB ballot | M0–M2 do not depend on the archive; default no collection (OPEN-EBB-HARVEST), a collector only after owner approval, inside the politeness governor; CER-observed systems; archive purchase is OPEN-DATA-10 | Owner, §47 | GATE-DATA-03, GATE-DATA-04 |
@@ -15521,3 +15521,3 @@
 | OPEN-CORE-16 | What does a court vacatur do to rates already collected? | Counsel | Written advice | The exposure Claim stays open | M2 | Open |
-| OPEN-NET-1 | Licences for EIA 2020 shapefiles, HIFLD mirrors and OSM (ODbL) in sealed Shadow and public artifacts | Owner, §47 | A licence ruling per source | Internal use only | M2 | Open (with OPEN-DATA-6) |
+| OPEN-NET-1 | Licences for EIA 2020 shapefiles, HIFLD mirrors and OSM (ODbL) in sealed Shadow and public artifacts | Owner, §47 | A licence ruling per source | Use only where §47.5's operation-specific grant is recorded; otherwise leave the geometry unavailable | M2 | Open (with OPEN-DATA-6) |
 | OPEN-NET-2 | Canadian class-location mapping (CSA Z662); does Canada need its own calculator? | §11 | The CSA text, read | No Canadian class claims | M4 | Open |
@@ -15574,3 +15574,3 @@
 | OPEN-DATA-1 | Against D-13's premise: free EBB history exists | Lead; owner for (b) | ASSEMBLY_NOTES | — | M0 | Resolved in part (lead): backfill where the EBB serves history (C008/C093); purchase → OPEN-010 |
-| OPEN-DATA-6 | Licence rulings for L2–L3 inputs (AER, OSM, HIFLD, GEM, LSEG) | Owner | A ruling per source | Internal only (INV-DATA-10) | M2 | Open |
+| OPEN-DATA-6 | Licence rulings for L2–L3 inputs (AER, OSM, HIFLD, GEM, LSEG) | Owner | A ruling per source | Only operations with a recorded compatible grant for every transitive input under §47.5. A pending or unclear grant withholds the affected operation (INV-DATA-10) | M2 | Open |
 | OPEN-DATA-7 | The SEC EDGAR User-Agent contact | Owner | Owner names the contact | `sec.edgar` does not run | M4 | Open |
```

**Confidence** — high. **Category** — robustness.

## R3-cod3-12 · Run the amended CER heat derivation on the same station cohort in both copies

**Sections affected** — §46, §52.3 KA-DATA-02

Part VI now includes Emerson I and dates the Monchy 2020 exceptions. The canonical gate still tests only Kingsgate and Monchy with an unqualified every-row tolerance. It can miss a systematic Emerson I conversion error while forcing a false failure for a declared comparison exception. Reuse the owning test’s per-point conversions and freeze the exception set before running. This is an arithmetic reproduction of reported values; it cannot settle Viking’s independent heat-basis question.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -15169,3 +15169,3 @@
 | KA-DATA-01 | §46 | K · regulation card | 284.13(c), (d)(1), (f) and 284.12(b)(3)(v) from eCFR XML of a pinned date | Byte for byte | M0 | Card refused |
-| KA-DATA-02 | §46 | K · CER Foothills GJ column | Volume × 37.80 for every Kingsgate and Monchy row | ±0.01 GJ/d | M0 | Heat content stays a Claim |
+| KA-DATA-02 | §46 | K · CER reported GJ columns | §46's pinned CER rows: volume × 37.500 for Emerson I and × 37.80 for Kingsgate and Monchy; freeze and list the dated Monchy 2020 exception rows by source vintage | ±0.01 GJ/d on every other row, with all exception rows retained and reported; this does not supply the independent heat-basis evidence required by D-14 | M0 | Heat content stays a Claim |
 | GATE-DATA-02 | §47 | K · provenance | Every fact in a release vs its raw bytes | 100% traced; re-parse bit-identical | M0 | Release blocked |
```

**Confidence** — high. **Category** — correctness.

## R3-cod3-13 · Require per-window boundary evidence and explicit refusal before any slot change

**Sections affected** — §50.2–§50.4, §52.3 GATE-DATA-08, §52.5 C-19

The Part VI gate checks all three annual and twelve quarterly windows, with deliberate missing and duplicate days. §52.3’s M0 row names only extrema, two annual values and the NBPL total. A wrong even-month join in a nonminimum quarter can leave those summaries untouched and the canonical checker green. Keep the summary figures for readers, but make window-level provenance, state and fail-closed mutations part of the required record. If a window is invalid, the discrepancy fallback still records it; it cannot advance a slot.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -15183,3 +15183,3 @@
 | KA-DATA-08 | §49 | R · tail dependence | AER WT/OD vs %SMYS | Report; switch copula family if the Gaussian under-predicts the upper tail by > 2× | M3 | t copula |
-| GATE-DATA-08 | §50 | R · BoundaryCoverage reproduction | Raw CER and FERC bytes for the §50.3 systems | Within 0.1 pp of the D_B7 FINAL D-14 values: Alliance minimum 87.57% (2024 Q3), Viking minimum 80.66% (2025 Q1), GTN 78.38% and 79.26% (2024, 2025 receipts) [FACT]; NBPL 0/12 quarters | M0 | ✖ On a larger difference, both values and the classified cause (source vintage, heat basis, calendar window, entity match) are recorded; the lead records the discrepancy against FINAL D-14's values under §54.5's rule for a B7-superseded entry and applies D-14's rule to the reproduced values, and the slot follows that result (qualified, provisional, or the GATE-SYS-01 fallback). The slot is never frozen indefinitely |
+| GATE-DATA-08 | §50 | R · BoundaryCoverage reproduction | Raw CER and FERC bytes for the §50.3 systems, the full registered annual and quarterly panel and a seeded missing day and duplicate day in each applicable window | Publish each window’s receipts scope, numerator, denominator, state and source locators; reject all seeded incomplete or duplicate-day windows. Comparisons within 0.1 pp of the D_B7 FINAL D-14 values: Alliance minimum 87.57% (2024 Q3), Viking minimum 80.66% (2025 Q1), GTN 78.38% and 79.26% (2024, 2025 receipts) [FACT]; NBPL 0/12 quarters | M0 | ✖ On a larger difference, both values and the classified cause (source vintage, heat basis, calendar window, entity match) are recorded; the lead records the discrepancy against FINAL D-14's values under §54.5's rule for a B7-superseded entry and applies D-14's rule to the reproduced values, and the slot follows that result (qualified, provisional, refused, or the GATE-SYS-01 fallback). An invalid window remains refused; its discrepancy record grants no slot qualification. The slot is never frozen indefinitely |
 | GATE-DATA-09 | §50 | K · hindcast freeze | Every hindcast series | Hashed, publication-timed, no vintage after the freeze | M3 | Hindcast void |
```

**Confidence** — high. **Category** — correctness.

## R3-cod3-14 · Distinguish calculation evidence on old regulatory editions from current applicability

**Sections affected** — §22.10, §52.3 GATE-REG-01, §53.1 RISK-02, §53.2 pre-mortem

R2 made the pin inventory cover the full citation set and added staged-effective replay to GATE-REG-02. The quote gate still says all superseded editions are refused. Taken literally it rejects a correctly pinned historic citation and disables the past-vintage replay the watch is required to exercise. Keep the quote check on its exact pinned edition. Invoke REF-206 only when an obsolete rule is offered for a decision at a cutoff to which that edition does not apply. The pre-mortem also points to the quote verifier for the seven-day watch. Send that risk to GATE-REG-02.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -15187,3 +15187,3 @@
 | GATE-SYS-01 | §50 | R · first-system qualification (D-14) | Oracle class 10; the frozen p.508 panel; §51.7 | Rule 1: a free daily border series, matched on entity, system, energy basis, calendar and vintage, covers ≥ 0.80 of p.520 receipts in each of the latest 3 annual filings and 12/12 quarter windows (Q1–Q3 from Form 3-Q direct periods or YTD differences; Q4 from the Form 2 fourth-quarter context or annual less Q3 YTD), with missing or duplicate days rejected and a minimum-quarter margin above the independently bounded heat-basis effect, else provisional. Rule 2: all five nulls fail for fuel claims (§51.7); the persistence MAPE test for forecasts; GATE-HYD-CAL for hydraulics. Rule 3: liquids by monthly CER Haskett (KA-RB-03) and the SFPP and Epping cohort (KA-RB-02). Slots: SYS-GAS-1 Alliance; SYS-GAS-2 Viking, provisional (OPEN-VIKING-HEAT, OPEN-SYS-GAS-2-FALLBACK); SYS-HYD-1 manufactured (GasLib cases only under OPEN-017 terms); SYS-LIQ-1 Keystone; SYS-LIQ-2 the SFPP cohort. GTN and NBPL demoted (D-14) | M0 coverage stage; M3 fuel and hydraulics stages, class `record` (D-12 M3 reports each lane as pass, fail, provisional or refused); every release rechecks the claims it makes | SYS-GAS-2 fallback (F73, F78): on a Viking heat-margin failure (OPEN-VIKING-HEAT) or 12 consecutive months without forward free EBB harvest, the first candidate in the order of a roster frozen and logged before any fallback result is opened (ranked order, tie-break, data and test windows) that passes the full boundary, forecast-headroom and station-fuel contracts advances; no candidate is reordered or relabelled. The contracts: each of the five nulls fails in ≥ 2 of 3 holdout years (the years may differ by null), the candidate passes in ≥ 2, and it beats the best null by the preregistered paired margin on a valid full panel. No frozen roster or passing candidate: the slot is recorded unfilled, and the gap does not block the manufactured M3 path; SYS-HYD-1 carries hydraulic validation |
-| GATE-REG-01 | §21–§24, App. J | K · the quote and edition verifier (IW-08) | `registries/reg_citations.toml` and every citation in this plan; `xtask check-quotes` against the pinned eCFR versioner XML | Every quoted span verbatim at its edition; every citation row has a CFR edition date; a citation to a part with no pinned edition fails (`reg.ecfr` pins every part `reg_citations.toml` names, P6 §47.9); a superseded edition is refused with 206 | M0 (binding); every commit | Citation rows unverified; the floor uses the in-force edition |
+| GATE-REG-01 | §21–§24, App. J | K · the quote and edition verifier (IW-08) | `registries/reg_citations.toml` and every citation in this plan; `xtask check-quotes` against the pinned eCFR versioner XML | Every quoted span verbatim at its edition; every citation row has a CFR edition date; a citation to a part with no pinned edition fails (`reg.ecfr` pins every part `reg_citations.toml` names, P6 §47.9); historical quotes replay against their pinned editions. A decision refuses 206 if it uses an obsolete edition for its effective and compliance dates; a pinned historical citation alone remains auditable | M0 (binding); every commit | Citation rows unverified; the floor uses the in-force edition |
 | GATE-REG-02 | §21–§24, App. J | K · the OB-REGWATCH pending-rule poller (IW-08) | The Federal Register API for every CFR part in `registries/reg_citations.toml`, the same derived set `reg.ecfr` pins (P6 §47.9), 40 CFR 60 and 98 included; a staged-effective amendment injected into a fixture edition of 192.933 and 192.714 | Every NPRM or final rule touching a cited section opens a review within 7 days; a final rule re-versions rows; every dependent `RegimeRow`, refusal hint and KA tolerance turns `stale` (flagged for review) within one watch cycle; publication, effective and compliance dates are exercised with exact historical replay; stored classes are never edited, and re-evaluations append receipts | M1 (binding); continuous | Outputs `regime_pending`; watch advisory; manual review |
@@ -15413,3 +15413,3 @@
     classifications kept the old 192.933 thresholds, and one quick-estimate verb never checked `class_floor`.
-    *Catch:* GATE-REG-01's 7-day review, CFR-edition versioning, `regime_pending`, and KILL-HOOP-1 in CI.
+    *Catch:* GATE-REG-02's 7-day review and `regime_pending`, GATE-REG-01's edition and quote checks, and KILL-HOOP-1 in CI.
 11. **The wall that wasn't** (RISK-03, RISK-04). An agent prepared shipper-facing analysis inside a session that
```

**Confidence** — high. **Category** — correctness.

## R3-cod3-15 · Fix the protected-firm oracle’s residual quantity

**Sections affected** — §17.3.2, §17.6 KA-SCHED-06, §52.3, §57.4 BD-160

The round-2 counterexample uses total capability 100, a protected 70 and a new confirmed 31. Both copies say a further 30 is admitted and 31 rejected, so an oracle cannot distinguish the intended partial admit from rejecting all 31. With §17.3.2’s divisible fixture and no other constraints, the new nomination takes the 30 residual and one is withheld. Pin both schedule quantities and the unserved amount for each class case, on the same candidate. The separately cited derate path still handles genuine infeasibility.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -5356,3 +5356,3 @@
 | KA-SCHED-05 | A hand-worked cash-out case for one real tariff's tiers | to the cent |
-| KA-SCHED-06 | Scheduling feasibility (§17.3.2): one 100 Dth/d right with two 80 Dth/d packages on one segment under loose capacity; disjoint segments, an intraday recall and an unchanged prior schedule; capability 100 with 70 protected, the new nomination once of a lower class and once of the same firm class under a pro-rata rule; floors made infeasible by a derate; a three-path, two-cut network with one path on both cuts, its allocation checked by an independent implementation | ≤ 100 Dth/d clears on the shared right; in both class cases the protected 70 is kept, a further 30 is admitted and 31 rejected; the infeasible floors open a curtailment record and are never pro-rated by the programme; the cited rule's allocation is reproduced exactly [TARGET] |
+| KA-SCHED-06 | Scheduling feasibility (§17.3.2): one 100 Dth/d right with two 80 Dth/d packages on one segment under loose capacity; disjoint segments, an intraday recall and an unchanged prior schedule; capability 100 with 70 protected, the new nomination once of a lower class and once of the same firm class under a pro-rata rule; floors made infeasible by a derate; a three-path, two-cut network with one path on both cuts, its allocation checked by an independent implementation | ≤ 100 Dth/d clears on the shared right; in both class cases the incumbent keeps 70 of its protected 70. Of the new confirmed 31, 30 is scheduled and 1 is unserved (total scheduled 100); the infeasible floors open a curtailment record and are never pro-rated by the programme; the cited rule's allocation is reproduced exactly [TARGET] |
 | GATE-SCHED-01 | Identity swap (§17.3.7) | 0 unexplained over 10³ permutations; false alarms ≤ 5% [TARGET] |
@@ -14995,3 +14995,3 @@
 | KA-SCHED-05 | §17 | K · cash-out | One real tariff's tiers, hand-worked | To the cent | M2 | Penalties not computed |
-| KA-SCHED-06 | §17 | K · scheduling feasibility (§17.3.2) | One 100 Dth/d right with two 80 Dth/d packages on one segment under loose capacity; disjoint segments, an intraday recall and an unchanged prior schedule; capability 100 with 70 protected, the new nomination once of a lower class and once of the same firm class under a pro-rata rule; floors made infeasible by a derate; a three-path, two-cut network with one path on both cuts, its allocation checked by an independent implementation | ≤ 100 Dth/d clears on the shared right; in both class cases the protected 70 is kept, a further 30 is admitted and 31 rejected; the infeasible floors open a curtailment record and are never pro-rated by the programme; the cited rule's allocation is reproduced exactly | M1 | Commit blocked |
+| KA-SCHED-06 | §17 | K · scheduling feasibility (§17.3.2) | One 100 Dth/d right with two 80 Dth/d packages on one segment under loose capacity; disjoint segments, an intraday recall and an unchanged prior schedule; capability 100 with 70 protected, the new nomination once of a lower class and once of the same firm class under a pro-rata rule; floors made infeasible by a derate; a three-path, two-cut network with one path on both cuts, its allocation checked by an independent implementation | ≤ 100 Dth/d clears on the shared right; in both class cases the incumbent keeps 70 of its protected 70. Of the new confirmed 31, 30 is scheduled and 1 is unserved (total scheduled 100); the infeasible floors open a curtailment record and are never pro-rated by the programme; the cited rule's allocation is reproduced exactly | M1 | Commit blocked |
 | GATE-SCHED-01 | §17 | K · nondiscrimination (D-36) | Identity swap over 10³ permutations | 0 unexplained; false alarms ≤ 5% | M2 | Scheduler not released |
```

**Confidence** — high. **Category** — correctness.

## R3-cod3-16 · Use the schedule history in the gas-day formula and keep capability distinct from the posting

**Sections affected** — §9.3, §17.3.2–§17.3.3, Appendix E.10 and K.1

Appendix E’s single-schedule EPSQ restatement would silently re-prorate the revised daily amount after ID1. In K.1 that gives IT1 about 15,625 Dth at ID2, even though the Evening schedule already accrued about 17,361 by ID1. Applying §17.3.3’s recurrence gives about 22,478 Dth instead, which can change the permissible next reduction [FACT about the arithmetic, derived from K.1’s illustrative rows]. The same example calls total path capability 'OAC' and leaves the two surviving IT shippers off the ID3 output. Preserve the settlement illustration and pass it through the owning rules.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -18088,3 +18088,3 @@
 | q_c = min(q_nom, q_up, q_down) | Confirmation | §17.3.1 |
-| EPSQ = q_sched × h_e/24; q_max = q_flowed + (MDQ/24)(24 − h_e) | h_e elapsed hours at the cycle's flow time | §17.3.3 |
+| EPSQ and maximum day total | Use §17.3.3's effective-schedule recursion and the pinned tariff's proration and rounding. A constant rate over an unchanged schedule is a special case; actual metered flow enters settlement. | §17.3.3 |
 | I = Σ[alc_r(1 − f) − alc_d] | Shipper imbalance Dth | §17.3.5 |
@@ -18958,3 +18958,3 @@
 
-One path with OAC of 1,000,000 Dth/d. Firm shippers F1 (MDQ 600,000) and F2 (MDQ 300,000) hold primary firm; IT1,
+Illustrative one-path total capability is 1,000,000 Dth/d before the derate. The posting reports available capacity after clearing. The fixture uses a 24-hour gas day and a pro-rata IT derate rule. Firm shippers F1 (MDQ 600,000) and F2 (MDQ 300,000) hold primary firm; IT1,
 IT2 and IT3 are interruptible. Cycle times and bumping rights are those of §17.3.1 [FACT; NAESB WGQ v4.0 by
@@ -18966,5 +18966,5 @@
 | Evening (9:00 a.m., 0) | F2 rises to its MDQ of 300,000; IT2 nominates 40,000 | 900,000 | 100,000 | Pro rata 100,000/240,000: IT1 83,333, IT2 16,667 | Bumping allowed; nothing has flowed, so no EPSQ |
-| ID1 (2:00 p.m., 5) | A compressor outage cuts OAC to 950,000 | 900,000 | 50,000 | Pro rata: IT1 41,667, IT2 8,333 | EPSQ = q × 5/24: IT1 17,361, IT2 3,472; both kept |
-| ID2 (6:00 p.m., 9) | F1 renominates down to 560,000 | 860,000 | 90,000 | IT1 41,667, IT2 8,333 (40,000 free) | F1's elapsed quantity 600,000 × 9/24 = 225,000 ≤ 560,000, so the reduction is feasible |
-| ID3 (10:00 p.m., 13) | IT3 nominates 30,000 Dth/d; no bumping in ID3 | 860,000 | 90,000 | IT3 30,000 × 11/24 = 13,750 from the free 40,000 | q_max = (30,000/24)(24 − 13) |
+| ID1 (2:00 p.m., 5) | A compressor outage reduces total capability to 950,000 | 900,000 | 50,000 | Pro rata: IT1 41,667, IT2 8,333 | Both IT schedules retain their accrued Evening floors (about 17,361 and 3,472 Dth) through the derate |
+| ID2 (6:00 p.m., 9) | F1 renominates down to 560,000 | 860,000 | 90,000 | IT1 41,667, IT2 8,333 (40,000 free) | F1's unchanged earlier schedule accrued 225,000 Dth. The IT floors carry through the ID1 change: E_ID2 = E_ID1 + (S_ID1 − E_ID1) × 4/19, about 22,478 and 4,496 Dth |
+| ID3 (10:00 p.m., 13) | IT3 nominates 30,000 Dth/d; no bumping in ID3 | 860,000 | 90,000 | IT1 41,667 and IT2 8,333 survive; IT3 schedules 13,750 Dth from residual capability | For this fixture IT3's MDQ is 30,000 Dth/d and its accrued quantity is zero. The 11 remaining hours admit 13,750 Dth under §17.3.3 |
 
```

**Confidence** — high. **Category** — correctness.

## R3-cod3-17 · Keep the retained-minus-used diagnostic distinct from the true-up balance

**Sections affected** — §14.10, §19.4, Appendix E.7

E.7 calls a single-period flow difference 'tracker true-up'. An implementer following that shortcut drops the opening credit, separate settlements and PPA corrections added to the Part in R2. On §19.4’s fixture, 90 Dth recovered against 100 Dth of cost is a −10 Dth period contribution, and the +10 Dth opening credit makes the closing balance zero. Keep the physical ledger diagnostic in E.7 and point to the canonical signed roll-forward and KA-TRF-02.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -18047,3 +18047,3 @@
 | Refuse (FPLINE-REF-250) if \|corr\| > 0.8 or posterior var > ½ prior var | Identifiability rule | §14.9 |
-| retained_z = Σ rate_z × receipts_z; tracker true-up = retained − (fuel + L&U) | Retention ledger | §14.10 |
+| retained_z = Σ rate_z × receipts_z; retained_z − (fuel_z + L&U_z) | Period fuel-retention diagnostic (§14.10), on a common quantity basis. Compute `TrackerTrueUp` from §19.4's signed opening balance, eligible recovery and cost, and separately settled credits (KA-TRF-02). | §14.10, §19.4 |
 
```

**Confidence** — high. **Category** — cut/merge.

## R3-cod3-18 · Give the compressor fuel formula a duration, a power unit and an energy basis

**Sections affected** — §13.7, Appendix E.3

R2 fixed the worked example and T-6 to compare HHV with HHV. The equation immediately above the example still multiplies shaft power, defined in watts in the prior row, by Btu/(hp·h), and calls this product Fuel. Used literally it is neither period energy nor on the filing basis. Integrate power after unit conversion and convert the interval's fuel to HHV using the matched gas composition. This retains the stated R2 example instead of adding a second formula with a conflicting basis.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -17987,3 +17987,3 @@
 | Q_surge(N) ≤ Q_a ≤ Q_choke(N) | Map limits; violation refused | §13.7 |
-| Fuel = P_shaft × HR | HR heat rate Btu/(hp·h) | §13.7 |
+| Fuel_LHV = ∫ HR_LHV(load, T_amb) · P_shaft[hp] dt[h]; Fuel_HHV is the same integral with the matched HHV/LHV ratio applied to each contribution | HR in Btu/(hp·h); power from the preceding row is first converted from W into hp. Convert the resulting energy into the cited ledger or filing units and record the basis conversion. | §12.5, §13.7 |
 | Example: Z 0.88, 288.15 K, M 17.4 g/mol, n/(n − 1) = 4.0, r 1.34, η 0.82 → H_p 36.8 kJ/kg; at 386.8 kg/s (1.6 Bcf/d) P = 17.4 MW (23,300 hp), fuel 4,750 Dth/d (LHV) or about 5,260 Dth/d (0.32%, HHV at HHV/LHV 1.108 [HYP]); η_mech = 1 | §13.7 worked case | §13.7 |
```

**Confidence** — high. **Category** — correctness.

## R3-cod3-19 · Give KA-FILE-01 a stable M1 closure class and keep renderer release on its own proof

**Sections affected** — §51.10, §52.3 KA-FILE-01, §28.10, §55.4

Round 2 made the M1 renderer a `record` to preserve D-12’s screen-only path. The register limits that class to while the row oracle has not passed. Thus a failed renderer can permit M1 on Monday with a pending oracle, but block the same base milestone on Tuesday when the oracle passes, even though §28.10 and §55.4 use a record and an assured renderer still needs its own test. Freeze the base class and require a typed reason if the test cannot run. Only assured renderer output needs the renderer PASS alongside the two CosShadow proofs.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -9842,3 +9842,3 @@
 |---|---|---|---|
-| KA-FILE-01 | Re-render Page 700 from FilingFacts for the applicable row oracle's frozen complete records: KA-RB-05's 44 if B3's export is recovered, else KA-RB-05/official's cohort (filing IDs pinned). The renderer test, a record separate from the row oracle it consumes (P7 C-31); P3b §19.8 points here | every filed line reproduced exactly; signed residuals and ≤$1 / ≤0.1% tolerance-set membership equal the oracle's, each exception listed; drafts stay `screen-only` until GATE-TRF-COS (≥95% within $1) also passes | M1, class `record`; receipt the result or oracle-blocked status |
+| KA-FILE-01 | Re-render Page 700 from FilingFacts for the applicable row oracle's frozen complete records: KA-RB-05's 44 if B3's export is recovered, else KA-RB-05/official's cohort (filing IDs pinned). The renderer test, a record separate from the row oracle it consumes (P7 C-31); P3b §19.8 points here | every filed line reproduced exactly; signed residuals and ≤$1 / ≤0.1% tolerance-set membership equal the oracle's, each exception listed; assured renderer output requires this renderer PASS, the applicable row oracle PASS and GATE-TRF-COS (≥95% within $1); exercise the `screen-only` guard while any is unpassed | M1, class `record`; receipt the result or oracle-blocked status |
 | GATE-FILE-01 | Independent fact census and the applicable published FERC validation rules, run offline, for the frozen 20 Form 2 and 20 Form 6 filings, including typed-axis, decimals, nil, duplicate and footnote fixtures; the round trip is replayed as a diagnostic | exact fact census; validator discrepancies reported; a mutation shared by ingest and render is detected | M1 |
@@ -15091,3 +15091,3 @@
 | GATE-FILE-05 | §28 | K · Stamp's flag-content wording | Stamp's flag-content rows in the GATE-WORD-01 corpus | 0 false negatives; ≤ 2% false positives | M0 (BD-091) | Stamp renders blocked |
-| KA-FILE-01 | §28 (definition owned by P3d §28.10) | K · Stamp's Page 700 renderer test, a record separate from the row oracle it consumes | FilingFacts for the applicable row oracle's frozen complete records (filing IDs pinned): KA-RB-05's 44 if B3's export is recovered, else KA-RB-05/official's cohort | Every filed line reproduced exactly; signed residuals and ≤ $1 / ≤ 0.1% tolerance-set membership equal the oracle's, each exception listed; drafts stay `screen-only` until GATE-TRF-01 (≥ 95% within $1) also passes (C-31) | M1, after the applicable row oracle is frozen; class `record` while that oracle has not passed: the renderer result, or an oracle-blocked record, plus a passing `screen-only` guard | Renderer not released; no assured renderer output until the row oracle and GATE-TRF-01 pass |
+| KA-FILE-01 | §28 (definition owned by P3d §28.10) | K · Stamp's Page 700 renderer test, a record separate from the row oracle it consumes | FilingFacts for the applicable row oracle's frozen complete records (filing IDs pinned): KA-RB-05's 44 if B3's export is recovered, else KA-RB-05/official's cohort | Every filed line reproduced exactly; signed residuals and ≤ $1 / ≤ 0.1% tolerance-set membership equal the oracle's, each exception listed; drafts stay `screen-only` until GATE-TRF-01 (≥ 95% within $1) also passes (C-31) | M1 base scope, class `record`: the renderer result or a typed oracle-blocked record, plus a passing `screen-only` guard whenever any assurance prerequisite is unpassed. Freeze the applicable row oracle before testing | Withhold assured renderer output until KA-FILE-01, the applicable row oracle and GATE-TRF-01 all pass |
 | GATE-GYM-STEP-01 | §30 | K · episode semantics | GYM-E1–E13, including the causality metamorphic test and the diverging-trace event-identity test | All rules pass; 0 causality violations in 10⁴ perturbations; 0 reassigned draws | M1 | No episode scored |
```

**Confidence** — high. **Category** — correctness.

## R3-cod3-20 · Use the clause catalogue for RecoveryLink’s tracker eligibility

**Sections affected** — §19.7.3, Appendix D.7 and J.5

Round 2’s PL15-1 check in J.5 explicitly retains the limited non-capital maintenance exception in footnote 40, but D.7 says eligible capital only. An agent using the example as a decision card will refuse a filed eligible-cost clause despite the owning `rcl_` design already requiring the actual path and evidence. Replace that duplicate eligibility claim with a pointer to §19.7.3’s compiled path and J.5. The example's at-risk outcome still follows the absence of a supporting clause.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -17881,6 +17881,5 @@
 recovery path is the spend line's `RecoveryLink` (`rcl_`, §19.7.3), with its lag PV and prudence interval. Each
-path cites its clause: gas base rates through a later §4 test period, an `rga_` deferral, a PL15-1 tracker (eligible
-capital only, J.5), an oil index, cost-of-service or settlement rate (342.3, 342.4), or a market-based, negotiated
-or committed rate. A line no clause covers is at risk: an expensed dig between rate cases is unrecovered unless an
-`rga_` defers it (284.10(c)(5)(iii)).
+path cites the applicable filed authority from §19.7.3. For a PL15-1 tracker, check the filed eligible-cost clause
+against §19.7.3 and J.5, including the scope of any approved maintenance exception. A line with no applicable
+recovery or approved deferral in this fixture stays `at risk`.
 
```

**Confidence** — high. **Category** — cut/merge.
