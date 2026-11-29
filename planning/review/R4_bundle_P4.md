# Round 4 items routed to P4

<!-- from R4-agy1.md -->
### `R4-agy1-01` — Multi-principal `OrgSpec` deadlock in `gym step --decision-point --envelopes` and missing Gym step continuation in §44.3

- **Classification:** `structural`
- **Confidence:** `high`
- **Category:** `architecture`
- **Plan sections affected:** §30.7 (ll. 10361–10385), §30.9 (ll. 10461–10462), §32.6 (ll. 10729–10730), §44.3 (ll. 13185, 13214–13221)

#### Analysis & Rationale
Round 3 (`R3-cod2-01`) tightened `gym step` to `step(ep, key, expected_decision_point, ordered_envelope_refs[])` with *"Only one step can commit per episode decision point"* (§30.7, l. 10368) and *"The request pins the ordered envelope refs and canonical request digests using the queue snapshot identified at submission"* (l. 10363–10364). This creates two concrete operability failures in Gym:

1. **Multi-principal `OrgSpec` wall deadlock (`TRK-CEO-01`, `GATE-CEO-PLAY-01`, `GATE-CEO-E2E-01`):** Under §6.10, §32.6, D-05, and `INV-SUB-32` (*"There is no global index, count or existence signal over walled or Restricted data"*), a company with a marketing affiliate runs separate TF (`Chair-T`, TF commercial/rates/scheduling), MF (`Chair-M`, MF commercial), and Public-only (`Board`) principals with walled sessions. No single agent principal may observe both `eff_tf` and `eff_mf`, so **no principal can construct a single `ordered_envelope_refs[]` spanning both lanes**. Worse, if `Chair-T` submits `fpline gym step <ep_> --decision-point <slot> --envelopes [eff_tf]`, that commits the sole allowed step at `<slot>` and advances to `next_decision_point`, causing `Chair-M`'s submission for `<slot>` to fail with `561` (`StaleAnchor`) and silently drop MF's turn at that decision point. A shared cross-wall orchestrator session cannot submit on their behalf either without violating `§44.5` (one principal per session) and creating a D-05 conduit.
   - **Resolution:** Keep the single-verb surface (`fpline gym step`) and the single durable scorer commit per episode decision point (`GATE-GYM-RESUME-01`), while distinguishing single-principal and multi-principal submission: in an `OrgSpec` episode with multiple active principals scheduled at `<slot>`, each eligible principal submits only its own lane-scoped `ordered_envelope_refs[]` (possibly empty) under key `fpline1:<world>:gym:<ep_>:<slot>.<principal>:NT:g0` (single-principal episodes keep `<slot>`). Each submission pins only that principal's prepared envelopes and idempotently records its turn; once every scheduled principal for `<slot>` has submitted (or exhausted its turn budget/timeout), `fpline-scored` commits **one** durable cut at `<slot>` using a deterministic canonical cross-principal order declared by `OrgSpec` (never arrival race, preventing timing leaks) and delivers each principal's lane-filtered `StepResult`. Waiting principals receive an opaque `awaiting_step_commit` status that discloses neither other principals' submissions nor counts (`INV-SUB-32`).

2. **Missing `gym step` continuation in §44.3 (`GATE-ROBOT-02` stall):** Walk a single-principal Gym agent through `company agenda show` → `workflow run WF-04 --trigger <pev_>` → `effect prepare recontract ...` → `Prepared`. When the agent next checks `workflow status <wfr_>` or `effect status <eff_>`, §44.3's **Effect continuations** table (l. 13217) returns only *"Authorized status plus a wait-for-visible-outcome reason"*. In Live, wall time passes while a human reviews; **in Gym, virtual time and the sealed approver ensemble never run until `fpline gym step` is submitted (§30.7 steps 2–3)**. Without a bound `gym step` continuation naming `ep_`, `decision_point`, and the caller's eligible prepared `eff_` refs, a fresh agent driving `WF-02`/`WF-04` purely from returned continuations (`GATE-ROBOT-02`) loops indefinitely on status reads.

