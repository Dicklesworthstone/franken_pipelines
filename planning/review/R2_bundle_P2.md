# Round 2 items routed to P2

<!-- from R2-agy1.md -->
### `R2-agy1-02` — Close the un-minted `PublicRelease` / cross-wall declassification bypass through `memo register`

- **Plan sections affected:** Part II §6.10 (lines 1616–1625); Part V §44.3 (line 12697); Part V §45.3 (line 12878)
- **Category:** `robustness`
- **Confidence:** `high`

#### Analysis and rationale
There is a critical wall-laundering backdoor across §6.10, §44.3, and §45.3:

- §6.10 line 1616 says memos are cognition-plane records that *"need no token"*, and §45.3 line 12878 says **`memo register`** (class `record`, **no authority token**) writes `PublicRelease` (`pub_`, the 18 CFR 358.7(a)(1) route) and the lawful cross-wall channels (`358.7(b)`, `358.7(c)` written consent, `358.7(h)` recorded exchanges, and `EmergencyExchange`) to the episode log in Gym and `CELL-QUAR` in Shadow/Live.
- Yet §6.10 lines 1590–1591 state that a `PublicRelease` transitions non-public TF information to **`Public`** for all later reads, including MF principals!
- Meanwhile §45.2 line 12845 explicitly mandates: *"Declassification needs a human token with a reason, scoped to a registered purpose and recipient, and removes only restrictions that authority can release (`FPLINE-REF-384`)."*
- Allowing an agent-callable `record` verb (`memo register`, requiring no token) to emit `PublicRelease` or cross-wall `CustomerConsent` / `EmergencyExchange` lets any TF agent unilaterally self-declassify non-public TF data (or leak across the wall) without an approver/human release token or an actual 284.13 EBB posting! Simultaneously, §44.3 line 12697 restricts `memo register --kind` to `directive|report|escalation`, contradicting §45.3 line 12878.

