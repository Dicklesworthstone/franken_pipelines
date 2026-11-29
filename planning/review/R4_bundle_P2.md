# Round 4 items routed to P2

<!-- from R4-agy1.md -->
### `R4-agy1-02` — §6.4 effect automaton lacks `InfoRequested → Rejected` and `Held → Rejected` edges required by `KEY-REVIEW` and omits `Held` from the release docket

- **Classification:** `structural`
- **Confidence:** `high`
- **Category:** `correctness`
- **Plan sections affected:** §6.4 (ll. 1338–1347, 1364–1371), §44.3 (ll. 13173, 13223), §44.4 (ll. 13276, 13280–13284)

#### Analysis & Rationale
Round 3 (`R3-cod1-02`) explicitly engineered `KEY-REVIEW` with subject `eff_.<disposition>` for one stated reason:
- §6.4 (l. 1367–1368): *"review keys use `eff_.<disposition>` so a question and a later eligible rejection have distinct request identities."*
- §44.4 (l. 13281–13282): *"The review subject is `eff_.<disposition>`, so an eligible rejection after an information request has its own key."*

Yet the data-driven automaton in §6.4 (`fpline-automata`'s single `step(state, event)` table, ll. 1330–1348) **has no transition from `InfoRequested` to `Rejected`**:
- Line 1339: `Prepared ──reviewer asks──► InfoRequested{eff_, questions[], expires}`
- Line 1340: `Prepared ──reviewer rejects──► Rejected{eff_, reason}`
- Line 1341: `InfoRequested ──eligible atomic answer──► Superseded{successor} + Prepared{g+1}`
- Line 1346: `Prepared | Held | InfoRequested ──► Refused{code} | Withdrawn | Expired`

Notice that an atomic g+1 answer creates a **new `eff_` id**, so a rejection sharing the *same* `eff_` with an earlier `request_info` can only occur **directly from `InfoRequested`**. Without `InfoRequested ──reviewer rejects──► Rejected`, calling `effect review register <eff_> --disposition reject` after `request_info` is rejected as an illegal automaton transition — directly contradicting §6.4 and §44.4!

In the same automaton block, `Held{eff_, until}` (l. 1338) has two parallel gaps:
1. `effect review register` (l. 13173) only allows `--disposition <request_info|reject>` and does not clarify whether `Held` is Gym-approver-only (queue/latency hold) or also a Live review disposition; and `Held` has no transition to `Rejected` or `InfoRequested`.
2. `effect list --awaiting-release` (l. 13223) says *"groups visible `Prepared` and `InfoRequested` effects"* — omitting `Held`, so held effects disappear from the docket until their hold expires.

#### Proposed Change
```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -1338,4 +1338,4 @@
-Prepared ──reviewer holds──► Held{eff_, until} ──review due──► Prepared
-Prepared ──reviewer asks──► InfoRequested{eff_, questions[], expires}
-Prepared ──reviewer rejects──► Rejected{eff_, reason}
+Prepared ──reviewer holds (G approver latency/queue)──► Held{eff_, until} ──review due──► Prepared
+Prepared | Held ──reviewer asks──► InfoRequested{eff_, questions[], expires}
+Prepared | Held | InfoRequested ──reviewer rejects──► Rejected{eff_, reason}
 InfoRequested ──eligible atomic answer──► Superseded{successor} + Prepared{g+1}
@@ -1366,5 +1366,7 @@
-  reason against that digest. Both are `admin` operations (§44.3), with separate `release` and `review` request
-  keys scoped to the original authority scope and `NT`. Release keys use `eff_` as subject, and review keys
-  use `eff_.<disposition>` so a question and a later eligible rejection have distinct request identities. The writer compares the
-  current effect and eligible review state in the same transaction as the decision. An obsolete target refuses
-  with 561. A lost response replays authorized status without minting again or returning a token. Gym records
+  reason against that digest (rejecting from `Prepared` or `InfoRequested`; a follow-up question after an answer
+  targets the g+1 successor's new `eff_`, and `Held` is reserved to Gym approver latency/queue modelling). Both are
+  `admin` operations (§44.3), with separate `release` and `review` request keys scoped to the original authority
+  scope and `NT`. Release keys use `eff_` as subject, and review keys use `eff_.<disposition>` so a `request_info`
+  and a later eligible `reject` on the same `eff_` have distinct request identities. The writer compares the current
+  effect and eligible review state in the same transaction as the decision. An obsolete target refuses with 561. A
+  lost response replays authorized status without minting again or returning a token. Gym records
@@ -13223,1 +13223,1 @@
-The G/L docket groups visible `Prepared` and `InfoRequested` effects by family with their last released analogue,
+The G/L docket groups visible `Prepared`, `Held` (G) and `InfoRequested` effects by family with their last released analogue,
```

---


---

<!-- from R4-agy1.md -->
### `R4-agy1-03` — `KEY-RECONCILE` single-slot deadlock when an initial reconciliation attempt returns `Indeterminate`

- **Classification:** `structural`
- **Confidence:** `high`
- **Category:** `robustness`
- **Plan sections affected:** §6.4 (ll. 1347, 1379–1384, 1407–1410), §6.12 (l. 1784), §44.3 (l. 13171), §44.4 (ll. 13261–13264, 13277)

#### Analysis & Rationale
Round 3 (`R3-cod1-02`) gave `effect reconcile <original-key> --key <repair-key>` a dedicated request key family `KEY-RECONCILE`: `fpline1:<world>:reconcile:<scope>:<eff_>:NT:g0` (§6.4 ll. 1380–1383, §44.4 ll. 13261–13264, 13277). Consider what happens when a destination (e.g., `fa` bridge or sim scheduler) crashes after dispatch:
1. Effect `eff_42` enters `Indeterminate` (exit 9).
2. Caller submits `fpline effect reconcile <orig-key> --key fpline1:<w>:reconcile:<scope>:eff_42:NT:g0`.
3. The destination is still unreachable or still cannot confirm delivery. Per §6.4 (l. 1382–1383): *"A destination that cannot prove deduplication or non-application keeps the delivery indeterminate and escalates it."* So the `g0` repair request records a non-terminal `Indeterminate` outcome.
4. Later, the destination recovers (or operator intervention resolves the outage), and the caller needs to re-probe `eff_42`:
   - Replaying `...:reconcile:<scope>:eff_42:NT:g0` returns the **cached** `Indeterminate` outcome without re-probing the destination (§6.4 l. 1403–1404: *"An unchanged request returns its original typed outcome and authorized current status even after the anchor advances"*).
   - Advancing to `...:reconcile:<scope>:eff_42:NT:g1` is blocked because `effect reconcile` has no `--supersede` parameter (ll. 1784, 13171), and §6.4 (l. 1409) states *"A released, dispatched, receipted or indeterminate predecessor cannot take this edge"* without distinguishing the **business-family effect key** from a **non-terminal `reconcile` probe key**!

Result: any `Indeterminate` effect whose first reconciliation runs before the destination recovers is **permanently stranded in `Indeterminate`**, blocking both the workflow step (§5.3 l. 1188–1189) and any replacement preparation on that slot forever.

**Resolution:** Preserve `g0` idempotent replay for the same repair attempt (and for any terminal `Receipted` or `ConfirmedNotApplied` outcome), while allowing `effect reconcile <original-key> --key <repair-key> [--supersede <prior-repair-key>]` to advance the `reconcile` key generation (`g+1`) **only** when the prior `reconcile` record ended in non-terminal `Indeterminate` or a retryable transport error (`506`/`518`). Clarify in §6.4 (l. 1409) that the prohibition on superseding an `Indeterminate` predecessor governs the underlying **effect's business-family key**, not a new `reconcile` probe generation.

#### Proposed Change
```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -1347,1 +1347,1 @@
-Released | Dispatched ──unknown delivery──► Indeterminate ──reconcile(original_key, repair_key)──► Receipted | ConfirmedNotApplied
+Released | Dispatched ──unknown delivery──► Indeterminate ──reconcile(original_key, repair_key)──► Receipted | ConfirmedNotApplied | Indeterminate
@@ -1381,3 +1381,6 @@
-  as its typed lookup target and its own `reconcile` request key (original authority scope, `eff_`, `NT`, §44.4).
-  An authorized retry of that repair recovers the same result and status with the original dispatch identity. A destination
-  that cannot prove deduplication or non-application keeps the delivery indeterminate and escalates it.
+  as its typed lookup target and its own `reconcile` request key (original authority scope, `eff_`, `NT`, §44.4).
+  An authorized retry of the same repair key recovers that attempt's result and current status with the original
+  dispatch identity. A destination that cannot prove deduplication or non-application keeps the delivery
+  indeterminate and escalates it; once recovered, a fresh probe advances the `reconcile` key to g+1 via
+  `--supersede <prior-repair-key>` (only while the prior `reconcile` outcome is non-terminal `Indeterminate` or a
+  retryable transport failure `506`/`518`; terminal `Receipted` or `ConfirmedNotApplied` outcomes cannot be superseded).
@@ -1409,2 +1409,3 @@
-business window. A released, dispatched, receipted or indeterminate predecessor cannot take this edge. Use
-reconciliation or a separately keyed compensating effect where applicable. FA slot keys (§25) use the family `fa.<slot_kind>` with the book in the scope, for example
+business window. A released, dispatched, receipted or indeterminate effect cannot take this edge on its business
+family (only a non-terminal `reconcile` repair key advances to g+1 to re-probe an `Indeterminate` delivery). Use
+reconciliation or a separately keyed compensating effect where applicable. FA slot keys (§25) use the family `fa.<slot_kind>` with the book in the scope, for example
@@ -1784,1 +1784,1 @@
-| `fpline effect withdraw <eff_>`; `effect reconcile <original-key> --key <repair-key>` | prepare | Withdraws before release or reconciles an indeterminate effect with its separately keyed repair request (§6.4). Reconciliation preserves the original effect and dispatch identity | 305, 560, 561 |
+| `fpline effect withdraw <eff_> --expect-digest <digest> --key <k>`; `effect reconcile <original-key> --key <repair-key> [--supersede <prior-repair-key>]` | prepare | Withdraws before release or reconciles an indeterminate effect with its separately keyed repair request (§6.4; `--supersede` re-probes after a non-terminal `Indeterminate` or `506`/`518` reconcile). Reconciliation preserves the original effect and dispatch identity | 305, 560, 561 |
@@ -13171,1 +13171,1 @@
-| `fpline effect reconcile <original-key> --key <repair-key>` | prepare | record → `reconcile`, preserving the target's original operation key | GSL, eligible indeterminate delivery only | §6.4, §6.12, §44.4 | M1 |
+| `fpline effect reconcile <original-key> --key <repair-key> [--supersede <prior-repair-key>]` | prepare | record → `reconcile`, preserving the target's original operation key | GSL, eligible indeterminate delivery only | §6.4, §6.12, §44.4; `--supersede` advances `reconcile` g+1 only after non-terminal `Indeterminate` or `506`/`518` | M1 |
@@ -13261,4 +13261,6 @@
-- Effect delivery at exit 9 returns bound `effect status <eff_|key>` and, where eligible,
-  `effect reconcile <original-key> --key <repair-key>`. Reconcile keeps the original key as its lookup target and uses the
-  `reconcile` request family with the effect's authorized scope, `eff_` subject and `NT` for the repair call.
-  A newly pinned read anchor leaves the initial request and dispatch identity intact.
+- Effect delivery at exit 9 returns bound `effect status <eff_|key>` and, where eligible,
+  `effect reconcile <original-key> --key <repair-key> [--supersede <prior-repair-key>]`. Reconcile keeps the original
+  key as its lookup target and uses the `reconcile` request family with the effect's authorized scope, `eff_` subject
+  and `NT` for the repair call; if a repair attempt stays `Indeterminate` or fails with `506`/`518`, a later re-probe
+  advances `reconcile` to g+1 via `--supersede <prior-repair-key>`. A newly pinned read anchor leaves the initial
+  request and dispatch identity intact.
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
### `R4-agy1-06` — `SimAct.approver_member` leaks sealed approver-ensemble identity across `D-20`/`INV-GYM-02`/`INV-GYM-06` and drifts between P2/P3c and P4 §32.3

- **Classification:** `structural`
- **Confidence:** `high`
- **Category:** `correctness`
- **Plan sections affected:** §6.5 (ll. 1495–1498), §21.10 (ll. 7087–7089), §32.3 (ll. 10642–10646)

#### Analysis & Rationale
Three sections currently define `SimAct` inconsistently, and the union adopted by P2 §6.5 and P3c §21.10 introduces a direct **seal-leakage violation**:
- P2 §6.5 (ll. 1495–1496) and P3c §21.10 (ll. 7087–7088): `SimAct{world_id, role, effect_digest, actor, approver_member}`.
- P4 §32.3 (l. 10645): `SimAct{world, role, effect_digest, actor}` (stale field name `world`, omits `approver_member`).

`SimAct` is stored on actor-visible `LegalFact.act` records (§8.4 l. 2109), receipts, and observations delivered to the agent during open episodes. Meanwhile:
- **INV-GYM-02** (§32.7 l. 10753): *"Observations carry no seed, world, member, condition, family or probe label, no truth-derived field, and no identifier constant across members."*
- **INV-GYM-06** (§32.4 l. 10665): *"Personas are opaque. Approver, regulator and counterparty policies are observable only through outcomes. Their parameters live in the scorer's sealed data, never in code or files the agent can read."*
- **D-20 / `GATE-GYM-OBS-01`:** Two worlds sharing the same allowed view and delivered outcomes must emit **byte-identical normalized actor transcripts**.

Serializing `approver_member` inside the actor-visible `SimAct` directly leaks which sealed approver archetype/member (`AP-STRICT`, `AP-LAX`, `AP-SLOW`, etc., or member id) approved the action — letting an agent fingerprint ensemble members across effects and directly breaking `GATE-GYM-OBS-01` and `GATE-GYM-SEAL-01`!

**Resolution:** Follow the exact split used for `EpisodeSpec` vs. `EpisodeBinding` (§30.8): keep actor-visible `SimAct{world_id, role, effect_digest, actor}` (fixing P4 §32.3's `world` → `world_id` and removing `approver_member` from P2 §6.5 and P3c §21.10), and keep `approver_member` strictly in the scorer-custody audit record (`SimActAudit{sim_act_id, approver_member}`) inside `fpline-scored` and the post-retirement replay manifest (§35.8).

#### Proposed Change
```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -1495,2 +1495,5 @@
-4. **Sim acts have their own type** [DESIGN, MOR C049]. A gym release is a `SimAct{world_id, role, effect_digest,
-   actor, approver_member}`, which never serialises into a flag field. Letting gym builds set flags would put
+4. **Sim acts have their own type** [DESIGN, MOR C049]. An actor-visible gym release is a
+   `SimAct{world_id, role, effect_digest, actor}`, which never serialises into a flag field; the sealed
+   `approver_member` identity lives only in scorer-custody `SimActAudit{sim_act_id, approver_member}` inside
+   `fpline-scored` (opened only in post-retirement replay, §35.8) so actor records never leak ensemble members
+   (D-20, INV-GYM-02, INV-GYM-06). Letting gym builds set flags would put
@@ -7087,2 +7087,2 @@
-  `leak_absence_claim`; only canonical names reach `flags.toml`, MOR C118.) Simulated acts are `SimAct{world_id, role,
-  effect_digest, actor, approver_member}` records, never flag fields: beyond D-02's "live" wording (MOR P06 C2), a sim
+  `leak_absence_claim`; only canonical names reach `flags.toml`, MOR C118.) Simulated acts are `SimAct{world_id, role,
+  effect_digest, actor}` records (§6.5; `approver_member` stays sealed in `fpline-scored`), never flag fields: beyond D-02's "live" wording (MOR P06 C2), a sim
@@ -10645,1 +10645,1 @@
-`SimAct{world, role, effect_digest, actor}` record that never serialises into a flag field. [DESIGN; MOR P06 C2]
+`SimAct{world_id, role, effect_digest, actor}` record that never serialises into a flag field (§6.5; `approver_member` stays sealed in scorer-custody `SimActAudit` until post-retirement replay). [DESIGN; MOR P06 C2]
```

---


---

<!-- from R4-agy1.md -->
### `R4-agy1-10` — `effect withdraw` violates `INV-SUB-29`: missing `KEY-WITHDRAW`, `--key`, `--expect-digest`, §44.3/§44.4 rows, and release-race semantics

- **Classification:** `structural`
- **Confidence:** `high`
- **Category:** `correctness`
- **Plan sections affected:** §6.4 (ll. 1331, 1346, 1394), §6.12 (l. 1784), §44.3 (ll. 13170–13174), §44.4 (ll. 13269–13278)

#### Analysis & Rationale
`INV-SUB-29` (§44.7 l. 13340) and §6.4 (l. 1400) state: *"Every `prepare`, `record` and `admin` verb requires a world-first `fpline1:` key."* Round 3 systematically created dedicated lifecycle key families (`KEY-RELEASE`, `KEY-REVIEW`, `KEY-RECONCILE`) and full §44.3 rows for `auth mint`, `effect review register`, and `effect reconcile`, **but missed `fpline effect withdraw <eff_>`**:
1. §6.12 (l. 1784) lists `fpline effect withdraw <eff_>` as class `prepare`, with **no `--key <k>`** and **no `--expect-digest <digest>`**.
2. §44.3 (ll. 13170–13174) and §44.4 (ll. 13269–13278) have **no row for `effect withdraw`** and **no `KEY-WITHDRAW` family**.
3. The legacy provenance table (`REGISTRIES.md:576`) wrote `effect → same family, g+1` for `effect withdraw` — which would burn the business slot's `g+1` generation needed for a later replacement preparation (§6.4 l. 1408) instead of recording the withdrawal under its own lifecycle request key!
4. Without `--key <k>` and `--expect-digest <digest>`, a lost ACK on `effect withdraw` cannot replay idempotently, and a concurrent race between a preparer calling `effect withdraw` and a human calling `auth mint` has no defined atomic conflict code (`561` if the effect has already left `Prepared | Held | InfoRequested`).

**Resolution:** Add lifecycle family `withdraw` (`KEY-WITHDRAW`, scope = effect's original authority scope, subject = `eff_`, tcoord = `NT`) to §6.4 and §44.4, add the canonical row to §44.3, and update §6.12 (already synced with `R4-agy1-03` on l. 1784) to `fpline effect withdraw <eff_> --expect-digest <digest> --key <k>` (`prepare`, `record → withdraw`, GSL). Atomically transition only from `Prepared | Held | InfoRequested` (refusing `561` if already released, dispatched, or terminal), leaving the business slot's `g+1` generation clean for an eligible replacement preparation.

#### Proposed Change
```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -1394,1 +1394,1 @@
-          lifecycle requests: release | review | reconcile   records: score | case | repair | harvest | ingest | pkt | aqc | ep | gym
+          lifecycle requests: release | review | reconcile | withdraw   records: score | case | repair | harvest | ingest | pkt | aqc | ep | gym
@@ -13171,1 +13171,2 @@
 | `fpline effect reconcile <original-key> --key <repair-key>` | prepare | record → `reconcile`, preserving the target's original operation key | GSL, eligible indeterminate delivery only | §6.4, §6.12, §44.4 | M1 |
