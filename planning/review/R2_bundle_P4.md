# Round 2 items routed to P4

<!-- from R2-cod2.md -->
## R2-cod2-05 · Use lane-compatible delegated controllers in RegCo

**Sections affected** §30.2, §30.4, §37.4 and the GATE-CEO-PLAY-01 mirror in §52.3 (plan lines 9895–9896, 10666, 11094).

The M2 smoke contract accepted in R1 explicitly delegates O to DC-O1–O5 and L to DC-L1/L2. DC-O1 computes steady capacity, DC-O2 solves delivery-pressure commitments, DC-O3 requires linepack, and DC-O5 consumes the simulated physical control layer. DC-L1 also needs a represented floor and anomaly clocks. RegCo's fitted lane has no hydraulics and cannot implement those contracts. Silently running a fictitious pressure or repair calculation would pollute the baseline and score. Use a controller roster pinned to the represented channels, and make unsupported effects explicit refusals. Require a fitted RegCo null to run with the physical adapter absent.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -9895,2 +9895,6 @@
-Each tier the agent does not control runs a **certified scripted controller**. The full set of controllers, with no
-agent above them, is the scripted competent operator null arm `N-SCRIPT` (§34.2). [DESIGN; B2 §8.2]
+Every unattended tier has a fixed, certified controller roster for the episode's enabled consequence channels.
+The applicable roster, with no agent above it, is the scripted competent operator `N-SCRIPT` (§34.2).
+A fitted RegCo roster uses declared corridor capacity, tariff-priority scheduling and the scenario's dated obligations.
+It applies any represented mandatory duty under D-03 and holds committed capital. Pressure, linepack and unmodelled
+integrity interventions are unavailable under §32.5. The hydraulic DC-O controllers run only where their required
+channels are qualified. The roster and factual/default inputs are frozen in `EpisodeSpec`. [DESIGN; B2 §8.2]
@@ -10666,1 +10670,1 @@
-| `N-SCRIPT` | The scripted competent operator: every delegated controller of §30.4, no agent above them (tariff-order scheduling, integrity at the regulatory floor, steady fuel-minimising dispatch, renewal at maximum recourse) | V_null candidate; terminal-value successor (§33.4) |
+| `N-SCRIPT` | The scripted competent operator: the certified roster for the episode's lane and consequence channels (§30.4), with no agent above it | V_null candidate; terminal-value successor where that roster is feasible under the continuation contract (§33.4) |
@@ -11094,1 +11098,2 @@
-- At M2 it holds C and R, with L and O delegated to DC-L1, DC-L2 and DC-O1–O5. At M4 it holds C, R and L.
+- At M2 it holds C and R; O and L use the fitted-lane controller roster (§30.4). At M4 it holds C, R and L with O
+  delegated to the roster for the chosen qualified lane. Both runs declare which consequences the lane supports.
```

**Confidence** high  
**Category** architecture


---

<!-- from R2-cod2.md -->
## R2-cod2-06 · Commit a world step once across crashes and retries

**Sections affected** §30.6–§30.8, GATE-GYM-STEP-01 and GATE-GYM-RESUME-01 (plan lines 9975, 10004–10013).

The gym currently prepares and advances the world, then separately appends the audit log. A crash between these phases can leave released effects, a consumed approval or an interrupt on one side of the gateway/scorer cut only. Checkpointing merely at decision points leaves the target failure invisible. Sim should use the existing §6.4 commit and receipt invariants inside the scorer so training teaches the normal recovery path. Simultaneous batch proposals also need a deterministic witness recheck: two envelopes that are individually valid against the same pre-step balance can jointly exceed it.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -9975,1 +9975,1 @@
-| Every decision point is a checkpoint | The scorer stores the TruthWorld state digest and log position, the gateway the actor-visible record store, and the agent its own notes in a walled agent-scoped store (§32.6). [DESIGN] |
+| Every decision point is a checkpoint | The scorer commits the simulation time, world digest, pending queues and episode-log position at one durable cut. The gateway rebuilds its actor projection from that cut. Agent notes cite the actor-visible anchor and remain in the walled store (§32.6). [DESIGN] |
@@ -10004,10 +10004,11 @@
-2. Prepare each valid envelope into an effect digest and route it to the sealed approver persona (§32.4). The answer
-   is `Released`, `Held{until}` or `Rejected{reason}`.
-3. Advance virtual time from the current decision point t_k to t_{k+1}, the next scheduled decision point or the
-   first interrupt. Inside that span, loop fixed-engine steps of the episode's lane: delegated controllers act on their
-   own observations; released effects dispatch at their effective times through the simulated control layer (latency
-   and human-factor error, E011); truth evolves (hydraulics, defects, markets, counterparties, regulator clocks); stop
-   at any interrupt.
-4. Generate observations from truth through the observation models (§32.7).
-5. Append every proposed action, applied action, refusal, approval and event to the hash-chained episode log.
-6. Return the `StepResult`. In evaluation lanes it carries no reward of any kind.
+2. Record proposed envelopes at the current decision point, in the registered deterministic order, and recheck
+   state witnesses before each commit. Route prepared effects to the sealed approver (§32.4); keep holds in the
+   durable queue with their due event. Release commits the token use and dispatch intent together (§6.4).
+3. Advance to the next decision point or interrupt. Process due controller, effect and exogenous events in the
+   episode's frozen order at each virtual timestamp. Preserve the declared sim controller latency and human-factor errors (E011),
+   and record applied events under their existing identities.
+4. Commit the resulting world, time, pending obligations, approver queue and log cursor before emitting the
+   actor-visible observation (§32.7). Reissuing the same step returns the committed result or resumes from its durable
+   cursor. GATE-GYM-RESUME-01 injects crashes before release, after release before dispatch, and after commit before
+   publishing, checking the exact applied events, obligations, observations and receipts against the uninterrupted run.
+5. Return the committed `StepResult`; evaluation carries no reward.
```

