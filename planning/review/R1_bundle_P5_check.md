# Round 1 items routed to P5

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
## R1-cc2-08 — Per-section OPEN subsections become id pointers; §54.4 lists only open rows

- **Sections:** the OPEN subsections listed below, §54.1, §54.4 and the §44.3 `open list` row.
- **Category:** cut/merge. **Confidence:** medium-high. **Lines saved:** about 230.

**Analysis.** Every OPEN item is recorded twice: once in prose in its section's OPEN subsection, and once as a row in
§54.4. §54.4 has 131 rows: 72 open, 31 resolved and 28 aliases [FACT about the count; a script over §54.4]. The
prose copies drift: for example, §28.11's OPEN-FILE-2 and §54.4's row word the same item differently.

`open.toml` (IW-11) is the registry, and `fpline open show` serves the history. The plan needs one rendered list of
open rows (R1-cc2-06), plus a one-line pointer in each section.

Resolved items whose resolution text carries design have to move into the section body before their row goes. The
clearest case is OPEN-HYD-3, whose resolution specifies the tabulated GERG world EOS. A design must not live only in
an OPEN record. §5.2 and §57.8 are handled in R1-cc2-09.

| Subsection | Lines | Lines now | Lines after |
|---|---|---:|---:|
| §10.8 | 2339–2360 | 22 | 3 |
| §11.17 | 2827–2838 | 12 | 2 |
| §12.16 | 3193–3208 | 16 | 2 |
| §13.21 (move OPEN-HYD-3's EOS design into §13 first) | 3782–3802 | 21 | 8 |
| §14.18 | 4129–4144 | 16 | 2 |
| §15.10, §16.11, §17.10, §18.10 | 4338–4344, 4700–4710, 5033–5045, 5272–5279 | 39 | 8 |
| §19.8.11 | 5924–5934 | 11 | 2 |
| §25.16, §26.14, §27.14, §28.11 | 8308–8325, 8669–8679, 9010–9022, 9255–9265 | 53 | 8 |
| §37.9 | 10772–10796 | 25 | 3 |
| §54.4, resolved and alias rows | 14489–14629 | 59 | 0 |
| **Total** | | **≈ 274** | **≈ 38** |

The total saving is about 236 lines. With a margin for design text that has to move into section bodies, I claim
about 230. The other mixed subsections (§6.13, §21.15–§24.8, §38.11, §46.14, §50.9, §51.11) keep their tests and
milestones; only their OPEN bullets become pointers.

**How it could fail.** A section reader loses the question text. `fpline open list --section` serves it in one call,
and the rendered §54.4 keeps it in the plan.

```diff
@@ §28.11, the example; every subsection in the table gets the same shape (lines 9255–9263) @@
-### 28.11 OPEN items
-
-- **OPEN-FILE-1.** Canadian filings (CER financial surveillance and toll filings) are not mapped; they enter when a
-  Canadian system is in scope.
-- **OPEN-FILE-2.** PHMSA F 7100.2-1 and F 7000-1.1 part letters must be read from the data dictionaries before
-  GATE-FILE-03.
-- **OPEN-FILE-3.** The final status of the GHGRP rescission and the Subpart W suspension proposal (IW-08 watch).
-- **OPEN-FILE-4.** Naming real pipelines in investor-channel outputs is `OPEN-NAMING-PUBLIC` (owner, §D-I); the
-  default is stable unnamed IDs, with the named internal packet as the record of acceptance (D-12).
+### 28.11 OPEN items
+
+Open: OPEN-FILE-1 to OPEN-FILE-4, as §54.4 states them (`fpline open list --section 28`).
@@ §54.4, resolved and alias rows; examples (lines 14489, 14490, 14492) @@
-| OPEN-CORE-1 | Against D-01: many effect families have no 49 CFR "qualified individual" | Lead | ADR to D-01 | The role the operator's RoleRegistry names (§6.6) | M1 | Resolved (lead): accepted |
-| OPEN-CORE-2 | Does Part 358 bind AI agent principals? | Counsel | OPEN-011 | As OPEN-011 | — | → OPEN-011 |
 | OPEN-CORE-3 | Which regulation anchors `custody_transfer_certified`? | §14 | A primary measurement rule, read | Flag kept false (D-02) | M1 | Open |
-| OPEN-CORE-4 | Should `tariff_effectiveness_claim` be a tenth hard-false flag? | Lead | ADR to D-02 | — | Assembly | Resolved (lead decision 1): yes, the tenth flag; one spelling `return_to_service` |
@@ §54.1, the reading notes (line 14434) @@
-with the resolution. Those rows stay in the register, because the closing record cites them (§54.5).
+with the resolution. Those rows stay in `open.toml`, because the closing record cites them (§54.5); §54.4 renders only open rows, `fpline open show <OPEN-id>` serves the rest, and each section's OPEN subsection is a one-line pointer.
@@ §44.3, `open list` (line 12135) @@
-| `fpline open list [--owner] [--blocking M]`; `open show <OPEN-id>` | read | none | GSL | §54 (IW-11) | M0 |
+| `fpline open list [--owner] [--blocking M] [--section <n>] [--status open\|resolved\|alias]`; `open show <OPEN-id>` | read | none | GSL | §54 (IW-11) | M0 |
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
## R1-cc2-12 — One CompanyBrief definition

- **Sections:** §11.12, §19.8.8, §27.9 and §44.3.
- **Category:** cut/merge. **Confidence:** high. **Lines saved:** about 29.

**Analysis.** CompanyBrief (IW-02) is defined in full four times: §11.12 (2730–2746), §19.8.8 (5864–5875), §27.9
(8902–8911) and §44.3 (12146). §30.9 (9673) adds a fifth, shorter copy. The copies already disagree on GATE-CBR-01's
milestone (R1-cc2-06).

The verb table names §44.3 as the owner, so §44.3 becomes canonical, with a section-ownership list. Each other copy
keeps only what its own section owns:
- §11.12: Alignment's B1 and the 248 refusal;
- §19.8.8: Ratebase's B2 and B3;
- §27.9: the frozen copy inside `aqc_`.

```diff
@@ §11.12 (lines 2730–2746) @@
-**CompanyBrief (IW-02)** [DESIGN]. `fpline company show <subject> --brief [--as-of <anc_>] [--section …]` returns a
-read-only `CompanyBrief` (`cbr_`) for a FERC CID, a PHMSA OPID, a CER company or the gym company of an episode. It
-joins, at one anchor, records that Parts II and III already define, and every cell keeps its knowledge state.
-Alignment owns section B1, identity and jurisdiction: the crosswalk links with match confidence (CID, OPID, CER,
-EIA), affiliates and `ParentLink`s, the facility facts for per-transaction jurisdiction (D-09), and whether Part 358
-applies. B5 (throughput, fuel and LAUF as filed) reads §14.10. B9 lists every `unknown`, `not_observable`, `redacted`
-or `conflicted` cell another section needs. Rules:
-- Each section names the decision family it feeds, and a row that feeds none is dropped.
-- A brief is built for one principal, and its digest is a pure function of (anchor, subject, principal, registry
-  epoch).
-- A `conflicted` link refuses in a decision-facing brief (FPLINE-REF-248).
-- A brief naming a real pipeline is private until the owner's naming decision (FPLINE-REF-346).
-- In the gym the same verb builds on BeliefWorld only, from actor-visible records. The EpisodeSpec carries the
-  anchor of the opening brief, and a request naming a truth handle refuses (FPLINE-REF-610).
-
-The sibling reads are `fpline company list --form 2|6 --has-packet` and `fpline company diff <id> --from <anc_> --to
-<anc_>`. GATE-CBR-01..03 are owned by §44. The gym company v0 brief lands at M1, and real-company briefs at M2.
+**CompanyBrief section B1 (IW-02)** [DESIGN]. The brief is defined once in §44.3. Alignment owns B1, identity and
+jurisdiction: the crosswalk links with match confidence (CID, OPID, CER, EIA), affiliates and `ParentLink`s, the
+facility facts for per-transaction jurisdiction (D-09), and whether Part 358 applies. A `conflicted` link refuses in a
+decision-facing brief (FPLINE-REF-248).
@@ §19.8.8 (lines 5864–5875) @@
-**CompanyBrief** [DESIGN, IW-02]. `fpline company show <subject> --brief [--as-of <anc_>] [--section …]` builds a
-read-only `CompanyBrief` (`cbr_`) for a CID, an OPID, a CER company or the gym company. Ratebase owns **B2**
-(regulated economics: the §19.8.5 screens, packets in their five states, both labelled returns) and **B3** (legal
-status of rates: the D-07 lattice, ceilings, movements); §16.4 supplies **B4** (position events over 36 months).
-Other Parts supply B1 identity and jurisdiction, B5 throughput, fuel and LAUF as filed, B6 integrity, B7 forecasts,
-B8 dates and obligations, and B9 what is not known. Each section names the decision family it feeds and keeps every
-record's knowledge state. The brief passes the wording lint with the flags hard-false, is built per principal, and is
-private by default (INV-RB-09; FPLINE-REF-346). Its digest is a pure function of (anchor, subject, principal,
-registry epoch), and in the gym it is built from BeliefWorld only (TruthWorld is FPLINE-REF-610). Companions: `company
-list --form 2|6 --has-packet` and `company diff <id> --from <anc_> --to <anc_>`. Gates at M2 [TARGET]: GATE-CBR-01
-(byte-identical regeneration, zero uncited numbers), GATE-CBR-02 (forbidden-token test, 610) and GATE-CBR-03 (2
-reader classes × 5 briefs).
+**CompanyBrief sections B2 and B3** [DESIGN, IW-02]. The brief is defined once in §44.3. Ratebase owns **B2**
+(regulated economics: the §19.8.5 screens, packets in their five states, both labelled returns) and **B3** (legal status
+of rates: the D-07 lattice, ceilings, movements). GATE-CBR-01..03 are §52.3's.
@@ §27.9 (lines 8902–8911) @@
-**The CompanyBrief** (`cbr_`, IW-02) is one anchored, evidence-labelled read per company, the same in the gym (on
-BeliefWorld only) and on public data: `fpline company show <subject> --brief --as-of <anc_>`. Sections B1 identity
-and jurisdiction, B2 regulated economics, B3 legal status of rates, B4 position events (next 36 months), B5
-throughput, fuel and LAUF as filed, B6 public integrity evidence, B7 forecasts, B8 dates and obligations, B9 what is
-not known. Each names the decision family it feeds (B2 → `red_`, B4 → `rcd_`, B6 → `igp_` and diligence), and rows
-feeding none are dropped. Its digest is a pure function of (anchor, subject, principal, registry epoch), so the
-frozen `aqc_` copy regenerates byte-identically. Real names follow `OPEN-NAMING-PUBLIC`'s unnamed-ID default. §27
-owns the announcement-frozen copy and its diligence use; IW-02 places the rest in §11, §16, §19.8, §21, §30 and §44,
-with gates GATE-CBR-01..03 (M2), M1 for the gym company and M2 for real companies.
-
+**The CompanyBrief** (`cbr_`, IW-02) is defined once in §44.3. §27 owns the copy frozen inside `aqc_` at announcement
+and its diligence use. The digest is a pure function of (anchor, subject, principal, registry epoch), so the frozen
+copy regenerates byte-identically. B2 feeds `red_`, B4 feeds `rcd_`, and B6 feeds `igp_` and diligence.
@@ §44.3, the CompanyBrief row (line 12146) @@
-| **CompanyBrief** (IW-02, `cbr_`) | One read joins, at one anchor, the records Parts II and III define for a CID, OPID, CER company or gym company, keeping every record's knowledge state. Built for one principal, so counts and absences come only from the caller's lane (INV-SUB-32). Private by default; a brief naming a real pipeline exports only after the owner's naming decision (INV-RB-09, 346). Its digest is a pure function of (anchor, subject, principal, registry epoch). In the gym it is built on BeliefWorld only (INV-GYM-05) and is the first `next_action` at each decision point | GATE-CBR-01 (M1 gym company, M2 real companies): briefs for every Form 2 major and every Form 6 filer with a Page 700 regenerate byte-identically, with no uncited number and every cell that is neither `known` nor `estimated` showing its state. GATE-CBR-02 (M2): gym briefs pass GATE-GYM-OBS-01's forbidden-token test |
+| **CompanyBrief** (IW-02, `cbr_`) | One read joins, at one anchor, the records Parts II and III define for a CID, OPID, CER company or gym company, keeping every record's knowledge state. Built for one principal, so counts and absences come only from the caller's lane (INV-SUB-32). Private by default; a brief naming a real pipeline exports only after the owner's naming decision (INV-RB-09, 346). Its digest is a pure function of (anchor, subject, principal, registry epoch). In the gym it is built on BeliefWorld only (INV-GYM-05) and is the first `next_action` at each decision point. Sections, each naming the decision family it feeds (a row that feeds none is dropped): B1 identity and jurisdiction (§11.12); B2 regulated economics and B3 legal status of rates (§19.8); B4 position events over 36 months (§16.4); B5 throughput, fuel and LAUF as filed (§14.10); B6 public integrity evidence (§21.13); B7 forecasts (§10); B8 dates and obligations (§39.7); B9 every `unknown`, `not_observable`, `redacted` or `conflicted` cell another section needs. A request naming a truth handle refuses (610). Companions: `company list --form 2\|6 --has-packet` and `company diff <id> --from <anc_> --to <anc_>` | GATE-CBR-01 (M1 gym company, M2 real companies): briefs for every Form 2 major and every Form 6 filer with a Page 700 regenerate byte-identically, with no uncited number and every cell that is neither `known` nor `estimated` showing its state. GATE-CBR-02 (M2): gym briefs pass GATE-GYM-OBS-01's forbidden-token test |
```

---


---

<!-- from R1-cc2.md -->
## R1-cc2-17 — Licence-rider and owner-default copies point to §54.2

- **Sections:** §29.2, §45.7 and §55.1.
- **Category:** cut/merge. **Confidence:** medium-low. **Lines saved:** about 13.

**Analysis.** The rider's terms and the D-12 owner defaults are stated in full in §54.2 (OPEN-001 and the queue), and
again in §1.4 Finding 6, §29.2, §45.7 and §55.1. The copies already differ on a legal point:
- §29.2 and §55.1 say "the rights holder's" permission;
- §54.2 and RISK-01 say "the licensor's (owner's)".

I read both rider copies, `frankensim/LICENSE:18–44` and `asupersync/LICENSE:18–44`. Both name a single individual,
the licensor, as the one who gives permission [FACT, read 2026-11-28]. A legal term should be written once. §1.4 Finding 6 stays, because it is
the thesis statement for the owner.

```diff
@@ §29.2 (lines 9313–9317) @@
-**Licence boundary (`OPEN-FSIM-LICENSE`, owner only).** `frankensim/LICENSE:18–44` applies to any covered use from M0
-onward, at every venue. Builds, access, tool delivery, tests or evaluations by or for a Restricted Party that involve
-covered software or derivatives need the rights holder's express prior written permission [FACT; B7 v8 D-12]. So
-evaluating some external model families in a gym that runs covered code waits on the owner. The default is that no
-such use occurs. Hydrotest's M0–M2 path has no frankensim dependency (D-12), so no M0–M2 gate waits on this. [DESIGN]
+**Licence boundary (`OPEN-FSIM-LICENSE`, owner only).** The rider and its D-12 default are stated once in §54.2
+(OPEN-001). For the gym, evaluating Restricted-Party model families in a gym that runs covered code waits on the
+owner. Hydrotest's M0–M2 path has no frankensim dependency, so no M0–M2 gate waits on it. [DESIGN]
@@ §45.7 (lines 12330–12335) @@
-Every sibling carries "MIT with OpenAI/Anthropic Rider" (E034). frankensim's rider (`LICENSE:18-44` @ `819d36bd9`) names
-the Restricted Parties, bars builds, access, tool delivery, tests or evaluations involving covered software by or for
-them without the rights holder's express prior written permission, and must be carried unmodified by derivatives. B7
-D-12 applies it from M0 at every venue. Hydrotest is an AI-agent evaluation environment and lifted files carry the rider
-(§41.7). This is owner-only: OPEN-FSIM-LICENSE defaults to no covered use by or for a Restricted Party, and M0–M2 do not
-depend on frankensim. It is a RISK for the owner and counsel (§53).
+Every sibling carries "MIT with OpenAI/Anthropic Rider" (E034). Its terms, D-12 default and owner are stated once in
+§54.2 (OPEN-001). For this Part, lifted files carry the rider unmodified (§41.7), and the rider is a RISK for the owner
+and counsel (RISK-01, §53).
@@ §55.1 (lines 14751–14759) @@
-shows the queue, and it is empty for M0–M5. The defaults this Part relies on:
+shows the queue, and it is empty for M0–M5. Every default this Part relies on is the one in §54.2's "Default until decided" column.
-
-- OPEN-NAMING-PUBLIC: public outputs use unnamed IDs; the named internal packet is the acceptance and audit record;
-  registration is proved by a published blinded commitment (D-26);
-- OPEN-DATA-KEY: keyless sources only, and a key-only input is `refused`; OPEN-EBB-HARVEST: no EBB collection;
-- OPEN-RB-ADOPTION: private reader trials (`rdt_` records); OPEN-LEADERBOARD: private release channel only;
-- OPEN-FSIM-LICENSE: from M0, no covered use by or for a Restricted Party without the rights holder's written
-  permission (`frankensim/LICENSE:18–44`); OPEN-RL-TRAINING: frozen arms, evaluation only;
-- OPEN-GYM-HUMANS and OPEN-OPERATOR-SHADOW: none; OPEN-ADVISORY-LIABILITY: outputs and the M6 API stay private.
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
## R1-cod1-05 · Bind service sessions to principals and authenticate the dispatch path

**Sections affected** Part V §§44.5, 45.6

The privacy and mint boundaries depend on the service knowing which principal actually sent a request. A peer UID identifies a process account, while OrgSpec principals can share infrastructure. If a gateway accepts a caller-supplied principal or a cached allow decision after a reconnect, the UI's tool exclusions have no authority effect. Resolve credentials to a single server-owned session context and apply the registry policy at dispatch, including for internal and offline consumers. This is useful as soon as the two-chair fixture exists.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -12177,2 +12177,1 @@
-- **`fplined`** serves all three over a local Unix socket with peer-uid checks, with no network listener until the M6
-  read-only API (D-12).
+- **`fplined` [DESIGN].** Use the local Unix socket with peer-uid checks and server-issued process or session credentials. Each binds one world, principal, role set, policy epoch and audience. The gateway authenticates the original principal, and the service derives the effective identity from that binding on every call. Validate the generated verb's class, capability and mode at dispatch. A rejected or stale session cannot transfer a cursor, cache entry or resume handle to a different principal. Through M6 only the read-only API may add a listener under D-12.
@@ -12324,3 +12323,1 @@
-- **HumanAuthorityToken (`tok_`)** (MP §31): a first-party macaroon bound to one effect digest, valid ≤ 15 min, with a
-  single-use nonce. It is minted only by `fpline auth mint` on an interactive terminal, never through MCP or by an
-  agent. In Gym mode, tokens are environment-minted (D-01).
+- **HumanAuthorityToken (`tok_`) [DESIGN].** §6.3 owns the human and Gym minters. Limit the Live mint endpoint to its dedicated credential and authenticated interactive workflow. Refuse mint at service dispatch for any agent or MCP credential under FPLINE-REF-309. Under GATE-CORE-05 exercise two same-uid principals and both direct and relayed requests, then reconnect after an entitlement change. Require the same decisions on reads, caches, replay/status lookup and writes [TARGET].
```

**Confidence** high  
**Category** architecture


---

<!-- from R1-cod1.md -->
## R1-cod1-06 · Checkpoint what the agent actually saw and submitted

**Sections affected** Part V §§39.3, 39.8, 43.6 (interfaces to §§30.6, 35.8)

Recomputing an episode epoch from seeded world streams reconstructs plant behavior. It does not recover a previously billed model call, a reviewer response or an agent action received after the checkpoint. Double billing, skipped attempts and divergent resume are possible even with a reproducible plant. Persist the small decision transcript at the input/output boundary and retain checkpoint-based replay for bulk world state. This also makes the D-23 audit complete across restarts.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -11143,3 +11143,1 @@
-- `Episodic`: group commit with fsync at each management-epoch checkpoint and at episode seal (SLO-SUB-02). For an
-  episode's own log. A crash between checkpoints loses at most one epoch, which the episode engine recomputes
-  deterministically from the checkpoint and its seed-derived streams.
+- `Episodic` [DESIGN]: group-commit reconstructible world events at the management checkpoint and at seal (SLO-SUB-02). Before delivering a non-reconstructible outcome to an agent, or applying an accepted command from it, journal the exchange id, accepted command, observation and response digests, action disposition, applicable charged-call receipt and obligation transition. Record any body needed for resume in the principal's eligible lane. Recover from the last complete checkpoint plus admitted exchanges. For a pending provider call, reconcile its original attempt and accounting before any newly charged retry.
@@ -11279,4 +11277,1 @@
-- **Replay.** `fpline replay verify --anchor <anc_>` rebuilds every projection from genesis and compares digests.
-  Episode replay follows D-20: the scorer draws each world seed from OS entropy with a ≥ 128-bit nonce, publishes only
-  its hash commitment in the preregistration, and reveals the preimage after the release decision (MOR C017, C029);
-  replay must then reproduce every observation digest and the scorecard digest (PO-TRENCH-6).
+- **Replay [DESIGN].** `fpline replay verify --anchor <anc_>` rebuilds projections and compares digests. Episode verification feeds the recorded calls and dispositions to the pinned engine and validates observation and scorecard digests under D-20 and §43.1. It never queries a model provider. Gate the transcript on a crash before provider acknowledgement, after acknowledgement, and after a visible result but before the next epoch checkpoint. Require identical resumed obligations, accepted actions and charge accounting to the uninterrupted run [TARGET; PO-TRENCH-6]. Confirmation transcripts remain within the D-20 seal and principal lanes until authorized release.
```

**Confidence** high  
**Category** robustness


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
## R1-cod1-16 · Return the same structured continuation on CLI, MCP and TUI

**Sections affected** Part V §§44.2, 44.5

A shell string in the robot envelope lacks typed arguments, a stable verb identity and a machine-visible commit boundary. MCP-first agents would have to parse local CLI syntax, and a refusal with no action the agent can take still has to invent a runnable command. Generate a portable invocation object from the registry. It preserves one surface while letting each client render the appropriate affordance. Users can still copy a CLI example without asking the model to reconstruct a quoting or retry policy.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -12063,1 +12063,1 @@
- "next_actions":[{"cmd":"fpline packet prepare --kind ratebase --screen rsc_…","why":"…"}]}
+ "next_actions":[{"verb_id":"packet.prepare","schema_version":1,"args":{"kind":"ratebase","screen":"rsc_…"},"anchor":"anc_…","class":"prepare","disposition":"caller_submit","why":"…"}]}
@@ -12081,4 +12081,6 @@
-Exit 1 is never emitted, so a panic is distinguishable from every designed outcome (MP §30). `registries/refusals.toml`
-is the single source: each row has `code`, `family`, `exit`, `title`, `why`, `fix` (command templates), `retryable` and
-`docs`. A refusal object carries `{code, title, why, evidence[], fix[], retry_after?, also_failing[]}`; every `fix` is a
-runnable command, never prose (G-REF-1).
+Exit 1 is reserved for undesigned failure. `registries/refusals.toml` defines each refusal's code, exit, message,
+disposition and typed action templates [DESIGN]. `fix[]` and `next_actions[]` bind a canonical verb id, schema version,
+structured args and any required anchor or derivation of the request key. Dispositions distinguish safe read/compute,
+caller-submitted changes, designated-human review, and a terminal reason code without a callable fix. At render,
+show only actions available to the active principal and mode. CLI argv, MCP calls and TUI actions render from the
+same object. Never form trusted routing fields from free text.
@@ -12168,6 +12170,6 @@
-- **MCP.** The satellite `fpline-mcp` (FD-FMCP-00) serves clusters of ≤ 7 tools each: `ratebase`, `filings`, `tariff`,
-  `forecast`, `trench` (anchors, obligations, as-of), `gym` (observe and act, inside an episode only) and `doctor`.
-  Tools are read, compute, `prepare_*` or record only. No `admin` verb is generated (`auth mint`, `repair run`), so no
-  tool mints or redeems an authority token (INV-CORE-05, §45.6). INT-FMCP-001 checks schema and output parity with the
-  CLI on every example. KILL-MCP replaces fastmcp with a hand-written stdio JSON-RPC server generated from the same
-  registry.
+- **MCP [DESIGN].** Publish a bounded catalog per capability cluster and expose the active session's available verbs,
+  schemas and continuation object through the same registry as robot-docs. A client must be able to finish NS-10
+  starting from the connected cluster, including paging and switching to an eligible cluster, without a CLI escape.
+  The service rejects any admin call from an MCP credential. INT-FMCP-001 compares the canonical request, refusal,
+  result and follow-up across CLI and MCP, including a paged result and an authorized prepare boundary. KILL-MCP
+  retains a stdio transport over the same registry.
```

**Confidence** high  
**Category** ergonomics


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
## R1-cod1-20 · Make an integrity repair a new verified generation

**Sections affected** Part V §§39.11, 44.6

A plan digest authenticates the repair plan but does not establish that its target remains the generation the operator reviewed. Truncating after a torn tail can also remove records already cited by an external release or a gate. Preserve original segments and publish a verified replacement generation only after matching known commitments and checking all downstream obligations. This protects evidence during the ordinary incident where a healthy writer resumes between diagnosis and approval.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -11369,4 +11369,7 @@
-**Failure modes, each with a deterministic fallback.** F1 `fplined` down: the CLI answers read-only from projections and
-says so. F2 torn segment (CRC or chain failure at open): read-only mode; `repair prepare` plans a truncation to the last
-verified record and keeps the evidence. F3 projection behind or corrupt: discard and rebuild; freshness-required queries
-refuse (540, 541). F4 FA unavailable: the outbox keeps intents, the shadow executor continues, and replay uses the same
+**Failure modes, each with a deterministic fallback [DESIGN].** F1 `fplined` down: serve only an authorized, explicitly
+stale snapshot with its cut and provenance, otherwise refuse. F2 torn segment: stop writes in the affected context.
+`repair prepare` records the immutable source bytes, retained verified prefix, expected heads, affected anchors and
+obligations. Rebuild a new generation, then check its prefix against published anchors and independent receipts before
+switching. Any committed range that is unrecoverable remains explicit and keeps dependent outputs withheld. F3
+projection behind or corrupt: rebuild and refuse freshness-required queries while rebuilding (540, 541). F4 FA
+unavailable: preserve intents, continue the shadow executor and replay the same
@@ -12185,3 +12188,4 @@
-- **Repair.** `fpline repair prepare` writes a plan document and prints its digest. `fpline repair run <digest>` (admin)
-  executes exactly that plan. Nothing is repaired automatically [DESIGN, MP §30]: an unreviewed repair of an authority
-  log is how evidence is lost.
+- **Repair [DESIGN].** `repair prepare` returns an immutable artifact binding the affected context, source segment
+  digests, current heads, recovery actions and evidence. `repair run <digest>` authenticates the admin and checks the
+  recorded heads before switching to the verified new generation. Preserve the old generation and its forensic
+  access rules. Lab-test a head advance after review and interrupted repair publication under GATE-TRENCH-LAB-01.
```

