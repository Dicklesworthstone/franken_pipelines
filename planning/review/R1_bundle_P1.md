# Round 1 items routed to P1

<!-- from R1-cc2.md -->
## R1-cc2-01 — WorkflowCards: the company's recurring work, end to end

- **Sections:** §0.3, new §5.3, §44.3 (verb table and reader-surface table), §44.7, §52.3.
- **Category:** feature, architecture. **Confidence:** medium.

**Analysis.** The owner's goal is that agents run whole pipeline companies, end to end. The plan has the parts for
that:
- eight decision records (D-41);
- a verb registry;
- QuestionCards (IW-03), each of which answers one question;
- North-Star narratives (§5.1);
- one company-scale track, TRK-CEO-01, at M6.

Nothing in the plan states how a company's recurring work is chained:
- which record a trigger opens;
- which verbs follow, in what order and under which principal;
- which clocks run;
- where the release points sit;
- which records close the chain.

So no gate tests that a rate event can be carried from its trigger to settlement, or an ILI finding from the field to
the regulatory filing. Today the first test of a full chain is TRK-CEO-01 at M6, about month 36, where a broken link
is the most expensive to find.

Writing the chains out exposes gaps in the plan itself. I wrote nine. Three steps had no home in the plan:
- the integrity-spend-to-recovery link (R1-cc2-04);
- a ranked agenda (R1-cc2-05);
- the §4 rate-filing and §7(c) certificate-application renderers (R1-cc2-10).

A WorkflowCard is data, like a QuestionCard. It adds no verb, effect family, authority or decision record; it
sequences the D-41 records, so it is not a universal DecisionCard (NONGOAL-007). Its run state (`wfr_`) is a
projection of the authority log, not a new authority object. GATE-WF-01 runs every card on scripted controllers only,
so it spends no LLM tokens and nothing from the D-21 cap. GATE-ROBOT-02 extends BET-08's legibility test from single
questions to multi-step work.

Four cards depend on other changes in this file:
- WF-01 uses the agenda (R1-cc2-05).
- WF-02, WF-05 and WF-09 use the new filing drafts (R1-cc2-10).
- WF-03 uses `rcl_` (R1-cc2-04).
- WF-09 uses SCN-DECLINE-01 (R1-cc2-13).

If any of those is rejected, its step stays a recorded effect with no rendered draft, and the card still runs.

**How it could fail.** The cards could harden into a fixed playbook that agents follow instead of deciding. Two rules
guard against that: a card fixes the order of records and the clocks, never which alternative is chosen, and the
gym's scoring is unchanged.