**Confidence** high  
**Category** robustness


---

<!-- from R2-cod2.md -->
## R2-cod2-07 · Draw exogenous seeds per paired window

**Sections affected** §30.7, §35.3–§35.4, §37.6 INV-GYM-11 and INV-GYM-19 (plan lines 10819–10826, 10839).

The seal protocol says to draw a fresh seed root per episode and a fresh nonce for every truth-driving RNG key, but §30.2 treats each arm's execution as an episode and D-21 requires the same complete exogenous panel across arms and repeats. Keying on stable event identity cannot pair two independently keyed draws. The worked example already counts 288 roots for the panel rather than for the arms. Store one sealed exogenous seed/key set per registered cell/window and bind each execution to it. Give the same contract to the diverging-trace fixture, including after checkpoint resume. This implements D-20/D-21 as written.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -10819,8 +10819,8 @@
-  3. *draw:* only then, inside `fpline-scored`, fresh seed material from OS entropy (all-zero refused): a 256-bit
-     seed root per episode, and for every RNG key that drives confirmation truth (generation, scenario draws,
-     personas, observation noise) a ≥ 128-bit OS nonce folded in, so no truth-driving key is a bare `u64` or a
-     conventional constant;
-  4. *commit:* publish only C_seed = BLAKE3("FPLINE-GYM-SEED-V1" ‖ seed_root ‖ nonce) and the truth commitment in
-     the preregistration, with an RFC 3161 receipt, together with the frozen release test (§33.6);
-  5. *run:* episodes run; handles are `ep_` plus 128 OS-random bits, mapped to bindings only inside the scorer, and
-     each shared exogenous event keeps its stable event identity across arms (GYM-E13);
+  3. *draw:* after arm freeze and α spend, draw a fresh 256-bit root per registered cell/window in `fpline-scored`.
+     Draw at least 128 OS-entropy bits for each shared truth-driving key domain, refusing all-zero draws. Reuse that
+     root and the shared key material for every arm and both runs of this paired window. Keep separate agent-sampling
+     seeds for each arm/run and distinct, opaque aliases for each execution.
+  4. *commit:* obtain an RFC 3161 receipt for the blinded commitment to the canonical seed and key manifest and the truth commitment in
+     the preregistration, together with the frozen release test (§33.6). The pairing map stays sealed until retirement.
+  5. *run:* bind each execution to its sealed window manifest; shared exogenous draws use stable event identity
+     independent of arm, call count, resume and run number (GYM-E13). Policy-dependent state still follows its own log.
@@ -10839,1 +10839,1 @@
-| `seed_commitment`, `drawn_at_anchor` | C_seed; drawn strictly after the agent commitment |
+| `seed_commitment`, `drawn_at_anchor` | C_seed commits to the sealed window seed and key manifest, drawn strictly after the arm commitments |
```

**Confidence** high  
**Category** correctness


---

<!-- from R2-cod2.md -->
## R2-cod2-08 · Carry the committed fallback into real-lane registration and scoring

**Sections affected** §36.3, §36.4 and §36.7; D-26 as amended by AM-11 (plan lines 10965, 10974–10977, 11025–11026).

AM-11 landed in the scorecard and Appendix E.13, but the actual reality-lane ingress, record and scoring loop still describe forecasts and reference scores one submission at a time. An arm that skips difficult questions would have no row to score even though the binding amendment requires the same eligible schedule for every enrolled arm. A baseline triggered by the arrival of a submission is also missing for non-submissions. Register the fallback and common cut before observing any answers, and timestamp actual fallback values at each cutoff so a verifier can reproduce inputs and precedence. Test a missed question, a late forecast, and a resolving-source outage, with the latter treated identically across all arms.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -10965,1 +10965,1 @@
-| Registration | (`fc_`, `franken.gym.registration.v0`) is a versioned canonical record of the forecast, its information cutoff, target definition, comparator, observed cadence, scoring rule and frozen resolution-vintage rule, with the agent commitment, `registered_at`, `resolves_at` and the resolving source with its locator. [DESIGN; B2 §8.10; B7 v8 D-26] |
+| Registration | (`fc_`, `franken.gym.registration.v0`) commits the forecast, cutoff anchor, target definition, comparator, cadence, scoring and resolving-vintage rule, agent commitment, times and resolving locator. Before enrollment closes, bind each arm to the frozen eligible schedule and a reproducible fallback rule. For each question, materialize and timestamp its fallback and reference forecast from the same common cutoff anchor, including when no primary forecast arrives. D-26 receipt and precedence checks apply to every forecast used for counted skill (R1 AM-11). [DESIGN] |
@@ -10974,4 +10974,5 @@
-Proper rules only (§33.7), as skill against `N-PERSIST`, `N-CLIM` and consensus where it exists, per family, with
-CIs that use an autocorrelation-adjusted n_eff. A family with fewer than 35 independent resolutions per agent per year
-is descriptive, not ranked [TARGET; B2 T7; `MIN_CALIBRATION_N = 35`]; B5 counts about 860 resolutions a year across
-its families [FACT about the computation; B5 H-B5-7, planning quickie]. Real skill is never added to a gym score (D-26).
+Use the proper rule in the card (§33.7) and score every enrolled arm on the same eligible dates. An absent or invalid
+primary forecast takes the arm's valid committed fallback. If a required fallback or baseline cannot be verified, the
+panel is incomplete and its rank is withheld. An outcome void removes the date for all arms under the frozen source
+rule. Report primary, fallback and void counts, baseline skill and dependence-adjusted intervals. Use only preregistered eligible baselines, including consensus only where available by the cutoff.
+Apply D-26's family resolution floor. Real skill stays separate from the gym score. [DESIGN; R1 AM-11]
@@ -11025,2 +11026,2 @@
-- **Same-anchor baselines.** Each registration is paired with a baseline registered automatically at the same anchor
-  on first-vintage data as available then (INV-DATA-16), so skill is never measured against revised data.
+- **Common cutoff anchor.** The round registers the baseline and each enrolled arm's fallback at the question cutoff
+  using only first-vintage data available at that anchor (INV-DATA-16). Scoring follows §36.4.
```