**Confidence** high  
**Category** robustness


---

<!-- from R1-cod1.md -->
## R1-cod1-21 · Require immutable exact inputs through projection and reproduction

**Sections affected** Part V §§38.2, 39.5

§38.2 groups a measured engine result and a filed number under one fixed-scale decimal and one float-to-exact conversion. This invites re-parsing a filing through a float and rounding away a source digit, even though the workpaper and exact allocation contracts depend on the original precision. Projection INTEGER fields also need a defined behavior when a value is outside the indexed range. Distinguish native source decimal from a reporting quantization, using one exact authority representation and explicitly bounded index keys.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -10891,4 +10891,5 @@
-**Representations [DESIGN].** Engines compute in `f64` under the determinism classes of §43. Values that cross into the
-authority log, the FA outbox or a filing reproduction use `ExactQty`: an `i128` scaled decimal with a scale declared per
-kind (10⁻³ Dth, 10⁻³ Mcf, 10⁻² bbl, 10⁻⁹ for fractions) [DESIGN]. `f64 → ExactQty` is an explicit, logged HalfEven
-rounding; it is never implicit (FMT-QTY-1 is the codec).
+**Representations [DESIGN].** Preserve filed and contracted decimals directly as mantissa, scale, kind and basis, with
+the source token available through lineage. Carry full checked precision until the rule names its rounding stage.
+Engine-produced quantities use `f64` under §43 and convert to the target `ExactQty` scale once under its registered
+rounding rule, which the receipt cites. Overflow is a typed refusal. FMT-QTY-1 encodes both source precision and
+declared reporting scale where needed.
@@ -11167,3 +11168,4 @@
-- fsqlite, pinned by git rev at or after `2fd94f0f7` (D-27), is the projection store: filing tables, tariff tables, FTS5
-  over tariff and order text, an R-tree over segment and HCA geometry, scheduling grids and the leaderboard view. Money
-  and volumes are stored as INTEGER minor units (R2 §3) [DESIGN].
+- fsqlite is the projection store under the exact D-27 lock. Store the authoritative decimal in the exact FMT-QTY-1
+  representation or resolve it by immutable reference. Use INTEGER lookup keys only after a checked conversion;
+  projection fallback must preserve ordering and inclusion for values outside that index range. GATE-STORE-01 compares
+  the log and projected answers for high-scale, negative and wide values and rejects silent coercion [DESIGN].
```

**Confidence** high  
**Category** correctness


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
## R1-cod1-23 · Keep the one-core qualification and the entire episode cost measurable

**Sections affected** Part V §§39.3, 41.8, 43.3

§43.3 makes the fixture look fixed at a 30-minute step and suggests that intra-episode parallelism can recover a failed one-core gate. §39 imputes a total from a per-batch tail objective, which cannot bound cumulative time. Price checkpoints, command-journal costs and event retries explicitly and keep the D-19 denominator and workload unchanged. Measure worker parallelism as an additional campaign result. For example, even a fast solver leaves a failed D-19 gate when serialization, checkpoint I/O or event retries push the required episode over the time limit.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -11146,4 +11146,4 @@
-- Why: at 10–100 authority facts per simulated gas day, a 10-year episode has 3,650 gas-day batches (B4 §5 H-B4-9). At
-  250 ms each that is ≤ 15 min of commit time [HYP, B4 budget], against D-19's ≤ 60 s for a 10-year episode. Durable
-  commits would dominate. The alternative "keep episode actions out of any log" was rejected, because replay and the
-  post-episode conduct audit (D-23) need the full action log.
+- **Cost reporting [DESIGN; D-19].** Freeze per-fixture batch count, event mix, bytes, checkpoint spacing and durability
+  profile before running. Measure aggregate serialization, journal, checkpoint and fsync time on the same qualified
+  runs that report solver-only and end-to-end time. A per-commit latency percentile cannot certify cumulative runtime.
+  Retain the action log and conduct evidence in every scored run (D-23).
@@ -11707,1 +11707,1 @@
-| **Whole jobs only** (D-28) | No RPC inside a coupled Newton iteration. A later coupled candidate needs same-host receipt parity with a qualified direct consumer and IPC adding ≤ 10% to matched direct wall time [TARGET]; the tested thermochemistry architecture's measured per-exchange latency already fails that |
+| **Whole jobs only** (D-28) | Exclude per-iteration RPC in coupled Newton work. A later candidate needs same-host typed receipt parity and both D-28 IPC limits [TARGET]: measured extra wall time ≤ 10% of matched direct wall time and IPC taking ≤ 10% of qualified candidate end-to-end wall time. The tested architecture remains refuted. |
@@ -11982,10 +11982,8 @@
-- **Cost (B7 D-19, GATE-PHYS-THRU) [TARGET].** One core advances an unbroken ten-year episode of 3,652.5 simulated days
-  in ≤ 60 s, which is ≥ 219,150 simulated days per wall-clock hour, or 16.4 ms per gas day [computed]. The gate states
-  core count, step and grid together (SYN-01): one core, the D-15 configuration qualified per workload (here Δt = 30
-  min, Δx ≤ station spacing/4). Workloads: SYS-HYD-1 (the pinned manufactured 26-node Y case with three clamped
-  stations) and the pinned multi-station scale fixture (≥ 100 nodes, ≥ 8 active clamped stations); GasLib serves only
-  under owner-approved terms (D-14; OPEN-HYD-6 blocks M3, and without approval SYS-HYD-1 runs on the manufactured
-  network alone). Solver-only and end-to-end times, steps, rejections, retries and hardware are reported apart. B1's
-  planning quickie (single run, Python) gave 0.020–0.034 s per gas day at Δt = 1 h, Δx = 10 km, an extrapolation, not a
-  pass. If the gate fails in Rust at M3, intra-episode parallelism over a *fixed* subnetwork partition is admitted by
-  ADR, keeping DeterministicPerIsa.
+- **Cost [TARGET; B7 FINAL D-19, GATE-PHYS-THRU].** One core advances an unbroken, accuracy-qualified ten-year episode
+  of 3,652.5 simulated days in ≤ 60 s on each pinned workload. Exercise manufactured SYS-HYD-1 and the multi-station
+  fixture with ≥ 100 nodes and ≥ 8 active clamped stations. Pin the D-15 mesh, qualified event and event-free
+  configurations, switches, retry budget and reference trajectory. Add GasLib only under owner-approved terms. Report
+  steps accepted/rejected, clamp activity, event refinement, solver-only and end-to-end wall time including §39.3,
+  and hardware and build. Separately measure calls, tokens, retries, compute and wall time for the agent campaign
+  shape [DESIGN]. A miss stays a miss. Repeat after measured changes on the same one-core workload. Any later multi-core
+  result reports its own throughput and cannot satisfy the one-core target.
```