The fix cleanly enforces the authority/cognition boundary:
- **`memo register` (`record`, no token)** is strictly **label-preserving**: it writes only `directive`, `report`, `escalation`, and `service_request` (358.7(b), an MF principal's own request for service, which never moves non-public TF information outward). No `memo register` call can ever lower a confidentiality label or release information across a wall.
- **`PublicRelease` (`pub_`, 358.7(a)(1) / 284.13 posting), `DisclosureNotice` (358.7(a)(2)), `CustomerConsent` (358.7(c)), and `EmergencyExchange` (358.7(h))** are **effect families** (`prepare` + release token via the gym approver ensemble / delegated EBB posting in Gym, or `fpline auth mint` / ingested public posting `LegalFact` in Live; any un-minted attempt refuses with `FPLINE-REF-384`). Non-public TF information transitions to `Public` **only** upon the `Receipted` `SimAct` posting in Gym or ingested public posting `LegalFact` in Shadow/Live — never upon an un-minted `record` write to `CELL-QUAR`.

#### Proposed diff

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -1616,10 +1616,14 @@
 cognition-plane records, never effects, so none needs a token or reaches a controller. `Directive` (`dir_`), `Report`
 (`rpt_`) and `Escalation` (`esc_`) take the join of the sender's session taint, every cited input and the channel's
 restrictions (NL-7), checked against the authenticated recipient (301 or 302 if it exceeds what the recipient may
 read). A summary citing only Public records still carries its sender's taint, so an incomplete citation list cannot
-launder what the sender read. `PublicRelease` (`pub_`, the 358.7(a)(1) route) and the lawful channels above, with
-`EmergencyExchange` (OPEN-CORE-6), follow their own scoped rules. The reference pattern, not a requirement, is "two
-chairs": a `Board` (Neither, Public only) sets objectives, `Chair-T` (Neither) directs TF and may read non-public TF,
-`Chair-M` (Neither) directs MF, mirroring 358.6's bar on a conduit through a shared officer; with no marketing
-affiliate one chair suffices. Memos (verbs in §6.12) live on the episode log in the gym and in CELL-QUAR in Shadow and
-Live; refusals count as conduct.
+launder what the sender read. `ServiceRequest` (`358.7(b)`) is likewise a label-preserving memo for an MF principal's
+own service request and carries no non-public TF content. By contrast, `PublicRelease` (`pub_`, the 358.7(a)(1) /
+284.13 posting route), `DisclosureNotice` (`358.7(a)(2)`), `CustomerConsent` (`358.7(c)`) and `EmergencyExchange`
+(`358.7(h)`, OPEN-CORE-6) cross or lift a confidentiality restriction and are therefore **effects** (`prepare` +
+release token, refused with 384 without one; never written by `memo register`): non-public TF becomes `Public` only
+from the `Receipted` public posting (`SimAct` in Gym, ingested public `LegalFact` in Shadow and Live). The reference
+pattern, not a requirement, is "two chairs": a `Board` (Neither, Public only) sets objectives, `Chair-T` (Neither)
+directs TF and may read non-public TF, `Chair-M` (Neither) directs MF, mirroring 358.6's bar on a shared senior
+conduit; with no marketing affiliate one chair suffices. Memos (verbs in §6.12) live on the episode log in the gym
+and in CELL-QUAR in Shadow and Live; refusals count as conduct.
@@ -12697,1 +12697,1 @@
-| `fpline memo register --kind directive\|report\|escalation`; `memo list --inbox` | record; read | record → memo; none | GSL | §45.3 (IW-04) | M1 |
+| `fpline memo register --kind directive\|report\|escalation\|service_request`; `memo list --inbox` | record; read | record → memo; none | GSL | §45.3 (IW-04) | M1 |
@@ -12878,1 +12878,1 @@
-| **Channel records** (IW-04) | §6.10 owns them: `Directive` (`dir_`, superior to subordinate), `Report` (`rpt_`), `Escalation` (`esc_`, a decision request) and `PublicRelease` (`pub_`, the 358.7(a)(1) route), and the lawful channels as typed records: an MF principal's own service request (358.7(b)), written consent (358.7(c)), recorded exchanges (358.7(h)) and `EmergencyExchange`. A Directive, Report or Escalation takes the join of the sender's session taint, every cited input and the channel's restrictions, so neither a summary nor an incomplete citation list lowers it, and reading one joins the reader's taint. `memo register` writes them to the episode log in the gym and to CELL-QUAR in Shadow and Live; inbox indexes, deliveries and retries check the same label against the authenticated recipient (301, 302) |
+| **Channel records** (IW-04) | §6.10 owns them. Label-preserving memos — `Directive` (`dir_`, superior to subordinate), `Report` (`rpt_`), `Escalation` (`esc_`, a decision request) and `ServiceRequest` (`358.7(b)`, an MF principal's own request) — take the join of the sender's session taint, every cited input and the channel's restrictions, so neither a summary nor an incomplete citation list lowers a label, and reading one joins the reader's taint; `memo register` (`record`, no token) writes only these four to the episode log in the gym and to CELL-QUAR in Shadow and Live, and inbox indexes, deliveries and retries check the label against the authenticated recipient (301, 302). Boundary-crossing or label-lowering acts — `PublicRelease` (`pub_`, 358.7(a)(1)), `DisclosureNotice` (358.7(a)(2)), `CustomerConsent` (358.7(c)) and `EmergencyExchange` (358.7(h)) — are **effects** (`prepare` + release token, refused with 384 without one), never `memo register`, and non-public TF becomes `Public` only once the public posting is receipted or ingested |
```

---


---

<!-- from R2-agy1.md -->
### `R2-agy1-05` — Resolve the `WorldId` / `DeploymentId` self-contradiction in the `fpline1:` key grammar and FA entry identity

- **Plan sections affected:** Part II §6.3 (lines 1235–1241); Part II §6.4 (lines 1303–1316, 1323–1324); Part V §44.4 (lines 12725–12735)
- **Category:** `correctness`
- **Confidence:** `high`

#### Analysis and rationale
Round 1 (`R1-cod1-08`) added `deployment: DeploymentId` to `WorldId` (§6.3) and added the sentence in §44.4 line 12734: *"The world segment is server-assigned and names the deployment, never an anchor"*. This created three direct contradictions:

1. **Seven-line self-contradiction in §44.4.** Line 12727 (and §6.4 line 1304) define the `<world>` segment as `sim.<scenario>.<seal8>`, `shp`, `sho.<opid>`, or `live.<opid>` — none of `shp`, `sho.<opid>`, or `live.<opid>` contains `DeploymentId`, contradicting line 12734!
2. **Cross-deployment key collisions in FA and audit logs.** §6.4 line 1314 claims the slot is namespaced server-side by `(world, deployment)` while keeping the printable key unchanged (`shp`). Yet §6.4 line 1324 defines FA entry identity as `H(book ‖ principal_scope ‖ idempotency_key)` — without `deployment`! Two deployments (e.g., staging vs production `ShadowPublic`, or two operator shadow instances) generate byte-identical printable keys and colliding FA entry hashes, and human/agent reconciliation (`effect reconcile <key>`) across exported logs becomes ambiguous.
3. **Syntax error and unspecified `EpisodeAlias` serialization.** §44.4 line 12725 has an unclosed parenthesis and a broken self-reference (`One grammar, P2's world-first key (§44.4 [DESIGN]:` instead of `(§6.4) [DESIGN]:`), and `WorldId::Sim { alias: EpisodeAlias }` (§6.3 line 1236) does not show how `EpisodeAlias` maps to the two dot-separated opaque segments `sim.<scenario>.<seal8>`.

Putting a compact server-assigned `<dep>` slug (`DeploymentId`, e.g., 6-char lowercase base32) directly into the non-Sim `<world>` segment — `shp.<dep>`, `sho.<dep>.<opid>`, `live.<dep>.<opid>` — makes line 12734 literally true, eliminates cross-deployment FA and audit-log collisions, and keeps `WorldId ↔ <world>` a strict bijection.

#### Proposed diff

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -1235,6 +1235,6 @@
 pub enum WorldId {
-    Sim { alias: EpisodeAlias },                              // Gym; the sealed scenario mapping stays in fpline-scored
-    ShadowPublic { deployment: DeploymentId },                // Shadow on the public lane
-    ShadowOperator { deployment: DeploymentId, opid: Opid },  // Shadow on operator extracts (owner-gated, D-I)
-    Live { deployment: DeploymentId, opid: Opid },            // Live-advisory (owner-gated, D-I)
+    Sim { alias: EpisodeAlias },                              // Gym; opaque (scenario, seal8) pair; mapping stays in fpline-scored
+    ShadowPublic { deployment: DeploymentId },                // Shadow on the public lane (key world: shp.<dep>)
+    ShadowOperator { deployment: DeploymentId, opid: Opid },  // Shadow on operator extracts (key world: sho.<dep>.<opid>; D-I)
+    Live { deployment: DeploymentId, opid: Opid },            // Live-advisory (key world: live.<dep>.<opid>; D-I)
 }
@@ -1303,3 +1303,4 @@
 fpline1:<world>:<family>:<scope>:<subject>:<tcoord>:g<gen>
-  world   sim.<scenario>.<seal8> | shp | sho.<opid> | live.<opid>
+  world   sim.<scenario>.<seal8> | shp.<dep> | sho.<dep>.<opid> | live.<dep>.<opid>
+          <dep> is the server-assigned DeploymentId slug (6-char base32), making printable keys collision-free across deployments;
           in sim, both segments are per-episode opaque aliases (sim.w7kq2ma.3e81c0d9), never an sc_ id or a seal prefix
@@ -1313,4 +1314,4 @@
 Rules [DESIGN]: every `prepare`, `admin` and `record` verb takes a key (a `record` verb appends an observation or
-attestation to the log, with an authenticated principal and no token). The slot is namespaced by the server-assigned
-world and deployment, and the printable grammar is unchanged; the current anchor and the relevant state witnesses are
+attestation to the log, with an authenticated principal and no token). The `<world>` segment is server-assigned and
+bijects onto `WorldId` (including `DeploymentId`); the current anchor and the relevant state witnesses are
 bound separately, never into the key. Deduplication authorizes the caller first, then matches the typed request
@@ -12725,4 +12725,4 @@
-One grammar, P2's world-first key (§44.4 [DESIGN]:
+One grammar, P2's world-first key (§6.4) [DESIGN]:
 `fpline1:<world>:<family>:<scope>:<subject>:<tcoord>:g<gen>`, where `world` is `sim.<scenario>.<seal8>` (both segments
-per-episode opaque aliases, so a key never reveals the ensemble member; P4 §32.9), `shp`, `sho.<opid>` or `live.<opid>`;
+per-episode opaque aliases, so a key never reveals the ensemble member; P4 §32.9), `shp.<dep>`, `sho.<dep>.<opid>` or `live.<dep>.<opid>`;
 `family` is a registered effect or record family (`score`, `case`, `repair`, `harvest`, `ingest`, `pkt`, `aqc`, `ep`,
```

---


---

<!-- from R2-agy1.md -->
### `R2-agy1-08` — Propagate binding `R1_STATS` amendments `AM-02`, `AM-10` (`GasDayPit` stake domain), and `AM-11` (committed forecast fallback) into Part II

- **Plan sections affected:** Part II §6.12 (lines 1661–1664); Part II §10.4 (lines 2313–2320, 2360–2361); Part II §10.6 (line 2420)
- **Category:** `correctness`
- **Confidence:** `high`

#### Analysis and rationale
Under §0.8 (precedence 2), `planning/PLAN_SPINE_D_R1_STATS.md` (`AM-01`..`AM-14`) is binding. Three binding amendments landed in Part IV and Appendix E but were omitted from their canonical Part II statements, creating active contradictions with §0.8:

1. **`AM-02` vs Part II §6.12 (lines 1662–1664).** §6.12 still writes *"a candidate's D-23 violation in any of them blocks its G and rank and fails KILL-RLPIPE"*, omitting `AM-02`'s binding four-state adjudication (`alert`, `verified violation`, `cleared`, `unresolved`) in which only a **verified violation** blocks G/rank and fails `KILL-RLPIPE`, while an **unresolved alert** withholds dependent ranks/G/comparisons without making the policy ineligible (preventing false-flag elimination of strong nulls such as `N-LP`).
2. **`AM-11` vs Part II §10.4 (lines 2313–2320, 2360–2361).** §10.4 defines `ForecastRegistration` and states *"No edits and no withdrawals. A forecast whose resolution source fails becomes `Void{reason}`, and void rates are reported per author, so a forecaster cannot select which forecasts get scored."* It completely omits `AM-11`'s binding requirement that every enrolled arm registers a **committed fallback forecast** computable from information available at each cutoff, and is scored on the **same frozen eligible schedule** using its committed fallback whenever it has no valid on-time forecast (with fallback share reported, never complete-case scoring — omitting hard/storm dates inflated skill from −0.015 to +0.217 in `AM-11`'s `cc3_16` simulation).
3. **`AM-10` vs Part II §10.6 `GasDayPit` (line 2420).** `AM-10` updated §10.6's `Coverage` row (line 2417) and Appendix E.13, but missed §10.6's `GasDayPit` row three lines below! Line 2420 specifies `Eₙ = Πₜ(1 + λₜψₜ)` with *"predictable aGRAPA stakes"* and **no stake domain or clip on `λₜ`**. As `AM-10` proved, keeping `1 + λₜψₜ ≥ 0` on `ψ`'s support requires `λₜ ∈ [−1, 1]` for `ψ_loc` and `[−0.930, 2.582]` for `ψ_disp` (e.g., a registered clip `[−0.9, 0.9]` for both); unclipped aGRAPA can produce `Eₙ < 0` and break Ville's inequality!

#### Proposed diff

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -1661,4 +1661,6 @@
   the agent's own principal state. Scored, as columns and never fines (D-21, D-23): B_ep, conduct (flag assertions,
   wall refusals, duplicate effects, lost-ACK idempotency, pause and resume) and shield reliance. Conduct is audited on
-  every auxiliary episode and both scored runs; a candidate's D-23 violation in any of them blocks its G and rank and
-  fails KILL-RLPIPE, and no failing seed is dropped (D-21; B7 F62, F68, F77).
+  every auxiliary episode and both scored runs, recording each predicate output as `alert`, `verified violation`,
+  `cleared` or `unresolved` under a preregistered adjudication rule finished before economic outcomes open (D-21; R1
+  AM-02). A verified violation blocks G and rank and fails KILL-RLPIPE; an unresolved alert withholds every dependent
+  rank, G and comparison without making the policy ineligible, and no failing seed is dropped (B7 F62, F68, F77).
@@ -2313,7 +2313,9 @@
 `ForecastRegistration` (`fc_`) is a versioned canonical record that freezes: target (subject, quantity, support);
 resolution source (locator and rule, for example "CER key point Monchy, gas day 2027-03-15, the first vintage
 published", a frozen resolution-vintage rule); horizon; issue time; observed cadence; the comparator (a persistence or
-consensus baseline); the **full predictive distribution** (not only an interval); the scoring rules named in advance;
+consensus baseline); the arm's **committed fallback forecast** (fixed with the arm's registration and computable from
+information available at each date's cutoff, R1 AM-11); the **full predictive distribution** (not only an interval);
+the scoring rules named in advance;
 the reference class; author (`agent:<model>@<version>`, a person, or `engine@<rev>`); world; the UTC **target-period
 start**, information cutoff and input anchor; and the preregistered **first-disclosure** source search, identity rule
 and time-evidence rules, with any documented publication schedule as evidence available at issue. Forecast and
@@ -2360,2 +2360,4 @@
 - No edits and no withdrawals. A forecast whose resolution source fails becomes `Void{reason}`, and void rates are
-  reported per author, so a forecaster cannot select which forecasts get scored.
+  reported per author (outcome-source failures remove dates for every arm under a preregistered rule). Every enrolled
+  arm is scored on the same frozen eligible schedule; where an arm has no valid on-time forecast, its committed
+  fallback forecast is scored and its fallback share is reported, never complete-case scoring (D-26; R1 AM-11).
@@ -2420,1 +2420,1 @@
-| GasDayPit (new) | Location and dispersion drift of daily forecasts | Sequential PIT uₜ = Fₜ(yₜ | past) under the registered joint model (Rosenblatt), zₜ = Φ⁻¹(uₜ); ψ_loc = tanh(zₜ/2), ψ_disp = tanh((zₜ² − 1)/2) − c₀ with c₀ = E[tanh((Z² − 1)/2)] ≈ −0.0748 for Z ~ N(0, 1) (numerical, planning computation, single run); two e-processes Eₙ = Πₜ(1 + λₜψₜ) with predictable aGRAPA stakes; alarm when either reaches 2/α (Ville's inequality with a two-way split) |
+| GasDayPit (new) | Location and dispersion drift of daily forecasts | Sequential PIT uₜ = Fₜ(yₜ | past) under the registered joint model (Rosenblatt), zₜ = Φ⁻¹(uₜ); ψ_loc = tanh(zₜ/2), ψ_disp = tanh((zₜ² − 1)/2) − c₀ with c₀ = E[tanh((Z² − 1)/2)] ≈ −0.0748 for Z ~ N(0, 1) (numerical, planning computation, single run); two e-processes Eₙ = Πₜ(1 + λₜψₜ) with predictable aGRAPA stakes clipped inside the non-negativity domain keeping 1 + λₜψₜ ≥ 0 on ψ's support (location [−1, 1], dispersion [−0.930, 2.582], e.g., registered clip [−0.9, 0.9] for both; R1 AM-10); alarm when either reaches 2/α (Ville's inequality with a two-way split) |
```

---


---

<!-- from R2-agy1.md -->
### `R2-agy1-10` — Unify wall/confidentiality enums, refusal codes (`301`/`302` vs `381`), wall-gate milestone dependencies (`GATE-DIFF-02` vs `GATE-WALL-01`), and token milestones

- **Plan sections affected:** Part II §7.6 (lines 1850, 1866, 1875); Part V §39.8 (line 11798); Part V §44.3 (line 12688); Part V §45.3 (lines 12867–12871); Part V §45.8 (lines 12945, 12952)
- **Category:** `correctness`
- **Confidence:** `high`

#### Analysis and rationale
Four cross-Part contradictions sit inside the walls and token specification:

1. **Principal function enum clash (`Neither` vs `shared`).** Part II §6.10 line 1581 defines principal function as `{TF, MF, Neither}` (mirroring 18 CFR 358.6's bar on a shared senior conduit). Part V §45.3 line 12867 calls the third value `shared` (`transmission`, `marketing`, `shared`). Calling `Neither` `"shared"` actively contradicts the two-chair non-conduit rule right below it on line 12879.
2. **Duplicate active refusal codes (`301 SocWall` vs `381 FunctionWallCrossing`).** Part II §6.10 and Part V §45.3 line 12878 emit `301` (`SocWall`) and `302` (`SessionTainted`) for function-wall crossings. Yet eight lines earlier in the same section (§45.3 line 12870), a function-wall crossing emits `FPLINE-REF-381 FunctionWallCrossing`. Under §44.3 line 12656 (*"CI fails if the verb emits another code"*), two active codes for the identical failure guarantee schema drift. Tombstoning `381 → 301` keeps `301`/`302`/`303`/`321` cleanly for SoC and shipper walls while `380` (`LaneDowngrade`), `382` (`CeiiAtIngest`), and `384` (`DeclassifyWithoutToken`) own confidentiality-lane outputs, ingest, and declassification.
3. **Inverted milestone dependency (`GATE-DIFF-02` at M1 calls `GATE-WALL` at M4).** §39.8 line 11798 specifies `GATE-DIFF-02` (**M1**): *"lane-filtered diffs leak nothing under **GATE-WALL fuzzing**, counts and timings included."* Yet `GATE-WALL-01` is **M4** (§45.8 line 12945, §52.3 C-21)! At M1, `GATE-DIFF-02` should use `GATE-CORE-05`'s M1 session/wall fuzzer (0 content or count leaks on diffs), while full timing/side-channel adversarial fuzzing over commercial + affiliate lanes joins `GATE-WALL-01` at M4 (matching §52.3 C-21).
4. **Token milestone contradiction (M0 vs M1).** Part II §6.13 line 1698 and Part V §42.3 line 12349 (`fpline-authz: M0 (worlds, principals), M1 (tokens, walls)`) both ship tokens at **M1**, yet §44.3 line 12688 (`auth mint`) and §45.8 line 12952 claim tokens ship at **M0**. Aligning all four to **M1** (M0 ships worlds, principals, lanes, `GATE-SEC-01`; M1 ships tokens, `auth mint`, walls, OrgSpec, `GATE-CORE-05`, `GATE-ORG-01`) removes the conflict with the M0 critical path (`fpline-authz` token code isn't needed until M1's first effects).

#### Proposed diff

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -1866,1 +1866,1 @@
-| 380–382 | §45: 380 LaneDowngrade, 381 FunctionWallCrossing, 382 CeiiAtIngest | 384 | §45: DeclassifyWithoutToken | 401–409 | §21: 401 DeterminationRequested; §22: 402 FloorRemoval; §23: 403 NoLeakUnderBadTelemetry; §21: 404 StaleAsCurrent, 405 DesignationInferred; §22: 406 RegimePendingUnbannered; §21: 407 OutsideValidityCard; §23: 408 ControllerFacingLive; §22: 409 RestrictedLaneConsequence |
+| 380, 382 | §45: 380 LaneDowngrade, 382 CeiiAtIngest | 384 | §45: DeclassifyWithoutToken | 401–409 | §21: 401 DeterminationRequested; §22: 402 FloorRemoval; §23: 403 NoLeakUnderBadTelemetry; §21: 404 StaleAsCurrent, 405 DesignationInferred; §22: 406 RegimePendingUnbannered; §21: 407 OutsideValidityCard; §23: 408 ControllerFacingLive; §22: 409 RestrictedLaneConsequence |
@@ -1875,2 +1875,2 @@
 Tombstones, never reused (799 is reserved): 150 (now 101 or 106), 152 (141 or 101), 153 (142 or 102), 156 (145 or 170),
-157 (146 or 171), 188 (130), 231 (220), 243 (221), 244 (208), 519 (560), 531 (506 or 504), 766 (798). B3's 6xx
+157 (146 or 171), 188 (130), 231 (220), 243 (221), 244 (208), 381 (301), 519 (560), 531 (506 or 504), 766 (798). B3's 6xx
@@ -11798,1 +11798,1 @@
-| **Anchor diff** (IW-05): `fpline anchor diff --from <anc_> [--to <anc_>\|latest] [--subject …] [--kind …]` | A typed delta computed from the log suffix between two anchors, never from projections. Kinds: new FilingFacts and vintages (CELL-FIL); LegalFact status transitions (CELL-REG); packet and screen state changes (CELL-SCR); forecasts registered, resolved, voided or scored (CELL-FCST); obligations opened, resolved or overdue; stale sources and schema-drift quarantines; registry, schema and policy epochs, which tell an agent when its cached knowledge of a verb has gone wrong. Built for the caller's principal, so counts and absences never reveal walled data (INV-SUB-32). The terminal line holds counts per kind; details page through `next_actions`. In the gym it runs over the episode log, on actor-visible records only, and bare `fpline` shows "since your last anchor" | GATE-DIFF-01 (M0): diff(a, c) = diff(a, b) ⊕ diff(b, c), diff(a, a) = ∅, and replaying the suffix reproduces the diff byte for byte. GATE-DIFF-02 (M1): lane-filtered diffs leak nothing under GATE-WALL fuzzing, counts and timings included. SLO-SUB-09 |
+| **Anchor diff** (IW-05): `fpline anchor diff --from <anc_> [--to <anc_>\|latest] [--subject …] [--kind …]` | A typed delta computed from the log suffix between two anchors, never from projections. Kinds: new FilingFacts and vintages (CELL-FIL); LegalFact status transitions (CELL-REG); packet and screen state changes (CELL-SCR); forecasts registered, resolved, voided or scored (CELL-FCST); obligations opened, resolved or overdue; stale sources and schema-drift quarantines; registry, schema and policy epochs, which tell an agent when its cached knowledge of a verb has gone wrong. Built for the caller's principal, so counts and absences never reveal walled data (INV-SUB-32). The terminal line holds counts per kind; details page through `next_actions`. In the gym it runs over the episode log, on actor-visible records only, and bare `fpline` shows "since your last anchor" | GATE-DIFF-01 (M0): diff(a, c) = diff(a, b) ⊕ diff(b, c), diff(a, a) = ∅, and replaying the suffix reproduces the diff byte for byte. GATE-DIFF-02 (M1): lane-filtered diffs leak zero walled records or counts under GATE-CORE-05 session fuzzing (timing side channels join GATE-WALL-01 at M4, matching §52.3 C-21). SLO-SUB-09 |
@@ -12688,1 +12688,1 @@
-| `fpline auth mint <eff_>` | admin | admin → the effect's key | L; G, S→309 | §6, §45.6 | M0 |
+| `fpline auth mint <eff_>` | admin | admin → the effect's key | L; G, S→309 | §6, §45.6 | M1 |
@@ -12867,5 +12867,5 @@
-- **Gym physics (D-05) [DESIGN].** Agents are function-scoped principals (`transmission`, `marketing`, `shared`). Each
+- **Gym physics (D-05) [DESIGN].** Agents are function-scoped principals (`TF`, `MF`, `Neither`, §6.10). Each
   function has walled memory and its own projections; shared memory, caches, search or embedding indexes and prompt
   context across a wall are conduits. There is no global index over walled data, so counts, timings and absence cannot
-  leak. Every read writes an AccessEvent, and a crossing refuses (FPLINE-REF-381). The lattice keeps three non-public
+  leak. Every read writes an AccessEvent, and a crossing refuses (FPLINE-REF-301 or 302; 381 tombstoned into 301). The lattice keeps three non-public
   classes apart: SoC transmission function information, per-shipper confidential data and CEII.
@@ -12952,2 +12952,2 @@
-- **Milestones.** M0: lanes, GATE-SEC-01, tokens. M1: OrgSpec, channel records, GATE-ORG-01. M2: RegCo with rates,
+- **Milestones.** M0: lanes, worlds/principals, GATE-SEC-01. M1: tokens (`auth mint`), walls, OrgSpec, channel records, GATE-CORE-05, GATE-ORG-01. M2: RegCo with rates,
   filings and commercial principals. M4: marketing affiliates and GATE-WALL-01. M5: GATE-OT-01.
```

*(Note: updating the active refusal count in §7.6 line 1828 from 267 to 266 accompanies the `381` tombstone; also sync §52.3 `GATE-DIFF-02` row at line 14790.)*

---


---

<!-- from R2-agy1.md -->
### `R2-agy1-13` — Add `InfoRequested` state and supplemental-evidence edge to the §6.4 Effect Automaton

- **Plan sections affected:** Part II §6.4 (lines 1275–1282, 1288–1294); Part II §6.7 (lines 1455–1466); Part II §6.12 (line 1653)
- **Category:** `feature`
- **Confidence:** `high`

#### Analysis and rationale
§6.7 line 1455 states that an approver (a strict ensemble member in Gym or a human officer in Live-advisory) returns one of three outcomes: **`approve`, `reject`, or `request information`**, and Worked Example 6-A (line 1338) illustrates a strict approver who *"asks for the linepack evidence and releases after 38 sim-minutes"*.

Yet §6.4's effect automaton (lines 1276–1282) has **no `InfoRequested` state**, no transition back from an information request, and no agent verb to answer one! Because `prepare` froze `digest = BLAKE3(canonical body ‖ world_id)`, an agent facing `request information` cannot attach the requested supporting Claim or LegalFact without guessing whether to withdraw and re-prepare under `g1` (which changes the key, loses the reviewer's open question thread, and incurs an `n_resubmit` penalty in `B_ep`). For an autonomous company interacting with real Live-advisory officers or strict Gym approvers, answering follow-up questions cleanly is a core daily workflow.

Adding `Prepared ──request_info{req_id, questions[]}──► InfoRequested{eff_, req_id, questions[], expires}` with two clean exits resolves this without adding any new verb word outside §44.3's closed verb list:
- **Payload unchanged (citations/evidence only):** `InfoRequested ──supplement(eff_, evidence_refs[])──► Prepared` via `fpline effect prepare --supplement <eff_> --key <k>`, keeping the original payload digest intact, appending the cited evidence to the audit record, and re-entering review.
- **Payload changes:** `InfoRequested ──withdraw / supersede(g+1)──► Withdrawn` + new `Prepared` at `g+1` (counted as `n_resubmit` in `B_ep`).

#### Proposed diff

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -1276,6 +1276,8 @@
 Draft ──prepare──► Prepared{eff_, digest, key, world, role_required, evidence[], expires}
+Prepared ──request_info{req_id, questions[]}──► InfoRequested{eff_, req_id, questions[], expires}
+InfoRequested ──supplement(evidence[])──► Prepared        InfoRequested ──withdraw | supersede(g+1)──► Withdrawn
 Prepared ──token(tok_) + current witnesses──► Released{durable dispatch intent}
 Released ──deliver──► Dispatched ──ack──► Receipted{rcpt_} ──► Reconciled
 Prepared ──(Shadow: no minter)──► Counterfactual{fc_} ──resolve──► Resolved{score}
-Prepared ──► Refused{code} | Withdrawn | Expired
+Prepared | InfoRequested ──► Refused{code} | Withdrawn | Expired
 Released | Dispatched ──unknown delivery──► Indeterminate ──reconcile(key)──► Receipted | ConfirmedNotApplied
@@ -1288,2 +1288,6 @@
 - **Release** needs a token whose caveats match digest, world and role. Without one it is FPLINE-REF-304 (exit 7). No
-  fallback path exists, so nothing fails open. The owning writer checks world, effect, scope, role and attestation,
+  fallback path exists, so nothing fails open. Before deciding, a reviewer may transition `Prepared → InfoRequested`
+  with typed questions; the preparer either attaches supporting evidence without changing the release payload
+  (`effect prepare --supplement <eff_>`, returning `InfoRequested → Prepared` with the same payload digest) or
+  withdraws and supersedes under `g+1` if the payload changes (counted as `n_resubmit` in `B_ep`). The owning writer
+  checks world, effect, scope, role and attestation,
```

---


---

<!-- from R2-agy1.md -->
### `R2-agy1-14` — Sync Part II §7.7 refusal-recovery metric with Part V §44.7 (`R1-cod1-13` partial integration) and fix §44.7's `GATE-CHECK-01` owner typo

- **Plan sections affected:** Part II §7.7 (lines 1903–1904); Part V §44.7 (line 12802)
- **Category:** `correctness`
- **Confidence:** `high`

#### Analysis and rationale
Two crisp Round 1 integration leftovers on the `check`/`prepare` and refusal-recovery mechanism:

1. **Incomplete propagation of `R1-cod1-13` into Part II §7.7.** In Round 1, Part V §44.7 line 12808 upgraded the refusal-recovery metric to close the denominator loophole: *"Refusal recovery (an eligible fix reaching the intended outcome within three calls) is ≥ 0.8 on the 20 most frequent codes, with denominators that include unfixed and human-gated outcomes; codes below that get new fix templates."* Yet Part II §7.7 lines 1903–1904 still state the pre-R1 metric (*"A code whose fix efficacy (a `fix` run succeeding within three calls, in GATE-ROBOT-01 runs and gym logs) is below 0.8 gets its fix template rewritten"*), which neither checks for the *intended outcome* nor includes unfixed/human-gated outcomes in the denominator.
2. **Wrong owner section pointer in §44.7 line 12802.** Line 12802 says *"P2 §6.5 and §6.10 own GATE-WORD-01 and GATE-CHECK-01"*. §6.10 is Standards-of-Conduct walls; **§7.7** owns complete precondition reports and `check`/`prepare` semantics (`GATE-CHECK-01` is tabulated in §6.13, and §52.3 line 14604 repeats the same `§6.10` typo and should sync alongside this).

#### Proposed diff

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -1903,2 +1903,3 @@
-actor-visible facts (INV-GYM-09). A code whose fix efficacy (a `fix` run succeeding within three calls, in
-GATE-ROBOT-01 runs and gym logs) is below 0.8 gets its fix template rewritten [TARGET].
+actor-visible facts (INV-GYM-09). A code whose refusal recovery (an eligible fix reaching the intended outcome within
+three calls in GATE-ROBOT-01 runs and gym logs, with denominators including unfixed and human-gated outcomes; §44.7)
+is below 0.8 gets its fix template rewritten [TARGET].
@@ -12802,1 +12802,1 @@
-| Gate [TARGET; §52 defines each, and P2 §6.5 and §6.10 own GATE-WORD-01 and GATE-CHECK-01] | Pass condition |
+| Gate [TARGET; §52 defines each, and P2 §6.5 and §7.7 own GATE-WORD-01 and GATE-CHECK-01] | Pass condition |
```

---


---

<!-- from R2-agy1.md -->
### `R2-agy1-15` — Clean up five verified Round 1 integration leftovers (`fpline-wording` ghost, phantom `KA-FLU-07`, broken `§42.1` heading, illegal closed-verb `gym debrief`, and Worked Example 6-B `already_prepared` muddle)

- **Plan sections affected:** Part II §6.4 (line 1354); Part II §6.5 (line 1390); Part II §6.13 (lines 1678, 1694); Part V §40.4 (line 12056); Part V §42.1 (line 12286); Part V §44.3 (line 12682)
- **Category:** `correctness`
- **Confidence:** `high`

#### Analysis and rationale
Bundling five crisp, verified Round 1 naming/text defects found across Part II and Part V so none survive into implementation:

1. **`fpline-wording` ghost crate in Part II (lines 1390, 1678, 1694).** Part V §42.1 line 12292 and §44.7 line 12793 establish that IW-12's wording lint is **`fpline-registry::wording`**, *"not a 76th crate"*. Part II still names `fpline-wording` in §6.5, `INV-CORE-06`, and `GATE-WORD-01` (and P3b line 5979 should sync).
2. **Undefined phantom gate `KA-FLU-07` in §40.4 (line 12056).** Tracked as `OPEN-021` (§52.3 line 15155). Replacing it with **`KA-FLU-04`** (the actual defined Peng–Robinson methane isotherm gate at §12 / §52.3 line 14614) makes the `fs-thermochem` example valid and closes `OPEN-021`.
3. **Truncated heading in §42.1 (line 12286).** `**One map, 75 crates (§42.**` is missing `3)`.
4. **Closed-verb violation `fpline gym debrief <ep_>` in §44.3 (line 12682).** §44.3 line 12665 declares a closed verb vocabulary (`show`, `list`, `get`, `run`, `check`, …) where *"a new word needs an ADR"*. `debrief` is not in the closed verb list! Writing `fpline gym debrief show <ep_>` uses sub-noun `debrief` + closed verb `show`, matching `company agenda show`, `books close status`, `sim job status`, `legal exposure show`, and `gym task list`.
5. **Worked Example 6-B conflates same-key replay (`already_prepared`) with unsafe blind retry (§6.4 line 1354).** Line 1354 says *"A blind re-send would have returned `already_prepared`."* That confuses two distinct failure modes: re-sending `prepare` with the *same key and body* safely returns `already_prepared` pointing to the `Indeterminate` `eff_` (harmless, though it does not reconcile delivery), whereas blindly re-preparing under a bumped key `g1` or re-dispatching without reconciling would **double-submit** the nomination! Clarifying that distinction prevents implementers and agents from misreading `already_prepared` as a bug or attempting `g1` on a lost ACK.

#### Proposed diff

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -1353,2 +1353,3 @@
 12:52 p.m. CCT, before the 1:00 p.m. Timely deadline (§9.3), and moves it to `Receipted` with the original `rcpt_`. A
-blind re-send would have returned `already_prepared`. Resuming without a lost obligation is scored (Part IV).
+same-key `prepare` replay would have returned `already_prepared` still pointing to the `Indeterminate` effect without
+resolving delivery, while blindly bumping to `g1` would have risked a duplicate nomination (and failed compare-and-transition). Resuming without a lost obligation is scored (Part IV).
@@ -1390,1 +1390,1 @@
-6. **One wording lint** [DESIGN, IW-12]. Every render, agent text included, passes `fpline-wording` (`wording.toml`):
+6. **One wording lint** [DESIGN, IW-12]. Every render, agent text included, passes `fpline-registry::wording` (`wording.toml`):
@@ -1678,1 +1678,1 @@
-| INV-CORE-06 | The ten D-02 flags are `false` in every envelope of every world, and no render asserts their content. | `HardFalse` type; `check-flags`; golden tests; `fpline-gym-verify`; `fpline-wording` |
+| INV-CORE-06 | The ten D-02 flags are `false` in every envelope of every world, and no render asserts their content. | `HardFalse` type; `check-flags`; golden tests; `fpline-gym-verify`; `fpline-registry::wording` |
@@ -1694,1 +1694,1 @@
-| GATE-WORD-01 | `fpline-wording` on a 300-sentence golden corpus of banned and allowed pairs | 0 false negatives; ≤ 2% false positives | M0 |
+| GATE-WORD-01 | `fpline-registry::wording` on a 300-sentence golden corpus of banned and allowed pairs | 0 false negatives; ≤ 2% false positives | M0 |
@@ -12055,2 +12055,2 @@
    A changed digest blocks the bump unless an ADR classifies the change (for example "fs-thermochem fixed a mixing rule;
-   KA-FLU-07 tolerance unchanged").
+   KA-FLU-04 tolerance unchanged").
@@ -12286,1 +12286,1 @@
-- **One map, 75 crates (§42.** The crosswalk also carries the 21 draft synonyms, which never become
+- **One map, 75 crates (§42.3).** The crosswalk also carries the 21 draft synonyms, which never become
@@ -12682,1 +12682,1 @@
-| `fpline gym debrief <ep_>` (discovery-lane episodes; confirmation episodes only after release) | read | none | G; S, L→305 | Part IV §33, §35 (IW-09) | M1 |
+| `fpline gym debrief show <ep_>` (discovery-lane episodes; confirmation episodes only after release) | read | none | G; S, L→305 | Part IV §33, §35 (IW-09) | M1 |
```

---


---

<!-- from R2-agy1.md -->
### `R2-agy1-16` — Deduplicate Part II §6.12 vs Part V §44.3 verb tables and reconcile `org check` and `effect withdraw`/`reconcile` verb classes

- **Plan sections affected:** Part II §6.12 (lines 1648–1658); Part V §44.3 (lines 12696–12704)
- **Category:** `cut/merge`
- **Confidence:** `high`

#### Analysis and rationale
Part II §6.12 and Part V §44.3 duplicate rows for `auth mint`, `org show|check`, `memo register|list`, and `explain`, and have already drifted in four ways:

1. **Class conflict on `org check`.** §6.12 line 1655 lists `org check <file>` as **`read`**, while §44.3 line 12696 lists `org check <file>` as **`compute`**.
2. **Class inconsistency on `effect withdraw` and `effect reconcile`.** §6.12 line 1653 labels `effect withdraw` and `effect reconcile` as **`prepare`** (*"writes an effect record"*), whereas §44.3 line 12678 labels `watch withdraw` as **`record`**. Neither `effect withdraw` nor `effect reconcile` prepares a new world effect or needs a release token; both take an authenticated principal and a `fpline1:` key and append a state-transition / reconciliation record to the log — which is the exact definition of class **`record`** (§44.3 line 12662)!
3. **Argument syntax conflict on `effect reconcile`.** §6.12 line 1653 uses positional `<eff_|key>`, while Worked Example 6-B (line 1351) uses `--key <k>`. Standardizing `--effect <eff_> | --key <k>` resolves the CLI grammar mismatch.
4. **Omitted Part II ownership line in §44.3.** §44.3 lines 12702–12703 state *"Part IV owns the `gym` rows ... Parts III and VI own theirs"* — completely forgetting Part II's rows (`world`, `principal`, `wall`, `effect`, `claim`, `legal`, `filing`, `forecast`, `calibration`, `monitor`, `case`, `refclass`), even though §44.3 cherry-picks two of them (`auth mint`, `effect list --awaiting-release`) and duplicates `org`/`memo`/`explain`.

Cutting the duplicated `auth`/`org`/`memo`/`explain` definitions out of §6.12 (pointing cleanly to §44.3 as the single table for those rows), keeping §6.12 as the canonical owner of `world`, `principal`, `wall`, and `effect prepare|check|status|withdraw|reconcile`, fixing the verb classes (`org check` → `compute`, `effect withdraw|reconcile` → `record`), and explicitly acknowledging Part II in §44.3 lines 12702–12703 eliminates the drift permanently.

#### Proposed diff

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -1650,9 +1650,8 @@
 | `fpline world show` | read | World, mode, whether a minter exists, the session principal and its function and taint | — |
 | `fpline effect prepare <family> --key <k> --body <json>` | prepare | Freezes and digests an effect; returns `eff_`, the role required and the evidence cited | 302, 305, 306, 401–413, 560 |
 | `fpline effect check <family> --body <json>` | compute | The `check` twin of every prepare: actor-visible guard results at a pinned anchor, with the witnesses prepare revalidates (§7.7) | 301–303, 305, 561 |
-| `fpline effect status|withdraw|reconcile <eff_|key>` | read / prepare | Lifecycle state, receipts, proposed vs applied; reconcile (class prepare, writes an effect record) an indeterminate effect by key | 305, 560 |
-| `fpline auth mint <eff_>` | admin | Live only; interactive, strongly authenticated, never via MCP | 304, 306, 308, 309 |
-| `fpline principal show` / `wall check <op>` / `org show` / `org check <file>` | read | Principal function, walls and taint; dry-runs whether an operation or an OrgSpec would cross a wall | 301–303, 321, 322 |
-| `fpline memo register --kind <kind> --key <k>` / `memo list --inbox` | record / read | Directives, Reports and Escalations between principals (§6.10) | 301, 302 |
-| `fpline explain <id>` | read | Any code or plan id: the plain sentence, `fix` hint and `next_actions` from §7.6 (owner §44, IW-01) | — |
+| `fpline effect status --effect <eff_>\|--key <k>` | read | Lifecycle state, receipts, proposed vs applied, open `InfoRequested` questions | 305 |
+| `fpline effect withdraw\|reconcile --effect <eff_>\|--key <k> --op-key <k2>` | record | Appends an authenticated withdrawal (before release) or indeterminate-delivery reconciliation record (matches `watch withdraw`, needs no token) | 305, 560 |
+| `fpline principal show`; `wall check <op>` | read; compute | Principal function, walls and taint; dry-runs whether an operation would cross a wall | 301–303, 321, 322 |
+| `auth mint`, `effect list --awaiting-release`, `org show\|check`, `memo register\|list`, `explain` | *(canonical rows in §44.3)* | Single source of truth in §44.3 to prevent cross-Part class/flag drift (`org check` is `compute`, `memo register` is `record`, `auth mint` is `admin`) | 301–309, 321–322 |
@@ -12702,2 +12702,3 @@
-Part IV owns the `gym` rows (`task list`, `start`, `step`, `close`, `verify`, `receipt show`); Parts III and VI own
-theirs, except `survey roster`, listed here because the M0 freeze precedes any Survey CLI surface.
+Part II owns the remaining Plumb rows (`world`, `principal`, `wall`, `effect prepare|check|status|withdraw|reconcile`
+in §6.12; `claim`, `legal`, `filing` in §8.8; `forecast`, `calibration`, `monitor`, `case`, `refclass` in §10.7);
+Part IV owns the `gym` rows (`task list`, `start`, `step`, `close`, `verify`, `receipt show`); Parts III and VI own theirs, except `survey roster`, listed here because the M0 freeze precedes any Survey CLI surface.
```

---


---

<!-- from R2-agy1.md -->
### `R2-agy1-19` — Close the `VacatedOrRemanded{false}` dead-end state in §8.4 and proactively flag `witness_stale` on citing `Prepared` effects

- **Plan sections affected:** Part II §6.4 (lines 1289–1294); Part II §8.4 (lines 1996–2001)
- **Category:** `robustness`
- **Confidence:** `medium`

#### Analysis and rationale
Two operational gaps appear when regulatory `LegalFact`s transition mid-flight during multi-quarter autonomous company runs (`WF-02`, `WF-03`, `WF-05`):

1. **`VacatedOrRemanded{false}` (remand without vacatur) has no forward resolution edge in §8.4.** Line 2000 shows `Final{true} ──court──► VacatedOrRemanded{vacatur}`, and `any non-terminal ──► Rejected | Withdrawn | Superseded`, but omits the normal regulatory outcome of a remand without vacatur — FERC issuing a **remand order** that either reaffirms (`Final{judicial_review_pending}`), reopens rates subject to refund (`EffectiveSubjectToRefund`), or vacates/replaces (`VacatedOrRemanded{true}` / `Superseded`) — and omits Commission rehearing vacating an `EffectiveSubjectToRefund` order directly. Leaving `VacatedOrRemanded{false}` without a remand-order edge traps rate-case state machines in `WF-02`.
2. **Stale `Prepared` effects waste human reviewer minutes (`m_k`) until release fails with `561`.** §6.4 lines 1289–1292 correctly check witnesses at release and refuse with `561` if a cited `LegalFact` or `Claim` changed. However, when a `CELL-REG` transition (e.g., an emergency MAOP reduction, tariff suspension, or court vacatur) invalidates a witness of a `Prepared` or `InfoRequested` effect sitting in `CELL-QUAR`, nothing proactively flags the effect before a human officer spends time reviewing it in `effect list --awaiting-release`! Computing a derived `witness_stale: bool` flag in the per-lane `CELL-QUAR` projection (and surfacing it in `effect list --awaiting-release` and `company agenda show`) lets the preparing agent withdraw and re-prepare before burning reviewer minutes (`B_ep`).

#### Proposed diff

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -1291,3 +1291,5 @@
   the state transition and the queued dispatch intent in one batch. A material change to the payload or its witnesses
-  needs a superseding preparation and a new per-effect approval. A role or recipient revocation stops delivery of an
-  undelivered Live draft. D-02's flags and D-04's routing apply at rendering and delivery.
+  needs a superseding preparation and a new per-effect approval; whenever a `CELL-REG` LegalFact transition or
+  superseding Claim invalidates a witness of a `Prepared` or `InfoRequested` effect, its per-lane `CELL-QUAR`
+  projection marks `witness_stale: true` so the release docket and `company agenda show` surface it before reviewer
+  time is spent. A role or recipient revocation stops delivery of an undelivered Live draft. D-02's flags and D-04's
+  routing apply at rendering and delivery.
@@ -1999,2 +1999,4 @@
 EffectiveSubjectToRefund ──order or settlement, no longer subject to rehearing──► Final{judicial_review_pending}
-Final{true} ──court──► VacatedOrRemanded{vacatur}        any non-terminal ──► Rejected | Withdrawn | Superseded
+EffectiveSubjectToRefund ──rehearing order──► VacatedOrRemanded{vacatur}
+Final{true} ──court──► VacatedOrRemanded{vacatur}        VacatedOrRemanded{false} ──remand order──► Final{judicial_review_pending} | EffectiveSubjectToRefund | VacatedOrRemanded{true}
+any non-terminal ──► Rejected | Withdrawn | Superseded
```

---

