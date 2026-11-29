# Round 4 items routed to P3d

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