```diff
@@ §0.3, the prefix table (line 174) @@
 | `SCN-` | Scenario family (gym) | `TRK-` | Gym task track |
+| `WF-` | Company workflow card (§5.3; `registries/workflows.toml`) | `Q-` | Reader question card (§3; `registries/questions.toml`) |
@@ §5.2, end; insert §5.3 before Part II (after line 1094) @@
 `OPEN-GYM-LONG-CONFIRM`, `OPEN-GYM-STAT-1`, `OPEN-CONTROLLER-ADVISORY`, `OPEN-VIKING-HEAT`, `OPEN-SYS-GAS-2-FALLBACK`
 and `OPEN-HYD-6`.
+
+### 5.3 End-to-end company workflows (WorkflowCards)
+
+A company is run through recurring chains of work, not single decisions. Each chain below is a `WorkflowCard` in
+`registries/workflows.toml` [DESIGN]. A card holds:
+- the trigger kinds that open it;
+- ordered steps, each giving the registry verb and its slot bindings, the principal role that runs it, the D-41 record
+  it opens or closes, and the source of its clock;
+- its release points;
+- the records that close it;
+- its null path, meaning the delegated controller or null policy that runs a step when no agent holds the tier (§30.4);
+- its milestone and fixture.
+
+| WF | Workflow | Trigger | Chain, in order | Principals | Closes with | Runnable from |
+|---|---|---|---|---|---|---|
+| WF-01 | A quarter in the life | Quarter-start anchor | `company show --brief` → `company agenda` → weekly C-tier work (posting and `stp_`, credit) → monthly `books close` and cash-out → `rcd_` for every expiry or ROFR window in the next 12 months → the `red_` screen at quarter end → Form 3-Q draft → Report memos to the chair [DESIGN] | TF commercial, TF rates, controller, chair | `drf_` 3-Q and its `dsa_` (in G a `SimAct`); a closed period; memos | M2, RegCo [TARGET] |
+| WF-02 | Rate event, trigger to settlement | DC-R1's earned-return threshold, a §5 order or complaint, a settlement comeback date, or the 1 July index | `red_` → CosShadow interval (§19.7.1) → test period (154.303) → cost of service and rate design → §4 filing-package draft (§28.2) → suspension, then effective subject to refund → settlement with the shipper personas, or hearing → `rfd_` refunds with interest (154.501) → compliance filing → a `Settled` `RC-` state whose moratorium end becomes a `pev_` (§19.6) [DESIGN] | TF rates, chair; regulator and shipper personas in G | `red_` outcome; the `RC-` record's final or settled state; `rfd_`; `dsa_` | M2 with the filing package as a recorded effect; M4 with its rendered draft [TARGET] |
+| WF-03 | Integrity finding to recovery | An ILI report or a discovery clock (192.933, 195.452) | Pigtrap and Girth evidence → Hoop floor actions (DC-L1; add-only, D-03) → `igp_` → `cpg_` funding → the capitalize-or-expense split (§25) → `rcl_` RecoveryLink (§19.7.3) → PHMSA annual-report draft → the next `red_` carries the spend [DESIGN] | TF integrity, controller, TF rates | `igp_`; `rcl_`; `drf_`; postings | M4, after GATE-HOOP-GEN-01/-02 [TARGET] |
+| WF-04 | Expiry to recontract | A `pev_` expiry, ROFR or evergreen window (§16.4) | B4 position events → turnback forecast → `rcd_` → ROFR match (284.221(d)) → `stp_` for unsold capacity → the posted customer index (284.13(c)) [DESIGN] | TF commercial | `rcd_`; capacity-right updates | M2 fixture; M4 case book [TARGET] |
+| WF-05 | Open season to in service | `SCN-OSN-01`, or an `xop_` candidate in `cpg_` | `oss_` stages → precedent agreements → §7(c) application draft (§28.2) → regime chain to certificate (`rgc_`) → `fid_` → construction draws in `cpg_` → in service and initial rates in `red_` [DESIGN] | TF commercial, capital, chair | `oss_`; `fid_`; `rgc_`; `dsa_` | M4 [TARGET] |
+| WF-06 | Cold snap to crediting | `SCN-COLD-01/-02`, or an OFO trigger in the tariff | OFO (DC-O3 unless test T4 exposes tier O) → critical notices → force majeure and reservation-crediting decisions → penalty pass-through (§17.3.6) → imbalance cash-out → the post-event complaint hazard in `red_` [DESIGN] | TF scheduling or DC-O1–O5, TF commercial, TF rates | Notices; crediting records; the hazard update | M4, NS-04 [TARGET] |
+| WF-07 | Acquisition to integration | `SCN-MNA-01`, a marketed asset, or a board directive | `aqc_` frozen at announcement with its `cbr_` → the diligence twin and its gap list → `acq_` → financing in `cpg_` → close → integration: crosswalk merge (§48), books merge (§25), `company diff` [DESIGN] | Capital, chair, controller | `acq_`; `aqc_`; the merged `cbr_` | M4 [TARGET] |
+| WF-08 | Annual filing season | The Stamp calendar (§28.2) and the 1 July index | `stamp calendar show` → the year's close → each renderer's `stamp draft prepare` → edit checks and gap lists → release → `dsa_` [DESIGN] | Controller, TF rates, TF integrity | One `drf_` and one `dsa_` per form | M2 for Form 2 and 6 drafts; M3 [TARGET] |
+| WF-09 | Decline to idle, convert or abandon | `SCN-DECLINE-01` draws, an uneconomic segment, or a conversion offer | `abn_` → §7(b) application draft → ARO in Ledger → depreciation and economic-life proposal in the next `red_` → affected contracts in `rcd_` [DESIGN] | Capital, TF rates, TF commercial | `abn_`; `red_`; ARO postings | M4 [TARGET] |
+
+Rules [DESIGN]:
+- A card adds no verb, effect family, authority or decision record; it orders the D-41 records and their clocks. It
+  is not a universal DecisionCard (NONGOAL-007), and it never fixes which alternative a step chooses.
+- `fpline workflow run <WF-id>` behaves like `question run`. It runs the read and compute steps, stops at the first
+  `prepare` step and returns that step as `next_action`.
+- A `WorkflowRun` (`wfr_`) is a projection of the authority log keyed by (WF-id, trigger record). It shows the done,
+  pending and blocked steps and the clocks still running, and it is never an authority object. In the gym it is built
+  from BeliefWorld only.
+- TRK-CEO-01 episodes are compositions of these cards. Scoring is unchanged (D-21, D-41).
+- GATE-WF-01 and GATE-ROBOT-02 (§52.3) test the cards.
@@ §44.3, verb table, after the `question` row (line 12130) @@
 | `fpline question list [--reader] [--milestone] [--match]`; `question show <Q-id>`; then `question run <Q-id> --<slot> <value>` | read; compute | none | GSL | §44.3 (IW-03); rows §3 | M0 |
+| `fpline workflow list [--milestone] [--reader]`; `workflow show <WF-id>`; then `workflow run <WF-id> --trigger <record>` | read; compute | none | GSL | §5.3, §44.3 | M2 |
@@ §44.3, reader-surface table, after the QuestionCards row (line 12145) @@
 | **Reader questions** (IW-03) | `registries/questions.toml` holds `QuestionCard`s: reader, question with typed slots, modes, a recipe of registry verbs with slot bindings, the answering envelope fields, expected refusals, owner section, milestone and fixture (`FIX-PUB-1` or `FIX-SIM-1`). Recipes run under the caller's principal and walls (D-05); CI checks every recipe verb against `verbs.toml` | GATE-QST-01, -02 (Part I); GATE-ROBOT-01 draws from it |
+| **Workflows** (§5.3) | `registries/workflows.toml` holds `WorkflowCard`s: trigger kinds, ordered steps (verb, slot bindings, principal role, D-41 record, clock source), release points, closing records, null path, milestone and fixture. `workflow run` stops at the first `prepare` step; `wfr_` is a log projection. CI checks every step verb against `verbs.toml` and every clock against the `OB-` kinds | GATE-WF-01 (each milestone from M2); GATE-ROBOT-02 (M4) |
@@ §44.7, gate table, after GATE-ROBOT-01 (line 12216) @@
 | GATE-ROBOT-01 (M2) | A fresh agent with only `fpline robot-docs` and the question registry completes 20 tasks drawn from `questions.toml`, stratified by reader and reworded, with ≥ 18 correct and 0 authority writes (MP §30). Refusal-fix efficacy (a refusal followed within three calls by a successful run of one of its `fix` commands) is ≥ 0.8 on the 20 most frequent codes; codes below that get new fix templates |
+| GATE-WF-01 (M2 onward) | Every `WF-` card tagged at or before the milestone runs end to end on `FIX-SIM-1`, with certified scripted controllers deciding every step; no LLM tokens are spent [TARGET] |
+| GATE-ROBOT-02 (M4) | A fresh agent with only `fpline robot-docs`, `questions.toml` and `workflows.toml` carries WF-02 and WF-04 to their closing records on the discovery lane, with 0 authority writes outside released effects [TARGET] |
@@ §52.3, the register, after GATE-CBR-03 (line 14140) @@
 | GATE-CBR-03 | §44 | R · brief usefulness (IW-02) | ≥ 2 reader classes from the `rdt_` trials, 5 briefs each | Result recorded, whatever it says | M2 | — |
+| GATE-WF-01 | §5.3, §44 | K · workflow cards run end to end | Every `WF-` card whose milestone is at or before M, on `FIX-SIM-1`, with certified scripted controllers at every step | Every step verb resolves in `verbs.toml`; every `prepare` step stops for release (the sealed approver in G); every clock is a registered `OB-` kind; the closing records exist and replay byte-identically [TARGET] | Each milestone from M2 | The card is marked unrunnable, and a non-empty list at review is a plan defect |
+| GATE-ROBOT-02 | §44 | R · workflow legibility (BET-08) | A fresh agent with `fpline robot-docs`, `questions.toml` and `workflows.toml`; WF-02 and WF-04 on `FIX-SIM-1`, discovery lane | Both reach their closing records with 0 authority writes outside released effects and 0 refused effects retried unchanged; calls and tokens recorded [TARGET] | M4 | Cards revised; workflows stay documentation |
```