#### Proposed Change
```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -10361,8 +10361,15 @@
-**One step [DESIGN].** `step(ep, key, expected_decision_point, ordered_envelope_refs[]) → StepResult`.
-The scorer binds the authenticated episode and issues an opaque slot for its current decision point. Use the registered
-`gym` family, episode scope, that slot as subject, `NT` and g0 (§6.4). The request pins the ordered envelope refs
-and canonical request digests using the queue snapshot identified at submission. After authorizing the caller for
-the submitted step, look up its key and stable request digest before reading the current queue, testing staleness
-or checking whether the episode ended. An unchanged request returns the committed result, including final
-observations, subject to current access checks; a changed request refuses with 560. A fresh request for a stale
-point refuses with 561 and an authorized cursor. Only one step can commit per episode decision point.
+**One step [DESIGN].** `step(ep, key, expected_decision_point, ordered_envelope_refs[]) → StepResult`.
+The scorer binds the authenticated episode and issues an opaque slot for its current decision point. In a
+single-principal episode, use the registered `gym` family, episode scope, that slot as subject, `NT` and g0 (§6.4).
+In a multi-principal `OrgSpec` episode (§32.6), each scheduled principal submits only its own lane-scoped
+`ordered_envelope_refs[]` (possibly empty) under subject `<slot>.<principal>`, preserving `INV-SUB-32` and D-05
+walls; earlier submissions receive an opaque `awaiting_step_commit` status (disclosing no other principal's count,
+timing or payload), and once all scheduled principals for `<slot>` have submitted or hit their turn cap, the scorer
+merges the submissions in deterministic `OrgSpec` principal order (never arrival order) and commits **one** durable
+cut for `<slot>`, returning each principal's lane-filtered `StepResult`. Each request pins its caller's ordered
+envelope refs and canonical request digests using the caller's queue snapshot at submission. After authorizing the
+caller for the submitted step, look up its key and stable request digest before reading the current queue, testing
+staleness or checking whether the episode ended. An unchanged request returns the committed result (or
+`awaiting_step_commit` before the cut completes), including final observations, subject to current access checks; a
+changed request refuses with 560. A fresh request for a stale point refuses with 561 and an authorized cursor. Only
+one durable cut can commit per episode decision point.
@@ -10462,1 +10462,1 @@
-| `fpline gym step <ep_> --key <k> --decision-point <slot> --envelopes <refs>` | §30.7 commits one step on the submitted ordered envelope set (possibly empty). Replay returns that step's authorized result | 305, 560, 561, 603, 605, 606, 607 |
+| `fpline gym step <ep_> --key <k> --decision-point <slot> --envelopes <refs>` | §30.7 submits the caller's lane-scoped ordered envelope set (possibly empty) for `<slot>` and commits one durable cut per decision point (directly in single-principal mode, or at the per-principal `OrgSpec` barrier). Replay returns that caller's authorized result | 305, 560, 561, 603, 605, 606, 607 |
@@ -13185,1 +13185,1 @@
-| `fpline gym step <ep_> --key <k> --decision-point <slot> --envelopes <refs>` | prepare | record → `gym`, episode scope, opaque decision slot, `NT`, g0 | G; S, L→305 | §30.7, §30.9. Ordered refs may be empty. Authorized replay returns the same result. Use 560 for conflicting body and 561 for stale decision slot | M1 |
+| `fpline gym step <ep_> --key <k> --decision-point <slot> --envelopes <refs>` | prepare | record → `gym`, episode scope, `<slot>` (or `<slot>.<principal>` in multi-principal `OrgSpec`), `NT`, g0 | G; S, L→305 | §30.7, §30.9. Ordered refs stay within the caller's lane and may be empty. One durable cut commits per decision point; authorized replay returns the caller's result. Use 560 for conflicting body and 561 for stale decision slot | M1 |
@@ -13217,1 +13217,2 @@
-| Current preparation or pending delivery | Authorized status plus a wait-for-visible-outcome reason |
+| Current preparation (unsubmitted in G) | In G: bound `gym step` (`ep_`, current `decision_point`, caller's eligible prepared `eff_` refs) plus authorized `effect status` |
+| Submitted preparation (`Prepared`/`Held`) or pending delivery | In L: authorized status plus `await_outcome` reason. In G: authorized status plus the next bound `gym step` (to advance virtual time for approver/controller latency) |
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
### `R4-agy1-12` — `truth_commitment` causal timing and cross-arm linkability in §35.3–§35.4, missing `truth_opening`, and dual custody/offline surface for `fpline gym verify`

- **Classification:** `structural`
- **Confidence:** `high`
- **Category:** `robustness`
- **Plan sections affected:** §30.9 (l. 10465), §35.3 (ll. 11222–11228), §35.4 (ll. 11244, 11249), §35.8 (ll. 11310–11311)

#### Analysis & Rationale
Round 3 (`R3-cod2-07`) hardened `truth_commitment` with a fresh 256-bit blinding nonce and split `GATE-GYM-REPLAY-01` into pre-publication custody verification and post-retirement offline verification. Auditing the exact cryptographic protocol exposes three concrete defects (purely cryptographic/protocol, touching no statistics rules):

1. **Causal impossibility / undefined scope of `truth_commitment` at step 4 vs. episode close:**
   - §35.3 step 4 (`commit`, **before** step 5 runs any episode, ll. 11222–11225) publishes *"the independently blinded truth commitment (§35.4) in the preregistration"*.
   - Yet §35.4's `SealReceipt` (ll. 11237–11250) is a **per-episode** receipt issued at episode close (alongside `log_root` and `score_digest`), and its `truth_commitment` row (l. 11244) never defines what `canonical truth digest` hashes.
   - Policy-dependent realized episode truth (`s_t(π)`, realized repairs/ruptures, regulator reactions) **does not exist at step 4**! Conversely, if `canonical truth digest` hashes only the pre-run **exogenous paired-window truth manifest** (member parameters and exogenous scenario draws) and every arm/episode on that window copies the same `truth_commitment` into `SealReceipt`, then **identical `truth_commitment` hashes link episodes across arms and runs before retirement**, leaking the pairing map that step 4 explicitly says *"stays sealed until retirement"* (l. 11225)!
   - **Resolution:** Split cleanly into two named commitments with independent fresh 256-bit blinding nonces:
     - **Release preregistration (step 4, pre-run):** `C_exog_truth = BLAKE3("FPLINE-GYM-EXOG-TRUTH-V1" ‖ nonce_exog ‖ exogenous_window_truth_manifest_digest)` — covers strictly the pre-run exogenous paired-window truth manifest (member parameters and exogenous event definitions determined by the sealed window manifest).
     - **Per-episode `SealReceipt` (at episode close):** `truth_commitment = BLAKE3("FPLINE-GYM-TRUTH-V1" ‖ nonce_ep_truth ‖ episode_realized_truth_digest)` with a fresh per-episode 256-bit blinding nonce so closed-episode `SealReceipt`s never correlate across arms, runs, or windows before retirement.
2. **Missing `truth_opening` field in `SealReceipt` (§35.4) / offline bundle (§35.8):** `SealReceipt` lists `revealed_seed` (l. 11249: *"Paired-window seed-and-key manifest and nonces"*), but neither `SealReceipt` nor §35.8 specifies an explicit `revealed_truth_opening` (`{exog_truth_nonce, exogenous_window_truth_manifest_digest, episode_truth_nonce, episode_realized_truth_digest}`) to verify both blinded commitments during offline replay!
3. **Dual custody/offline invocation of `fpline gym verify`:** §30.9 (l. 10465) and §35.8 (l. 11311) list only `fpline gym verify <bundle>` for two opposite trust domains: (a) pre-publication cold-check of a sealed manifest **inside scorer custody** (before any offline `<bundle>` exists, where non-custodian callers must refuse with `601`), vs. (b) post-retirement offline verification of `<bundle>`. Naming both explicit invocations (`fpline gym verify --sealed-manifest <id>` for the custodian pre-publication check, non-custodian → `601`; `fpline gym verify <bundle>` for post-retirement offline bundles) removes the CLI/security ambiguity in `GATE-GYM-REPLAY-01`.

#### Proposed Change
```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -10465,1 +10465,1 @@
-| `fpline gym verify <bundle>` | Authorized offline verification after retirement for confirmation evidence; the pre-publication verifier uses the sealed manifest inside custody (§35.8) | 601, 614, 344 |
+| `fpline gym verify <bundle>` / `gym verify --sealed-manifest <id>` | `<bundle>` runs authorized offline verification after retirement (discovery or retired confirmation); `--sealed-manifest <id>` runs the pre-publication cold check inside scorer custody (custodian principal only; non-custodian → 601) (§35.8) | 601, 614, 344 |
@@ -11222,4 +11222,6 @@
   4. *commit:* let manifest_digest hash the canonical sealed window seed-and-key manifest. Publish only the
      blinded commitment C_seed = BLAKE3("FPLINE-GYM-SEED-V1" ‖ manifest_digest ‖ nonce) and the independently