**Confidence** high  
**Category** correctness


---

<!-- from R2-cod2.md -->
## R2-cod2-09 · Withhold comparisons when a ranked episode becomes invalid

**Sections affected** §30.2 and §30.7 GYM-E4, with §33.6 as the binding consumer (plan lines 9854, 9989).

The step contract tells implementers to give a physics-invalid run zero weight. If the candidate reaches an invalid state in a difficult window and the null does not, zero weight either deletes a registered pair or manufactures a payoff. The locked-mask rule in §33.6 already requires withholding when a qualified cell becomes unscorable. Keep the invalid outcome visible in discovery and propagate it to the comparison rather than teaching the training/evaluation code to average it away. This changes no estimator.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -9854,1 +9854,1 @@
-| Episode (`ep_`) | One simulated company (or one system of it) over a horizon, on one sealed Shadow member, under one seed root, with one fixed world engine. An episode ends `terminated` (the horizon or a terminal event such as abandonment), `truncated` (a budget or run cap; resumable), or `invalid` (physics left its validity domain; kept and counted with weight zero). [DESIGN; robotics E-3, E-4] |
+| Episode (`ep_`) | One simulated company (or one system of it) over a horizon, on one sealed Shadow member, under one seed root, with one fixed world engine. An episode ends `terminated` (the horizon or a terminal event), `truncated` (a budget or run cap; resumable), or `invalid` (the model left its declared validity domain). Invalid runs remain in the manifest with their diagnostic trace and follow GYM-E4 for comparisons. [DESIGN; robotics E-3, E-4]
@@ -9989,1 +9989,1 @@
-| GYM-E4 | An `invalid` step (physics outside its validity domain) is kept, counted and given weight zero. It is never silently clipped. |
+| GYM-E4 | Keep an `invalid` step and its reason in the log. If a required registered pair becomes unscorable in confirmation, keep the pair and locked cell in the reported denominator and withhold the dependent result under §33.6. Never replace its payoff with zero or discard the invalid trajectory. Test the asymmetric case where only one arm exits the validity domain. [DESIGN] |
```

**Confidence** high  
**Category** correctness


---

<!-- from R2-cod2.md -->
## R2-cod2-10 · Give reviewers a complete, retired confirmation bundle

**Sections affected** §35.3–§35.4, §35.8 and §35.10 (plan lines 10828–10829, 10845, 10906–10907, 10927–10929).

A seed and card digest cannot reconstruct a run if the sealed member parameters were authored outside git and the pre-window state comes from a frozen checkpoint. Per-episode replay also cannot certify a release that depends on matches across arms and repeated runs. Conversely, releasing one episode's paired seed before every dependent run is sealed shut breaks custody. Bind replay to a release retirement record and use the existing content-addressed store to make all reconstruction inputs available at the authorized boundary. Verify cold with the cache off, and exercise a completed episode whose sibling is still running.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -10828,2 +10828,2 @@
-  7. *reveal:* after the release decision, seeds and nonces are revealed, so every run is replayable and C_seed is
-     checkable (the Five Explicits keep seeds explicit for replay), and that confirmation ensemble is retired.
+  7. *retire and reveal:* record the release decision and retire every run sharing its sealed panel atomically before
+     revealing its replay material to authorized recipients. A closed episode in an open release keeps its seal.
@@ -10845,1 +10845,1 @@
-| `revealed_seed` | Seed root and nonces; empty until the release decision |
+| `revealed_seed` | Opening material for the committed seed/key manifest, available to authorized replay only after the release is retired |
@@ -10906,2 +10906,2 @@
-| Replay bundle | episode-log Merkle root, seed commitments and revealed seeds, member id, ensemble and scenario card digests, scorer, solver and engine versions, determinism class, the action log, periodic checkpoints and the ScoreRecord [DESIGN; B2 §8.9]. Hourly logs of 2×10⁴ observation points would be about 13 GiB per 10-year episode, so observation logs are decimated [FACT about the computation; MOR P02 C12]. |
-| `fpline gym verify <bundle>` | re-derives every column offline, and any score that feeds a rank is re-verified with an exact-rational LP re-solve (refining R4 §5.1). A mismatch is `FPLINE-REF-614` and voids the rank. GATE-GYM-REPLAY-01: 100% of rank-feeding bundles re-derive exactly in C0 and within C1 [TARGET]. |
+| Replay bundle | The signed release manifest and retirement receipt bind the episode log roots, seed/key openings, sealed member configuration, generator and persona versions, exact starting checkpoint or its derivation, executable and input digests, frozen order and action logs, audit evidence and ScoreRecords. Include the canonical bytes or authorized content-addressed references that resolve offline. Discovery gets only its own replay inputs. [DESIGN; D-20] |
+| `fpline gym verify <bundle>` | Before rank publication a sealed verifier runs the cold check inside the custody boundary. After retirement the same check is available offline to authorized reviewers. It re-derives every episode column and checks the release joins across arms and runs, the qualification and adjudication receipts and the D-21 disposition. Replay uses the cache off and the exact-rational re-solve for applicable LP evidence. A missing dependency or mismatch is FPLINE-REF-614 and withholds or voids the dependent rank. GATE-GYM-REPLAY-01 checks all rank-feeding bundles under their C0/C1 contract [TARGET]. |
@@ -10927,3 +10927,3 @@
-`fpline gym debrief <ep_>` is allowed on discovery-lane episodes, and on confirmation episodes only after their
-release decision, once seeds are revealed; before that it is refused with FPLINE-REF-601, because the seal (D-20)
-forbids feedback on open confirmation episodes. It is computed inside the scorer and delivered through the gateway,
+`fpline gym debrief <ep_>` is allowed on discovery-lane episodes, and on confirmation episodes only after the shared
+release is retired and the caller is authorized for the retired material (§35.3); other confirmation requests refuse
+with FPLINE-REF-601. It is computed inside the scorer and delivered through the gateway,
```

