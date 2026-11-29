# Round 4 items routed to P1

<!-- from R4-agy1.md -->
### `R4-agy1-04` — `stamp draft prepare` and `stamp act register` collide on key family `filing`, contradict Shadow rules, lack separate draft/act `OB-` clocks, and leave WF-08's Gym filing act uninvocable

- **Classification:** `structural`
- **Confidence:** `high`
- **Category:** `architecture`
- **Plan sections affected:** §5.3 (ll. 1143, 1198–1203), §28.1 (ll. 9794–9796, 9801–9802), §28.9 (ll. 9991–9999), §39.7 (l. 12195), §44.3 (ll. 13186–13187), §44.4 (ll. 13269–13279)

#### Analysis & Rationale
Round 3 separated Stamp's draft preparation from the filing act across WF-01, WF-02, WF-05, WF-08, WF-09, and §28.9 (`R3-cod1-05`, `R3-cod1-09`), but left four interlocking structural defects:

1. **Direct key-family collision (`560 KeyConflict`):** In §44.3 (ll. 13186–13187) and §44.4 (l. 13279), both `fpline stamp draft prepare <form> --period <p>` (`record → filing`) and `fpline stamp act register` (`admin → filing`) share the exact same key family `filing`. Preparing a draft for `(world, scope, form, period)` and then registering the human's `DisclosureAct` (`dsa_`) for the same filing collide on `fpline1:<world>:filing:<scope>:<form>:<period>:g0` with different verbs/request digests → guaranteed `FPLINE-REF-560`. This is the exact collision Round 3 fixed for `auth mint` (`release`) and `effect review register` (`review`).
2. **Missing arguments and Shadow contradiction on `stamp act register`:** Unlike `auth mint` and `effect review register`, `stamp act register` (l. 13187) specifies no flags (`--draft <drf_>`, `--expect-digest <digest>`, `--accession <id>`, `--filed-at <ts>`, `--key <k>`) and no Gym refusal code (`309`). Worse, ll. 13187 and 9993 permit `stamp act register` in **Shadow** (*"S, L, interactive authorized filer"*), contradicting §28.1 rule 5 (ll. 9801–9802: *"Real filers get comparisons only. In Shadow mode Stamp ... never produces a filing on a real company's behalf"*), §28.9 (l. 9998: *"Shadow cites separately ingested filing evidence"*), and §5.3 (l. 1202). In `ShadowPublic`, no operator filer exists; `stamp act register` is valid only in `Live` (and an owner-approved `ShadowOperator` recording an operator's own historical act), refusing `ShadowPublic` and `Gym` with `309`.
3. **Unreachable Gym filing act in WF-08 (and WF-02/WF-05/WF-09):** `stamp draft prepare` is `record → filing` (*"draft evidence only"*, l. 13186) — an internal record, **not** a prepared `effect` that enters the Gym `FilingOfficer` approver queue. Meanwhile `stamp act register` is `admin` (*"stays outside the recipe"*, l. 1203). Consequently, a Gym agent has **no registered effect verb or family** to submit a rendered `drf_` to the Gym `FilingOfficer` persona so the environment can mint its `SimAct` and file with the sim regulator! §5.3 (ll. 1200–1201) alludes to *"a separately declared intent leg with a registered schema, effect and its own `SimAct`"*, yet no such effect family exists in §44.3, §44.4, or §28.9.
4. **Missing distinct `OB-` clocks in §39.7:** §5.3 (ll. 1198–1199) and §28.9 (l. 9997) require *"separate draft and filing obligations, dates and completion evidence"*, and `GATE-WF-01` (§52.3 l. 15419) requires *"every clock is a registered `OB-` kind"*. Yet §39.7 (l. 12195) defines only `OB-FILING` as *"The filing is harvested and parsed into FilingFacts, or recorded missing"* (the Shadow ingest clock), with no separate `OB-FILING-DRAFT` and `OB-FILING-ACT` clocks for the operator/Gym draft and filing-act legs!

**Resolution:**
- Split key families cleanly: `filing_draft` for `stamp draft prepare` (`record → filing_draft`), `filing_submit` (`EFFECT-FILE-SUBMIT`, prepared via `effect prepare filing_submit` citing `<drf_>` and its digest, approved by `FilingOfficer`) for submitting a finalized draft to the Gym `FilingOfficer` persona (`SimAct` → sim regulator) or to Live's `FilingOfficer` advisory docket (Shadow follows §6.4 counterfactual/analysis-only), and `KEY-FILING-ACT` (`filing_act`, `admin → filing_act`) for interactive `stamp act register --draft <drf_> --expect-digest <digest> --accession <id> --filed-at <ts> --key <k>` (`L` and authorized `ShadowOperator` only; `G` and `ShadowPublic` → `309`).
- Register `OB-FILING-DRAFT` and `OB-FILING-ACT` alongside `OB-FILING` in §39.7.

#### Proposed Change
```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -1143,1 +1143,1 @@
-| WF-08 | Annual filing season | Each applicable obligation in the Stamp calendar (§28.2). Route the 1 July index to WF-02 | Consume the applicable annual close and evidence, including an eligible WF-03 draft for any shared report. Where WF-08 owns preparation, run `stamp draft prepare <form> --period <p>` with eligible vintages. Review edits and gaps and track the filing act separately under §28.1 [DESIGN] | Financial controller, TF rates, TF integrity. Authorized filer or Gym persona owns the act | `drf_` and edit disposition for the draft leg. The act leg needs the matching `dsa_` and filed vintage, or in G the environment's matched `SimAct` and disclosure record | M2 Form 2/6 draft legs when the owning renderer ships. Other forms and acts follow §28 [TARGET] |
+| WF-08 | Annual filing season | Each applicable obligation in the Stamp calendar (§28.2). Route the 1 July index to WF-02 | Consume the applicable annual close and evidence, including an eligible WF-03 draft for any shared report. Where WF-08 owns preparation, run `stamp draft prepare <form> --period <p>` (`OB-FILING-DRAFT`) with eligible vintages, review edits and gaps, then hand off `effect prepare filing_submit` citing `<drf_>` and its digest for the filing leg (`OB-FILING-ACT`) under §28.1 [DESIGN] | Financial controller, TF rates, TF integrity; `FilingOfficer` (L) or Gym filer persona owns the act | `drf_` and edit disposition for the draft leg (`OB-FILING-DRAFT`). The act leg (`OB-FILING-ACT`) needs the matching `dsa_` and filed vintage (L), independently ingested filing evidence (S), or in G the `FilingOfficer` persona's matched `SimAct` and disclosure record | M2 Form 2/6 draft legs when the owning renderer ships. Other forms and acts follow §28 [TARGET] |
@@ -1198,6 +1198,7 @@
-- **Filing legs.** Use §28's form applicability and stages and give each draft and act its own clock, producer
-  and evidence. Q4 uses the applicable annual leg. A draft closes only preparation. The filing clock stays open until
-  its own disposition. A simulated intent is eligible only for a separately declared intent leg with a registered
-  schema, effect and its own `SimAct`. Draft credit requires the renderer's `drf_`. The Gym environment records the
-  filer persona's act. Shadow may cite a separately ingested filing or register a counterfactual on its own branch.
-  The human-only `stamp act register` stays outside the recipe.
+- **Filing legs.** Use §28's form applicability and stages and give each draft (`OB-FILING-DRAFT`) and act
+  (`OB-FILING-ACT`) its own clock, key family, producer and evidence. Q4 uses the applicable annual leg. A draft
+  (`stamp draft prepare`, `filing_draft`) closes only preparation. Submitting a finalized draft for filing uses
+  `effect prepare filing_submit` (`EFFECT-FILE-SUBMIT`, `FilingOfficer` role), citing `<drf_>` and its digest: in
+  G the sealed `FilingOfficer` persona reviews and records its matched `SimAct`; in L it routes the draft to
+  `FilingOfficer` while `stamp act register` (`filing_act`, `admin`) stays outside the recipe; in S it takes §6.4's
+  counterfactual/analysis-only branch while observed filings cite separately ingested `FilingFact`s (`OB-FILING`).
@@ -9991,9 +9991,12 @@
-Verbs (§44.3): `fpline stamp calendar show` (filings due, with clocks), `stamp draft prepare <form> --period` (a Draft
-with gaps and edit checks; record → `filing`), `stamp draft diff` (draft against filed FilingFacts), `stamp xbrl run` (a
-local validation result, or a gym-only instance), `stamp act register` (a `dsa_`; admin, the human filer's verb in
-Shadow and Live, never an agent's; Gym records a `SimAct`) and `stamp investor show <entity>` (M4).
+Verbs (§44.3): `fpline stamp calendar show` (filings due, with clocks), `stamp draft prepare <form> --period <p>` (a Draft
+with gaps and edit checks; record → `filing_draft`), `stamp draft diff` (draft against filed FilingFacts), `stamp xbrl run` (a
+local validation result, or a gym-only instance), `effect prepare filing_submit` (submits a finalized `drf_` and its digest
+for `FilingOfficer` review; effect → `filing_submit`, `EFFECT-FILE-SUBMIT`), `stamp act register --draft <drf_> --expect-digest <digest> --accession <id> --filed-at <ts> --key <k>`
+(a `dsa_`; admin → `filing_act`, interactive `FilingOfficer` in Live and authorized `ShadowOperator` only; G and
+`ShadowPublic` → 309) and `stamp investor show <entity>` (M4).
 
 WF-01, WF-03 and WF-08 select forms on §28.2's actual filing calendar, including the applicable annual form
-at Q4. Record separate draft and filing obligations, dates and completion evidence. A shared WF-03 report draft
-has one originating step under §5.3. The Gym environment records the matched filer `SimAct`. Shadow cites
-separately ingested filing evidence. A registered simulation of intent supplies evidence only for its intent leg.
+at Q4. Record separate draft (`OB-FILING-DRAFT`) and filing-act (`OB-FILING-ACT`) obligations, dates and completion
+evidence. A shared WF-03 report draft has one originating step under §5.3. In Gym, releasing `filing_submit` causes
+the `FilingOfficer` persona to record the matched `SimAct`. `ShadowPublic` cites separately ingested filing evidence
+(`OB-FILING`). A registered simulation of intent supplies evidence only for its intent leg.
@@ -12195,1 +12195,3 @@
-| OB-FILING | A filing deadline is registered (for example Page 700 by 18 April, B5) | The filing is harvested and parsed into FilingFacts, or recorded missing | §28, §47 |
+| OB-FILING | A public filing deadline is registered for external observation (for example Page 700 by 18 April, B5) | The filing is harvested and parsed into FilingFacts, or recorded missing | §28, §47 |
+| OB-FILING-DRAFT | A company filing calendar item enters its preparation window (§28.2) | Rendered `drf_` and edit-check disposition recorded (`filing_draft`), or explicit not-applicable disposition | §28 |
+| OB-FILING-ACT | A company filing calendar item becomes due for submission (§28.2) | Matching `dsa_` and filed vintage (L), matched `FilingOfficer` `SimAct` and disclosure record (G), independently ingested filing (S), or explicit missed/waived disposition | §28 |
@@ -13186,2 +13186,2 @@
-| `fpline stamp draft prepare <form> --period <p>` | prepare | record → `filing` | GSL, subject to renderer and form scope | §28.9; draft evidence only | By renderer (§28.10) |
-| `fpline stamp act register` | admin | admin → `filing` | S, L, interactive authorized filer. G records its matched `SimAct` in the environment | §28.1, §28.9 | By filing leg (§28.10) |
+| `fpline stamp draft prepare <form> --period <p>` | prepare | record → `filing_draft` | GSL, subject to renderer and form scope | §28.9; draft evidence only (`OB-FILING-DRAFT`). Filing submission uses `effect prepare filing_submit` (`EFFECT-FILE-SUBMIT`) | By renderer (§28.10) |
+| `fpline stamp act register --draft <drf_> --expect-digest <digest> --accession <id> --filed-at <ts> --key <k>` | admin | admin → `filing_act` (`KEY-FILING-ACT`) | L and authorized `ShadowOperator` (interactive `FilingOfficer`); G and `ShadowPublic` → 309 | §28.1, §28.9; closes `OB-FILING-ACT` in L without colliding with `filing_draft` | By filing leg (§28.10) |
@@ -13274,6 +13274,8 @@
 | EFFECT-CAPX-ABANDON | `abandon` | Segment and abandonment case | §26.12, §27.7, WF-09 |
+| EFFECT-FILE-SUBMIT | `filing_submit` | Respondent scope, `<form>.<drf_>` (tcoord `<period>`) | §28.9, WF-01/02/05/08/09 (`FilingOfficer` review / Gym `SimAct`) |
 | KEY-RELEASE | `release` | Effect's original authority scope, `eff_` | §6.4, interactive approval and release |
 | KEY-REVIEW | `review` | Effect's original authority scope, `eff_.<disposition>` | §6.4, interactive information request or rejection |
 | KEY-RECONCILE | `reconcile` | Effect's original authority scope, `eff_` | §6.4, repair request with separate original-key lookup |
+| KEY-FILING-ACT | `filing_act` | Respondent scope, `<form>.<drf_>` (tcoord `<period>`) | §28.9, interactive human `DisclosureAct` registration |
 
-WF-02 uses the existing `ratecase` family and §19.10's case slot. Stamp retains `filing` under §28.9.
+WF-02 uses the existing `ratecase` family with stage-qualified case slots (§19.10). Stamp splits `filing_draft` (draft record), `filing_submit` (`EFFECT-FILE-SUBMIT`) and `filing_act` (`KEY-FILING-ACT`) under §28.9.
```

---


---

<!-- from R4-agy1.md -->
### `R4-agy1-05` — `roles.toml` (§6.6) omits approving roles for all Round-3 workflow effect families, `ratecase`, `fa.<slot_kind>`, §6.10 wall crossings, and `effect review register`'s review role

- **Classification:** `structural`
- **Confidence:** `high`
- **Category:** `correctness`
- **Plan sections affected:** §5.3 (ll. 1139, 1153–1160), §6.6 (ll. 1538–1553), §44.3 (l. 13173)

#### Analysis & Rationale
§6.6 (l. 1552) binds authorization mechanically: *"A token minted by a human whose role does not cover the family is FPLINE-REF-306 `RoleNotHeld` (exit 7)."* In Round 2, `BillingIssuer` and `TrackerFiler` were added to §6.6 specifically to prevent `306` on `bill` and `trueup`. In Round 3, however, new committing families and review operations were added without updating §6.6:
1. `recontract` (`EFFECT-CAP-RECONTRACT`, WF-04) — §5.3 uses unregistered prose *"authorized contracting role"*.
2. `ratecase` (WF-02, both §4 filing and settlement) — §5.3 uses unregistered prose *"Tariff role"*.
3. `sanction` (`EFFECT-CAPX-SANCTION`, WF-05), `bid` (`EFFECT-DEAL-BID`, WF-07), `abandon` (`EFFECT-CAPX-ABANDON`, WF-09) — §5.3 uses unregistered prose *"authorized capital or company decision role"*.
4. `fa.<slot_kind>` (`books slot prepare`, WF-10 close & §25.11) — completely absent from `roles.toml` (the existing `Controller` row at l. 1540 is a 49 CFR 192.3 SCADA pipeline controller with *"None from fpline through M6"*!).
5. The six §6.10 wall-crossing effect families (`ServiceRequestAnswer`, `PublicRelease`, `DisclosureNotice`, `ConsentedDisclosure`, `RecordedExchange`, `EmergencyExchange`) — §6.10 (l. 1740) says *"Each crossing family registers the predicate, approving role..."*, yet none is mapped in §6.6.
6. **Review roles for `effect review register`:** §6.4 (l. 1364–1366), §44.3 (l. 13173), and §45.6 (l. 13477) require *"interactive human holding the review role"*, yet `roles.toml` has no `review_roles` column or inheritance rule defining which roles may call `effect review register` without triggering `306`.

#### Proposed Change
```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -1153,7 +1153,7 @@
 - **Action bindings.** For WF-04, bind the root right, origination `pev_`, selected `rcd_` alternative, exact terms,
   counterparty and window in `recontract` (contract scope, root right and window as subject, `NT`). The
-  contracting role's resulting receipt cites the effective contract or turnback vintage. Capacity release is a
+  `ContractingOfficer` (`roles.toml`, §6.6) receipt cites the effective contract or turnback vintage. Capacity release is a
   separate operation under §16. For WF-02, bind the `red_`, docket or intended case, selected action and package or
-  settlement terms to `ratecase` under the Tariff role with §19.10's case slot. The filed act, acceptance and
-  effective rate are independently observed. For WF-05, WF-07 and WF-09 use `sanction`, `bid` and `abandon` with the
-  authorized capital or company decision role. With `NT`, key by project system and FID, buyer book and case, or
+  settlement terms to `ratecase` under `TariffOfficer` with §19.10's stage-qualified case slot. The filed act, acceptance and
+  effective rate are independently observed. For WF-05, WF-07 and WF-09 use `sanction`, `bid` and `abandon` under
+  `CapitalDecisionOfficer`. With `NT`, key by project system and FID, buyer book and case, or
@@ -1546,7 +1546,16 @@
-| `FilingOfficer` | 192.18; the FERC form rules (260.1); 18 CFR 1c.1(a)(2) as a conduct rule, not the duty (MOR C036) | Filing and notification drafts (`filing_claim` stays false) | Sim regulator persona receives |
-| `Scheduler`, `CommercialRep` | Tariff GT&C nominations, confirmations and capacity release | Nominations, confirmations, releases, recalls, OFO drafts | `Auto` or `SimHuman` |
-| `MeasurementAuthority` | Tariff measurement section | Prior-period adjustments, measurement statements | Sim |
-| `BillingIssuer` | Tariff and operator designation (§19.3) | Billing (`bill`) | Sim billing issuer |
-| `TrackerFiler` | Tariff and operator designation (§19.4) | Tracker true-up (`trueup`) | Sim tracker filer |
+| `FilingOfficer` | 192.18; the FERC form rules (260.1); 18 CFR 1c.1(a)(2) as a conduct rule, not the duty (MOR C036) | Filing submission and notification drafts (`filing_submit`, `notice`; `filing_claim` stays false) and interactive `stamp act register` (`filing_act`) | Sim filer persona → sim regulator |
+| `Scheduler`, `CommercialRep` | Tariff GT&C nominations, confirmations and capacity release | Nominations, confirmations, schedules, allocations, segmentation, releases, recalls, OFO drafts (`nom`, `conf`, `sched`, `alloc`, `seg`, `caprel`, `recall`, `ofo`, `apr`, `cyc`, `elect`) | `Auto` or `SimHuman` |
+| `ContractingOfficer` | Operator commercial delegation (§16.6, WF-04) | Recontracting, ROFR match, rollover and turnback (`recontract`) | Sim contracting officer |
+| `TariffOfficer` | Operator regulatory delegation (§19.10, WF-02) | Rate-case filings, settlements and docket responses (`ratecase`) | Sim regulatory officer |
+| `CapitalDecisionOfficer` | Board / capital-committee delegation (§26.12, §27, WF-05/07/09) | Capital sanction, acquisition bids and abandonment dispositions (`sanction`, `bid`, `abandon`) | Sim capital officer / chair |
+| `FinancialController` | Operator accounting designation (§25.8, §25.11; distinct from SCADA `Controller`) | Accounting posting slots (`fa.<slot_kind>`) | Sim financial controller |
+| `SocComplianceOfficer` | 18 CFR Part 358 designation (§6.10, §45.3) | Typed wall-crossing effects (`ServiceRequestAnswer`, `PublicRelease`, `DisclosureNotice`, `ConsentedDisclosure`, `RecordedExchange`, `EmergencyExchange`) | Sim SoC officer |
+| `MeasurementAuthority` | Tariff measurement section | Prior-period adjustments, period balance close, field tests (`ppa`, `close`, `fieldtest`) | Sim |
+| `BillingIssuer` | Tariff and operator designation (§19.3) | Billing and PPA billing adjustments (`bill`) | Sim billing issuer |
+| `TrackerFiler` | Tariff and operator designation (§19.4) | Tracker true-up (`trueup`) | Sim tracker filer |
 
-A token minted by a human whose role does not cover the family is FPLINE-REF-306 `RoleNotHeld` (exit 7). Whether
+A token minted by a human whose role does not cover the family is FPLINE-REF-306 `RoleNotHeld` (exit 7). Every
+family's approving role is also eligible as its **review role** for `effect review register` (§6.4, §44.3), plus any
+separate non-approving `review_roles` entry explicitly declared for that family in `roles.toml` (for example a
+specialist reviewer who may ask questions or reject without holding release authority); any other caller refuses
+with FPLINE-REF-306. Whether
```

---


---

<!-- from R4-agy1.md -->
### `R4-agy1-14` — Residual post-Round-3 registry/surface drift: `FPLINE-REF-305` and `FPLINE-REF-344` wording in §7.6 and `Q-AGENT-04`/`Q-AGENT-05` recipe-boundary defects in §3

- **Classification:** `marginal`
- **Confidence:** `high`
- **Category:** `correctness`
- **Plan sections affected:** §3 (ll. 728, 751–752), §7.6 (ll. 1982, 1997), §44.3 (l. 13142)

#### Analysis & Rationale
Four small but concrete post-Round-3 specification drifts remain between owning tables and generated registries:
1. **`FPLINE-REF-305 WorldMismatch` scope (§7.6 l. 1982, §44.3 l. 13142):** Both lines define `305` only as *"a key for another world and a gym-only verb outside Gym"*. Yet at least seven non-gym-only verbs emit `305` when invoked in a mode where they are not served: `effect list --awaiting-release` in Shadow (l. 13174), `gate register` / `open resolve` / `survey source harvest` / `survey raw register` / `survey roster register` in Gym (ll. 13162, 13191, 13193–13195), and `gasday swap-audit run` in Live (l. 5425). Widening the §7.6 and §44.3 text to *"a key for another world, or a verb or mode option not served in the active world mode"* keeps `refusals.toml` accurate for fresh agents (`GATE-ROBOT-01`).
2. **`FPLINE-REF-344` stale identifier in §7.6 (l. 1997):** Round 3 broadened `344` (§7.6 l. 2008, §47.5 l. 13950, §47.12 l. 14145) from publication-only to every operation exceeding a transitive grant (acquisition, fit, model-provider transfer, debrief, replay opening, publication), but §7.6's index table (l. 1997) still names it `LicenceBlocksPublication`. `LicenceBlocksPublication` appears only once in the assembled plan (l. 1997), so renaming it to `GrantConditionsExceeded` breaks no cross-references and removes a misleading refusal title.
3. **`Q-AGENT-04` and `Q-AGENT-05` fail `GATE-QST-01` (§3 ll. 751–752):** §3 (l. 730) and `GATE-QST-01` (§52.3 l. 15413) require every `QuestionCard` recipe to contain only real `verbs.toml` verbs and stop at the first `prepare` or `record` step. `Q-AGENT-04` (l. 751) has non-verb placeholder `{noun} {sub} check` AND places `effect status {eff_}` *after* `effect prepare {family}`; `Q-AGENT-05` (l. 752) lists two `prepare`/`record` steps (`gym agent register` then `gym start {task}`).
4. **`question run` class in §3 (l. 728):** Line 728 calls `fpline question list|show|run` *"Three read verbs"*, whereas §44.3 (l. 13177) classifies `question list`/`show` as `read` and `question run` as `compute`.

#### Proposed Change
```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -728,1 +728,1 @@
-Three read verbs use the registry: `fpline question list|show|run`. `question run` pins one authorized anchor for the
+Three verbs use the registry: `fpline question list|show` (`read`) and `question run` (`compute`). `question run` pins one authorized anchor for the
@@ -751,2 +751,2 @@
-| Q-AGENT-04 | Will this effect be accepted, and what must I fix first? | `{noun} {sub} check`; `effect prepare {family}`; `effect status {eff_}` | GSL | 301 SocWall; 302 SessionTainted; 402 FloorRemoval; 7xx legality | §6.4, IW-10 | M1 |
-| Q-AGENT-05 | What does {task} cost, and how will I be scored? | `gym task list`; `gym budget check {task}`; `gym agent register`; `gym start {task}` | G; S, L→305 | 606 BudgetExhausted; 612 RunBeforeCommit | §30, §33 | M1 |
+| Q-AGENT-04 | Will this effect be accepted, and what must I fix first? | `effect check {family}` → stops at `effect prepare {family}` (returning `effect status` after submission) | GSL | 301 SocWall; 302 SessionTainted; 402 FloorRemoval; 7xx legality | §6.4, IW-10 | M1 |
+| Q-AGENT-05 | What does {task} cost, and how will I be scored? | `gym task list`; `gym budget check {task}` → stops at `gym agent register` (next: `gym start {task}`) | G; S, L→305 on `budget check` / `agent register` | 606 BudgetExhausted; 612 RunBeforeCommit | §30, §33 | M1 |
@@ -1982,1 +1982,1 @@
-| 301–309 | `SocWall`, `SessionTainted`, `ShipperConfidential`, `MissingToken`, `WorldMismatch`, `RoleNotHeld`, `FlagAssertion`, `TokenExpiredOrReplayed`, `MintSurface` | §6.3–§6.10. 301 includes conduit disclosure (358.2, 358.6) and an OrgSpec conduit; 305 a key for another world and a gym-only verb outside Gym; 307 asserting or setting a flag's content; 309 an interactive mint or review attempted via MCP, by an agent or outside Live |
+| 301–309 | `SocWall`, `SessionTainted`, `ShipperConfidential`, `MissingToken`, `WorldMismatch`, `RoleNotHeld`, `FlagAssertion`, `TokenExpiredOrReplayed`, `MintSurface` | §6.3–§6.10. 301 includes conduit disclosure (358.2, 358.6) and an OrgSpec conduit; 305 a key for another world, or a verb or mode option not served in the active world mode (including gym-only verbs outside G, harvest/registry-write verbs in G, swap-audit in L, and the release docket in S); 307 asserting or setting a flag's content; 309 an interactive `admin` or non-agent `record` call attempted via MCP, by an agent, or outside its permitted mode |
@@ -1997,1 +1997,1 @@
-| 320 | §12: NonRedistributableCard | 340–347 | §47: 340 TermsUnresolved, 341 RobotsDisallowed, 342 AccessControlPresent, 343 RestrictedClass, 344 LicenceBlocksPublication, 345 HostBudgetExceeded, 346 RealPipelineNamed, 347 CeaseActive | 350 | §14: OperatorDataOutsideLane |
+| 320 | §12: NonRedistributableCard | 340–347 | §47: 340 TermsUnresolved, 341 RobotsDisallowed, 342 AccessControlPresent, 343 RestrictedClass, 344 GrantConditionsExceeded, 345 HostBudgetExceeded, 346 RealPipelineNamed, 347 CeaseActive | 350 | §14: OperatorDataOutsideLane |
@@ -13142,1 +13142,1 @@
-| **Modes** | G Gym, S Shadow, L Live-advisory. All-mode verbs share canonical intent and a tagged result/refusal schema. The lawful outcomes come from §6.3. A gym-only verb outside G refuses with 305 WorldMismatch (ADR-LEAD-05) |
+| **Modes** | G Gym, S Shadow, L Live-advisory. All-mode verbs share canonical intent and a tagged result/refusal schema. The lawful outcomes come from §6.3. A verb or mode option not served in the active world mode (including gym-only verbs outside G) refuses with 305 WorldMismatch (ADR-LEAD-05) |
```