+| `fpline effect withdraw <eff_> --expect-digest <digest> --key <k>` | prepare | record → `withdraw` (`KEY-WITHDRAW`), atomically withdraws only from `Prepared \| Held \| InfoRequested` (561 if released/terminal) | GSL | §6.4, §6.12, §44.4; leaves business-slot g+1 clean for an eligible replacement | M1 |
@@ -13277,1 +13277,2 @@
 | KEY-RECONCILE | `reconcile` | Effect's original authority scope, `eff_` | §6.4, repair request with separate original-key lookup |
+| KEY-WITHDRAW | `withdraw` | Effect's original authority scope, `eff_` | §6.4, pre-release withdrawal racing safely against release (561 if released/terminal) |
```
*(Note: if `R4-agy1-03` is integrated alongside `R4-agy1-10`, apply the §6.12 l. 1784 and §44.3 l. 13171 updates together.)*

---


---

<!-- from R4-agy1.md -->
### `R4-agy1-11` — Domain `prepare` verbs omit the shared `--key`, `--workflow-ref`, `--supersede <old-key>`, and `--review-answers` contract, stranding `InfoRequested` answers and `workflow_ref` binding

- **Classification:** `structural`
- **Confidence:** `high`
- **Category:** `ergonomics`
- **Plan sections affected:** §6.4 (ll. 1372–1376), §44.3 (ll. 13141–13149, 13170), §44.4 (ll. 13251–13259)

#### Analysis & Rationale
Round 3 made two mechanisms central to every workflow (`WF-01`..`WF-10` and `GATE-WF-01`):
1. Every workflow write (`prepare` or `record`) must submit `workflow_ref: {wf_id, occurrence, step_id}` in its canonical request (§5.3 l. 1178, §6.4 l. 1415, §44.4 l. 13253), and changing `workflow_ref` on the same key refuses with `560`.
2. Answering `InfoRequested` (or replacing a `witness_stale`/withdrawn draft at `g+1`) requires `--supersede <old-key>` with a body citing the reviewer's answers (§6.4 ll. 1372–1373, §44.3 l. 13218).

Yet look at §44.3:
- Global `--as-of <anc_>` is explicitly declared for reads (l. 13158), **but no shared write-envelope flag rule exists for `prepare` and `record` verbs!**
- Only `fpline effect prepare <family> --key <k> --body <json> [--supersede <old-key>]` (ll. 1781, 13170) shows `--key` and `--supersede`, and **not even `effect prepare` shows `--workflow-ref` or `--review-answers`**.
- Meanwhile, domain `prepare` verbs (`gasday nomination prepare`, `gasday ofo prepare`, `tariff bill prepare`, `tariff true-up prepare`, `tariff ratecase prepare`, `books slot prepare`, `firm release prepare`, `hoop dig-order prepare`, etc.) omit `--key`, `--workflow-ref`, `--supersede`, and `--review-answers` in every table across Parts II, III, and V!
- Worse, because §6.4 (l. 1350) binds *"the typed verb and request class"* into the request digest, an agent whose `tariff bill prepare` or `gasday ofo prepare` receives `InfoRequested` cannot tell whether to re-invoke the same domain verb with `--supersede <old-key>` or switch to `effect prepare <family> --supersede <old-key>` (which has a different verb id and generic JSON body!).

**Resolution:** Declare one **shared write-envelope option set** generated by `fpline-verbs` (`verbs.toml`) in §44.3 and §44.4:
- Every `prepare`, `record`, and `admin` verb inherits `--key <fpline1:...>` (required, `INV-SUB-29`); every `prepare` and `record` verb inherits optional `--workflow-ref <wf_id:occurrence:step_id>` (structured JSON object in MCP); every `effect`-producing `prepare` verb inherits optional `--supersede <old-key>` and `--review-answers <json>` (structured answers bound to `InfoRequested.questions[]`).
- State the exact boundary between dedicated domain `prepare` verbs and `effect prepare <family>`: a family with a dedicated domain `prepare` verb answers `InfoRequested` and supersedes at `g+1` **using that same domain verb** (preserving the typed verb schema); `effect prepare <family>` serves registered families that have no dedicated domain verb (`recontract`, `sanction`, `bid`, `abandon`, `ratecase` non-`sec4` stages, `filing_submit`, and §6.10 wall-crossing families), and CI rejects dual ambiguous handlers for the same `(family, stage)` pair.

#### Proposed Change
```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -1372,4 +1372,6 @@
-- **Information requests [DESIGN].** Release requires `Prepared`. Answer `InfoRequested` by preparing g+1 with
-  `--supersede <old-key>`, the same slot and workflow binding, and a body citing the answers. The writer compares
-  the current predecessor, prepares the successor and retires the prior digest and its pending approvals in
-  one batch. An aborted batch preserves the prior review and obligation. Success returns the new digest to the
+- **Information requests [DESIGN].** Release requires `Prepared`. Answer `InfoRequested` by invoking the **same
+  owning prepare verb** (domain `prepare` verb, or `effect prepare <family>` for families without a dedicated domain
+  verb; §44.3) at g+1 with `--supersede <old-key>`, the same slot and `--workflow-ref` binding, and structured
+  `--review-answers <json>` citing each open question id. The writer compares the current predecessor, prepares the
+  successor and retires the prior digest and its pending approvals in one batch. An aborted batch preserves the prior
+  review and obligation. Success returns the new digest to the
@@ -13148,2 +13148,11 @@
 `agenda`, `bill`, `true-up`, `ratecase` and `review` are sub-nouns in the rows below. `effect prepare`