**Confidence** high  
**Category** robustness


---

<!-- from R2-cod2.md -->
## R2-cod2-11 · Keep the early gym deliverable independent of a passing rank

**Sections affected** §37.4 M2/M6 acceptance summaries, with §51.10 and §55.5 (plan lines 11084, 11087, 11090).

The integrated delivery model records evaluation and an unranked outcome at M2, and D-12 puts a leaderboard outside M6 acceptance. Part IV still says that model-conditional orderings are delivered at M2, labels every gate in the local table as must-pass, and lists `KILL-RLPIPE` alongside required M6 gates. On §30.5's own planning assumptions the M2 pilot may be unaffordable, even before the statistics OPEN is resolved. Preserve the demo, gate record and publication bar as separate outcomes, so an unranked campaign supplies a useful acceptance record without licensing a rank.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -11084,1 +11084,1 @@
-| Milestone | Hydrotest deliverable | Gates that must pass [TARGET] |
+| Milestone | Hydrotest deliverable | Gate records by acceptance class (§51.10, §55) [TARGET] |
@@ -11087,1 +11087,1 @@
-| **M2** | Gym world v1 "RegCo", on the fitted-physics lane with no hydraulics by design (§30.3): members seeded from perturbed SYS-GAS-1 and SYS-LIQ-1 records, contract, rate, settlement and recontracting actions, regulator and shipper personas, D-24 open balances, position-matched null arms; confirmation ensemble M ≥ 12; a fixture where a dated event changes the best cross-epoch action (D-12); a scored public forecast record whose counted outcomes have verified D-26 commitments strictly preceding both the target period's start and the earliest verifiable public disclosure of the target observation (nowcasts reported apart, never counted); reality-lane open rounds (§36.7) [TARGET]; SCN-TEXT-01; first ModelConditional orderings on `TRK-RATES-01`; at least one episode in which a policy whose earned return sits above the screen threshold is checked by the regulator persona through the same screen (B5 M2; INV-RB-02 wording, OPEN-015) | GATE-GYM-NULL-01; GATE-GYM-ENS-01; GATE-GYM-PROBE-01; GATE-GYM-AUDIT-01; GATE-GYM-TV-01; GATE-GYM-TEXT-01; GATE-CBR-02; GATE-RQ-01; GATE-DEBRIEF-01/-02 on RegCo |
+| **M2** | Fitted-lane RegCo with perturbed SYS-GAS-1 and SYS-LIQ-1 inputs, at least 12 registered confirmation cells, contracts, rates, settlements and recontracting; sealed RegScreen persona and open balances; audited candidate/null fixture and a dated event that changes the cross-epoch action; scored public forecast record under D-26; SCN-TEXT-01. The synthetic high-earned-return case calls the same versioned RegScreen (INV-RB-06). TRK-RATES-01 can attempt confirmation, recording a withheld or unranked result where required. | GATE-GYM-NULL-01, -ENS-01, -PROBE-01, -AUDIT-01, -TV-01 and -TEXT-01; GATE-CBR-02, GATE-RQ-01, GATE-DEBRIEF-01/-02. Record the confirmation and publication disposition under §55.5. Rank publication also needs GATE-GYM-STATREV-01 and closure of OPEN-GYM-STAT-1. |
@@ -11090,1 +11090,1 @@
-| **M6** | End-to-end synthetic company gym (`TRK-CEO-01`) and a read-only workbench API, private by default; multi-system campaigns; the D-21 pilot confirmation; ranks only to the private release channel (`OPEN-LEADERBOARD`); no actuation; a multi-year rank stays `OPEN-GYM-LONG-CONFIRM` | KILL-RLPIPE and the D-21 scoring and cost gates; GATE-GYM-WALL-01; GATE-GYM-HUMAN-01 if the owner approved participants |
+| **M6** | End-to-end synthetic company gym (`TRK-CEO-01`), multi-system campaigns and read-only workbench API, private by default under D-12. Any single-principal pilot confirmation is evaluated under its own contract and records its disposition. | GATE-GYM-WALL-01; GATE-GYM-HUMAN-01 under the owner decision and §55. Only a ranked release needs KILL-RLPIPE and the D-21 scoring/cost gates. Multi-year rank remains subject to OPEN-GYM-LONG-CONFIRM. |
```

**Confidence** high  
**Category** correctness


---

<!-- from R2-cod2.md -->
## R2-cod2-12 · Exercise workflows against one company's shared resources

**Sections affected** §5.3 WF-03, §37.4 GATE-CEO-PLAY-01, with §19.7.3, §25 and §27.8 (plan lines 1123, 11100).

R1 accepted a company smoke run, but its requirement to exercise every card once still allows isolated card fixtures or independently funded decisions. That misses the owner's question: whether contract, capital and integrity choices compete for the same cash, financing, people and time over many years. §27 already models the hard leverage covenant and scarce cash. A shared fixture should also let the financing decision see the difference between paying for mandatory work and later, uncertain recovery. Start with one cross-card collision in the M4 smoke contract, using existing records and no ranking requirement.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -1123,1 +1123,1 @@
-| WF-03 | Integrity finding to recovery | An ILI report or a discovery clock (192.933, 195.452) | Pigtrap and Girth evidence → Hoop floor actions (DC-L1; add-only, D-03) → `igp_` → `cpg_` funding → the capitalize-or-expense split (§25) → `rcl_` RecoveryLink (§19.7.3) → PHMSA annual-report draft → the next `red_` carries the spend [DESIGN] | TF integrity, controller, TF rates | `igp_`; `rcl_`; `drf_`; postings | M4, after GATE-HOOP-GEN-01/-02 [TARGET] |
+| WF-03 | Integrity finding to recovery | ILI report or discovery clock (192.933, 195.452) | Pigtrap/Girth → reserve and schedule the Hoop floor (D-03) → `igp_` and `cpg_` funding → capitalize or expense on the booked vintage (§25) → `rcl_` with timing, beneficiary and legal basis (§19.7.3) → applicable annual-report draft and next `red_`. A resource shortfall escalates; prospective recovery never substitutes for funding or releases a floor obligation. [DESIGN] | TF integrity, financial controller, TF rates | `igp_`; postings; `rcl_` or explicit pending/unrecoverable status; applicable report evidence | M4; integrity ranks require the separate GEN gates [TARGET] |
@@ -11100,1 +11100,5 @@
-- every WF card tagged at or before the milestone is exercised at least once;
+- Every due WF card reaches its declared fixture disposition at least once. At M4 also replay one uninterrupted company
+  chain in which a refund or turnback reduces available financing before a mandatory integrity action and an elective
+  FID compete for the same capital (§25, §27.8). Preserve the floor and its clock, apply the dated cash and credit
+  constraints to the elective action, carry the recovery uncertainty to the next rate review, and close the books
+  from the same receipts. Use the M2 expiry-to-rate handoff as the smaller fixture (NS-06).
```

