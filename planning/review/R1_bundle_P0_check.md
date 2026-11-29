# Round 1 items routed to P0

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
## R1-cc2-06 — Render registry-backed tables; fix the copies that already disagree

- **Sections:** §0.7 rule 7, §13.19, §52.3 (GATE-GYM-PARITY-01) and §52.5 C-32.
- **Category:** architecture, correctness. **Confidence:** medium-high.

**Analysis.** §52.5 C-32 resolved that "§52.3 is the single definition; other tables become citations at assembly".
That was never carried out. 198 gate rows sit outside §52, restating 178 ids that §52.3 also defines; I counted them
with a script over every table row that starts with `GATE-`, `KA-` or `KILL-`. Three copies already disagree:

1. **GATE-HYD-T6.** It disagrees with itself in three places:
   - §13.19 (3754) calls it "retired", replaced by the D-14 battery;
   - §52.3 (13958) lists it as a live M3 gate with a ±25% kill;
   - §52.5 C-07 (14208) records it as "retargeted to SYS-GAS-2", resolved.
2. **GATE-GYM-PARITY-01.** §31 (9794) carries "≥ 80% of eligible stations within ±15%" and "beats N0–N3b". The §52.3
   row (14081) has only "±15% on station fuel", so the "single definition" is the weaker one.
3. **GATE-CBR-01.** Its milestone is "M2" in §19.8 (5873) and §27.9 (8910), but "M1 gym company; M2 real companies"
   in §52.3 (14138).

The fix that lasts:
- The registries (`gates.toml`, `open.toml`, `flags.toml`, `refusals.toml`) become the source.
- `planning/tools/plan_render.py` writes the tables between generated-block markers.
- `plan_lint` fails a hand edit inside a block.

`plan_lint.py` already parses tables and id definitions (`id_definitions`, `check_id_definitions`), so the renderer
is small. It saves few lines directly. It stops this class of defect, which B7's drift check found is the main source
of new high findings. The two diffs below fix the known contradictions now, using §52.5 C-07 as the recorded
resolution. If the lead prefers retirement, tombstone GATE-HYD-T6 in §52.2 instead.

**How it could fail.** Generated tables are harder to edit by hand during drafting. Drafts may edit freely; the
blocks are regenerated at assembly.

```diff
@@ §0.7 rule 7 (lines 366–368) @@
-7. Registries come first. Refusal codes, verbs, crates, flags, ids and idempotency grammar each live in one
-   registry (§7.6, §42, §44). The plan linter `planning/tools/plan_lint.py` must report zero errors before any
-   revision of this plan is accepted (IW-01). `fpline explain <id>` resolves any id in this plan to its definition.
+7. Registries come first. Refusal codes, verbs, crates, flags, ids and idempotency grammar each live in one
+   registry (§7.6, §42, §44). The plan linter `planning/tools/plan_lint.py` must report zero errors before any
+   revision of this plan is accepted (IW-01). `fpline explain <id>` resolves any id in this plan to its definition.
+   Every table that restates a registry is generated by `planning/tools/plan_render.py` from `registries/*.toml`,
+   between `<!-- generated: <registry> <filter> -->` and `<!-- end generated -->` markers. That covers section gate
+   tables, §52.3, the OPEN lists and §54.4, and the flag and refusal lists. `plan_lint` fails a hand edit inside a
+   marker (§52.5 C-32).
@@ §13.19 (line 3754) @@
-| GATE-HYD-T6 (B5 T-6; retired) | Replaced by the D-14 battery under KILL-PHYS-NULL above. Its heat rate × HP × hours test cannot discriminate: on GTN, which D-14 demotes, the run-hours null N2 alone passes 92% of stations. | — | — |
+| GATE-HYD-T6 (B5 T-6) | Retargeted from GTN to SYS-GAS-2 (Viking, provisional) by §52.5 C-07. It counts only together with KILL-PHYS-NULL above, because on GTN the run-hours null N2 alone passed 92% of stations [FACT; B7 FINAL D-14 fixture]. §52.3 holds the pass rule | — | — |
@@ §52.3, GATE-GYM-PARITY-01 (line 14081) @@
-| GATE-GYM-PARITY-01 | §31 | R · Shadow world vs real series | Viking p.508 fuel; Alliance and Viking border series; p.520; EIA storage (C-18) | Declared tolerance per series (±15% on station fuel) | M3 | Shadow world `ModelledUncalibrated` |
+| GATE-GYM-PARITY-01 | §31 | R · Shadow world vs real series | Viking p.508 fuel; Alliance and Viking border series; p.520; EIA storage (C-18) | Declared tolerance per series, fixed before scoring (≥ 80% of eligible stations within ±15% station fuel, D-14); fuel parity counts only if the member also beats N0–N3b (§34.8); a parity claim about the world, never about agents | M3 | Shadow world `ModelledUncalibrated` |
@@ §52.5, C-32 (line 14233) @@
-| C-32 | Section gate tables in P2–P8 | Section-end tables restate §52 rows, some with pre-v4 thresholds (P8 §55: GATE-RB-04 at an 80% macro-average; GATE-SYS-01 on GTN). The lead rules that P2 keeps GATE-ORG-01, GATE-WORD-01 and GATE-CHECK-01 | §52.3 is the single definition; other tables become citations at assembly; the three P2 rows appear here as "owned by" pointers | Part VII |
+| C-32 | Section gate tables in P2–P8 | Section-end tables restate §52 rows, some with pre-v4 thresholds (P8 §55: GATE-RB-04 at an 80% macro-average; GATE-SYS-01 on GTN). The lead rules that P2 keeps GATE-ORG-01, GATE-WORD-01 and GATE-CHECK-01 | §52.3 is the single definition; other tables become citations at assembly; the three P2 rows appear here as "owned by" pointers; carried out by generated blocks (§0.7 rule 7), so a section gate table is a filtered view of `registries/gates.toml` | Part VII |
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