**Confidence** high  
**Category** performance


---

<!-- from R1-cod1.md -->
## R1-cod1-24 · Bound interactive output and benchmark user-visible latency under load

**Sections affected** Part V §§39.12, 44.2

A single warm-read p95 gives no guarantee that a CompanyBrief fits an agent's observation budget or that pagination is cheap. A huge lineage can be technically correct and still time out or crowd out the instructions an agent needs to finish. Version a compact view with deterministic paging and measure the complete operation under realistic concurrency and background work. The same fixture can expose the cost of MCP versus CLI without adding a runtime.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -11416,4 +11416,9 @@
-| SLO-SUB-06 | `fpline` cold start to first byte ≤ 50 ms |
-| SLO-SUB-07 | Read verb on a warm projection, p95 ≤ 200 ms |
-| SLO-SUB-08 | `fpline doctor` without replay ≤ 5 s |
-| SLO-SUB-09 | `anchor diff` over 30 days of M0 contexts, p95 ≤ 2 s (IW-05) |
+| SLO-SUB-06 | Cold CLI start to first framed byte ≤ 50 ms. Also report time to the terminal envelope on the same calls. |
+| SLO-SUB-07 | Warm first-page read p95 ≤ 200 ms on the frozen mixed-workload profile below. Report queue, service, render and transport time with p50/p95/p99 and all refusals. |
+| SLO-SUB-08 | `fpline doctor` without replay ≤ 5 s |
+| SLO-SUB-09 | First useful page of a 30-day `anchor diff` over M0 contexts p95 ≤ 2 s (IW-05). Report full traversal time and bytes independently. |
+
+**Workload contract [DESIGN].** Freeze host, concurrency, representative cohort sizes, authorized fanout, page limits,
+cache state and background ingest or replay before measurement. Cover bare triage, CompanyBrief, anchor diff and
+claim lineage through CLI and MCP once admitted. Keep the response bytes, truncation/pagination status, latency and
+refusal codes together. Compare to a quiet warm baseline and report the busy case at its offered load.
@@ -12052,2 +12057,4 @@
-NDJSON on stdout: zero or more `progress` lines, then exactly one terminal line. Human text goes to stderr only. Output
-is NDJSON when stdout is not a terminal or `--json` is given; `--human` forces text [DESIGN].
+Robot stdout uses NDJSON with zero or more progress lines and one terminal result or refusal. Human mode is explicit
+[DESIGN]. Each verb declares page and byte limits. Page tokens bind anchor, principal, policy epoch, sort key and
+query fingerprint. Return coverage and an eligible continuation when capped. A continued request either serves the
+same authorized cut or requires a restart. Test a concurrent append and a permission change between pages.
```

**Confidence** high  
**Category** performance


---

<!-- from R1-cod1.md -->
## R1-cod1-29 · Admit only active dependency rows and measure first-slice delivery risk

**Sections affected** Part V §§40.2, 42.4, 42.5

Treating every transitive package as a hand-maintained foundation row duplicates the lock. Requiring all 75 design-budget entries to look like live crates at M0 encourages placeholder projects, while the 32-agent-day estimate excludes acceptance and operational proof. Retain the complete inventory and all declared budgets, but generate mechanical dependency facts and audit operation-specific slices. This reduces ledger upkeep and makes the first Ratebase replay on a clean host the scheduling input.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -11443,3 +11443,4 @@
-**`xtask check-stack-lock`** fails CI if a `Cargo.lock` package outside `fpline-*` has no row, a rev or checksum differs
-from its row, a crate outside `confined_to` depends on the row, a second package id for any Cx-carrying crate appears,
-or the `toolchain` row differs from `rust-toolchain.toml` (FPLINE-REF-500, 501, 509).
+**`xtask check-stack-lock` [DESIGN].** Record the authored foundation policy once. Generate the exhaustive package
+inventory from each milestone lock and the resolved features and target closure. Verify all names, source identities,
+revs and checksums against that inventory and the foundation admission policy. Fail on stale output, out-of-scope
+imports, a second Cx-carrying package id or toolchain mismatch (500, 501, 509).
@@ -11534,1 +11535,1 @@
-- **INV-SUB-15.** Every non-`fpline-*` package in `Cargo.lock` has a stack-lock row whose rev and checksum match.
+- **INV-SUB-15.** Every non-`fpline-*` package has an exact generated inventory entry for its resolved profile and a recorded admission route. Foundation rows carry the authored scope and behavioral evidence.
@@ -11896,4 +11897,4 @@
-- **M0.** The M0 slice of the 31 crates first shipped at M0 is about 115k LOC [TARGET]: the earlier 100k plus the
-  crosswalk identity, tariff ceiling, Page 700 re-render and authz world-and-principal slices, and the gate, question,
-  wording and watch registries. At mining's median velocity of about 3,540 LOC per agent-day (MP §28) [FACT for mining;
-  HYP for transfer] that is about 32 agent-days.
+- **M0 [TARGET].** Treat 115k LOC as a scope forecast. In the first Ratebase workpaper-to-robot replay, measure time
+  by ingest, implementation, integration and oracle/checking work. Update elapsed critical-path estimates from that
+  slice, with gate dependencies and the remaining first-consumer work visible. Use the result to defer general
+  adapters and unused schema variants while preserving the D-12 M0 acceptance bundle [DESIGN].
@@ -11917,2 +11918,3 @@
-- **GATE-NAME-01 (M0)** `xtask check-names` passes, and `registries/budgets.toml` has 75 rows. **GATE-SCOPE-01 (M0, then
-  every PR):** `xtask check-layers` and `xtask check-scope` are clean.
+- **GATE-NAME-01 (M0) [TARGET].** Check every active crate and generated verb against the name and budget registries.
+  Mark future names and budgets planned, and check there is no undeclared active crate. **GATE-SCOPE-01 (M0, then
+  every PR):** verify the declared budgets and layers on each active profile.
```

**Confidence** medium  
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