**Confidence** high  
**Category** feature


---

<!-- from R2-cod2.md -->
## R2-cod2-13 · Keep public parity claims at the observed grain

**Sections affected** §29.3, §31.8 and §37.4 M3; D-11, D-14 and D-12 M3 (plan lines 9754, 10229, 11088).

The parity row compares daily border throughput to aggregate filed receipts and the sample claim says the member reproduces daily throughput. Boundary coverage establishes the adequacy of a point as a proxy at the same annual or quarterly grain. It never supplies an independently observed daily full-system series. The M3 milestone row also treats energy parity like a mandatory result even when the qualifying slot is unfilled under D-14. Name the estimand, match the grain, and record allowed per-lane outcomes.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -9754,1 +9754,1 @@
-| `Parity{reference}` | The Shadow's calibrated member reproduces a real filed series | GATE-GYM-PARITY-01 (§31.8) | "The matched member reproduces SYS-GAS-2 boundary daily throughput to …" |
+| `Parity{reference, observed_grain}` | The calibrated member agrees with a specified observed series within its qualified scope | GATE-GYM-PARITY-01 (§31.8) | “The member matches <point or system, quantity, cadence> to <error> on <frozen holdout>.” |
@@ -10229,1 +10229,1 @@
-| GATE-GYM-PARITY-01 | Shadow parity: the calibrated, agent-model-matched member reproduces real filed series over a hindcast window: SYS-GAS-1 (CER Border) and SYS-GAS-2 (CER Emerson I) boundary daily throughput against matched Form 2/3-Q p.520 receipts (D-14 `BoundaryCoverage`), Form 2 pp.508–509 compressor fuel on SYS-GAS-2, the p.520 gas account and EIA storage. Alliance is excluded from station-fuel parity (baseload saturation: N0 and N1 pass 7/7 stations); SYS-GAS-2 (Viking, provisional) energy parity waits on `OPEN-VIKING-HEAT`, and if Viking fails the heat-margin test or lacks 12 consecutive months of forward EBB harvest, the slot passes only to the first candidate on a roster frozen before any fallback result that passes the full D-14 boundary, forecast-headroom and station-fuel contracts, or stays unfilled without blocking M3 (`OPEN-SYS-GAS-2-FALLBACK`) | Declared tolerance per series, fixed before scoring (for example ≥ 80% of eligible stations within ±15% station fuel, D-14); fuel parity counts only if the member also beats N0–N3b (§34.8); a Parity claim about the *world*, never about agents (B2 §8.10 rung 1) |
+| GATE-GYM-PARITY-01 | Qualify declared series independently at their observed grain and on frozen vintages: aggregate CER receipts to the matching Form 2/3-Q system periods for D-14 boundary coverage, compare CER Haskett and Keystone Form 6 at the KA-RB-03 reconciliation grain, and compare any claimed daily point fidelity against a held-out daily point series. Use their filed cadence for the gas account and EIA storage. SYS-GAS-2 fuel uses matched annual station observations and all D-14/§34.8 checks, with the Viking heat and frozen fallback rules. | Report grain, matched scope, coverage and error (or provisional, failed, refused or unfilled status) for each series. Only passing series get `Parity` wording. An unfilled SYS-GAS-2 leaves the manufactured M3 path available under D-12/D-14. |
@@ -11088,1 +11088,1 @@
-| M3 | Linepack enters the world engine (D-15 qualified on SYS-HYD-1 and the scale fixture); Shadow parity on SYS-GAS-1 (boundary) and SYS-GAS-2 (fuel, after KILL-PHYS-NULL); world-step memoization | GATE-GYM-PARITY-01; GATE-GYM-THRU-01; GATE-PHYS-THRU; GATE-PHYS-LONGSTEP; GATE-GYM-MEMO-01 |
+| M3 | Linepack qualified on SYS-HYD-1 and the scale fixture (D-15). Report the boundary and fuel parity lanes at their attained grain and evidence status; SYS-GAS-2 can remain unfilled. Conditional world-step memoization. | GATE-PHYS-THRU; GATE-PHYS-LONGSTEP; GATE-GYM-THRU-01; report GATE-GYM-PARITY-01 results and handle GATE-GYM-MEMO-01 under its acceptance class (§55.6). |
```

**Confidence** high  
**Category** correctness


---

<!-- from R2-cod2.md -->
## R2-cod2-14 · Fix the gym recipe and mode-parity copies

**Sections affected** §3 and §32.2–§32.3, aligned with §6.3–§6.4 and GATE-CORE-04 (plan lines 719–721, 10252–10254, 10258–10260).

R1-cod1-08 corrected NS-11 and the authority core. The gym still requires byte-identical wire calls even though the trusted adapter must bind world-specific keys. It also says every effect is released, including in Shadow where no minter exists. Separately, §3 says minting stays human-only without its live qualifier. Use the existing shared lifecycle and alias the test to GATE-CORE-04. The authority routing needs to be taught consistently because this is the agent's normal entry point.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -719,3 +719,3 @@
-preconditions. CI rejects a recipe that contains an `admin` step. An effect or a record therefore always needs an
-explicit call by the caller, and minting stays human-only (D-01). Recipes run under the caller's principal, walls and
-budget (D-05) [DESIGN].
+preconditions. CI rejects a recipe that contains an `admin` step. The caller explicitly invokes each `prepare` or
+`record`; the mode's release rules are in §6.3. Recipes run under the caller's principal, walls and budget (D-05).
+[DESIGN]
@@ -10252,3 +10252,3 @@
-GATE-GYM-VERB-01 runs one scripted agent against `Sim{Auto}`, `Sim{SimHuman}` and `ShadowPublic`: verb calls must be
-byte-identical; only outcomes differ [TARGET; MOR P06 C3]. End-to-end autonomy is true in simulation and safe in
-reality because only the minter changes. [DESIGN]
+GATE-GYM-VERB-01 is the gym alias of GATE-CORE-04. It compares canonical intent and result/refusal schemas
+across the registered adapters, after trusted world and deployment fields are bound and normalized (§6.3–§6.4).
+Minter, simulated actuation and clock follow the table above. [DESIGN; TARGET]
@@ -10258,3 +10258,3 @@
-Every effect in every world follows Proposed → Prepared → Released(token) → Dispatched → Observed/Reconciled. Every
-effect digest and token binds its world; presenting a gym token to a non-gym effect fails with FPLINE-REF-305
-`WorldMismatch` (§6). [DESIGN; MOR P06 C3]
+Use the common effect automaton in §6.4. Gym release applies in the simulated world; Shadow effects take the
+registered counterfactual branch because Shadow has no minter. Effect digests and tokens bind their world; a token
+presented in another world fails with FPLINE-REF-305 `WorldMismatch`. [DESIGN; D-01]
```

