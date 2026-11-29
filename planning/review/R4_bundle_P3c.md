# Round 4 items routed to P3c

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

