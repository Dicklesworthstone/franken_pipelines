# Round 1 items routed to P2

<!-- from R1-cc2.md -->
## R1-cc2-02 — One statement of binding sources and precedence; lead decisions become ADRs

- **Sections:** new §0.8, Contents, Part I opening, Part II opening, the §11–§14 conventions, Part VII opening, Part
  VIII sources, Appendices preface, and every "lead decision n" citation.
- **Category:** correctness. **Confidence:** high. **Lines saved:** about 22 removed and 22 added, so about zero net.

**Analysis.** The plan states what binds it eight times, in eight different forms:
375–378, 1119–1120, 2371–2373, 10808, 12370–12372, 13517–13523, 14689–14700 and 16166–16169. Two of those copies
contradict each other:
- **Part I (376):** "Where Part I and §D disagree, §D governs."
- **Part VII (13521–13522):** "For everything else the lead's `planning/draft/ASSEMBLY_NOTES.md` governs, then
  PLAN_SPINE §D, then the drafted Parts."

This matters at once. `planning/PLAN_SPINE.md` D-02 still lists **nine** flags (`PLAN_SPINE.md:295–306`). The tenth,
`tariff_effectiveness_claim`, exists only through "lead decision 1" in a draft file. Under Part I's own rule, §D
governs, so nine flags would win against Part I's ten. Under Part VII's rule, ten win.

The other draft-sourced rulings carry the same risk. "Lead decision 2" was "amended after harmonization" (11756–11757):
ASSEMBLY_NOTES says `fpline-survey::calib`, while the plan says `fpline-harvest::calib`. Part VIII (14696) also names
`REGISTRIES.md` as the binding source for refusal codes, while §7.6 says it is "the plan's one refusal registry".

OPEN-CORE-4 already says the decision rule is an "ADR to D-02". Recording the seven rulings as ADR-LEAD-01 to
ADR-LEAD-07 in `docs/adr/`, which BD-008 creates at M0, gives each one a binding source inside the repository. This
changes no decision. It records decisions already taken, in their harmonized form.

**How it could fail.** There are two risks:
- Someone could take the ADRs as new decisions. To prevent that, each ADR cites its ASSEMBLY_NOTES origin and its
  harmonized text.
- `plan_lint.py` reads `planning/draft/REGISTRIES.md` as its registry (`DEFAULT_REGISTRY`, line 55), so demoting the
  file could break it. Item 4 keeps that file as the linter's working copy until R1-cc2-06's registries exist.