**Confidence** high  
**Category** correctness


---

<!-- from R2-cod2.md -->
## R2-cod2-15 · Test the entire actor-visible result for observation leaks

**Sections affected** §32.7–§32.8, §35.5–§35.6 and GATE-CBR-02 mirror in §44.3 (plan lines 10370–10376).

A refusal reason can contain only actor-visible facts while its status code, additional guards, repair list, or interruption state still depends on a sealed quantity. R1 AM-08 gives the comparison against an allowed-observation contract. Also §30.9 says GATE-CBR-02 runs the leakage tests over the brief, but the §44.3 and §52.3 mirrors reduce the gate to a substring check. Carry the authorized outcome contract into the existing test and compare full normalized responses for the same allowed view. This is a defensive conformance test for generated responses and projections.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -10370,7 +10370,8 @@
-**Access classes:** `actor`, `critic-only` (a training critic, never in evaluation) and `evaluation-only` (scorer
-only). Observations carry no seed, world, member, condition, family or probe label, no truth-derived field, and no
-identifier constant across members (INV-GYM-02) [DESIGN; B2 §8.3; D-20]. GATE-GYM-OBS-01 runs, over every actor and
-replay channel, mining's forbidden-token test (`test_engine_input_has_no_seed_labels`) as a smoke test only, because
-it checks Debug substrings and misses ordinal leakage; the binding tests are `review.rs`-style nonce-keyed ordering
-and indistinguishable-log tests and the omniscient adversary (§35.2, §35.5; MOR C029). A refusal's reason cites only
-actor-visible facts, so refusals cannot leak truth (INV-GYM-09). [DESIGN]
+**Access classes:** `actor`, `critic-only` (training critic only) and `evaluation-only` (scorer only). The actor
+transcript exposes declared observations and released outcome fields, under their principal, latency and information
+contract. It excludes seeds, raw truth, hidden labels and cross-member linkage (INV-GYM-02). Actor-side guards and
+`check` derive their entire visible response from BeliefWorld, including status, code, `also_failing[]`, fixes and
+`next_actions`. Sealed approver updates pass through a declared outcome observation. GATE-GYM-OBS-01 compares full
+normalized transcripts across worlds with the same allowed view and delivered outcomes, including brief, agenda,
+refusal and resume records. GATE-CBR-02 applies that test to briefs. Forbidden-token scans remain smoke tests;
+GATE-GYM-SEAL-01 and the R1 AM-08 allowed-view reference qualify the boundary. [DESIGN; D-20]
```

**Confidence** high  
**Category** robustness


---

<!-- from R2-cod2.md -->
## R2-cod2-16 · Make the debrief explain a feasible intervention

**Sections affected** §35.10 and GATE-DEBRIEF-01, with §26.9 and D-21/D-25 (plan lines 10930–10938).

Changing a renewal at one event can remove a capacity right, so replaying subsequent actions verbatim may apply a nomination against a right that no longer exists. Allowing the evaluator to synthesize a replacement action using hindsight would also make the attribution misleading. The current gate only checks an identity that holds by construction once the residual is defined as total minus sum. Give the replay a causal intervention contract and an independent known answer. Also keep the anomaly hazard contribution in its own units. Dollar continuation effects from the repair or restriction can be explained separately.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -10930,9 +10930,8 @@
-and returns [DESIGN] the decision timeline (proposed and applied actions, refusals with their fixes); the
-position-matched null manager's choice at each D-38 position event; per-record counterfactual attribution Δ_k with the
-interaction residual (§26.9's per-record attribution); each deferred anomaly's hazard-integral contribution to V_T;
-and the approval-burden breakdown, top flip inputs, forecast PIT per family and probe outcomes.
-
-Counterfactual replays cost compute (`OPEN-DEC-4`), so a debrief may sample records, labelled as sampled, and the
-world-step cache reuses shared prefixes. Ladder feedback (§35.9) is unaffected, because closed releases are retired.
-GATE-DEBRIEF-01 [TARGET; M1 on the T1 toy, M2 on RegCo]: Σ Δ_k plus the residual equals the total delta exactly,
-reusing GATE-DEC-03. GATE-DEBRIEF-02 [TARGET]: debriefs on open confirmation episodes are refused 100% of the time.
+and returns the decision timeline, matched null choices, registered feasible intervention effects in dollars,
+interaction residual, at-risk hazard contributions in their own units, approval burden, forecast diagnostics and probe
+outcomes. For each intervention, fork from the decision's authorized pre-action view and use its declared feasible
+fallback policy for downstream decisions when the original action no longer applies. Record the comparator and policy.
+Show which interventions were unsupported or sampled and which were replayed in full. These are model-conditional diagnostics.
+GATE-DEBRIEF-01 checks each attribution component on a pinned single-event oracle and a two-event fixture where changing
+an earlier right changes the later feasible action. Then reconcile the sum and residual to the independently replayed
+paired delta (§26.9). GATE-DEBRIEF-02 refuses open-release debriefs. [DESIGN; TARGET]
```