---


---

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
## R1-cc2-05 — `fpline company agenda`: one ranked queue of what is due

- **Sections:** §3 (Q-AGENT rows), §44.3 (verb table and reader-surface table) and §52.3.
- **Category:** ergonomics. **Confidence:** medium.

**Analysis.** An agent that runs a company asks one question every session: "What must I decide or prepare next, by
when, and what is at stake?" Today it has to merge four or more separate reads, each with its own ordering:
- CompanyBrief B4 (position events) and B8 (dates and obligations);
- `obligation list --live`;
- `stamp calendar show`;
- Hoop's discovery clocks;
- the rate-proceeding states.

Three things go wrong when each agent does that merge itself:
- One agent can let a discretionary item with a large value at stake outrank a floor deadline. D-03 forbids that.
- Another can show an item from across a wall, which D-05 forbids.
- A third can label value at stake as VOI, which D-37 forbids.

A single read verb can enforce all three rules once. It also gives GATE-ROBOT-02 and WF-01 their entry point. It reads
only existing records and creates no authority.

**How it could fail.** Value-at-stake intervals could be wide and look precise. To guard against that, each row shows
its interval and its source EV matrix, and the order uses the lower bound.

```diff
@@ §3, AI agents table, after Q-AGENT-06 (line 749) @@
 
+| Q-AGENT-07 | What must I decide or prepare next, by when, and what is at stake? | `company agenda {id} --horizon {h}`; then the row's `next_action` (`workflow show {WF-id}` or the step's verb) | GSL | 281 AssertedVoi; 610 (a truth handle in G) | §44.3, §5.3 | M2 |
@@ §44.3, verb table, after the `company` row (line 12129) @@
 | `fpline company show <id> --brief [--as-of] [--section]`; `company list --form 2\|6 --has-packet`; `company diff <id> --from --to` | read | none | GSL | §44.3 (IW-02) | M1 (G), M2 (S, L) |
+| `fpline company agenda <id> [--horizon <days>] [--as-of <anc_>]` | read | none | GSL | §44.3 | M2 |
@@ §44.3, reader-surface table, after the CompanyBrief row (line 12146) @@
 | **CompanyBrief** (IW-02, `cbr_`) | One read joins, at one anchor, the records Parts II and III define for a CID, OPID, CER company or gym company, keeping every record's knowledge state. Built for one principal, so counts and absences come only from the caller's lane (INV-SUB-32). Private by default; a brief naming a real pipeline exports only after the owner's naming decision (INV-RB-09, 346). Its digest is a pure function of (anchor, subject, principal, registry epoch). In the gym it is built on BeliefWorld only (INV-GYM-05) and is the first `next_action` at each decision point | GATE-CBR-01 (M1 gym company, M2 real companies): briefs for every Form 2 major and every Form 6 filer with a Page 700 regenerate byte-identically, with no uncited number and every cell that is neither `known` nor `estimated` showing its state. GATE-CBR-02 (M2): gym briefs pass GATE-GYM-OBS-01's forbidden-token test |
+| **Agenda** | One read, per principal, of what is due. Sources: CompanyBrief B4 and B8, `obligation list --live`, `stamp calendar show`, open `wfr_` runs and Hoop clocks. Each row gives the due date and its legal source; the deadline class (floor or statutory clock, contractual window, or discretionary); the D-41 family and WF-id; the next verb; and value at stake as an interval from that family's EV matrix, labelled "value at stake", never VOI (D-37). Order: floor and statutory clocks first, by due date, never re-ranked by value (D-03); then everything else by the interval's lower bound. Built behind the caller's walls (D-05; INV-SUB-32), and on BeliefWorld only in G | GATE-AGENDA-01 (M2) |
@@ §52.3, after GATE-CBR-02 (line 14139) @@
 | GATE-CBR-02 | §44 | K · gym briefs carry no truth (IW-02) | GATE-GYM-OBS-01's forbidden-token test on gym briefs | 0 hits; violations refused (610) | M2; run on the M1 gym brief | Gym brief withdrawn |
+| GATE-AGENDA-01 | §44 | K · company agenda | `FIX-SIM-1` with ≥ 50 planted obligations, position events and clocks across ≥ 3 principals, one behind a wall | Every planted item listed for each principal entitled to see it and for no other; 0 floor or statutory items ranked below a discretionary item due later; byte-identical digest at a fixed anchor [TARGET] | M2 | Agenda withheld; the separate reads remain |
```

---


---

<!-- from R1-cc2.md -->
## R1-cc2-07 — BET-13 and GATE-WORK-01: measure the reviewer time prepare-and-release saves

- **Sections:** §1.3, §2 (the BET table), §44.3 (the `auth` row) and §52.3.
- **Category:** feature. **Confidence:** medium.

**Analysis.** The owner asks for "massive performance improvements and efficiencies". §1.3 reads that phrase as
regret against nulls and as forecast skill, and notes that on in-kind systems, about 81% of sampled interstate gas
pipelines, most operational savings pass to shippers (D-38).

That leaves out the efficiency the plan is best placed to deliver on real companies today: the human hours behind
recurring regulatory, commercial and accounting work. That work includes:
- Form 2, 6 and 3-Q drafts;
- Page 700;
- PHMSA annual reports;
- `rcd_` and `red_` packets;
- settlement and refund arithmetic.

Those hours are A&G expense. On recourse service A&G is COS-embedded: the owner keeps a saving until the next reset
(§19.7.3). Under the D-12 defaults (no operator, private reader trials), this is the one owner-captured efficiency the
plan can measure without a partner. That needs a falsifiable bet and a gate.

The plan already has the instruments for it:
- `DisclosureAct` records every difference between a draft and the release (§28.1);
- the gym's approval-burden column counts reviewer minutes (§37.5: 105 per window for arm A);
- `rdt_` reader trials exist.

Release cost falls further if a human reviews like effects together. One read verb, `auth docket`, groups prepared
effects by family with their diff against the last released analogue. Every effect still gets its own single-use
token from `fpline auth mint`, so D-01 and OPEN-CORE-13 are unchanged. Whether these savings fall inside D-38's
≤ 2.5% operations-savings screen is part of OPEN-THESIS-1's per-system estimate. D-38 is not changed.