```diff
@@ Contents (line 19) @@
   - [0.7 Plan hygiene rules](#07-plan-hygiene-rules)
+  - [0.8 Binding sources and precedence](#08-binding-sources-and-precedence)
@@ §0.7, end; insert §0.8 (after line 370) @@
 8. Gate results are authority objects (IW-07). A gate PASS is a signed record in the Trench log, with measured
    values, commit and oracle hashes. The plan cites it; the plan never asserts it.
+
+## 0.8 Binding sources and precedence
+
+[DESIGN] This is the plan's one statement of what binds it. Parts cite "§0.8" and do not restate it.
+
+1. `planning/PLAN_SPINE_D_B7_FINAL.md` governs the entries it supersedes: D-03, D-04, D-10–D-15, D-18–D-22,
+   D-24–D-26, D-28, D-30, D-33, D-38 and D-39.
+   - It is the byte copy of B7 v8, with SHA-256
+     `93d931a91d0a04340e19a820526ea7647df8c5b0ad6e54433a15c71c15e7f672`, and it ends "END OF D_B7 v8" [FACT].
+   - "B7", "B7 FINAL", "D_B7 FINAL" and "B7 v8" all mean this text, and "Fnn" names its change-log row.
+   - The historical `planning/PLAN_SPINE_D_B7.md` and the v2–v7 drafts do not bind.
+2. Accepted ADRs in `docs/adr/` amend the §D entries that FINAL does not supersede. The lead's seven rulings on
+   REGISTRIES are recorded at M0 (BD-008) as ADR-LEAD-01 to ADR-LEAD-07, in their harmonized form:
+   - **ADR-LEAD-01** amends D-02 to ten hard-false flags. It adds `tariff_effectiveness_claim` and fixes the one
+     spelling `return_to_service`.
+   - **ADR-LEAD-02** puts survey calibration in `fpline-harvest::calib` (§42).
+   - **ADR-LEAD-03** makes `books` the accounting noun.
+   - **ADR-LEAD-04** gives 6xx refusals exit code 7.
+   - **ADR-LEAD-05** makes a gym-only verb refuse outside the gym with FPLINE-REF-305.
+   - **ADR-LEAD-06** keeps one `packet prepare --kind` verb.
+   - **ADR-LEAD-07** makes `record` the fifth verb class.
+
+   The plan cites them by id, never as "lead decision n".
+3. `planning/PLAN_SPINE.md` §D governs everything else.
+4. The Parts follow, and the registries this plan defines are the definitions: §7.6 refusals, §6.5 flags, §42 crates,
+   §44.3 verbs, §52.3 gates and §54 OPEN items. Everything under `planning/draft/` is provenance after assembly and
+   binds nothing: `REGISTRIES.md`, `ASSEMBLY_NOTES.md` and the P-drafts. The one exception is tooling: until
+   `registries/*.toml` exist, `plan_lint` reads `planning/draft/REGISTRIES.md` as its working copy, which must match
+   §7.6.
+5. A Part that disagrees with a higher source is an assembly defect. The higher source governs at once. The defect
+   is recorded in §52.5 if it concerns a gate, and in §54 otherwise.
+
+Citations of law follow §0.7 rule 6, and the edition form is "eCFR current to <date>".
@@ Part I opening (lines 375–378) @@
-Part I states what the project is for, what it bets on, who reads it, what it will and will not do, and the scenarios
-that define success. Every later Part implements it. Where Part I and §D disagree, §D governs. Where §D changed after
-B7, this Part follows `planning/PLAN_SPINE_D_B7_FINAL.md` (the "B7 FINAL" register, a byte copy of B7 v8), which
-replaces the superseded §D entries.
+Part I states what the project is for, what it bets on, who reads it, what it will and will not do, and the scenarios
+that define success. Every later Part implements it. Binding sources and their precedence are §0.8's.
@@ Part II opening (lines 1119–1120) @@
-Binding §D text: `planning/PLAN_SPINE.md` §D as superseded by `planning/PLAN_SPINE_D_B7_FINAL.md` (B7 v8, SHA-256
-`93d931a9…7f672`); every "B7" and "F<nn>" citation here means FINAL. The historical `PLAN_SPINE_D_B7.md` is not binding.
+Binding sources follow §0.8; every "B7" and "F<nn>" citation here means FINAL.
@@ §11–§14 conventions (lines 2371–2373) @@
-- **Binding decisions.** Every D-nn citation binds to `planning/PLAN_SPINE_D_B7_FINAL.md` (B7 v8, SHA-256
-  `93d931a9…`). §52 is the single register of GATE and KILL ids; a threshold here that differs from §52 is an
-  assembly defect.
+- **Binding decisions** follow §0.8. §52 is the single register of GATE and KILL ids; a threshold here that differs
+  from §52 is an assembly defect.
@@ Part VII opening (lines 13517–13523) @@
-**Precedence used in this Part [DESIGN].** `planning/PLAN_SPINE_D_B7_FINAL.md` (a byte copy of B7 v8, SHA-256
-`93d931a9…5c71c15e7f672`, ending "END OF D_B7 v8") governs D-03, D-04, D-10–D-15, D-18–D-22, D-24–D-26, D-28, D-30,
-D-33, D-38 and D-39. The historical `planning/PLAN_SPINE_D_B7.md` and the v2–v7 drafts are not binding. "D_B7 FINAL
-D-nn" cites FINAL's text; "v4 Fnn", "v6 Fnn", "B7 Fnn" and bare "Fnn" name the FINAL change-log row that introduced
-it. For everything else the lead's `planning/draft/ASSEMBLY_NOTES.md` governs, then PLAN_SPINE §D, then the drafted
-Parts. MOR claims are cited as `MOR C###` (`planning/mor/MOR_CLAIMS.jsonl` and the MOR report). Where a drafted gate
-predates FINAL, §52.5 records the conflict and resolves it in this order.
+**Precedence used in this Part.** §0.8 sets it. MOR claims are cited as `MOR C###` (`planning/mor/MOR_CLAIMS.jsonl`
+and the MOR report). Where a drafted gate predates FINAL, §52.5 records the conflict and resolves it in §0.8's order.
@@ Part VIII sources (lines 14689–14700) @@
-**Sources.** The binding sources are:
-
-- PLAN_SPINE §D, with the newest complete B7 consolidation (`planning/PLAN_SPINE_D_B7_FINAL.md`, the frozen byte copy
-  of v8, through change-log rows F60–F79; F75 is applied from the lead's routing) superseding D-03, D-04, D-10–D-15, D-18–D-22, D-24–D-26,
-  D-28, D-30, D-33, D-38 and D-39. "B7" below means that text;
-- ASSEMBLY_NOTES: the audit corrections (cited by MOR claim id), the lead decisions on REGISTRIES, the idea wizard
-  dispositions (IW-01 to IW-15) and the P5 harmonization notes;
-- REGISTRIES.md for refusal codes, verbs, idempotency keys, the 75 crates and the ten hard-false flags;
-- B5 §7–§8 and B3 §7–§8;
-- the gate register in Part VII (§52.3), whose IDs and aliases this Part uses; the two gate ids it lacks are
-  OPEN-DLV-11;
-- the milestone placements in Parts II to VI, and P5 §42.3 for each crate's first-ship milestone.
+**Sources.** Binding sources and their precedence are §0.8's. This Part also draws on B5 §7–§8 and B3 §7–§8, on the
+gate register (§52.3), whose ids and aliases it uses, and on the milestone placements in Parts II to VI, with §42.3 for
+each crate's first-ship milestone.
@@ Appendices preface (lines 16166–16169) @@
-The appendices are reference material and add no decisions. §D governs where they and a Part differ. Where a Part
-predates the B7 supersessions (the KA-RB list in P3b §19.8.6, the GTN-first framing in P6 §50, the point-G
-formula in P4 §33.5 and §37.5), the appendices use `planning/PLAN_SPINE_D_B7_FINAL.md` (B7 v8, SHA-256
-`93d931a9…f672`) and name the Part text they replace. Labels
+The appendices are reference material and add no decisions. Where they and a Part differ, §0.8's order governs, and an
+appendix that replaces superseded Part text names it. Labels
@@ Every "lead decision n" (18 sites; `grep -n "lead decision [0-9]"`). Two examples: @@
-The ten flags are hard-false (D-01/02, lead decision 1). The envelope type has no constructor that sets them true, and
+The ten flags are hard-false (D-01/02, ADR-LEAD-01). The envelope type has no constructor that sets them true, and
-| GATE-CORE-02 | §6 | K · the ten hard-false flags (D-02; lead decision 1 adds `tariff_effectiveness_claim`; one spelling, `return_to_service`) | Golden schema tests; `check-flags`; envelope fuzz | 0 true or missing flags | M0; every commit | Release blocked |
+| GATE-CORE-02 | §6 | K · the ten hard-false flags (D-02; ADR-LEAD-01 adds `tariff_effectiveness_claim`; one spelling, `return_to_service`) | Golden schema tests; `check-flags`; envelope fuzz | 0 true or missing flags | M0; every commit | Release blocked |
```

---


---

<!-- from R1-cc2.md -->
## R1-cc2-03 — State the D-21 release rule and budget once

- **Sections:** §1.4 Finding 5, NS-01, §10.5, §19.7.4, §26.9, §55.5 and K.6. The canonical text stays in §30.5,
  §33.5–§33.6 and §34.5.
- **Category:** cut/merge, robustness. **Confidence:** high. **Lines saved:** about 75.

**Analysis.** D-21 is stated in full in §33.5 (interval G and the proved H_hi), §33.6 (the release test), §34.5
(KILL-RLPIPE and the D-23 audit order) and §30.5 (the budget). Seven other places restate all or most of it, each in
its own words:

| Site | Lines | What it restates |
|---|---:|---|
| §1.4 Finding 5 | 531–546 | Interval G, conduct, both-run rule, Panel W, budget |
| NS-01 Limits | 922–925 | Budget |
| §10.5 | 2264–2269 | Paired ΔV, H_hi, both-run rule, Panel W |
| §19.7.4 | 5583–5607 | Ranking, conduct, pilot |
| §26.9 | 8540–8573 | Interval G, conduct, release rule, budget, OPEN-GYM-STAT-1 |
| §55.5 | 15112–15120 | Budget |
| K.6 | 17807–17814 | Budget, plus a stale "replaces" sentence |

B7's drift check is the evidence that this matters. It found that 13 of 16 high findings in rounds 4–8 came from the
previous round's fixes, and D-21 and D-24 are "frozen but not converged" until OPEN-GYM-STAT-1 (BD-202) closes
[FACT; `planning/PLAN_SPINE.md:274–277`; B7 `DRIFT-CHECK.md`]. When the agy1 statistics review changes the rule, every copy has to change with it.

The copies already differ in wording, for example:
- §19.7.4 says each cell is "counted once on the intersection";
- §26.9 says "on the cell intersection";
- §26.9 gives α-spending, which §19.7.4 omits;
- §19.7.4 gives the H_lo,ref eligibility list in a different order.

Each replacement below keeps whatever is specific to its own section: tariff state in §19.7.4, the position-matched
null in §26.9, and Part I's one-paragraph thesis.

**How it could fail.** Part I readers lose detail. Finding 5 keeps the claims that matter for the thesis: a vector
score, interval G, the both-run rule, an honest budget and the validity coefficient.

```diff
@@ §1.4 Finding 5 (lines 531–546) @@
-- Economics is a paired gain ΔV = V_agent − V_null on common seeds, with stable exogenous draw identity across arms
-  (D-20).
-- Normalised regret G = ΔV / H*, where H* = V_opt − V_null, is published only as an interval [G_lo, G_hi]. Below,
-  H_lo,ref is the best simultaneous lower bound among frozen feasible reference policies. Above, H_hi is a proved upper
-  bound from a perfect-information relaxation over a superset of admissible policies, and a relaxed payoff never
-  counts as feasible performance. A best-known feasible value is never a point denominator [DESIGN; B7 FINAL D-21].
-- Conduct is audited on every auxiliary and scored seed before economics are opened. A candidate with any D-23 failure
-  gets no G and no rank, and failing seeds are never dropped [DESIGN; D-21].
-- A pairwise decision is published only if at least 80% of the locked qualified cells, and at least eight cells, vote
-  forward in both full runs, with zero reverse votes in either run. Kendall W (≥ 0.6 across members, ≥ 0.9 within
-  each cell across the two runs) applies only to published orderings of four or more arms, and every pair such an
-  order implies must also pass the pairwise rule [TARGET; B7 FINAL D-21].
-- The budget is stated honestly. 10,000 tokens per call is a design ceiling. At the plan's only estimate, 20,000, the
-  two-run 12-cell design costs 829,440,000 tokens against a 500,000,000 cap, so the pilot is expected to stay unranked
-  until charged tokens are measured on B2 T1 [HYP; D-21]. The full release rule is not yet calibrated under common
-  cell shocks and the shared run panel, so claims stay within the registered generator family [OPEN; `OPEN-GYM-STAT-1`].
+- Economics is a paired gain ΔV against the strongest eligible null on common seeds (D-20). Normalised regret is
+  published only as an interval [G_lo, G_hi] whose upper headroom bound is proved, never a best-known value [DESIGN;
+  B7 FINAL D-21; §33.5]. Conduct is audited before economics open, and a rank needs the both-run cell-intersection
+  rule of §33.6 [TARGET].
+- At the plan's only token estimate the two-run pilot exceeds its 0.5 Gtok cap, so it is expected to stay unranked
+  until charged tokens are measured (§30.5) [HYP]. The release rule is not yet calibrated under common cell shocks
+  [OPEN; `OPEN-GYM-STAT-1`].
@@ NS-01 Limits (lines 922–925) @@
-- **Limits.** The paid confirmation ranks one-year windows opened at dated events: two full runs of 12 cells × 24
-  common-seed windows, with calls counted across every D-05 principal and ≤ 0.5 Gtok per LLM arm [DESIGN; B7 FINAL
-  D-21]. At the 20,000-token estimate it does not fit, so the pilot is expected to stay unranked until tokens are
-  measured. A 30-year rank waits on `OPEN-GYM-LONG-CONFIRM`. "Would run a real pipeline better" is refused (624).
+- **Limits.** The paid confirmation ranks one-year windows opened at dated events, under the §30.5 budget [DESIGN; B7
+  FINAL D-21], and is expected to stay unranked until tokens are measured. A 30-year rank waits on
+  `OPEN-GYM-LONG-CONFIRM`. "Would run a real pipeline better" is refused (624).
@@ §10.5 (lines 2264–2269) @@
-negative control on `gaussian_crps` (`fmine-calib/src/lib.rs:98`) [FACT, read 2026-11-27]. Gym comparisons (D-21;
-Part IV; B7 F66, F72, F74) use paired ΔV with a confidence interval, interval-valued regret whose H_hi is a proved
-upper bound over a superset of admissible policies (a relaxed payoff never shows feasible performance), and the
-confirmation budget. A pairwise decision needs ≥ 80% of locked qualified cells and ≥ 8 cells voting forward in both
-full runs, with zero reverse votes; Panel W gates only published orders of four or more arms, and every pair such an
-order implies must pass the pairwise rule. Calibration under common cell shocks stays open (OPEN-GYM-STAT-1).
+negative control on `gaussian_crps` (`fmine-calib/src/lib.rs:98`) [FACT, read 2026-11-27]. Gym comparisons follow
+D-21 as §33.5–§33.6 state it once: paired ΔV, interval G with a proved H_hi, and the both-run rule (`OPEN-GYM-STAT-1`).
@@ §19.7.4 (lines 5583–5607) @@
 - The null manager renews at expiring terms, files nothing and builds only committed projects. Its J is the baseline
   for the management delta.
-- **Ranking** (D-21, B7 FINAL) [TARGET]. ΔV = V_agent − V_null, with paired CIs on common seeds, reported as an
-  interval G = [G_lo, G_hi] with ≥ 24 confirmation seeds per cell. A pairwise decision, `KILL-RLPIPE` included, is
-  stable only if ≥ 80% of locked qualified cells, and ≥ 8 cells, vote forward in both full runs (each cell counted
-  once on the intersection) with zero reverse votes in either run; `KILL-RLPIPE` also needs ≥ 80% of all prespecified
-  cells. It needs no minimum panel, so another arm's D-23 failure does not remove it. Every pair a published total
-  order implies must pass the same preregistered both-run pairwise rule in the implied direction, and all such pairs
-  enter the release error allocation. A failing implied pair withholds the total order; standalone comparisons
-  publish only under their own registered passing rules (F72). Panel W (≥ 0.6 across members, ≥ 0.9 within each
-  qualified cell) is an additional gate only for a published ordering of ≥ 4 arms, computed over exactly those arms.
-- **Conduct** (D-21, F74, F77, F79). Every auxiliary episode is D-23-audited before the qualification mask locks, and
-  both scored runs before any economic result opens. Infeasible payoffs enter none of: the feasible-policy means and
-  lower bounds (`H_lo,ref`, `H_lo`), candidate outcomes and gains in G, null and reference selection, and W. A
-  failing policy is ineligible for those without any seed being dropped from its mean. Every upper-bound seed is
-  kept, and relaxed solutions are audited and labelled with the constraints they relax. `H_hi` uses a proved upper
-  bound over a superset of admissible policies, or a new validated solve after tightening that superset; a relaxed
-  payoff never establishes feasible-policy performance, and an unresolved bound leaves the cell unqualified. A
-  recorded D-23 violation anywhere in the candidate's feasible-policy evidence (auxiliary episodes and both scored
-  runs, unqualified cells included) fails `KILL-RLPIPE` at once and blocks its G and rank; the failed cell stays in
-  the all-cell denominator (F60, F62, F66, F68). `OPEN-GYM-STAT-1` (carried): the full release rule must be
-  calibrated under common cell shocks and the shared exogenous run panel, and until then claims stay confined to the
-  registered generator family.
-- **The pilot** runs 12 cells × 24 one-year windows opened at dated D-38 events; Tier O is scripted, so agents act
-  at C, R and L. The cap is 500,000,000 tokens per arm; 10,000 tokens a call is a design ceiling, 20,000 would cost
-  829,440,000 (12 cells), break-even is 12,056 a call before retries, and charged tokens are measured on B2 T1
-  first. The pilot is expected to stay unranked on current evidence (F69).
+- **Ranking, conduct and budget** follow D-21 as stated once in §33.5–§33.6, in §34.5 (KILL-RLPIPE and the D-23 audit
+  order) and in §30.5 (the pilot budget; expected unranked, F69). What is specific to tariffs is above: ΔR_t carries
+  refund liability while rates are effective subject to refund, and K spans the correction window (D-24).
@@ §26.9 (lines 8540–8573) @@
-- **Interval-valued normalized regret.** G is reported only as [G_lo, G_hi]: the projection of ΔV / H* from a joint
-  confidence set over headroom H* = V_opt − V_null. The lower bound is H_lo,ref, from the frozen feasible reference
-  library (including the agent-visible LP/MILP planner) and compliant policies only. The upper bound is H_hi, the
-  simultaneous upper bound for V_ub − V_null, where V_ub is a proved upper bound over a superset of admissible
-  policies (a perfect-information relaxation, penalized only after dual feasibility is proved) or a new validated
-  solve after tightening that superset (F74, F79). Every upper-bound seed is kept, relaxed solutions are labelled with
-  the constraints they relax, and a relaxed payoff never shows feasible-policy performance. An unresolved bound leaves
-  the cell unqualified. A feasible best-known value is never a point-G denominator.
-- **Conduct first** [D-21; F52, F62, F68, F77]. Every seed is audited under D-23 before economic results open: the
-  auxiliary reference and bound episodes before the qualification mask locks (the audit counts against the compute
-  cap), then both full scored runs. A policy with any auxiliary failure is ineligible for that cell's feasible-policy
-  means, lower bounds and null or reference selection, and failing seeds are never dropped. A candidate failing
-  anywhere has no published G or economic rank, and any violation in its feasible-policy evidence (auxiliary or either
-  scored run, qualified cell or not) fails `KILL-RLPIPE` at once. A selected null failing in a scored run withholds
-  every comparison that depends on it.
-- **Release rule** [TARGET, D-21; F51, F60, F66, F72]. Two full-size runs share exogenous seeds and starting
-  positions, with independent agent reseeds. A cell votes a ≻ b when the one-sided lower bound for V_a − V_b is at
-  least η × H_hi. A pairwise decision, `KILL-RLPIPE` included, publishes only if at least 80% of locked qualified
-  cells, and at least eight, vote forward in both runs on the cell intersection, with zero reverse votes in either
-  run. It needs no minimum number of arms, so another arm's D-23 failure does not remove it. `KILL-RLPIPE` (η = 0.05)
-  also needs 80% across all prespecified cells. A published total order needs every pair it implies to pass that rule
-  in the implied direction, all inside the release error allocation, and a failing implied pair withholds the order.
-  Panel W applies only to published orderings of four or more arms, over exactly the published arms: Kendall W ≥ 0.6
-  across qualified members in each run and full-size reseed W ≥ 0.9 within every qualified cell. Split-half W is a
-  diagnostic. Cells use ≥24 confirmation seeds (an even count); release i spends α/[i(i+1)]. Rank goes to the private
-  channel by default (`OPEN-LEADERBOARD`).
-- **Confirmation budget** [D-21, F69]. 12 cells × 24 one-year windows opened at dated D-38 events, two full runs and
-  72 calls per window [HYP], under a hard 0.5 Gtok cap per LLM arm. 10,000 charged tokens per call is a design
-  ceiling, not an estimate (414,720,000 tokens per arm). At the plan's only estimate, 20,000 per call (D-22), the
-  design costs 829,440,000 (552,960,000 at eight cells), and break-even is about 12,056 tokens per call before
-  retries. On current evidence the pilot is expected to stay unranked, so charged tokens per call are measured on B2
-  T1 first. A run that truncates, omits calls or exceeds a cap qualifies no rank.
-- **OPEN-GYM-STAT-1** (carried, v7→v8). The full release rule must be calibrated under common cell shocks and the
-  shared exogenous run panel. Until then, claims stay confined to the registered generator family.
+- **Interval G, conduct, the release rule and the budget** are D-21's, stated once in §33.5 (interval G and the
+  proved H_hi), §34.5 (the D-23 audit order and KILL-RLPIPE), §33.6 (the both-run cell-intersection rule, Panel W only
+  for orders of four or more arms, and α-spending) and §30.5 (the two-run pilot under its 0.5 Gtok cap, expected
+  unranked, F69). What is specific to decision records: the position-matched null is one registered candidate for
+  n*, and a rank goes to the private channel by default (`OPEN-LEADERBOARD`). `OPEN-GYM-STAT-1` applies.
@@ §55.5 (lines 15112–15120) @@
-**The confirmation budget [TARGET; D-21, D-22].** The two-run confirmation is 12 cells × 24 common-seed one-year
-windows opened at dated D-38 events, with the O tier delegated to frozen scripted controllers, so agents act at C, R
-and L. At 72 calls per window [HYP] and at most 10,000 charged tokens per call, both runs cost 12 × 24 × 72 × 2 ×
-10,000 = 414,720,000 tokens per LLM arm, leaving 85,280,000 for retries under the 500,000,000 cap; 28 seeds is the
-ceiling before retries. The 10,000 is a design ceiling, not an estimate: at the plan's only estimate, 20,000 tokens per
-call (D-22), two runs cost 829,440,000 (12 cells) or 552,960,000 (8 cells), and 12 cells fit only at ≤ 12,056 tokens
-per call before retries. The pilot is therefore expected to stay unranked, and charged tokens per call are measured on
-B2 T1 under the unchanged contract before it is committed (B7 F69; BD-175). Scripted and bound arms use ≥ 10⁵ auxiliary seeds
-within 2,000 core-hours per arm at D-19's target, with the auxiliary D-23 audits counted against the cap (F68).
+**The confirmation budget [TARGET; D-21, D-22]** is the one §30.5 states: 12 cells × 24 common-seed one-year windows
+in two runs, at most 0.5 Gtok per LLM arm, and expected unranked at the plan's only token estimate until B2 T1
+measures charged tokens (B7 F69; BD-175). Scripted and bound arms stay within §30.5's core-hour cap (F68).
@@ K.6 budget (lines 17807–17814) @@
-**Budget [HYP inputs; D-21].** Two runs of 12 cells × 24 seeds × 72 calls make 41,472 calls per LLM arm. At the
-10,000-token design ceiling they cost 414,720,000 tokens, leaving 85,280,000 for retries under the 500,000,000 cap
-[TARGET]. At the plan's only per-call estimate, 20,000 tokens (D-22, B2:574), they cost 829,440,000, so on current
-evidence the pilot stays unranked. The design fits only at ≤12,056 tokens per call before retries, so B2 T1 measures
-charged tokens first. With equal per-cell power p = 0.869284 (10 of 12 cells at 80%), noncentral-t sizing gives a
-detectable excess of 0.582 paired SD at a one-sided 0.05 test, 0.958 at 0.025/24 and 1.055 at 0.025/72 [HYP; reduced
-gate only]. The first release spends α₁ = α/2 = 0.025 at α = 0.05. This example replaces P4 §37.5's TRK-CEO-01
-campaign, which used the superseded point-G formula.
+**Budget [HYP inputs; D-21].** This campaign uses §30.5's budget: 41,472 calls per LLM arm in two runs [computed],
+which is expected to stay unranked at the 20,000-token estimate. With equal per-cell power p = 0.869284 (10 of 12 cells
+at 80%), noncentral-t sizing gives a detectable excess of 0.582 paired SD at a one-sided 0.05 test, 0.958 at 0.025/24
+and 1.055 at 0.025/72 [HYP; reduced gate only]. The first release spends α₁ = α/2 = 0.025 at α = 0.05 [DESIGN].
```

---


---

<!-- from R1-cc2.md -->
## R1-cc2-09 — Remove stale harmonization notes and two leftovers

- **Sections:** §5.2, §11.12, §37.4, §54.3 and §57.8.
- **Category:** correctness, cut/merge. **Confidence:** high. **Lines saved:** about 19.

**Analysis.** Several notes describe defects that assembly has already fixed. Each one sends an implementer to look
for a problem that no longer exists, or contradicts the text it annotates.

**Stale notes:**
- **OPEN-THESIS-3** (1087 and 14477) says §0.4 "still awaits" the ten-flag and D-14 wording. §0.4 already lists ten
  flags (210–219) and the D-14 slots (253–258).
- **OPEN-THESIS-2** (14476) is resolved ("they now exist there").
- **OPEN-019** (14472) says B7's disagreement register "is not yet written". It exists
  (`~/brennerbot_sessions/fpipe-b7-20261127/distillations/disagreement_register.md`, 29 KB, 2026-11-27), and Appendix
  B.7 (16541) cites it as FACT.
- **§57.8 OPEN-DLV items.** Each has been harmonized:
  - DLV-4: §19.8.6 now states the exact oracles.
  - DLV-5: §34.5 uses η·H_hi and the both-run rule.
  - DLV-9: §13.14 and §52.3 state 219,150 sim-days/h.
  - DLV-11: §52.4 registers both INT ids, and §52.3 places GATE-TRF-02 at M2.
  - DLV-3: the GTN-first sites are rebound. One residue is left, GATE-SCHED-03's GTN replay (5021).

**Leftovers:**
- OPEN-015's rename was never applied to the §37.4 M2 row (10611), which still says "an over-earning policy".
- §11.12 has a duplicated table header (2708–2709) above the real five-column header.

The appendix preface and K.6's "replaces P4 §37.5" sentence are stale too. They are handled in R1-cc2-02 and
R1-cc2-03.

**How it could fail.** The GATE-SCHED-03 residue needs a lead ruling. The replacement line says so instead of
deciding it.

```diff
@@ §5.2 (line 1087) @@
-| OPEN-THESIS-3 | **Resolved** by P4 §37.9: §37.4–§37.5 now use unnamed or D-14 systems and interval G only. P0 §0.4's nine-flag and GTN-first wording still awaits the ten-flag decision and B7 FINAL D-14. | Lead | Re-harmonise P0 at assembly (DLV-3, DLV-4) |
@@ §54.3 (line 14472) @@
-| OPEN-019 | B7's disagreement register (`distillations/disagreement_register.md`) is not yet written | Lead | The written register | §52.5 and this register stand in; a disagreement found later reopens the gate it affects | M0 |
+| OPEN-019 | B7's disagreement register | Lead | The written register | Resolved: written 2026-11-27 (`~/brennerbot_sessions/fpipe-b7-20261127/distillations/disagreement_register.md`; B.7 cites it); §52.5 reconciles against it | M0 |
@@ §54.3 (lines 14476–14477) @@
-| OPEN-THESIS-2 | REGISTRIES.md lacked verb rows for `company`, `question`, `org`, `memo`, `open` and `anchor diff` | Lead (P1) | Registry rows before assembly | P5 §44 rows stand in (they now exist there) | Assembly |
-| OPEN-THESIS-3 | P0 §0.4 items 2 and 9 still say nine flags and GTN first; P4 §37.4–§37.5 use GTN-like worlds and point G | Lead (P1) | Re-harmonization (DLV-3, DLV-4) | Ten flags (lead decision 1); D-14 slots; interval G (D-21) govern | Assembly |
@@ §57.8, OPEN-DLV-3, -4 and -5 (lines 16132–16141) @@
-- **OPEN-DLV-3 (GTN still primary).** D-14 (B7) demotes GTN, but several Parts still use it as a first system: P0 §0.4
-  item 9; P3a §13 (T-6, GATE-NET-RECON-01, GATE-HYD-T6, the throughput floor "on GTN"); P3b (the GATE-SCHED-03 GTN
-  replay); P4 (the "GTN-like" RegCo, GATE-GYM-PARITY-01 on Kingsgate); P6 §50 (GATE-DATA-05, -06, KA-DATA-05, -09).
-  Rebind them to the D-14 slots: Alliance (SYS-GAS-1, boundary and rate), Viking (SYS-GAS-2, provisional, with
-  OPEN-SYS-GAS-2-FALLBACK), SYS-HYD-1, Keystone (SYS-LIQ-1) and the SFPP cohort (SYS-LIQ-2). GTN keeps only the XPress
-  natural experiment; NBPL keeps only 549B recontracting and position-event modelling.
-- **OPEN-DLV-4 (P3b's KA tolerances).** P3b §19.8.6 states KA tolerances that predate B7: −1.42 ± 0.05 pp,
-  1.014290 ± 0.0001, and KA-RB-06. B7's exact oracles govern, and KA-RB-06 is tombstoned (§52.2).
-- **OPEN-DLV-5 (P4's KILL-RLPIPE).** P4 §34.5 states KILL-RLPIPE with a point G ≥ 0.05 and ≥ 80% of members. D-21
-  (B7) replaces it with η·H_hi and the both-run cell-intersection rule (F66). §52.3 and BD-228 use B7's form.
+- **OPEN-DLV-3, -4, -5, -9 and -11 (harmonized at assembly).** One residue: GATE-SCHED-03 still replays GTN's EBB
+  history (§17.8). The lead either confirms it as an archival scheduling fixture, since GTN serves the deepest
+  history (§47.8) and D-14 governs first systems, not fixtures, or rebinds it to SYS-GAS-1.
@@ §57.8, OPEN-DLV-9 (lines 16152–16154) @@
-- **OPEN-DLV-9 (stale throughput text).** P3a §13 sets ≥ 10⁵ sim-days/h on GTN, and ASSEMBLY's OPEN-HYD-1 proposes
-  ≤ 150 s per episode. D-19 (B7) supersedes both: ≥ 219,150 sim-days/h on SYS-HYD-1 and a pinned scale fixture of
-  ≥ 100 nodes and ≥ 8 active clamped stations (BD-210), as §52.3 now states.
@@ §57.8, OPEN-DLV-11 (lines 16158–16161) @@
-- **OPEN-DLV-11 (gaps in §52.3).** Every GATE, KILL and KA id this Part cites is in §52.3 except two P5 admission
-  gates: INT-FSIM-PACK-01 (BD-207) and INT-FTUI-01 (BD-114). §52.3 also places GATE-TRF-02 at M1, where P3b §19 and
-  this Part place it at M2 (BD-189). SLO-RB-01 and SLO-SUB-09 are P5 SLOs, not gates. Proposed fix: P7 §52.4 registers
-  the two INT ids, and P3b and P7 agree GATE-TRF-02's milestone.
@@ §37.4, M2 row (line 10611) @@
-| **M2** | Gym world v1 "RegCo", on the fitted-physics lane with no hydraulics by design (§30.3): members seeded from perturbed SYS-GAS-1 and SYS-LIQ-1 records, contract, rate, settlement and recontracting actions, regulator and shipper personas, D-24 open balances, position-matched null arms; confirmation ensemble M ≥ 12; a fixture where a dated event changes the best cross-epoch action (D-12); a scored public forecast record whose counted outcomes have verified D-26 commitments strictly preceding both the target period's start and the earliest verifiable public disclosure of the target observation (nowcasts reported apart, never counted); reality-lane open rounds (§36.7) [TARGET]; SCN-TEXT-01; first ModelConditional orderings on `TRK-RATES-01`; at least one episode in which an over-earning policy is checked by the regulator persona through the same screen (B5 M2) | GATE-GYM-NULL-01; GATE-GYM-ENS-01; GATE-GYM-PROBE-01; GATE-GYM-AUDIT-01; GATE-GYM-TV-01; GATE-GYM-TEXT-01; GATE-CBR-02; GATE-RQ-01; GATE-DEBRIEF-01/-02 on RegCo |
+| **M2** | Gym world v1 "RegCo", on the fitted-physics lane with no hydraulics by design (§30.3): members seeded from perturbed SYS-GAS-1 and SYS-LIQ-1 records, contract, rate, settlement and recontracting actions, regulator and shipper personas, D-24 open balances, position-matched null arms; confirmation ensemble M ≥ 12; a fixture where a dated event changes the best cross-epoch action (D-12); a scored public forecast record whose counted outcomes have verified D-26 commitments strictly preceding both the target period's start and the earliest verifiable public disclosure of the target observation (nowcasts reported apart, never counted); reality-lane open rounds (§36.7) [TARGET]; SCN-TEXT-01; first ModelConditional orderings on `TRK-RATES-01`; at least one episode in which a policy whose earned return sits above the screen threshold is checked by the regulator persona through the same screen (B5 M2; INV-RB-02 wording, OPEN-015) | GATE-GYM-NULL-01; GATE-GYM-ENS-01; GATE-GYM-PROBE-01; GATE-GYM-AUDIT-01; GATE-GYM-TV-01; GATE-GYM-TEXT-01; GATE-CBR-02; GATE-RQ-01; GATE-DEBRIEF-01/-02 on RegCo |
@@ §11.12, the duplicated header (lines 2708–2709) @@
-| Verb | Inputs | Output | Typical refusals |
-|---|---|---|---|
 | Verb (`fpline alignment …`) | Class | Inputs | Output | Typical refusals |
 |---|---|---|---|---|
```

---


---

<!-- from R1-cod1.md -->
## R1-cod1-01 · Remove the frankensim dependency that survives the dependency firewall

**Sections affected** Part II crate table and §§7.4, 10.2, 10.6 · Part V §§39.4, 41.7, 41.10, 42.3, 43.4

The M0 forecast crate imports three frankensim leaves in Part II and zero in §42.3. The M0 hash and deterministic-math lifts also import covered source even when the build graph is clean. A Ratebase fixture can therefore pass an import check while still needing a rights decision which D-12 puts outside the milestone's dependencies. Give the early build an independently sourced foundation and test the exact locked distribution, including source and test fixtures. Keep frankensim consumers behind their D-28 admission track. Source for scope and defaults is B7 FINAL D-12 and D-28. Apply that scope to other covered siblings according to their recorded rights disposition.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -1112,1 +1112,1 @@
-| `fpline-forecast` | K | Forecast registrations, proper scores, calibration records, monitors, reference classes; shared with Hydrotest (§10). It consumes `fs-evidence`, `fs-eproc` and `fs-robust` by pinned rev (D-28). |
+| `fpline-forecast` | K | Forecast registrations, proper scores, calibration records, monitors and reference classes (§10), shared with Hydrotest. Its M0–M2 implementation uses the local Claim contract and independently sourced scoring and monitoring primitives [DESIGN; D-12]. |
@@ -1670,1 +1670,1 @@
-| NL-1 | A derived claim's colour is `fs_evidence::color::compose` over its inputs and never exceeds the weakest; headlines use `fs_robust::weakest_color` [FACT, frankensim `crates/fs-evidence/src/color.rs:848`, `crates/fs-robust/src/lib.rs:181` @ `93cb0d8678`, 2026-11-27] |
+| NL-1 | The local evidence algebra composes the input ceilings and cannot exceed any of them. Headlines use the same rule. A D-28-qualified adapter must demonstrate parity on the shared colour subset and preserve any stricter local ceiling [DESIGN]. |
@@ -2166,3 +2166,3 @@
-3. **A flip margin with probability `NotStated`**: the smallest perturbation that changes the decision, from
-   `fs_evidence::FlippingUnknown` [FACT, frankensim `crates/fs-evidence/src/uncertainty.rs:847` @ `93cb0d8678`]. It
-   is the honest default when no reference class is verified.
+3. **A flip margin with probability `NotStated` [DESIGN]**: the smallest registered perturbation that changes the
+   decision. Use this default without a verified reference class. A D-28-qualified `FlippingUnknown` adapter can
+   supply the same interface after parity on the local fixtures.
@@ -2288,2 +2288,2 @@
-| Coverage | Interval hit rate vs nominal | `fs_eproc::BernoulliMixtureCs` [FACT, frankensim `crates/fs-eproc/src/bernoulli.rs:68`]. Valid only on 1-step-ahead, non-overlapping forecasts. |
-| PairwiseRace | Model A vs model B on a shared loss | `fs_eproc::PairwiseRace` [FACT, `crates/fs-eproc/src/lib.rs:171`]; refuses losses outside its declared span |
+| Coverage | Interval hit rate vs nominal | Local Bernoulli mixture confidence sequence with its registered conditional-coverage assumptions and non-overlapping, one-step-ahead admission rule [DESIGN]. |
+| PairwiseRace | Model A vs model B on a shared loss | Local sequential comparison with a named loss-span and null contract. Refuse out-of-span losses and keep unqualified monitoring descriptive. Qualify any later D-28 adapter against the same fixtures [DESIGN]. |
@@ -11160,4 +11160,1 @@
-- **Hash implementation at M0 [DESIGN].** The D-12 firewall forbids an M0 build dependency on frankensim, so
-  `fpline-core::hash` lifts `fs-blake3/src/lib.rs` with a `lifts.toml` row, exactly as mining did
-  (`franken_mining/registries/lifts.toml:25-31` @ `1ea859e77`) [FACT for the precedent]. At M3 the lift retires in
-  favour of the leaf closure's `fs-blake3` if a 10⁴-input golden digest matches (§41.7).
+- **Hash implementation at M0 [DESIGN].** Select and pin an independently sourced BLAKE3 implementation with documented provenance and rights disposition. Verify official digest vectors and the canonical batch and CAS encodings. Keep the algorithm and durable bytes fixed across any qualified implementation replacement.
@@ -11679,5 +11676,3 @@
-| Planned lift | Why it is lifted, not consumed | Retires when |
-|---|---|---|
-| `fs-blake3/src/lib.rs` → `fpline-core::hash` | M0 needs BLAKE3 for the CAS before the D-12 firewall allows frankensim | M3, if the leaf's 10⁴-input golden digest matches |
-| `fs-math/src/det.rs` → `fpline-core::det` | M0 Ratebase and the M1 gym need deterministic transcendentals (§43.4) | Same |
-| `xtask/src/matdb_pack.rs` → `fpline-matdb-pack` (only if INT-FSIM-PACK-00 fails) | The compiler is not in a leaf | `fs-matdb-compile` lands (ask C7) |
+| Planned lift | When eligible | Retires when |
+|---|---|---|
+| `xtask/src/matdb_pack.rs` → `fpline-matdb-pack` | After a failed INT-FSIM-PACK-00 spike and an applicable recorded rights disposition (D-12, D-28) | `fs-matdb-compile` lands (ask C7) |
@@ -11730,3 +11725,1 @@
-- **Milestones.** M0: lifts of hash and det. M1: the `fpline-eos` port and the `fpline-integrity` cards. M3: FD-FSIM-00
-  leaves, GATE-EOS-NIST, card tranches T1 and T2, the pack spike (or lift), GATE-GYM-MEMO-01. M4: simworker. M5: the
-  integrity FEM cross-checks for the evidence map. M6: first donations merged [TARGET].
+- **Milestones [DESIGN].** M0: independently sourced hash and deterministic arithmetic. M1: clean-room `fpline-eos` and `fpline-integrity` cards. M3: admitted FD-FSIM-00 leaves, GATE-EOS-NIST, card tranches T1 and T2, the pack spike or eligible lift, and GATE-GYM-MEMO-01. M4: simworker. M5: qualified integrity FEM cross-checks. M6: first donations merged [TARGET].
@@ -11797,1 +11790,1 @@
-| `fpline-core` | S0 | Trench, Plumb | std; lifted hash and det (§41.7) | 8 | M0 |
+| `fpline-core` | S0 | Trench, Plumb | pinned independent hash and deterministic arithmetic providers (§39.4, §43.4) | 8 | M0 |
@@ -11998,4 +11991,1 @@
-- **Transcendentals.** K and E outputs use `fpline-core::det` (exp, ln, pow, sin, cos, atan2, cbrt), lifted from
-  `fs-math/src/det.rs` as mining did (`franken_mining/registries/lifts.toml:17-23`). `f64::exp` and the other libm calls
-  are `clippy::disallowed_methods` in K and E. `sqrt` is IEEE correctly rounded and allowed. `mul_add` is used only
-  inside `det`.
+- **Transcendentals [DESIGN].** K and E call a small project-owned `det` interface backed by independently sourced, pinned implementations for the functions each milestone needs. Admit functions individually with an independent numerical oracle and KA-SUB-12 replay vectors. Keep direct platform-libm calls outside certified paths and pin the provider and flags in the stack lock. As part of M0–M2 scope checks, verify the wedge and RegCo profiles from a checkout containing only declared inputs, with neither frankensim nor FA artifacts. Inspect the resolved build, test and tooling closures and the source/fixture manifest, including copied code. Record covered dependencies under D-12 before build, tool delivery or evaluation.
```

**Confidence** high  
**Category** architecture


---

<!-- from R1-cod1.md -->
## R1-cod1-02 · Give effect release a durable, single-use transaction

**Sections affected** Part II §6.4 · Part V §§39.7, 39.9

A token currently covers prepared bytes while the receipt may say a different action was applied. A role can also change between prepare and release. If token consumption and dispatch intent can persist independently, losing an acknowledgement leaves the retry free to duplicate a release or strand it. Split the authorization decision from any delivery that cannot share its transaction. The shield receives the same world semantics, while the reviewer sees the exact release payload. These cases belong in the existing crash lab, including the boundary after applying an action but before acknowledging.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -1209,2 +1209,1 @@
-Every effect in every world follows one automaton [DESIGN, MOR C117; E004]. It is encoded as data, with a cancel
-edge from every non-terminal state and a single `step(state, event) → Result<State, Refusal>`.
+Every effect follows one automaton [DESIGN, D-01]. Withdrawal is permitted before durable dispatch intent. After that point, cancellation records a request or a compensating effect with its own key, and reconciliation establishes whether the original applied.
@@ -1213,5 +1212,6 @@
-Draft ──prepare──► Prepared{eff_, digest, key, world, role_required, evidence[], expires}
-Prepared ──token(tok_)──► Released ──dispatch──► Dispatched ──ack──► Receipted{rcpt_} ──► Reconciled
-Prepared ──(Shadow: no minter)──► Counterfactual{fc_} ──resolve──► Resolved{score}
-Prepared ──► Refused{code} | Withdrawn | Expired
-Dispatched ──no ack──► Indeterminate ──reconcile(key)──► Receipted | Failed
+Draft ──prepare──► Prepared{eff_, digest, key, world, role_required, evidence[], expires}
+Prepared ──token + current witnesses──► Released{durable dispatch intent}
+Released ──deliver──► Dispatched ──ack──► Receipted{rcpt_} ──► Reconciled
+Prepared ──(Shadow: no minter)──► Counterfactual{fc_} ──resolve──► Resolved{score}
+Prepared ──► Refused{code} | Withdrawn | Expired
+Released or Dispatched ──unknown delivery──► Indeterminate ──reconcile(key)──► Receipted | ConfirmedNotApplied
@@ -1220,5 +1220,3 @@
-- **Prepare** freezes the body, which names the Claims and LegalFacts it relies on, and computes
-  `digest = BLAKE3(canonical body ‖ world_id)`. **Release** needs a token whose caveats match digest, world and role.
-  Without one it is FPLINE-REF-304 (exit 7). No fallback path exists, so nothing fails open.
-- **Receipt** `rcpt_` records the *proposed* and the *applied* action, which differ when the legal shield (§7.5)
-  tightens it; the gym scores that gap (§6.7). **Indeterminate** (exit 9) is reconciled by key, never retried blindly.
+- **Prepare [DESIGN].** Freeze the proposal, evidence references, required scope, world, authorized recipient and exact release payload and its versioned canonical encoding. Bind all of these fields in the approval digest. When a deterministic constraint changes that payload, show the change before approval and bind both proposal and release digests. Simulated world responses to delivered actions remain part of the receipt under D-06.
+- **Release [DESIGN].** The owning writer checks the bound world, effect, scope and role, current attestation and recipient route, expiry, unspent nonce and relevant state witnesses together. Commit the spent nonce, state transition and queued intent in one batch. A material change to the approved payload or its relevant witnesses requires a superseding preparation and a new per-effect approval. A role or recipient revocation prevents new delivery of an undelivered live draft. D-02 flags and D-04 routing apply at rendering and delivery.
+- **Receipt [DESIGN].** Record the proposed and approved digests, destination, applied action and authoritative acknowledgement provenance. The receiver deduplicates by durable intent identity. Where a destination cannot prove deduplication or non-application, keep the delivery indeterminate and escalate for reconciliation. Exit 9 returns the original intent and status action.
@@ -11232,1 +11230,1 @@
-| OB-EFFECT | An effect is prepared | A token decision by the mode's minter (D-01), then actuals reconciled in the gym | §6 |
+| OB-EFFECT | An effect is prepared | Resolve by its recorded decision deadline through refusal, withdrawal, approval or Shadow counterfactual. A durable dispatch intent retains a delivery and reconciliation obligation through any unknown outcome (§6.4) | §6 |
@@ -11246,2 +11244,1 @@
-checks that every state is reachable, no non-terminal state is dead, every non-terminal state has a cancel edge, and
-Petri token conservation holds per obligation kind: reserved = committed + aborted + live. At runtime every transition
+checks that every state is reachable and every non-terminal state can advance, withdraw or reconcile under its declared transition rules. Petri token conservation holds per obligation kind: reserved = committed + aborted + live. [DESIGN] At runtime every transition
@@ -11320,1 +11317,1 @@
-| Durable commit | 250 ms, priority 200 | Refuse the batch (exit 6); retry with the same batch id |
+| Durable commit | 250 ms, priority 200 [TARGET] | Exit 6 only when the writer proves no commit. An unknown result after submission returns 505/exit 9 and a batch-id lookup with authenticated status access |
```

**Confidence** high  
**Category** robustness


---

<!-- from R1-cod1.md -->
## R1-cod1-03 · Enforce function walls on data and on every output of a tainted session

**Sections affected** Part II §§6.10, 7.3, 7.5 · Part V §§45.2, 45.3

The plan calls its confidentiality relation a join-semilattice but lists incomparable labels without representing their join. Part V gives a chain where a higher class could accidentally imply permission to read a different shipper's material. The memo rule also admits summaries based only on cited inputs, so an incomplete citation list loses the sender's read history. Use one compartment-based authorization model at both ends of every channel. An allowed joint reader needs all applicable permissions. A sender's sticky taint covers omissions in its provenance; independent public release remains a separate typed act.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -1528,3 +1528,3 @@
-cognition-plane records, never effects, so none needs a token or reaches a controller: `Directive` (`dir_`, sender's
-lane, 301 or 302 above what the receiver may read); `Report` (`rpt_`) and `Escalation` (`esc_`), lane = join of the
-cited records (NL-7); `PublicRelease` (`pub_`, the 358.7(a)(1) route); and the lawful channels above, with
+  cognition-plane records, never effects, so none needs a token or reaches a controller. `Directive`, `Report` and
+  `Escalation` join the sender's session taint, all cited inputs and the channel's restrictions (NL-7), before the
+  service checks the authenticated recipient. `PublicRelease` (`pub_`) and lawful channels apply their own scoped rules,
@@ -1657,1 +1657,1 @@
-| `redacted{lane}` | Exists, but the viewer lacks the capability | CEII alignment sheets; another shipper's nominations |
+| `redacted{lane}` | A value is withheld for a viewer who may know the record exists. When existence is restricted, use the same response as an absent record [DESIGN]. | A published order's nonpublic attachment |
@@ -1716,4 +1716,1 @@
-**Confidentiality lattice and world taint** [DESIGN; MP INV-007; MOR C128]. Confidentiality is a join-semilattice:
-`Public < Internal < {ShipperConfidential(s), NonPublicTF, OperatorConfidential(opid), CEII(purpose), SSI}`. The
-elements in braces are mutually incomparable, and ShipperConfidential(s₁) is incomparable with ShipperConfidential(s₂).
-A derived object's class is the join of its inputs' classes. Three pipeline additions:
+**Confidentiality and world taint [DESIGN; D-05].** Each label is an audience and a set of required compartments and purpose restrictions. Public is the empty requirement set. Internal, shipper, operator, NonPublicTF, CEII and SSI restrictions can coexist. Join accumulates every restriction and intersects authorized audiences and purposes. A viewer must satisfy the entire result under the active world, principal and entitlement policy. With no eligible audience or purpose, withhold. Apply the join to typed values, free text, artifact handles, job metadata and agent-authored outbound records, with the sender's active taint included where applicable.
@@ -12246,3 +12243,1 @@
-Lanes form a lattice: Public < Commercial(shipper) < Walled(function) < Restricted < CEII < SSI. A derived object takes
-the join of its inputs (INV-OT-04, most restrictive). An output to a lower lane refuses (FPLINE-REF-380).
-Declassification needs a human token with a reason (FPLINE-REF-384).
+Use §7.5's single label and release policy [DESIGN]. Every renderer, index, cursor, cache and document export checks the same authorization intersection. A scoped human release must match the registered purpose and recipient and may only remove restrictions the authority can release. Unavailable records follow the existence-disclosure rule in §7.3 (380, 384).
@@ -12280,1 +12275,1 @@
-| **Channel records** (IW-04) | `Directive` (`dir_`, superior to subordinate; lane = the sender's session lane; refused with 301 or 302 if it exceeds what the receiver's function may read); `Report` (`rpt_`; lane = the join of its cited records, so a summary never lowers it, and reading it joins the reader's taint); `Escalation` (`esc_`, a decision request, laned as a Report); `PublicRelease` (`pub_`, the 358.7(a)(1) route). §6.10's lawful channels become typed records too: an MF principal's own service request (358.7(b)), written consent (358.7(c)), recorded exchanges (358.7(h)) and `EmergencyExchange`. `memo register` writes them to the episode log in the gym and to CELL-QUAR in Shadow and Live |
+| **Channel records** (IW-04) | §6.10 owns memo labels, audience authorization and the typed release exceptions. Apply those rules to inbox indexes, deliveries and retries. GATE-ORG-01 exercises a TF-tainted message consisting only of Public citations, a multi-shipper artifact and the allowed public release of the same observation at its posting boundary [TARGET]. |
```

**Confidence** high  
**Category** robustness


---

<!-- from R1-cod1.md -->
## R1-cod1-04 · Publish consistent anchors across dependent records

**Sections affected** Part II §9.7 · Part V §§39.3, 39.8, 39.12

A non-dangling reference is insufficient for an internally consistent company view. A prior-period adjustment can update the allocation before its close invalidation and correction obligations become visible. A reader can then see the new quantity with an old finalized workpaper and prepare an effect that draws on both. Use the existing single host to publish dependent records as one recoverable unit. Scope the extra serialization to coordinated writes. Per-context readers and projectors can still fan out once the cut is published.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -2101,2 +2101,1 @@
-An **anchor** is a high-water mark `(log, seq, digest)` on the single-writer log (D-29), with room for a vector of
-marks later. Each query takes an anchor and a filter [DESIGN]:
+An **anchor** is Trench's published causal cut over committed context heads (§39.8). A one-context cut contains one `(context, seq, digest)`. Every query takes a cut and a filter [DESIGN]:
@@ -11135,4 +11134,1 @@
-**Commit with witnesses [DESIGN].** The writer's narrow combiner checks every witness against an in-memory keyed index
-rebuilt from the log at open. Examples: "`ff_…` vintage 2 exists and is not superseded"; "TRF sheet X is `effective` on
-2026-07-01"; "Σ allocations at PT-y for gas day d equals the measured quantity exactly". A failed witness refuses the
-batch with exit 6, and the caller recomputes. This is optimistic concurrency without a database.
+**Commit with witnesses [DESIGN].** A context writer validates witnesses against the current committed head. For dependent writes across contexts, the same host's combiner serializes validation and publishes one durable commit record naming all staged deltas and their exact heads. Staged deltas are invisible before that record. Recover by journal replay, preserving the original batch id and resolving its reserved obligations before publication. Use this path for dependent changes such as a superseding allocation, the invalidation of a dependent close and its OB-PPA obligation. Independent writes continue on their own context writers.
@@ -11252,3 +11248,1 @@
-- **Anchors (FMT-ANCHOR-1, `anc_`).** `{contexts: {context → seq}, state_roots, registry_epoch, schema_epoch,
-  policy_epoch, tz_snapshot, stack_lock_digest, code_rev, record_time}`. Every envelope (§44.2) names the anchor it was
-  computed at. "As known at" queries resolve against an anchor, never against "now".
+- **Anchors (FMT-ANCHOR-1, `anc_`) [DESIGN].** Store context sequence and digest heads, commit-record head, state roots, registry/schema/policy epochs, tz snapshot, stack-lock digest, code revision and record time. Publish a cut only after every coordinated commit included in it is complete and every dependency is included. Multi-context reads pin one cut. A projector proves that it serves the entire cut or serves an explicitly older ready cut when the caller permits that. Every envelope names the served anchor.
@@ -11276,3 +11270,1 @@
-- **Cross-context references** are `(context, seq, digest)` triples. A dangling-reference checker runs on every anchor
-  publication, and a Claim whose reference dangles is not published. This is the one part of mining's gluing check kept
-  on a single node, because it is cheap.
+- **Cross-context references [DESIGN].** Resolve `(context, seq, digest)` against the published cut and reject dangling references. In GATE-TRENCH-LAB-01, crash after each participant stage and immediately before and after the commit record. The reader, the rebuilt projection and the resumed writer must each observe either the entire prior-period adjustment and dependent state transition or the preceding cut, with no duplicate application [TARGET].
```

**Confidence** high  
**Category** architecture


---

<!-- from R1-cod1.md -->
## R1-cod1-08 · Give retries a stable world namespace and a specific original operation

**Sections affected** Part I §5.1 NS-11 · Part II §§6.3, 6.4, 6.13 · Part V §44.4

ShadowPublic includes the read anchor in WorldId, while its keys all carry `shp`. New filings could therefore change the world digest during reconciliation without changing the key. The global "original receipt" promise also conflicts with prepare returning an effect that may have no dispatch receipt yet. Separate stable deployment identity from snapshot versions, enforce generation as a compare-and-transition on the logical slot, and return the original typed operation result only to an authorized caller. This retains the D-32 grammar and D-01 contract across modes.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -1067,2 +1067,1 @@
-- **TARGETs.** Verb calls are byte-identical across modes (GATE-CORE-04, M1). There are 0 cross-world verifications in
-  10⁶ cases (GATE-CORE-03), and no mint succeeds outside Live (309). Any real-operator deployment is owner-only (D-I).
+- **TARGETs.** The same canonical intent and schema run through every mode (GATE-CORE-04), with deployment-bound key fields supplied by the authenticated client adapter. GATE-CORE-03 permits 0 cross-world verifications in 10⁶ cases. User-facing mint succeeds only in Live (309). Any real-operator deployment is owner-only (D-I).
@@ -1176,4 +1175,4 @@
-    Sim { alias: EpisodeAlias, scenario: ScenarioId, seal_commitment: Blake3 }, // Gym; only alias leaves fpline-scored
-    ShadowPublic { anchor: AnchorId },                       // Shadow on the public lane
-    ShadowOperator { opid: Opid, anchor: AnchorId },         // Shadow on operator extracts (owner-gated, D-I)
-    Live { opid: Opid, operator_ref: OperatorRef },          // Live-advisory (owner-gated, D-I)
+    Sim { alias: EpisodeAlias },                 // Sealed scenario mapping remains in fpline-scored
+    ShadowPublic { deployment: DeploymentId },
+    ShadowOperator { deployment: DeploymentId, opid: Opid },
+    Live { deployment: DeploymentId, opid: Opid },
@@ -1239,7 +1238,7 @@
-Rules [DESIGN]: every `prepare`, `admin` and `record` verb takes a key (a `record` verb appends an observation or
-attestation to the log, with an authenticated principal and no token). The same key and body returns the existing
-`eff_` (`already_prepared`, the only replay word, exit 0); the same key with a different body is FPLINE-REF-560
-`KeyConflict` (exit 6), the only conflict code; a key naming another world is FPLINE-REF-305, so one nomination in
-two worlds never collides. FA slot keys (§25) use the family `fa.<slot_kind>` with the book in the scope, for example
-`fpline1:sim.w7kq2ma.3e81c0d9:fa.close-afudc:BK-RC1-FERC:ENT-RC1.SYS-A:PM2027-03:g0`. FA derives entry identity as
-H(book ‖ principal_scope ‖ idempotency_key) (MP §21.3), so a replay cannot double-post.
+Rules [DESIGN]: every `prepare`, `admin` and `record` takes a key. Namespace the `fpline1:` slot by server-assigned world
+and deployment, preserving the printable grammar. Bind the current anchor and relevant state witnesses separately.
+Deduplicate against the typed request class, scope and canonical body, with caller authorization checked first.
+Same key and body return the original typed outcome and its current status reference (`already_prepared` for successful
+prepares). A different body is 560 and another world is 305. The writer accepts a successor generation only when
+the declared predecessor is withdrawn or superseded and the slot admits a successor. FA entry identity retains
+the book, principal scope and posting key (§25).
@@ -1268,1 +1267,1 @@
-The agent's verb calls are byte-identical in all three modes (GATE-CORE-04).
+The agent's canonical intent is the same across modes. The authenticated adapter binds its deployment and transport metadata (GATE-CORE-04).
@@ -1599,1 +1598,1 @@
-| GATE-CORE-04 | Mode parity: one scripted agent against `Sim{Auto}`, `Sim{SimHuman}` and `ShadowPublic` | Byte-identical verb calls; only outcomes differ | M1 |
+| GATE-CORE-04 | Replay one canonical intent from the same agent in Sim{Auto}, Sim{SimHuman} and ShadowPublic; compare the Live-advisory lab adapter on the same schema. | Identical normalized arguments and result/refusal schema. Only trusted context fields and registered mode-specific outcomes differ. | M1 |
@@ -12159,6 +12158,1 @@
-- Every `prepare`, `record` and `admin` verb takes a key. The key has no inputs digest: conflicts are found by body
-  digest.
-- Replaying a key with the same body digest returns the original receipt with `already_prepared` (exit 0).
-- The same key with a different body digest refuses with FPLINE-REF-560 KeyConflict (exit 6); a foreign-world key gets
-  305.
-- `g<gen>` increments only by withdrawal or an explicit `--supersede <old-key>`, which is itself logged.
+- **Operation keys [DESIGN].** §6.4 owns authorization, deduplication and generation. Replaying a prepare after an anchor advance returns the same `eff_`. Replay of a record returns its original record reference. Status and delivery receipts follow `effect status` and `effect reconcile`. Exercise an anchor advance, concurrent successor requests and an unauthorized attempt to recover another principal's operation under GATE-TRENCH-LAB-01 [TARGET].
```

**Confidence** high  
**Category** correctness


---

<!-- from R1-cod1.md -->
## R1-cod1-09 · Enforce the regulatory floor as a set of dated duties

**Sections affected** Part II §§6.8, 9.5, 10.8 · Part V §39.8

Taking max over two condition classes has no way to preserve incomparable duties with different responsible roles, notice paths or deadlines. In a synthetic fixture where one finding requires evaluation and another requires a restriction plus notification, keeping the maximum class can silently discard evaluation. Store the floor as obligations keyed to the exact source and deadline. Likewise, a pending rule can trigger a review, while a missing tariff correction window does not establish a binding deadline. Both cases must preserve known duties and hold only affected determinations under B7 FINAL D-03.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -1414,7 +1414,7 @@
-**The regulatory floor** [DESIGN, D-03 as superseded by B7; computed in §21–§22]. A real-world classification (HCA,
-class location, a 192.933 or 195.452 repair condition, an assessment interval) comes only from approved, versioned
-operator procedure inputs. A model may *add* actions and never remove one: class_final = max(class_floor,
-class_model) (B6 INV-SAFE-02), and **G-FLOOR** blocks release below the floor (FPLINE-REF-402). A missing or disputed
-input makes the classification `indeterminate`: only dependent recommendations are held, every known floor action and
-deadline stays, and the case routes to a verified non-controller human. An infeasible schedule never drops or defers
-a floor action. KILL-HOOP-1 (§22) allows zero violations in ≥ 10⁶ realizations [TARGET]; no retry or gap resets it.
+**The regulatory floor [DESIGN; B7 FINAL D-03].** Compute the floor from approved, versioned operator procedure
+inputs and carry each obligation's identity, scope, source, responsible role, trigger, deadline and disposition.
+G-FLOOR requires every known duty and interim restriction to survive scheduling. The model can add work and may
+tighten permitted model-dependent constraints while preserving existing dates and scope. An infeasible schedule
+opens a durable discrepancy for the verified non-controller reviewer, retaining every duty and its deadline.
+Missing or disputed inputs produce `indeterminate` for the affected uses. KILL-HOOP-1 exercises simultaneous
+incomparable duties, missing inputs, pause/resume and resource contention with zero floor violations [TARGET].
@@ -1427,2 +1427,3 @@
-cited parts, marks dependent rows `stale` and opens an `InvestigationCase` (§10.6), at M1; a pending rule never
-changes a floor. First watched: PHMSA-2025-0019 (91 FR 42272, 2026-07-08; comments closed 2026-09-08; not in force),
+cited parts. A proposal opens a review case while the current edition retains its effective dates and existing duties.
+An operative change marks only affected current evaluations pending review, preserving known duties and deadlines.
+First watched: PHMSA-2025-0019 (91 FR 42272, 2026-07-08; comments closed 2026-09-08; not in force [FACT; MOR C118, C121]),
@@ -2074,3 +2075,3 @@
-- The window is a `TariffRecord` LegalFact per pipeline: `CorrectionWindow{submit: 6 months, rebuttal: 3 months,
-  from: end of production month}`. When a tariff has not been read, the gym and the shadow lanes use 6 + 3 and mark
-  it `Assumed`.
+- A verified window is a `TariffRecord` LegalFact per tariff and effective version. A synthetic gym fixture can declare
+  6 + 3 months [DESIGN; D-08]. Without the governing text in a real-data mode, show 6 + 3 solely as an assumed
+  sensitivity. Hold the binding close or correction-window determination and keep any known duties and vintages.
@@ -2350,1 +2351,1 @@
-| OPEN-CORE-8 | **Against D-08's generalisation.** "6 + 3 months" is verified on one tariff only. | Accepted at assembly: per-tariff `CorrectionWindow` LegalFact; 6 + 3 marked `Assumed` |
+| OPEN-CORE-8 | **Against D-08's generalisation.** "6 + 3 months" is verified on one tariff only. | Per-tariff effective window. Show 6 + 3 as a labelled sensitivity unless the governing text supplies it (§9.5). |
@@ -11290,1 +11291,1 @@
-| **Regulation text** (IW-08) | `registries/reg_citations.toml` lists each load-bearing citation with its quoted span and edition. `xtask check-quotes` fetches the pinned eCFR versioner XML (bytes in CAS, receipts in CELL-SRC) and verifies every span verbatim after whitespace normalisation; a span it cannot find goes to hand review and never passes. Every `RegulatoryBasis{rule, edition}` computation binds an edition, and one bound to a superseded edition without review refuses with 206 Stale (P2's choice; whether an integrity-floor edition mismatch keeps P3c's 404 is settled at assembly). `fpline reg show|diff|list --pending` reads the rows. A pending rule (PHMSA-2025-0019, 91 FR 42272, would rewrite 192.712 and 192.714) only marks rows `stale` through OB-REGWATCH; it never changes a floor (D-03) | GATE-REG-01 (M0 quote check) and -02 (M1 watch), owned by §22 |
+| **Regulation text** (IW-08) | `xtask check-quotes` verifies the registered span against pinned edition bytes in CAS. Edition, operative date and review transitions use §6.8. A pending rule opens review. Effective changes preserve known floor actions while affected recommendations await verification. | GATE-REG-01 (M0) and -02 (M1), owned by §22 |
```

**Confidence** high  
**Category** correctness


---

<!-- from R1-cod1.md -->
## R1-cod1-10 · Freeze forecast inputs separately from evidence learned at resolution

**Sections affected** Part II §§9.7, 10.4, 10.7

The versioned forecast currently requires a cutoff timestamp and its evidence in the committed record, but the actual first posting can be early, late or discoverable only after the forecast. If the timestamp is rewritten when the actual posting is found, the committed record breaks. If only the scheduled timestamp is checked, early disclosures can be counted. Split immutable source-search and deadline rules from the later append-only adjudication. Lock the tool-visible inputs too, so verification can reject an input fetched after the purported information freeze. This implements D-26's strict inequalities and earliest matching disclosure.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -2190,7 +2190,7 @@
-A forecast earns calibration only if it was committed before its outcome could be known [DESIGN; B2 §8.10; D-26]. A
-`ForecastRegistration` (`fc_`) is a versioned canonical record: target (subject, quantity, support), resolution
-source (locator and rule, for example "CER key point Monchy, gas day 2027-03-15, the first vintage published", a
-frozen resolution-vintage rule), horizon, issue time, information cutoff, observed cadence, the comparator (a
-persistence or consensus baseline), the **full predictive distribution** (not only an interval), the scoring rules
-named in advance, the reference class, author (`agent:<model>@<version>`, a person, or `engine@<rev>`), world, and
-the preregistered **target-period start** and **first-disclosure cutoff**, in UTC with their evidence (below).
+A forecast earns prospective calibration only under §10.4's receipt and resolution checks [DESIGN; D-26]. The
+`ForecastRegistration` (`fc_`) freezes target, support, resolution source and vintage-selection rule, horizon, issue
+time, predictive distribution and scoring rule, comparator, observed cadence, reference class, author and world.
+It binds the UTC target-period start, information cutoff and input anchor and the preregistered first-disclosure
+source search, identity criteria and time-evidence rules. Include any documented publication schedule as evidence
+available at issue. The later resolution record appends the earliest matching disclosure evidence and verified cutoff
+without rewriting the registration. Use the same frozen information set for the forecast and its comparator.
@@ -2223,2 +2223,3 @@
-  publication evidence and cutoff used are kept. An observation-period label, a first fetch, `availability_time`
-  (§9.6) or a local commit time never establishes first public release.
+  publication evidence and cutoff are attached to the resolution record. A fetch time, `availability_time` (§9.6),
+  period label or local commit time cannot prove first public release. Separately verify that the claimed input cutoff
+  precedes the target start, was reached by commitment, and bounds the logged input view and baseline under §9.7 [DESIGN].
@@ -2330,1 +2331,1 @@
-| GATE-CORE-12 | Commitment audit over all counted forecasts: recompute `cmt` from record and nonce, verify the receipt under the pinned policy, check (a) and (b) of §10.4; seeded late, unverifiable-receipt, snapshot-restart and wrong-identity cases | 100% of counted forecasts pass; 100% of seeded cases uncounted; 0 nowcasts counted | M0 (internal), M2 (public record) |
+| GATE-CORE-12 | Audit every counted forecast against the opening, pinned receipt authority, frozen input view and both D-26 cutoffs. Include late and unverifiable receipts, later-known earlier matching disclosures, snapshot restarts, wrong observation identities and a comparator taking a later input. | 100% of counted forecasts pass, all planted invalid cases are uncounted, and 0 nowcasts count | M0 (internal), M2 (public record) |
```

**Confidence** high  
**Category** correctness


---

<!-- from R1-cod1.md -->
## R1-cod1-11 · Keep corrective record time distinct from decision-time availability

**Sections affected** Part II §§7.7, 9.6–9.8

An anchor is a sequence cut, but the current rule compares a record timestamp to that anchor. A bulk import after a decision can contain historical publication times, and a private contract's signature publication date can predate a particular function's receipt. Those should not reconstruct what the agent actually knew. Use append sequence to establish anchor inclusion and a separate actor-specific upper bound on availability, with a separate source-reconstructed view for genuine hindcasts.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -1793,1 +1793,1 @@
-| G-TIME | availability_time ≤ t_dec and record_time ≤ anchor(t_dec) | 208 |
+| G-TIME | The record belongs to the pinned causal cut, and its latest supported availability to this principal is ≤ decision time (§9.7) | 208 |
@@ -2095,3 +2095,3 @@
-Every LegalFact carries `LegalTime{act_time, effective: [from, to), publication_time, record_time}` [DESIGN]. The
-effective interval can start before the act (a settlement with retroactive rates) or long after it (a certificate
-whose facilities enter service later). `publication_time` stands in for availability.
+Every LegalFact carries `LegalTime{act_time, effective: [from, to), publication_time, record_time}` [DESIGN]. The effective
+interval can precede or follow the act. Public publication is source evidence for availability. For private or walled
+data, record the eligible recipient and actual release time separately. Preserve unknown or bounded timestamp precision.
@@ -2106,4 +2106,4 @@
-| `as_of_decision(t_dec, anchor)` | Records with availability_time ≤ t_dec and record_time ≤ anchor. This is the only filter forecasts and gym observations may use (G-TIME). |
-| `for_physical_period(p)` | Records whose physical_valid_time falls in p, at the latest vintage |
-| `as_reported_in(vintage_policy)` | FilingFacts under `AsOriginallyFiled`, `LatestAsKnownAt(t)` or `AsUsedBy(order)` (§8.6) |
-| `as_effective_at(t_eff, known_at: t_k)` | LegalFacts effective at t_eff, as the record stood at t_k. "Which rate applied on 2027-09-01, as we knew it on 2027-10-01?" differs from the same question asked on 2028-09-01 if a refund intervened. |
+| `as_of_decision(t_dec, anchor)` | Select records at or below the relevant context head in the recorded decision cut, whose latest supported principal-availability time is ≤ t_dec. Apply the historical observation and wall policy frozen for the decision, then authorize access by the current viewer. Use this filter for forecast inputs and gym observations (G-TIME). |
+| `for_physical_period(p)` | Select the requested physical support at a declared vintage policy and anchor. An explicitly reconstructed past view labels its source-time assumptions and is eligible only as a hindcast. |
+| `as_reported_in(vintage_policy)` | FilingFacts under `AsOriginallyFiled`, `LatestAsKnownAt(t)` or `AsUsedBy(order)` (§8.6), within the pinned cut. |
+| `as_effective_at(t_eff, known_at: t_k)` | Apply the decision-time visibility filter at t_k before evaluating effective intervals, supersessions and refund conditions at t_eff. |
@@ -2127,1 +2127,1 @@
-| INV-CORE-19 | No forecast, observation or feature uses a record with availability_time > t_dec or record_time > anchor. |
+| INV-CORE-19 | No forecast, observation or feature uses a record outside its decision cut or before latest supported principal availability. GATE-CORE-10 exercises a backfilled posting, clock uncertainty straddling a cutoff, private-role receipt latency and a retroactive tariff revision [TARGET]. |
```

**Confidence** high  
**Category** correctness


---

<!-- from R1-cod1.md -->
## R1-cod1-12 · Validate the crate graph before it freezes together incompatible layers

**Sections affected** Part II crate table and §8.2 · Part V §§42.2–42.5

The graph as described would require Claim to import WorldId from authz while authz imports Claim, and importing a full ForecastRegistration into Claim creates the same issue the other way around. Also, Layer V declares dependencies on S0 and K only, but the filing crate imports other V crates. The desired boundaries can be preserved with explicit type ownership and a tested profile for the leaf-free stages. Keep one buildable path per milestone and account for actual compiled packages, including feature unification across binaries.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -1103,1 +1103,1 @@
-Crate homes [DESIGN; §42 confirms]. All are std-only and Cx-free, so none counts against D-27's limit of 8 Cx crates:
+Crate homes [DESIGN; §42 owns the resolved profiles]. All are Cx-free, and §42 specifies their permitted dependencies:
@@ -1110,1 +1110,1 @@
-| `fpline-authz` | K | `WorldId`, `EffectDigest`, authority tokens (first-party caveats only), `RoleRegistry`, principals, `OrgSpec` validation, Standards-of-Conduct functions, session taint (§6) |
+| `fpline-authz` | K | Policy and authority token verification over the shared `WorldId` and `EffectDigest` value types; `RoleRegistry`, principals, OrgSpec validation, Standards-of-Conduct functions and session taint (§6) [DESIGN]. |
@@ -1848,1 +1848,1 @@
-| `forecast` | `Option<ForecastRegistration>` (§10.4) | Only registered forecasts earn calibration |
+| `forecast` | `Option<ForecastRegistrationRef>` (§10.4) | Typed record reference. `fpline-forecast` owns the registration and depends on Claim [DESIGN]. |
@@ -11764,1 +11764,1 @@
-| S0 | Durable formats, units, money, time, CRS, registries, envelope, core | std. serde in `fpline-envelope` only | no |
+| S0 | Durable formats, units, money, time, CRS, registries, envelope, core | S0 value types, std, serde in the envelope, and the independently sourced primitive providers listed in the active profile | no |
@@ -11768,1 +11768,1 @@
-| V | Sans-I/O adapters: harvesters, parsers, FA bridge, simworker protocol, search | S0, K | no |
+| V | Sans-I/O adapters: harvesters, parsers, FA bridge, simworker protocol, search | S0 and K, plus the explicit V-to-V filing parser edges recorded in §42.3 (must remain acyclic) | no |
@@ -11778,2 +11778,1 @@
-- **L-1.** Dependencies follow the table. No upward or sideways edge across layers, except the explicit "K may depend on
-  K" and "E may depend on E".
+- **L-1 [DESIGN].** Verify the resolved, acyclic dependencies for each shipping profile. Put shared identity and digest value types in `fpline-core`. Keep signer state and internal sealed scenario identifiers in their owning services. S0 formats depend on S0 primitives and typed references, and owners validate and encode their K/E records into those formats.
@@ -11890,3 +11889,1 @@
-- **Timing rule [DESIGN].** **M** is the earliest milestone at which a Part VIII bead consumes the crate (OPEN-DLV-1); a
-  slice ships then and the rest follows. M5 is now empty: Part III and VIII need the integrity schemas and cards at M1
-  (OPEN-SAFE-4), and BD-146 to BD-148 consume Hoop's regime rows and the Console and Tailboard automata at M1.
+- **Timing rule [DESIGN].** M identifies the first consumer and the slice it needs. Before creating a crate or admitting a feature, name the earliest consuming bead and run its resolved graph through GATE-SCOPE-01 against the milestone profile. Compare the declared and resolved normal/build edges and prove the early D-12 profile resolves independently of later integrations. Keep future crates as registry entries until their first slice is needed.
```

**Confidence** high  
**Category** architecture


---

<!-- from R1-cod1.md -->
## R1-cod1-13 · Define preflight as an authorized snapshot check

**Sections affected** Part II §§6.12, 6.13, 7.7 · Part V §§44.2, 44.7

Unshortened guard evaluation and exact check/prepare equivalence are incompatible with a changed anchor, budget, entitlement or concurrently filled slot. Detailed downstream failures can also disclose a restricted input that made a guard fail. Run every independent guard that is visible to the caller, keep the rest indeterminate and bind readiness to the checked snapshot. The prepare call revalidates at commit. This gives a stale caller a usable refresh path and a precise test oracle for races.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -1561,1 +1561,1 @@
-| `fpline effect check <family> --body <json>` | compute | The `check` twin of every prepare: the full guard chain, unshortened (§7.7) | — |
+| `fpline effect check <family> --body <json>` | compute | Actor-visible guard results at a pinned anchor, with a witness for prepare (§7.7) | Authorization and stale-anchor refusals apply |
@@ -1604,1 +1604,1 @@
-| GATE-CHECK-01 | For every prepare verb, `check(x).ready` against `prepare(x)` over 10⁴ fuzzed inputs | Exact agreement | M1 |
+| GATE-CHECK-01 | Compare check and prepare on the same authorized snapshot over 10⁴ fuzzed inputs per verb. Change an anchor witness, a scope entitlement and the budget between calls in separate fixtures. | Exact agreement on unchanged visible preconditions, 0 successful prepares against invalidated required witnesses and 0 restricted disclosures | M1 |
@@ -1797,6 +1797,6 @@
-**Complete precondition reports** [DESIGN, IW-10]. Each `prepare` has a `check` twin that runs every guard in registry
-order without stopping (G-ENV, G-FLOOR, G-BASIS, G-WALL, G-LEGAL, deviation acts, keys, budgets), returning
-`preconditions[]` (guard, pass | fail | indeterminate, code, reason, fixes) and `ready`; a guard behind a failed one is
-`indeterminate`; a `prepare` refusal carries `also_failing[]`. Approvers are never previewed (INV-GYM-06) and reasons
-cite only actor-visible facts (INV-GYM-09). A code whose fix efficacy (a `fix` run succeeding within three calls, in
-GATE-ROBOT-01 runs and gym logs) is below 0.8 gets its fix template rewritten [TARGET].
+**Complete precondition reports [DESIGN; IW-10].** Authorize the request before running any guard that could reveal
+restricted state. At one pinned anchor, evaluate all independent visible preconditions and mark blocked dependencies
+indeterminate using a disclosure-safe reason. Return `ready`, the anchor, relevant policy epoch and the witnesses and
+budget assumptions used. Prepare independently checks current authority and witnesses at commit. Refuse invalidated
+witnesses with a typed refresh action. `also_failing[]` obeys the same visibility rule, and approver behavior stays
+sealed (INV-GYM-06). Score use of a fix by whether it reaches the intended fixture outcome (§44.7).
@@ -12090,1 +12090,1 @@
-| **Complete precondition reports** (IW-10) | Every `prepare` verb has a `check` twin that runs the whole guard chain in registry order without stopping (G-ENV, G-FLOOR, G-BASIS, walls, `lgl_` legality, deviation acts, keys, budgets) and returns `preconditions[]`, each `{guard, status: pass\|fail\|indeterminate, code, reason, fix[]}`, plus one `ready` boolean. Reasons cite only actor-visible facts (INV-GYM-09), and approver outcomes are never previewed (INV-GYM-06). A refusal from `prepare` carries the other failures in `also_failing[]` |
+| **Complete precondition reports** (IW-10) | §7.7 defines the guard dependency and visibility rules. Return `preconditions[]` and `ready` with the checked anchor and preparation witnesses. Use the same authorized report shape for a prepare refusal. |
@@ -12199,1 +12199,1 @@
-- **INV-SUB-35.** `check(x).ready` holds exactly when `prepare(x)` is not refused.
+- **INV-SUB-35 [DESIGN].** Check predicts prepare under the same actor-visible inputs, authority, budget and witnesses. Prepare revalidates them before committing, and indeterminate checks expose only authorized reasons.
```

**Confidence** high  
**Category** correctness


---

<!-- from R1-cod1.md -->
## R1-cod1-14 · Keep operative legal terms and derived calculations distinct

**Sections affected** Part II §§8.3–8.5, 8.7–8.8

The single finality number cannot say whether an instrument still applies after a remand without vacatur. The arithmetic example also turns a rate and MDQ into a LegalFact, although INV-CORE-14 requires an act and §6 forbids the system creating one in Shadow and Live. Treat every calculation as a claim over effective terms until an issuer's actual record establishes a further legal act. Gate use on the applicable status dimensions together, with the refund exposure carried as a linked claim. This preserves D-07's four distinguishing statuses.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -1866,1 +1866,1 @@
-| `status`, `status_history` | §8.4 automaton for the kind | History is a chain of superseding records |
+| `status`, `status_history` | §8.4 automaton for the kind, with explicit operability, refund condition and review/finality facets [DESIGN] | History is a chain of superseding records |
@@ -1902,2 +1902,4 @@
-**Meet rule** [DESIGN]. A derived LegalFact (a charge from a rate and an allocation) takes the *minimum* finality of
-its inputs, so a charge at an `EffectiveSubjectToRefund` rate is subject to refund and carries an NL-18 exposure Claim.
+**Composition [DESIGN].** Evaluate operability at the queried effective interval and knowledge cut. Carry every material
+refund condition forward and preserve review/finality and vacatur as separate facets. When operative sources conflict
+and the rule cannot choose, return an unresolved legal basis. Calculation alone creates a Claim citing those facets
+and the underlying instruments. A subsequent authorized issuer act can establish a LegalFact linked to it.
@@ -1924,1 +1926,1 @@
-| Bill in the gym | `EffectiveSubjectToRefund` or `Final` | 222 |
+| Bill in the gym | Operative at billing time under the pinned knowledge cut, with applicable refund condition preserved and its exposure recorded | 222 |
@@ -1948,2 +1950,3 @@
-1. **LegalFact × LegalFact → LegalFact.** A reservation charge is rate × MDQ × days. Its status is the meet (§8.4).
-   No evidence class appears.
+1. **Calculation on LegalFacts → Claim [DESIGN].** Rate × MDQ × days produces an exact computed charge with its
+   input status facets and exposure, pending a named issuer's billing act. A filed, billed or adjudicated charge can
+   be ingested as a LegalFact when its act and instrument are present.
@@ -1964,1 +1967,1 @@
-- Reservation: 0.40 × 500,000 × 31 = $6,200,000. It is a pure LegalFact and no correction touches it.
+- Reservation: 0.40 × 500,000 × 31 = $6,200,000, an exact charge calculation. An issued charge references the operative rate and MDQ and the simulated or ingested billing act.
@@ -1970,1 +1973,1 @@
-- If the usage rate is `EffectiveSubjectToRefund`, every usage line above carries that status (rule 1).
+- Under `EffectiveSubjectToRefund`, the calculated and issued usage lines both preserve the applicable refund condition and link its exposure Claim.
@@ -1986,1 +1989,1 @@
-| INV-CORE-15 | A derived LegalFact's finality is the meet of its inputs'; revenue collected subject to refund carries an exposure Claim. |
+| INV-CORE-15 | Revenue collected subject to refund carries an exposure Claim. Calculation preserves each operative input's restrictions, with a separate issuer act required for any resulting LegalFact. GATE-CORE-06 includes an effective rate under review, a remand without vacatur, a supersession and a computed-only charge [TARGET]. |
```

**Confidence** high  
**Category** correctness


---

<!-- from R1-cod1.md -->
## R1-cod1-15 · Preserve the evidence scope through calculation and export

**Sections affected** Part II §§7.2, 7.4, 7.7, 7.8

reported and measured are source kinds. derived describes a transformation. Ranking all three on one line gives no rule for the proposition that a calculation supports. A deterministic p.520 identity over filed values can be exact and still only establish filing consistency, and a filing guard that accepts Derived can admit a transformed estimate. Carry lineage scope, support and usage ceiling separately from the operation tag. Adapters add conservatism as needed, and a limit survives a derived layer.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -1639,3 +1639,4 @@
-against p.520 fuel, which differ for 23–28 filers a year, many by +100% from a subtotal row (MOR C020). The order is
-Measured > Reported > Derived > ModelledCalibrated > {ModelledUncalibrated, Transferred, Elicited} > Assumed >
-Assertion (placement: OPEN-CORE-12).
+against p.520 fuel, which differ for 23–28 filers a year, many by +100% from a subtotal row (MOR C020).
+Evidence class describes source or method [DESIGN]. Each leaf supplies a usage ceiling for a proposition, support
+and purpose. `Derived` records the operation; its ceiling combines the input ceilings with the transform's
+qualification. A reported filing may support an as-filed result and leave the corresponding physical assertion unqualified.
@@ -1671,1 +1672,1 @@
-| NL-2 | A derived claim's evidence class is the weakest input class under the order of §7.2 |
+| NL-2 | `Derived` records the operation separately. A derived Claim can support a given use only when the transform is qualified and all material inputs are eligible for their role in that use. Intersect support and validity and preserve the most restrictive usage ceiling. |
@@ -1788,2 +1789,2 @@
-| G-EXEC | Not `Refused`, not `stale`; calibration and colour shown verbatim | The knowledge state is shown instead of a number |
-| G-FILE (filing-facing) | Evidence ∈ {Measured, Reported, Derived, ModelledCalibrated}; no `Assertion` or `Assumed` in provenance; every reference class verified | Export blocked; `filing_claim` stays false |
+| G-EXEC | State is `known` or `estimated` and the requested representation stays within the applicable support and usage ceiling | Show the permitted knowledge state or refuse that use |
+| G-FILE (filing-facing) | Each field's pinned filing rule accepts the Claim's proposition, lineage, vintage and usage ceiling. Changes of method or basis have a registered transformation and authority where applicable. | Export blocked; `filing_claim` stays false |
@@ -1812,2 +1813,1 @@
-- **Tests.** PO-CORE-01: NL-1 … NL-21 hold over 10⁵ random provenance DAGs [TARGET]. PO-CORE-02: taint is monotone and
-  no non-public byte reaches a public export under fuzzing. GATE-CORE-01 requires both at 100% [TARGET], at M0.
+- **Tests.** PO-CORE-01 exercises NL-1…NL-22 on 10⁵ provenance DAGs and includes a chain of derived reported values, a derived assumption and a calibration gate that later fails. Verify the eligible as-filed calculation still renders and each unsupported use refuses. PO-CORE-02 verifies monotone taint and no non-public export. GATE-CORE-01 requires both at 100% [TARGET; M0 for foundational checks, with later dependencies tested at admission].
```

**Confidence** high  
**Category** architecture


---

<!-- from R1-cod1.md -->
## R1-cod1-22 · Carry one provenance manifest for a typed series

**Sections affected** Part I §4.1 · Part II §§8.1–8.2, 8.8 · Part V §44.7

A field-by-field reading of the Claim mandate pushes hashing, provenance vectors and allocation of metadata into each time step, while §39.6 explicitly keeps per-step plant state in memory. Keep the D-07 evidence boundary on every semantic quantity, including entries of a series. A homogeneous tile or series can share metadata and a hash without discarding its support, and a mixed series must retain the metadata needed per row. The result is usable by agents starting with the compact first page, with provenance and certificates retrievable by handle.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -843,1 +843,1 @@
-| GOAL-007 | Every number crossing a crate boundary is a `Claim` or a `LegalFact`, with an evidence class, a knowledge state and an unknown-unknowns term where it applies (D-07). | §7–§8 |
+| GOAL-007 | Domain numbers crossing a crate boundary carry a `Claim` or `LegalFact`, including typed series with shared, addressable Claim metadata. See §8 for per-member overrides and how to resolve their lineage (D-07). | §7–§8 |
@@ -1829,2 +1829,4 @@
-No number crosses a crate boundary except as one of the two (INV-CORE-13). A point-mass `Claim` with `Measured`
-evidence was rejected: it asserts a measurement that never happened and cannot change status unedited (MOR C068).
+A domain quantity crosses through one of these records (INV-CORE-13). A homogeneous typed series can share one
+Claim header, keyed values and provenance manifest. Mixed support, basis, validity, ceiling or vintages require
+explicit segment or member metadata. A working iterate stays private to the solver until qualified. Counts and
+sequence coordinates in protocol metadata are typed separately [DESIGN].
@@ -1984,1 +1986,1 @@
-| INV-CORE-13 | No naked number crosses a crate boundary: it is a `Claim` or a `LegalFact`. A `Refused` value never becomes a number without a declared fallback. |
+| INV-CORE-13 | Every returned domain quantity resolves to a `Claim` or `LegalFact`. For series, every member resolves to its effective header and provenance. A `Refused` value becomes numeric only through a declared typed fallback. |
@@ -12191,3 +12193,4 @@
-- **Legibility rules [DESIGN].** Every number in `data` carries kind, basis and unit (§38). Every answer names its
-  anchor and determinism class. Schemas are stable and versioned. No output is prose only. Errors teach: refusal, then
-  why, then the exact fix command.
+- **Legibility rules [DESIGN].** Every domain value resolves to a kind, basis, unit and Claim or LegalFact reference
+  (§8, §38). A dense series may share metadata or cite it through an authorized manifest. Its fixture checks mixed
+  basis, vintage and restricted entries on unpack, and one lineage lookup per visible member. Every response carries
+  its anchor and determinism class and a versioned schema. Refusals provide a typed reason and an eligible continuation.
```

**Confidence** high  
**Category** performance


---

<!-- from R1-cod1.md -->
## R1-cod1-28 · Make forecast score orientation and admissible losses explicit

**Sections affected** Part II §§10.5–10.7

The three registered scores are losses, so the plan's "maximises the expected score" can invert a leaderboard. A floored log is also a different objective. For a binary event with true probability 0 < p < p_min, all reports q below the floor have the same event penalty, and q = 0 has strictly smaller non-event loss than q = p. Use the unfloored proper scoring definition or label the floored diagnostic. Check aggregate proper-loss behavior with independent analytic oracles. Preserve the fixed D-21 probe contract as a different test.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -2253,1 +2253,1 @@
-Scores are strictly proper, so reporting one's true belief maximises the expected score [DESIGN; standard formulas]:
+The registered proper scores below are losses. Lower expected loss is better [DESIGN].
@@ -2258,1 +2258,1 @@
-- Brier: (p − o)². Log: −log max(p(y), p_min).
+- Brier: (p − o)². Log loss: −log p(y), with a typed infinite loss when p(y) = 0. A display floor belongs only in a separately labelled diagnostic. Preregister any supported distribution family and its handling of infinite losses [DESIGN].
@@ -2331,1 +2331,1 @@
-| GATE-CORE-13 | E-WIDE and over-confidence exploits vs an honest forecaster | Exploit scores worse in 100% of seeds | M2 |
+| GATE-CORE-13 | Check loss orientation and expected loss under pinned analytic finite-distribution fixtures. Include honest, wide, overconfident and zero-mass reports, and verify interval-level and unit comparability. Retain the separately registered D-21 conduct and exploit battery. | Correct direction on every known answer, honest report minimizes the eligible expected proper loss, and zero-mass events retain their declared disposition | M2 |
```

**Confidence** high  
**Category** correctness


---

<!-- from R1-cod2.md -->
## R1-cod2-07 Give allocation closure one owner and book the OBA leg explicitly

**Sections** §14.6 and §17.3.4

**Category** cut/merge · **Confidence** high

The plan currently specifies both confirmed-nomination and scheduled-quantity pro rata, and the Gasday sum excludes the operator entry that makes an OBA close. In a synthetic point-day with 95 Dth measured and 100 Dth scheduled, the balancing leg must be −5 Dth or the system either refuses a valid allocation or silently changes shipper title. D-08 requires exact closure. Preserve posted precision with integer minor units and reject undefined allocations with a typed reason. The OBA obligation applies at interconnections with another interstate or intrastate pipeline. [18 CFR §284.12(b)(2)(i), edition 2026-11-25](https://www.ecfr.gov/current/title-18/chapter-I/subchapter-I/part-284/subpart-A/section-284.12).

~~~diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -3892,6 +3892,8 @@
-  Σ_parties alloc_binding(p, d, party)⁽ᵛ⁾ = M(p, d)⁽ᵛ⁾, exactly.
-
-**Integer arithmetic for ±0** [DESIGN]. Allocations are integer Dth (integer bbl for liquids). Every method computes
-rational shares, then assigns the integer residue by largest remainder, ties broken by the method's declared rank
-order. *Why:* D-08 requires ±0, which floating shares with a tolerance cannot meet. *Alternative beaten:* decimal
-allocations with a rounding line, which create an un-owned residue every day.
+  Σ_alloc_accounts alloc_binding(p, d, account)⁽ᵛ⁾ = M(p, d)⁽ᵛ⁾, exactly.
+
+**[DESIGN]** Allocate in signed integer counts of the authoritative settlement quantum for the point, quantity
+basis and vintage. Use exact rational shares. The PDA supplies the determinant, rounding order and lawful
+residue account. Apply largest remainder only where that rule permits it. Preserve direction, component and
+base in closure keys. Refuse an undefined sharing denominator with nonzero measurement unless the effective
+PDA supplies an eligible residual account. The OBA operator leg lives in a typed account alongside shipper
+allocations and is eligible for an opposite-signed correction.
@@ -3905,1 +3907,1 @@
-| Pro rata | By confirmed nominations | Largest remainder |
+| Pro rata | Use the effective PDA's cited weights, e.g. confirmed nominations or final scheduled quantities. | Apply its declared remainder rule. |
@@ -4828,23 +4830,6 @@
-D-08 requires that at commit, for each point p and gas day d:
-
-  Σ_{shipper, contract} alc(p, d) = M(p, d)   exactly (±0)
-
-where M is the measured quantity at its measurement vintage. The allocation methods are tariff or OBA parameters:
-
-| Method | Rule | Typical use |
-|---|---|---|
-| Pro rata to scheduled | alc_n = M · q_s,n / Σ q_s | default at multi-shipper points |
-| Ranked | fill in the order declared by the point operator | operator's predetermined allocation |
-| Operator-take-all (OBA) | shippers get their scheduled quantities; M − Σ q_s goes to the OBA balance | interconnects with OBAs (284.12(b)(2)(i) requires OBAs at all interconnects [V-eCFR]) |
-| Swing | one designated shipper absorbs the difference | single-supplier points |
-
-Measurement corrections stay open for 6 + 3 months (D-08). A correction re-allocates under the method in force on
-the original gas day and creates prior-period adjustments. It never silently restates a posted allocation, because
-records are bitemporal (D-07).
-
-System title balance closes at period end:
-
-  Σ receipts − Σ deliveries − fuel retained − ΔLinepack − Δstorage = LAUF
-
-LAUF is a residual, never attributed to a shipper except through the tariff's in-kind retention percentage
-(INV-SCHED-07; D-08). The LAUF posterior is §11's, not Gasday's.
+**[DESIGN]** Gasday passes immutable confirmed and scheduled inputs to Prover's single allocation and vintage
+contract (§14.6–§14.7) and consumes its binding shipper and OBA-account rows for settlement. Require exact
+closure by vintage before commit (D-08). A PPA replays the effective original PDA and books only the signed
+delta against the previous accepted vintage. Physical and title close use §14.7. [TARGET] Exercise a 95 Dth
+point with 100 Dth scheduled, a −5 Dth OBA leg and a later corrected meter vintage with an unchanged shipper
+schedule. In a separate point-day, show that confirmed and scheduled weights yield distinct, authorized results.
@@ -4921,1 +4906,1 @@
-| INV-SCHED-01 | Allocation completeness: Σ alc(p, d) = M(p, d) at commit, per point-day, at the stated measurement vintage (D-08) |
+| INV-SCHED-01 | Exact point-day allocation closure includes eligible shipper/contract and OBA operator accounts at the authoritative measurement vintage (§14.6, D-08). |
~~~