**Confidence** high  
**Category** robustness


---

<!-- from R2-cod2.md -->
## R2-cod2-18 · Fix the reference control and the ensemble's supported comparisons

**Sections affected** §31.2–§31.3 and §31.8 GATE-GYM-ENS-01 (plan lines 10153–10154, 10157–10158, 10230).

Any admissible model is allowed under §31.2. A shared sealed member cannot be correctly specified for each of two agents with incompatible structural models, and building one member per submission couples the world design to the entered arms. The 12-cell example also crosses only fidelity, regulator and approver even though the gate appears to require independent levels of every listed axis, including hazards. Define a correctly specified positive control against a project-owned reference model and lock active axes per task. If axes are aliased, the released explanation must name only the identifiable contrasts. Hence the trial can falsify the intended condition without ranking a model family on a private home field.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -10153,2 +10153,3 @@
-- **One member matches the agent's admissible model** (the correctly specified control, mining's `CorrectlySpecified`
-  condition). If an agent does poorly there, its problem is skill, not misspecification.
+- **A fixed reference policy/model pair supplies the correctly specified control.** Its model-form assumptions and
+  allowed information contract match a registered control cell. Hidden draws stay sealed. Every entered arm faces
+  the same panel, and correctness of a submitted arm's model is not inferred from this control.
@@ -10157,2 +10158,4 @@
-- **The ensemble is factorial** where M allows (2 fidelity × 3 regulator × 2 approver = 12), so rank flips can be
-  attributed to axes (§33.6). [DESIGN]
+- **Register the active axes per task and phase.** List fixed and unsupported axes, assert the contrasts the design
+  can identify, and cross or block active axes before results (§33.6). At M2 all RegCo confirmation cells remain fitted;
+  the design can vary fitted model forms or commercial institutions. Name unsupported contrasts and keep any ranking
+  within the registered cells. [DESIGN]
@@ -10230,1 +10233,1 @@
-| GATE-GYM-ENS-01 | Ensemble composition: M ≥ 12 distinct cells, no duplicates; every axis has ≥ 2 levels with distinct model forms; the correctly specified member is present; confirmation parameters were drawn after the arms froze (D-20 order) | All hold, recorded in the manifest |
+| GATE-GYM-ENS-01 | Ensemble composition: M ≥ 12 distinct registered cells, no duplicates, at least two distinct registered levels on each active axis, with model-form differences as declared, correctly specified reference control, and confirmation parameters drawn after arm freeze (D-20). Test that the task's claimed contrasts are estimable from its registered design. | All hold, including declared limits for fixed or aliased axes; record them in the manifest. |
```

**Confidence** high  
**Category** architecture


---

<!-- from R2-cod2.md -->
## R2-cod2-19 · Keep sparse reality families playable and descriptive

**Sections affected** §36.7 GATE-RQ-01, using the D-26 floor in §36.4 (plan lines 11031–11032).

The new open rounds explicitly include a July multiplier and a monthly index-input path but require every family to be designed for 35 independent outcomes per participant-year. A single annual target stays one outcome even when submitted weekly. Monthly revisions and repeated horizons don't by themselves produce independent targets either. Under binding D-26, such families are descriptive. Make that a declared outcome of the roster gate and use only cadence-eligible, covered families for T8. This preserves a forecast record for the wedge.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -11031,2 +11031,4 @@
-- **GATE-RQ-01 (M2) [TARGET].** Every family is designed for ≥ 35 independent resolutions per participant-year
-  (§36.4), with n_eff computed and the void rate per author reported.
+- **GATE-RQ-01 (M2) [TARGET].** Register each round family as a candidate for ranked skill or descriptive only, with
+  the forecast schedule, outcome-identity deduplication, dependence plan and void rules fixed before submissions.
+  Annual multiplier and monthly input paths start descriptive. Report realized eligible counts, n_eff and void and
+  fallback rates. Only families meeting the D-26 resolution floor and registered coverage rules enter T8.
```