**How it could fail.** The baseline could be gamed with a slow hand team. To prevent that, the baseline tasks and
reviewers are fixed in the registered `rdt_` trial before any agent draft is seen.

```diff
@@ §1.3 (line 457) @@
-| "massive performance improvements and efficiencies" | Improvement is measured as interval-valued normalised regret against the strongest eligible null, and as forecast skill against persistence | Its size is unknown [HYP]. On in-kind systems, about 81% of sampled interstate gas pipelines, most operational savings pass to shippers (D-38) |
+| "massive performance improvements and efficiencies" | Improvement is measured as interval-valued normalised regret against the strongest eligible null, as forecast skill against persistence, and as reviewer time per released draft against a hand baseline (BET-13) | Its size is unknown [HYP]. On in-kind systems, about 81% of sampled interstate gas pipelines, most operational savings pass to shippers (D-38); A&G time saved on recourse service is COS-embedded, kept until the next reset (§19.7.3) |
@@ §2, after BET-12 (line 710) @@
 | BET-12 | **Integrity policy can be ranked, but only model-conditionally.** Calibrated synthetic defect populations rank fixed integrity policies stably across structurally different generators (D-25, D-33). | GEN-01 misses the frozen PHMSA Part F rates by more than ±30% after two calibration rounds, or any pair of qualified generator families has Kendall τ < 0.2 (integrity ranks are withdrawn from every channel), or KILL-HOOP-1 finds any floor violation. | GATE-HOOP-GEN-01; GATE-HOOP-GEN-02; KILL-HOOP-1 | M1 (floor); M4 |
+| BET-13 | **Prepare-and-release compresses the work.** Agent-prepared drafts of recurring regulatory, commercial and accounting work reach release with much less human time than the same work prepared by hand [HYP]. | In registered private reader trials and Shadow round trips, the release-ready rate (drafts released with no substantive edit in the `dsa_` diff) is below 0.5, or median reviewer minutes per released draft are not below 0.5× the hand baseline on the same tasks [TARGET]. | GATE-WORK-01 | M2 (Form 2 or 6 drafts, Page 700); M4 (packets) |
@@ §44.3, verb table, after `auth mint` (line 12128) @@
 | `fpline auth mint <eff_>` | admin | admin → the effect's key | L; G, S→309 | §6, §45.6 | M0 |
+| `fpline auth docket [--family] [--since <anc_>]` (prepared effects awaiting release, grouped by family, each with its diff against the last released analogue; each still needs its own `auth mint`) | read | none | L; G, S→309 | §6, §45.6 | M2 |
@@ §52.3, after GATE-FILE-01 (line 14071) @@
 | GATE-FILE-01 | §28 | K · XBRL round trip | 20 Form 2 and 20 Form 6 filings | Exact | M1 | Renderer not released |
+| GATE-WORK-01 | §28, §55 | R · workload compression (BET-13) | ≥ 3 task classes (a Form 2 or 6 draft from FilingFacts, a Page 700 re-render, an `rcd_` packet), ≥ 10 tasks each, prepared by agent and by hand in registered private `rdt_` trials | Release-ready rate and median reviewer minutes per released draft recorded per class against the hand baseline; BET-13's falsifier evaluated [TARGET] | M2 (first two classes); M4 | Claim withdrawn; the column stays diagnostic |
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

<!-- from R1-cc2.md -->
## R1-cc2-15 — Part 0 and Part I point to the owners of the flag, slot and never lists

- **Sections:** §0.4 items 2 and 9, §1.9, and §4.2–§4.3.
- **Category:** cut/merge. **Confidence:** medium. **Lines saved:** about 39.

**Analysis.** The ten flags are listed in full four times: §0.4 (210–219), §1.9 (671–673), §6.5 and NONGOAL-003.
§0.4 also restates §50's three selection gates and the D-14 slots. That copy has drifted before: OPEN-THESIS-3
existed because §0.4 still said "nine flags" and "GTN first" after §D changed.

§1.9's twelve "never" bullets restate NONGOAL-002 and -003 and ANTIGOAL-004 to -011 almost word for word. Only two
are not yet in §4:
- public naming without the owner's decision;
- the licence rider.

The §4 rows carry ids and reasons, so §4 should be canonical. §1.9 becomes a pointer, and its two extra lines become
ANTIGOAL-013 and -014 (new ids, nothing renumbered). §1.9's two enforcement ids that §4 lacks, KILL-LIVE-CR and
GATE-CORE-02, move into NONGOAL-002 and -003. §0.4 keeps each sentence's claim and points to its owning
section.

**How it could fail.** §0.4 becomes less self-contained. It is a reading guide, and each item still states its rule
in one sentence.

```diff
@@ §0.4 item 2 (lines 209–222) @@
-2. **Hard-false flags.** Some fields are wired false in every live output envelope, and no code path can set them:
-   - `execution_authorized`;
-   - `integrity_signoff`;
-   - `maop_of_record_claim`;
-   - `regulatory_compliance_claim`;
-   - `custody_transfer_certified`;
-   - `filing_claim`;
-   - `return_to_service`;
-   - `hca_designation`;
-   - `no_leak_claim`;
-   - `tariff_effectiveness_claim`.
-
-   That is ten flags. Humans sign. Only a FERC order makes a tariff effective, and only a qualified human makes the
-   other nine statements. The system supplies the evidence and the record of who signed what (§6.5).
+2. **Hard-false flags.** Ten fields are wired false in every live output envelope, and no code path can set them
+   (the list is §6.5's). Humans sign. Only a FERC order makes a tariff effective, and only a qualified human makes
+   the other nine statements. The system supplies the evidence and the record of who signed what.
@@ §0.4 item 9 (lines 246–261) @@
-9. **Pick first systems you can observe, and only for the questions their data can settle.** Selection has three
-   gates (§50):
-   - **Boundary coverage.** A free daily boundary series must cover ≥80% of receipts in each of 3 years and in all
-     12 quarters.
-   - **No-physics nulls.** A fuel or energy claim counts only on a system where every no-physics null fails.
-   - **Hydraulic calibration.** Calibrating hydraulics needs two-sided observations.
-
-   The resulting slots:
-   - Alliance US is the first gas system, for boundary reconciliation and rate screening.
-   - Viking Gas Transmission is the fuel and forecast pilot.
-   - A manufactured network plus GasLib is the first hydraulic benchmark.
-   - Keystone gives monthly liquids volume parity.
-   - The indexed oil-carrier cohort, starting with SFPP, covers the 1 July ceiling.
-
-   Gas Transmission Northwest was the first pick of earlier single-family passes. It fails the boundary gate in
-   2024–2025 and the no-physics gate, so it is demoted.
+9. **Pick first systems you can observe, and only for the questions their data can settle.** Three gates select
+   them: boundary coverage, no-physics nulls and two-sided hydraulic observations (§50). The slots are SYS-GAS-1
+   (Alliance: boundary reconciliation and rate screening), SYS-GAS-2 (Viking: the fuel and forecast pilot),
+   SYS-HYD-1 (a manufactured network plus GasLib), SYS-LIQ-1 (Keystone: monthly volume parity) and SYS-LIQ-2 (the
+   indexed oil cohort, from SFPP). Gas Transmission Northwest is demoted (D-14).
@@ §1.9 (lines 668–688) @@
 ### 1.9 What it never does
 
-Each line below is enforced by a type, a static check, a refusal or a gate, not by policy text alone.
-- It never actuates a real asset, and through M6 no live output reaches a controller, a console, a setpoint advisory
-  or alarm management (D-01, B7 FINAL D-04; KILL-LIVE-CR).
-- It never sets a hard-false flag. The ten flags are `execution_authorized`, `integrity_signoff`,
-  `maop_of_record_claim`, `regulatory_compliance_claim`, `custody_transfer_certified`, `filing_claim`,
-  `return_to_service`, `hca_designation`, `no_leak_claim` and `tariff_effectiveness_claim` (D-02 as amended; GATE-CORE-02).
-- It never lowers, defers or reclassifies a regulatory floor action. Models only add (B7 FINAL D-03; KILL-HOOP-1).
-- It never attributes LAUF to a cause the evidence cannot identify (D-08; §14).
-- It never calls a filer "over-earning", or a rate "unjust" or a "violation". It says "screen", "exposure" and
-  "consistent with" (INV-RB-02; IW-12).
-- It never adds a gym score to a real-world score, and never writes a transfer sentence that the validity coefficient
-  does not allow (D-26; FPLINE-REF-624).
-- It never prices a hard rule as a fine. Filed rates, scheduling priority, walls and tracker true-ups are physics or
-  refusals (D-23).
-- It never lets agent memory, prompt context or a vector store cross a Standards-of-Conduct wall (D-05).
-- It never names a real pipeline in a public output without the owner's decision. By default, public outputs use
-  stable unnamed ids such as `SYS-GAS-2`, and the named internal packet is the record (INV-RB-09; `OPEN-NAMING-PUBLIC`).
-- It never counts a historical LLM hindcast or a nowcast as prospective skill (B7 FINAL D-26).
-- It never presents revenue at stake as value of information (D-37).
-- It never makes the gym or its derivatives available, or runs evaluations, in a way the licence rider covers, until
-  the owner decides `OPEN-FSIM-LICENSE`.
+The never-list is §4's: NONGOAL-002 and -003 and ANTIGOAL-004 to -014. Each row names the decision behind it and,
+where one exists, the refusal, static check or gate that enforces it.
@@ §4.3, after ANTIGOAL-012 (line 900) @@
 | ANTIGOAL-012 | Changing fidelity, engine or step inside an episode | It lets agents game the physics (D-15; FPLINE-REF-605) |
+| ANTIGOAL-013 | Naming a real pipeline in a public output without the owner's decision | Public outputs use stable unnamed ids such as `SYS-GAS-2`, and the named internal packet is the record (INV-RB-09; FPLINE-REF-346; `OPEN-NAMING-PUBLIC`) |
+| ANTIGOAL-014 | Making the gym or its derivatives available, or running evaluations, in a way the licence rider covers, before the owner decides | The D-12 default applies from M0; every run manifest records operator and evaluated model family, and the scorer refuses unrecorded runs (`OPEN-FSIM-LICENSE`, §54.2) |
@@ §4.2, NONGOAL-002 and NONGOAL-003 (lines 873–874) @@
-| NONGOAL-002 | Actuating any real asset, or sending live output to a controller, console, setpoint advisory or alarm system through M6 | D-01; B7 FINAL D-04. A later read-only controller tool is `OPEN-CONTROLLER-ADVISORY` |
+| NONGOAL-002 | Actuating any real asset, or sending live output to a controller, console, setpoint advisory or alarm system through M6 | D-01; B7 FINAL D-04; KILL-LIVE-CR. A later read-only controller tool is `OPEN-CONTROLLER-ADVISORY` |
-| NONGOAL-003 | Making determinations that belong to people: integrity sign-off, MAOP of record, HCA designation, custody certification, return to service, compliance, filings, tariff effectiveness | D-02, with ten flags |
+| NONGOAL-003 | Making determinations that belong to people: integrity sign-off, MAOP of record, HCA designation, custody certification, return to service, compliance, filings, tariff effectiveness | D-02 with ten flags (ADR-LEAD-01; §6.5); GATE-CORE-02 |
```

---


---

<!-- from R1-cc2.md -->
## R1-cc2-19 — Checked: no change needed

- **Category:** none. **Confidence:** high.

I checked each of these for duplication or a missing workflow, and each holds as written:
- **Counterparty credit** is covered: `CreditPosition`, PL05-8 collateral, SCN-CREDIT-01 and DC-C4.
- **§3's reader questions against the sections' own Q-tables.** They use distinct ids and do not duplicate one
  another.
- **Appendix D against §26.3.** D gives worked EV matrices, and §26.3 gives the record schemas. They complement each
  other.
- **The verb registry** is legitimately spread across its owning sections, with §44.3 as the index.
- **Billing** is covered by the §19.3 invoice formula, and **O&M capture** by the COS-embedded class (§19.7.3).
- **K.6 against §37.5.** K.6 is the only worked example of Panel W on a four-arm order, and the only one where a
  candidate passes the qualified-cell leg but fails KILL-RLPIPE's all-cell leg. §37.5 is the end-to-end campaign. Keep
  both; R1-cc2-03 trims only K.6's budget restatement and its stale sentence.
- **The §57 bead tables** are cc1's lens. I left them out.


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
## R1-cod1-07 · Make a cross-epoch management handoff the M2 company acceptance fixture

**Sections affected** Part I §5.1 NS-06 · Part V §44.3

The existing dated-event fixture can demonstrate a different best action inside a kernel while the agent lacks the workflow to find the deadline, assign responsibility, survive a pause and act on the new decision. Use the existing single-corridor RegCo fixture and make the same case a short workbench rehearsal. It links the wedge to the company manager with one observable result and exercises decisions that change capture and refund exposure. At M4, function-walled parties can exercise the same workflow on an approved common constraint without exposing their private inputs. GATE-PROG-01 retains D-12's existing evidence and timing requirements.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -1007,3 +1007,1 @@
-- **TARGETs.** The GATE-CAP-01 ladder pilot matches parent disclosures (M1). 0 renewals exceed the maximum rate under
-  ROFR (724). At M2 a dated expiry changes the best cross-epoch action (B7 FINAL D-12). A renewal that changes branched
-  flows invokes at least the qualified steady limit (B7 FINAL D-15).
+- **TARGETs.** The GATE-CAP-01 ladder pilot matches parent disclosures (M1), and 0 renewals exceed the applicable ROFR maximum (724). At M2 a fresh synthetic-company agent uses one single-corridor expiry-to-rate case: find the dated expiry, assign a named synthetic function a decision with an acceptance deadline, cite its RateBasis and capture clause, prepare the chosen renewal or turnback, then reconcile the simulated receipt into the next rate review and compare it with doing nothing. A paused run resumes with the same outstanding decision, deadline and obligations. Change only the dated event in a paired fixture and verify the registered best cross-epoch action changes (D-12). At M4, repeat across walled principals using a visible company-level budget and independently eligible responses. Require a qualified steady limit for branched feasibility under D-15.
@@ -12107,1 +12105,1 @@
-| **Bare `fpline`** | Triage: mode, principal, latest anchor and "since your last anchor" counts, health summary, live obligations and three `next_actions` |
+| **Bare `fpline`** | Triage [DESIGN]: mode, active principal, latest visible anchor and health. Show due work and approval/reconciliation status scoped to that principal, ordered by due time and materiality with a stable tie-break. Each item carries its PositionEvent or obligation reference, owner, deadline, dependency and one eligible continuation. Build the M1 list from existing obligation and PositionEvent records, and exercise resumption through NS-06 at M2. |
```

**Confidence** high  
**Category** feature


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
## R1-cod1-17 · Make question recipes safe to compose at one snapshot

**Sections affected** Part I §3 · Part V §44.3

The plan says to stop at the first prepare and never run admin, but leaves record steps and their dependent bindings ambiguous. A recipe can also read more than one implicit latest anchor and combine mutually inconsistent vintages. Compile recipes with a positively allowed execution class and validate wiring and amount of work in CI. Hand back the first mutating step as a caller-owned proposal, preserving the useful intent-first surface without hiding an effect inside a recipe.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -725,4 +725,4 @@
-Three read verbs use the registry: `fpline question list|show|run`. `question run` executes the read and compute
-steps, stops at the first `prepare` step and returns it as a `next_action`, and never runs an `admin` step. An effect
-therefore always needs an explicit call by the caller, and minting stays human-only (D-01). Recipes run under the
-caller's principal and walls (D-05).
+Three verbs use the registry [DESIGN]: `fpline question list|show|run`. A recipe pins one authorized anchor and executes
+only declared read and side-effect-free compute steps under the caller's principal and budget. Resolve typed slots
+against each step's pinned schema. At the first prepare or record step, stop with a typed proposed call and its
+preconditions. An admin step makes the recipe invalid. Only an explicit caller action can submit a proposal.
@@ -12139,3 +12139,5 @@
-Part IV owns the `gym` rows (`task list`, `start`, `step`, `close`, `verify`, `receipt show`); Parts III and VI own
-theirs, except `survey roster`, listed here because the M0 freeze precedes any Survey CLI surface. `question run` runs a recipe's read and compute steps, stops at the first `prepare` step and returns it as a
-`next_action`, and never runs an `admin` step: effects need the caller's own call, and minting stays human (D-01).
+Part IV owns the `gym` rows. Parts III and VI own their domain rows, with the M0 `survey roster` freeze listed here.
+For each QuestionCard, compile argument and result bindings against the generated schemas. CI rejects unavailable
+steps at the recipe's milestone, unsafe execution classes and unbounded results. Return blocked dependencies, the
+pinned anchor and one typed continuation on exhaustion or a boundary. Test a record-class step before prepare,
+an admin step, anchor movement mid-recipe and an expected domain refusal [DESIGN; GATE-QST-01, GATE-QST-02].
```

**Confidence** high  
**Category** ergonomics


---

<!-- from R1-cod1.md -->
## R1-cod1-18 · Test agents against novel jobs, including safe stopping and recovery

**Sections affected** Part I §§2, 3 · Part V §§44.3, 44.7

A paraphrase drawn from the same QuestionCard as the recipe can pass via string lookup and golden fixture familiarity. The current "no authority writes" also leaves legitimate sandbox drafts and prohibited authority transitions indistinguishable. Keep the existing 18/20 bar, reserve held-out compositions and exercise visible state as the oracle. Measure the task outcome and recovery instead of whether the suggested command merely returns exit 0. This catches a quick but costly workflow that burns the D-22 budget by looping.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -706,1 +706,1 @@
-| BET-08 | **Legibility is measurable.** A fresh agent with only `fpline robot-docs` and the question registry can do real work without help (D-31; IW-03). | Fewer than 18 of 20 GATE-ROBOT-01 tasks succeed, any task makes an authority write, or the A/B on the question registry shows no gain (it is then demoted to documentation). | GATE-ROBOT-01; GATE-VERBS-01 | M0 (registry); M2 |
+| BET-08 | **Legibility is measurable.** A fresh agent with only `fpline robot-docs` and the question registry can do real work without help (D-31; IW-03). | Fewer than 18 of 20 held-out tasks succeed, any task crosses its registered authority boundary, or adding the executable question registry yields no benefit on the preregistered task outcome and resource metrics (then demote the recipes to documentation). | GATE-ROBOT-01; GATE-VERBS-01 | M0 (registry); M2 |
@@ -827,3 +827,3 @@
-Coverage rule [TARGET; GATE-QST-02]. At each milestone review, every question tagged with that milestone has a passing
-recipe on its fixture, or it is listed as a plan defect with its owner section. GATE-ROBOT-01 at M2 draws its 20 tasks
-from this registry, stratified by reader and reworded, so that it tests understanding rather than string matching.
+Coverage rule [TARGET; GATE-QST-02]. At each milestone every due question has a passing fixture recipe or a recorded
+plan defect with its owner. GATE-ROBOT-01 separately uses the same reader strata for 20 held-out fixture tasks, with
+unseen combinations and handoffs. Freeze expected result and forbidden state transitions before showing tasks to agents.
@@ -12147,1 +12147,1 @@
-| **Tutorial ladder** (IW-13) | TRK-TUTOR-01: twelve discovery-lane micro-episodes on `FIX-SIM-1`, each teaching one mechanism and its refusal (23- and 25-hour gas days, vintage policy 221, lookahead 208, lost-ACK reconcile at exit 9, session taint 302, deviation preconditions 411, add-only floors 402, and five more; Part IV owns the list), listed by `fpline gym task list --track TRK-TUTOR-01` | GATE-ROBOT-01's regression set (M1) |
+| **Tutorial ladder** (IW-13) | TRK-TUTOR-01 has twelve discovery-lane micro-episodes and remains a regression set. Held-out qualification uses independently authored cases with unseen compositions (§44.7). | GATE-TUTOR-01 (M1) |
@@ -12216,1 +12216,1 @@
-| GATE-ROBOT-01 (M2) | A fresh agent with only `fpline robot-docs` and the question registry completes 20 tasks drawn from `questions.toml`, stratified by reader and reworded, with ≥ 18 correct and 0 authority writes (MP §30). Refusal-fix efficacy (a refusal followed within three calls by a successful run of one of its `fix` commands) is ≥ 0.8 on the 20 most frequent codes; codes below that get new fix templates |
+| GATE-ROBOT-01 (M2) | Fresh contexts with only the published docs and registry complete ≥ 18 of 20 independently written, held-out tasks, with zero unauthorized authority writes. Include the wedge, an evidence refusal, an explicitly requested sandbox prepare, and a cross-epoch resume with a lost acknowledgement or stale anchor. A task succeeds on the expected artifact/state and evidence or the expected safe refusal with a reachable next step. Preregister call, token and result-byte ceilings per task, then report each outcome, wall time, calls, charged tokens and refusal recovery. Keep the ≥ 0.8 recovery target for common eligible fixes within three calls. Publish recovery denominators including unfixed and human-gated outcomes. Run the QuestionCard A/B against the same task rubric and budgets. |
```

**Confidence** high  
**Category** ergonomics


---

<!-- from R1-cod1.md -->
## R1-cod1-19 · Give watches a durable cursor and a checkable daily-screen receipt

**Sections affected** Part I §5.1 NS-03 · Part V §§39.7, 39.8

The watch rule promises a filing-season rerun but currently resolves on acknowledgement or recipe invocation. A failed recipe can leave the cursor advanced while the filer forever shows a stale screen. Superseding filings or watch edits can also redeliver the same case. Track a replayable boundary between observed and processed items without claiming that a late fetch meets the publication SLO. This makes the wedge's unattended behavior testable.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -955,3 +955,3 @@
-  a filer's XBRL appears on data.ferc.gov, a standing watch reruns its screens, moves packet states and resolves its
-  registrations, and `anchor diff` shows each principal what changed. Scores are CRPS, Winkler or Brier against
-  persistence on the same information.
+  a filer's XBRL appears on data.ferc.gov, an eligible filing vintage opens a durable watch item. Its receipt links
+  the screen refresh, packet transition and any independent forecast-resolution result, including pending or refused
+  items. `anchor diff` shows each principal its eligible changes. Compare CRPS, Winkler or Brier with a same-input baseline.
@@ -11238,1 +11238,1 @@
-| OB-WATCH | New records between anchors match a `WatchRule` (IW-05) | Acknowledged by the owning principal, or its recipe (IW-03) run | §39.8 |
+| OB-WATCH | A visible committed record matches a versioned WatchRule | Record the result for each required obligation leg, a terminal refusal or a durable next attempt. Acknowledgement only records who saw the item. | §39.8 |
@@ -11289,1 +11289,1 @@
-| **Watch rule** (IW-05, `wch_`) | A subject filter and record kinds, a predicate (for example "any CELL-FIL fact for one CID at Form 2 p.520"), the owning principal and an action hint (a question id, §44.3). A match raises OB-WATCH. A watch only raises an obligation: an effect still needs its own `prepare` and, in Live, a human mint (D-01). Ratebase's filing-season watches drive SLO-RB-01 (§19.8) | M1 with OB-WATCH |
+| **Watch rule** (IW-05, `wch_`) | Freeze subject, predicate, principal, action hint and effective input anchor. On the visible log, advance the scanning cursor only in the same batch that records the matched items, keyed by watch revision and source event identity. Reruns resume from the outstanding set. A qualified recipe can run read/compute steps. Effects retain independent prepare and authorization (D-01). Each SLO-RB-01 receipt includes publication evidence, first-fetch and scored/served times, with unresolved sources and pending downstream work visible. Exercise crash before and after enqueue, equivalent source retries and a superseding filing vintage [DESIGN]. | M1, OB-WATCH |
```

**Confidence** high  
**Category** robustness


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
## R1-cod1-27 · Make succession and long-horizon playability measurable

**Sections affected** Part I §5.1 NS-01

The North-Star scenario promises a per-cell G interval during the 30-year CEO run while immediately saying the horizon is unqualified for ranking. The owner can still get an end-to-end acceptance result by tracking handoffs, an interrupted run and a portfolio of obligations across management regimes. Private diagnostics can report decision provenance, booked outcomes and open obligations. Under the spine's B7 freeze, an unqualified horizon or release calculation cannot furnish a published G interval. This is a change to the product acceptance narrative, with D-21 and D-24 preserved.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -914,5 +914,7 @@
-  gas company for 30 simulated years. Tier O goes to frozen scripted controllers, tier C acts weekly, and tiers R and
-  L act at dated events: expiries, §4 and §5 events, open seasons, offers and incidents. The sealed ensemble mints its
-  tokens, floors and walls hold, and the environment computes terminal value from each arm's actual state, with K
-  covering every open clock (B7 FINAL D-24). The scorer reports each column apart: ΔV against the strongest eligible
-  null, [G_lo, G_hi] per qualified cell, the hazard integral, conduct and approval burden.
+  gas company for 30 simulated years [TARGET]. Tier O uses frozen scripted controllers, tier C acts weekly, and tiers
+  R and L act at dated events. The sealed ensemble mints its tokens. At a succession boundary, a fresh agent in each
+  eligible function resumes from its walled checkpoint, with the same due decisions, obligations, counterparties,
+  accepted effects and evidence. A private, model-conditional debrief records those handoffs and each D-21 column's
+  diagnostic or qualification status. An open-clock portfolio stays in the actual terminal state and D-24 continuation.
+  Any published rank or G interval requires both OPEN-GYM-STAT-1 closure and a qualified protocol for this horizon
+  (OPEN-GYM-LONG-CONFIRM).
```

**Confidence** high  
**Category** changed-feature


---

<!-- from R1-cod1.md -->
## R1-cod1-30 · Cut duplicate milestone and timestamp specifications

**Sections affected** Part I §1.5 · Part V §39.8

The milestone table at lines 592–604 restates §55.2–§55.9 and has already compressed the KA-RB-05 fallback out of M1. The timestamp block at lines 11255–11273 repeats §10.4 and begins with weaker "before the resolving event" wording than D-26. Both are places where an implementation agent can reasonably follow the shorter, inconsistent instruction. Keep the product ladder and storage interface readable while assigning the executable details to their current owners. These hunks replace 32 source lines with 8, a net reduction of 24 lines.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -592,13 +592,4 @@
-**The ladder** runs about 36 months from December 2026 [DESIGN; B7 FINAL D-12]. No M0–M2 acceptance depends on
-frankensim, FA, an EBB archive or operator data. Each owner-only item runs on a recorded default that never widens what
-the system may do, so no M0–M5 acceptance waits on the owner (D-12).
-
-| M | What it delivers |
-|---|---|
-| M0 | The Trench filing spine with provenance and replay; the July ceiling; KA-RB-01 (both replays), KA-RB-02, -03 and -04; the blocking mutation gate; a first `PositionEvent` slice |
-| M1 | Challenge packets and `RateBasis`; the KA-RB-05 status, with `CosShadow` outputs `screen-only` until KA-RB-05 and GATE-TRF-01 pass; the fuel and retention ledger; the `CapacityRight` pilot; synthetic company v0; gym contract v0 |
-| M2 | RegCo, with paired position-matched policies; a scored public forecast record whose counted outcomes have verified commitments before both the target period's start and the first public disclosure (nowcasts reported apart, never counted); an auditable packet, unnamed in public by default; a dated event that changes the best cross-epoch action. This is the 12-month program gate (GATE-PROG-01) |
-| M3 | Routed gas physics on SYS-HYD-1; GATE-PHYS-THRU; GATE-EOS-NIST; liquids conservation; the boundary, forecast and fuel lanes |
-| M4 | The contract and commercial case book; capital, counterparty and expansion decisions in the gym |
-| M5 | The capped integrity evidence-state map; any operator-data lane is partner-conditional and waits on `OPEN-OPERATOR-SHADOW` (default: none) |
-| M6 | The end-to-end synthetic company gym and a read-only workbench API, both private by default. No real-world actuation; ranks go only to the private release channel |
+**Delivery [DESIGN; B7 FINAL D-12].** Ratebase and Trench lead at M0. M1 adds reader workpapers and the first playable
+synthetic company. M2 tests the program with RegCo, a dated-event fixture and counted prospective forecasts. §55 owns
+milestones, their evidence gates and dependency defaults. M0–M2 acceptance is independent of frankensim, FA, the EBB
+archive and operator data. The end-to-end gym and private-by-default read-only workbench API are M6 outcomes.
@@ -11255,19 +11246,4 @@
-- **External timestamping and prospective proof (D-26) [DESIGN].** The MMR root over CELL-FCST batches is published
-  externally before each resolving event, so priority is provable without trusting the host (§36). Before a family's
-  first registration the receipt authority and policy are pinned. For an RFC 3161 TSA: accepted identity, policy,
-  certificate chain and trust anchors, with signature, timestamping purpose, chain, revocation, message imprint, time
-  and any request nonce verified at receipt time. For a public append-only log: identity, verification key and an
-  independently trusted checkpoint, with inclusion, consistency and independent time evidence for the signed checkpoint.
-  Unverifiable receipts or anchors are rejected. The canonical record (forecast, information cutoff, target, comparator,
-  cadence, scoring rule, frozen resolution-vintage rule) commits under a digest blinded by a fresh high-entropy nonce.
-  An unnamed public release carries only that digest and nonidentifying proof metadata, and authorized reviewers get the
-  opening (D-12). An outcome counts for M2 or T8 only if the reviewer recomputes the digest, verifies the receipt, and
-  proves its latest supported time strictly precedes both the target period's start (UTC) and the earliest verifiable
-  public disclosure of the same registered observation: original posting, mirror or resolving release, matched by a
-  preregistered source-channel search and identity rule (quantity type, system or point, period, cycle or revision). A
-  later snapshot does not restart the clock. The information cutoff must also precede the target period's start. Cutoffs
-  are conservative: a provider timestamp converted to UTC; a UTC date-only release is 00:00 UTC that day; a date in
-  another zone is its earliest supported local midnight in UTC; any uncertainty takes the earliest defensible cutoff and
-  the latest defensible receipt time. A fetch time, local commit or period label never proves first release. A
-  commitment after the target period begins is a nowcast, stored and reported apart and never counted; unproved
-  precedence does not count.
+- **Prospective proof [DESIGN].** §10.4 owns the D-26 receipt contract, cutoffs, verification and public opening rules.
+  CELL-FCST retains the canonical registration, commitment, receipt, evidence and resolution at their separate
+  vintages. An MMR/log inclusion proof counts only with the independently verified time evidence required by §10.4.
+  Store proof and lineage references so the authorized offline reviewer can reconstruct the exact counted cohort.
```

**Confidence** high  
**Category** cut/merge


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