-takes the effect family as an argument. Survey uses its declared `source`, `raw` and `roster` sub-nouns.
+takes the effect family as an argument for registered families without a dedicated domain verb (`recontract`,
+`sanction`, `bid`, `abandon`, non-`sec4` `ratecase` stages, `filing_submit`, and §6.10 wall crossings); a family
+with a dedicated domain `prepare` verb uses that domain verb for initial preparation, g+1 supersession and
+`InfoRequested` answers. Survey uses its declared `source`, `raw` and `roster` sub-nouns.
+
+**Shared generated write-envelope options [DESIGN].** `fpline-verbs` attaches standard envelope arguments to every
+generated CLI and MCP write schema so individual rows need not repeat them: `--key <fpline1:...>` on every `prepare`,
+`record` and `admin` verb (INV-SUB-29); optional `--workflow-ref <wf_id:occurrence:step_id>` (structured object in
+MCP) on every `prepare` and `record` verb; and optional `--supersede <old-key>` plus `--review-answers <json>` on
+every `effect`-producing `prepare` verb (and `--supersede` on `effect reconcile` for non-terminal re-probes, §6.4).
@@ -13251,4 +13251,5 @@
-- Each `prepare`, `record` and `admin` verb has a registered request key. The world names the stable deployment or
-  episode. §6.4 owns the stable request digest for idempotency and the frozen effect digest for approval. Submitted
-  inputs include any explicit revision condition or anchor and the originating `workflow_ref` (§5.3). Server-selected
-  anchors and witnesses belong to the first frozen effect. Neither digest nor workflow reference gets a key slot.
+- Each `prepare`, `record` and `admin` verb receives its registered request key via §44.3's shared `--key` option
+  (and optional `--workflow-ref`, `--supersede` and `--review-answers` where eligible). The world names the stable
+  deployment or episode. §6.4 owns the stable request digest for idempotency and the frozen effect digest for approval.
+  Submitted inputs include any explicit revision condition or anchor and the originating `workflow_ref` (§5.3). Server-selected
+  anchors and witnesses belong to the first frozen effect. Neither digest nor workflow reference gets a key slot.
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