-     blinded truth commitment (§35.4) in the preregistration, with an RFC 3161 receipt and the frozen release test
-     (§33.6). The pairing map stays sealed until retirement;
+     blinded exogenous-truth commitment C_exog_truth = BLAKE3("FPLINE-GYM-EXOG-TRUTH-V1" ‖ nonce_exog ‖
+     exogenous_window_truth_manifest_digest) in the preregistration, with an RFC 3161 receipt and the frozen release
+     test (§33.6). Each episode later emits its own independently blinded per-episode `truth_commitment` at close
+     (§35.4) so receipts cannot be correlated across arms or runs. The pairing map stays sealed until retirement;
@@ -11244,1 +11244,1 @@
-| `truth_commitment` | BLAKE3("FPLINE-GYM-TRUTH-V1" ‖ independent fresh 256-bit blinding nonce ‖ canonical truth digest). The raw digest and opening stay in custody until authorized post-retirement replay (§35.8). |
+| `truth_commitment` | Per-episode BLAKE3("FPLINE-GYM-TRUTH-V1" ‖ fresh per-episode 256-bit blinding nonce ‖ episode realized truth digest), computed at episode close (distinct from step 4's pre-run `C_exog_truth`, so receipts across arms/runs share no hash). Raw digests and nonces stay in custody until authorized post-retirement replay (§35.8). |
@@ -11249,1 +11249,2 @@
 | `revealed_seed` | Paired-window seed-and-key manifest and nonces, opened to authorized replay once the release is retired (§35.3 step 7); empty until then |
+| `revealed_truth_opening` | `{exog_truth_nonce, exogenous_window_truth_manifest_digest, episode_truth_nonce, episode_realized_truth_digest}` opened with the offline bundle after retirement so offline verification checks both `C_exog_truth` and `truth_commitment`; empty until then |
@@ -11311,1 +11311,1 @@
-| `fpline gym verify <bundle>` | Before rank publication, cold-check the sealed manifest in custody with cache off. Re-derive episode columns, cross-arm and cross-run joins, qualification and adjudication receipts and the proposed §33.6 disposition; keep the exact-rational LP re-solve for rank inputs (R4 §5.1). One ended episode can verify internally with a sibling still open; whole-release verification remains pending. Record the verified disposition and retire the sharing set atomically (§35.3) before opening the offline bundle. The offline verifier checks and replays the same manifest, confirming the retirement receipt binds the manifest and disposition and every opening matches the original commitment. A missing input or mismatch is 614 and withholds or voids the dependent rank. GATE-GYM-REPLAY-01 requires 100% of rank-feeding cases to re-derive in both stages at §30.7's C0/C1 tolerances, with the open-sibling fixture exposing no replay material [TARGET]. |
+| `fpline gym verify <bundle>` / `gym verify --sealed-manifest <id>` | Before rank publication, a custodian runs `gym verify --sealed-manifest <id>` (non-custodian → 601) to cold-check the sealed manifest in custody with cache off. Re-derive episode columns, cross-arm and cross-run joins, qualification and adjudication receipts and the proposed §33.6 disposition; keep the exact-rational LP re-solve for rank inputs (R4 §5.1). One ended episode can verify internally with a sibling still open; whole-release verification remains pending. Record the verified disposition and retire the sharing set atomically (§35.3) before opening the offline bundle. Offline `gym verify <bundle>` checks and replays the same manifest, confirming the retirement receipt binds the manifest and disposition and that `revealed_seed` and `revealed_truth_opening` match `C_seed`, `C_exog_truth` and every episode's `truth_commitment`. A missing input or mismatch is 614 and withholds or voids the dependent rank. GATE-GYM-REPLAY-01 requires 100% of rank-feeding cases to re-derive in both stages at §30.7's C0/C1 tolerances, with the open-sibling fixture exposing no replay material [TARGET]. |
```

---