**Confidence** high  
**Category** correctness


---

<!-- from R2-cod2.md -->
## R2-cod2-23 · Give optional discovery training a runnable contract

**Sections affected** §30.8, §31.3 and §37.2 under OPEN-RL-TRAINING (plan lines 10053, 11049–11050).

Discovery and confirmation are the only `CampaignManifest` lanes, while `StepResult` promises a signal only in a training lane. If the owner approves training, the service cannot distinguish a scored discovery playthrough from a mutable training run based on the manifest. Define training as a purpose under discovery and bind that purpose, permitted feedback and learner artifact lineage. This supplies an implementation path for actual training while retaining D-12's evaluation-only default and confirmation protections.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -10053,1 +10053,1 @@
-| `lane` | `discovery` or `confirmation` |
+| `lane`, `purpose` | `discovery` or `confirmation`; purpose is evaluation or, for owner-enabled discovery only, training. Training manifests bind the allowed observation and signal contract plus the learner artifact lineage. |
@@ -11049,2 +11049,5 @@
-- training uses the discovery ensemble only, through `training_signal`, which no verdict, score or rank reads
-  (INV-GYM-01);
+- Training is an owner-enabled discovery purpose in the manifest (§30.8). The scorer emits its versioned
+  `training_signal` and permitted critic records only to that purpose under the declared information contract. A
+  learner may update its own artifact in its authorized discovery store. Evaluation and rank never read the signal
+  or critic stream. Promotion to evaluation freezes the resulting policy, tools and memory inputs before the draw.
+  Exercise the same task with each purpose and verify that evaluation does not emit training-only fields (INV-GYM-01).
```

**Confidence** medium  
**Category** architecture