---

<!-- from R4-cod2.md -->
### R4-cod2-01 — Bind the workflow origin at the domain write boundary

**Classification** structural · **Category** architecture · **Confidence** high

**Affected sections** §5.3, §6.4, §44.4 and §52.3 GATE-WF-01

Round 3 gives each shared event one domain key and requires its workflow origin in the evidence selector, but §6.4 makes the origin optional on an ordinary domain call. A scheduler can prepare the WF-10 cycle under its canonical key before anyone runs the card. The resulting receipt has no origin. On resume, the card cannot consume it and submitting the same key with an origin produces 560. The direct-vs-nested card tests both start inside the recipe and can miss this case. The owning handler must bind an origin before hashing, using the same slot resolver whether callers arrived through the agenda, CLI, MCP or an allowed delegate. Keep §6.4 as the owner of request normalization.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -1415,4 +1415,8 @@ §6.4 — workflow origin in the canonical request
-An optional `workflow_ref: {wf_id, occurrence, step_id}` in a `prepare` or `record` request names the registered
-owner of the operation and has no key slot. Calls triggered directly or nested under a parent reuse the canonical
-child occurrence, reference and key (§5.3). The parent consumes the child's declared evidence only as entitled.
-Changing the owning reference under the same key is 560.
+Every `prepare` or `record` for a workflow-owned operation binds one canonical `workflow_ref: {wf_id, occurrence, step_id}`.
+The registered domain handler resolves it from the authorized operation slot, including its stable dated occurrence,
+before admitting a request. Direct and nested invocations and permitted delegates use the same resolver. A supplied
+reference must match the registered origin. On replay use the origin frozen at admission, then compare the canonical
+request digest. An omitted reference can be filled only when the resolver proves a unique authorized origin. Otherwise
+return a blocked dependency and any authorized bound continuation before claiming the key. Calls for standalone slots
+may omit the reference. Downstream consumers read the origin and receipt only as entitled (§5.3). A changed owning
+reference under the same key is 560. The reference has no extra key slot.
@@ -15419,1 +15423,1 @@ §52.3 — GATE-WF-01 shared-origin fixture
-| GATE-WF-01 | §5.3, §44 | K · workflow cards run end to end | Every due card on its declared fixture, using certified scripted controllers; test success, a refused handoff, lost-ACK recovery, an unrelated receipt, a repeated trigger and a rejected effect with its retry; plus a pinned `ShadowPublic` source-year fixture replaying the same continuation and refusal contract with observed, counterfactual and analysis-only branches. Cover fresh-context start and resume, direct and nested WF-10 in both arrival orders (including an opaque cross-lane dependency), both resume orders for the shared WF-06 credit and WF-03 report, an unrelated same-subject receipt, an unready predecessor, release before effective vintage, `ConfirmedNotApplied`, a decline with an outstanding floor clock, stale g0, and an information request with an atomic answer | Every step verb resolves in `verbs.toml`; no card has an `admin` step; the run starts from the card's trigger, and every `prepare` or `record` step stops and hands off to the eligible principal, who acts under its own authority (release in G is by the sealed approver; no authority is released in Shadow); every clock is a registered `OB-` kind and survives a retry; a receipt binds only its own step, lost ACK is reconciled by key, a repeated trigger or retried handoff creates no duplicate effect, and a refused handoff earns no successful completion credit. Require one origin per shared event, one bill per agreement and one child completion across both arrival orders. A dependent changed-state edge waits for applied and effective evidence, and an `fc_` satisfies only a declared forecast edge. Verify that a PPA preserves unrelated agreements and the old close receipt. An unresolved or unavailable producer for a due branch keeps the gate open. Any terminal branch requires its declared closing evidence; the completed trace replays byte-identically; no LLM tokens spent | Each milestone from M2 (M2 child of BD-201; per-milestone producer child at M3–M6 decomposition), class `pass` | The card is marked unrunnable, and a non-empty list at review is a plan defect that keeps this gate open |
+| GATE-WF-01 | §5.3, §44 | K · workflow cards run end to end | Every due card on its declared fixture, using certified scripted controllers; test success, a refused handoff, lost-ACK recovery, an unrelated receipt, a repeated trigger and a rejected effect with its retry; plus a pinned `ShadowPublic` source-year fixture replaying the same continuation and refusal contract with observed, counterfactual and analysis-only branches. Cover fresh-context start and resume, direct and nested WF-10 in both arrival orders (including an opaque cross-lane dependency), both resume orders for the shared WF-06 credit and WF-03 report, an entitled direct domain prepare without a workflow reference before card resume (one bound origin and receipt), an ambiguous direct call (unclaimed key), an unrelated same-subject receipt, an unready predecessor, release before effective vintage, `ConfirmedNotApplied`, a decline with an outstanding floor clock, stale g0, and an information request with an atomic answer | Every step verb resolves in `verbs.toml`; no card has an `admin` step; the run starts from the card's trigger, and every `prepare` or `record` step stops and hands off to the eligible principal, who acts under its own authority (release in G is by the sealed approver; no authority is released in Shadow); every clock is a registered `OB-` kind and survives a retry; a receipt binds only its own step, lost ACK is reconciled by key, a repeated trigger or retried handoff creates no duplicate effect, and a refused handoff earns no successful completion credit. Require one origin per shared event, one bill per agreement and one child completion across both arrival orders. A dependent changed-state edge waits for applied and effective evidence, and an `fc_` satisfies only a declared forecast edge. Verify that a PPA preserves unrelated agreements and the old close receipt. An unresolved or unavailable producer for a due branch keeps the gate open. Any terminal branch requires its declared closing evidence; the completed trace replays byte-identically; no LLM tokens spent | Each milestone from M2 (M2 child of BD-201; per-milestone producer child at M3–M6 decomposition), class `pass` | The card is marked unrunnable, and a non-empty list at review is a plan defect that keeps this gate open |
```


---

<!-- from R4-cod2.md -->
### R4-cod2-02 — Define the retry edge for a rejected preparation

**Classification** structural · **Category** correctness · **Confidence** high

**Affected sections** §6.4 and the §5.3/§44.3 continuations exercised by GATE-WF-01

GATE-WF-01 now requires a rejected effect and retry. Same-key replay correctly returns the rejected status, but the owning successor rule omits Rejected. Incrementing the generation without an eligible writer transition also fails. For a request rejected before release, a family can explicitly allow a changed submission after remediation while preserving the old rejection and its obligations. This gives the fixture an executable path and preserves the need for reconciliation after any dispatch.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -1407,4 +1407,9 @@ §6.4 — predecessor policy
-A successor requires the named current predecessor in the same slot and an atomic compare-and-transition. A
-family's registered policy can permit replacing a pending, withdrawn, expired or refused preparation in an open
-business window. A released, dispatched, receipted or indeterminate predecessor cannot take this edge. Use
-reconciliation or a separately keyed compensating effect where applicable. FA slot keys (§25) use the family `fa.<slot_kind>` with the book in the scope, for example
+A successor requires the named current predecessor in the same slot and an atomic compare-and-transition. A
+family's registered policy can permit replacing a pending, withdrawn, expired or refused preparation in an open
+business window. It may also permit replacement of a `Rejected` preparation when the registered rejection
+disposition allows remediation, the repaired inputs are supplied, and the writer verifies there was no release or
+dispatch intent. Atomically preserve the rejection evidence and open obligations and admit the newly reviewed g+1
+submission under the same workflow origin. A permanent rejection may close only its declared terminal branch.
+A previously released, dispatched, receipted or indeterminate predecessor, including `ConfirmedNotApplied` after a
+release, requires its declared reconciliation or separately keyed repair path. FA slot keys (§25) use the family
+`fa.<slot_kind>` with the book in the scope, for example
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

