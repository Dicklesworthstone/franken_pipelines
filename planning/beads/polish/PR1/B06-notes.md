# Polish PR1 Notes — Batch B06 (`BD-135`–`BD-159`)

**Model family:** Gemini (reviewing Claude-enriched B06 beads).
**Scope:** 25 M1 base-lane beads (`BD-135`–`BD-159`) across WP-13, WP-15, WP-17, WP-18, and WP-19; allocated new plan
IDs `BD-324`–`BD-335` (8 created: `BD-324`–`BD-331`).
**Baseline checker:** 10 of 25 B06 beads failed `python3 planning/tools/beads_check.py` (all Check `T`: `BD-138`,
`BD-139`, `BD-143`, `BD-145`, `BD-146`, `BD-148`, `BD-149`, `BD-155`, `BD-156`, `BD-158`), plus 1 latent Check `T`
false pass (`BD-140` matched `"150-unit"` without an actual Unit tests subsection).
**Post-polish checker:** 33/33 checked beads (`BD-135`–`BD-159` + `BD-324`–`BD-331`) pass with **0 failures** and
**0 cycles**; zero beads were thinned (every revised bead is strictly richer than its enriched original).

---

## 1. Per-bead change summary

| Bead | Status | What changed and why |
|---|---|---|
| **BD-135** | Untouched (clean) | Audited against §10.4–10.5, §19.8.7–19.8.9, §50.7–50.8, D-26, R1 AM-11, and R5 AM-43. All 10 sections, `beads_check` checks, CRPS worked constants (`0.137` at `N(2.25, 0.12^2), y=2.45`; `0.2336949773` at `N(0,1), y=0`), and upstream deps (`BD-095, BD-052, BD-039, BD-111`) are already complete and accurate. Schedule coupling through `BD-111 -> BD-152` is logged in Section 4 (outside B06). |
| **BD-136** | Revised + split | Decomposed into `BD-324` (Hub EIA weekly & CER monthly, shallow chain `{BD-038, BD-045, BD-058}` protecting Sat 2027-05-22) and `BD-325` (Q2/Q3 2027 Form 3-Q wired to `{BD-055, BD-057}`) per `P-B06-WP13-04`. Kept `BD-136` as the integrating bead depending on `BD-324` and `BD-325` so `BD-184` and `BD-193` inherit both transitively; strengthened R5 AM-43 (typed forecast representations) and AM-45 (`ObservationOperator` / CER quarterly batch lag / target age vs lead time). |
| **BD-137** | Untouched (clean) | Audited against §19.6, §19.8.7, `KA-RB-02` (confirmed exact Epping `32.00¢` prior rate, `139.06¢` prior ceiling, `141.84¢` new ceiling eff. 1 Aug; Brier `0.7225`, log loss `1.897`), D-11, D-26, Appendix H `2027-05-01` cutoff, and `BD-095`/`BD-079` deps. All 10 sections and checks pass cleanly. |
| **BD-138** | Revised + split + edges | Fixed `beads_check` Check `T` (`missing logging`) by specifying §57.2 structured NDJSON fields stored in CAS; wired missing upstream `BD-058` (Keystone CER committed-volume seed per D-39 item 1 & §16.10, `P-B06-WP15-03`); split out the missing `ebb.ioc` 284.13(c) snapshot harvester into `BD-326` (`P-B06-WP15-07`) and wired `BD-138 -> BD-326`; noted §16.4 vs §28.2 dataset-34 key tension under `OPEN-DATA-KEY`. |
| **BD-139** | Revised + edge | Fixed `beads_check` Check `T` (`missing logging`) with explicit §57.2 NDJSON schema; wired missing upstream `BD-089` (`fpline-tariff` M0 slice required by §42.3 for `720`/`724` rate-cap enforcement, `P-B06-WP15-04`); reconciled §16.5 `FPLINE-REF-103` vs §38.2 `FPLINE-REF-180` coverage across algebra and units layers (`P-B06-WP15-02`) and ensured full `KA-CAP-03` union. |
| **BD-140** | Revised | Fixed latent Check `T` false pass (previously matched `"150-unit"` without a Unit tests subsection) by adding 6 named deterministic unit tests covering conservation, lineage, intraday recall, permanent release, `151`, and `201`/`203`; added golden fixture manifest; expanded negative refusal coverage across the full Firm block (`720–727, 729, 730`). |
| **BD-141** | Untouched (clean) | Audited against §16.6–16.9, `KA-CAP-02` (NBPL 2025Q2 `4,851,750 Dth/d`, `176` contracts, `4.43 yr`, `10%` negotiated, `15%` affiliate, unreplicated `51.6%` caveat), `GATE-CAP-01` dry run, `OPEN-DATA-7`, and `BD-138`/`BD-042` deps (now transitively inheriting `BD-326` via `BD-138`). Clean. |
| **BD-142** | Untouched (clean) | Audited against §25.1–25.15, `KA-FA-03` (`$400M`, 35%→21%, `$56M` to 254, ARAM), `KA-FA-08` (rate base 100, equity 50%, op inc 10, debt 2.5 → 10% ROR / 15% EER), 16-task close DAG v0, D-24/D-30, AM-39, refusals `511–521`/`560`, and `BD-090`/`BD-126` deps. Spotless; crate-layer timing note (`fpline-fa-bridge -> fpline-books` M1 vs M2–M3) recorded in Section 6. |
| **BD-143** | Revised + edge | Fixed `beads_check` Check `T` (`missing unit`) by adding 8 named deterministic unit tests covering all 5 `KA-MEAS-06` (`KA-SUB-15`) cases (a)–(e), `ClosePolicy` required-vs-advisory blocking, late PPA `142`, and settlement finality; wired missing upstream `BD-162` (Prover fuel/retention ledger supplying M1 `R_physical` with pinned `σ` per §14.7); expanded refusals with `141`, `142`, `146`. |
| **BD-144** | Revised + split + edge | Split pure-function Form 2 p.520 and pp. 508–509 renderer implementation and edit checks into new task bead `BD-327` (`P-B06-WP17-10`, depending on `BD-091, BD-053, BD-162`) and wired `BD-144 -> BD-327`; kept `BD-144` as a clean `[test]` gate bead for `GATE-FILE-01`, `KA-FILE-01`, and `screen-only` guards; added R5 AM-39 reporting-fidelity binding note. |
| **BD-145** | Revised | Fixed `beads_check` Check `T` (`missing golden,e2e`) by adding frozen pin-manifest golden fixture (`fixtures/wp18/ask_packet_pins_20261127.json`), offline E2E verifier script (`e2e/bd145_verify_ask_packet.sh`) emitting §57.2 NDJSON, and deterministic pin-parser unit checks; kept shallow dep chain (`BD-005` only, strictly outside M0–M2 closures); documented Appendix F.2 stale `(BD-128)` label in Section 6. |
| **BD-146** | Revised | Fixed `beads_check` Check `T` (`missing e2e`) by adding cross-tool golden round-trip E2E script (`e2e/bd146_contract_v0_roundtrip.sh`); tightened AM-43 (`representation`, `elicited_object`, error-bound metadata on `ScoreRecord`) and AM-44 (`assurance_contracts`, `adv_budgets` on `SealReceipt`) schema contracts; linked downstream `BD-329`. |
| **BD-147** | Revised + split + edge | Wired `BD-042` (`P-B06-WP19T-03`) for §57.2 NDJSON logging; separated post-integration `GATE-GYM-RESUME-01` across real `BD-149` and `BD-157` into new `[fault]` test bead `BD-328` (`P-B06-WP19T-02`), eliminating the circular acceptance ordering while preserving all pre-integration stubbed crash checks on `BD-147`. |
| **BD-148** | Revised | Fixed `beads_check` Check `T` (`missing e2e`) by adding real two-OS-user custody lifecycle E2E script (`e2e/bd148_scored_custody.sh`); linked new downstream beads `BD-328`, `BD-329` (`fpline-gym-verify`), and `BD-331` (minimal T1 toy world). |
| **BD-149** | Revised + edge | Fixed `beads_check` Check `T` (`missing e2e`) by adding real automaton/approver/docket E2E script (`e2e/bd149_worlds_automaton.sh`); wired missing upstream `BD-034` (`fpline-authz` M0 slice that `BD-149` extends, `P-B06-WP19T-01`); decoupled minimal T1 toy world (`BD-331`) and Live `auth mint`/lab adapter (`BD-330`) cleanly out of `BD-149`. |
| **BD-150** | Untouched (clean) | Audited against §6.3–6.4, §6.13 (`INV-CORE-03`), §52.3 `GATE-CORE-03`, WorldId key segments (`sim.<scenario>.<seal8>`, `shp.<dep>`, `sho.<dep>.<opid>`, `live.<dep>.<opid>`), `10^6` paired controls, fresh stateful cases, and `BD-149`/`BD-042` deps. Clean. |
| **BD-151** | Revised + edge | Resolved missing-owner graph gap (`P-B06-WP19X-07`) by creating `BD-330` (interactive Live `auth mint`, `effect review register`, MCP `admin` exclusion, Live lab adapter) and wiring `BD-151 -> BD-330`; added R5 AM-45 `ObservationOperator` check on `ShadowPublic`'s `fc_eligible_target` branch. |
| **BD-152** | Untouched (clean) | Audited against 18 CFR 358.2/358.3/358.6/284.12(b)(4)(ii), §6.10 worked example 6-D, §30.7 sibling-timeout view fixture, §45.3 `543` required-audit failure, §45.6 session cases, `10^4` query pairs, affiliate identity-swap test, and `BD-149`/`BD-157`/`BD-042` deps. Clean; `BD-111 -> BD-152` schedule-coupling proposal logged in Section 4. |
| **BD-153** | Revised + edges | Wired `BD-329` (`fpline-gym-verify`, `P-B06-WP19T-04`) and `BD-331` (pinned T1 toy presets including worked example 6-E, `P-B06-WP19T-05`) as explicit upstreams and updated Crates/Dependencies. |
| **BD-154** | Revised + edges | Resolved graph gap (`P-B06-WP19X-02`) by wiring `BD-148` (`fpline-scored` custody & `GYM-E7`/`E13` draws), `BD-149` (`GYM-E8` access classes & `GYM-E12` approver logging), and `BD-331` (toy world `toy_t1_base`); added R5 AM-44 post-truncation 64-bit Philox collision check to `e7_no_seed_in_agent_channel`. |
| **BD-155** | Revised + edges | Fixed `beads_check` Check `T` (`missing property`) by adding 3 explicit Property/metamorphic tests (noninterference invariance, keyed-BLAKE3 domain separation + post-truncation non-collision, multi-target `log₂ M` monotonicity) and 2 Golden fixtures (`philox_kat_v1.json`, `seal01_planted_leaks.ndjson`); resolved graph gap (`P-B06-WP19X-03`) by wiring `BD-149` and `BD-329`. |
| **BD-156** | Revised + edges | Fixed `beads_check` Check `T` (`missing unit,e2e`) by adding 6 named deterministic unit tests, golden fixtures, and real-binary E2E script (`e2e/bd156_null_arms_toy.sh`); wired missing upstreams `BD-149` (effect automaton & `B_ep`) and `BD-331` (pinned T1 toy world instance, `P-B06-WP19T-05`). |
| **BD-157** | Revised + edge | Wired missing upstream `BD-042` (`P-B06-WP19T-03`) required for `GATE-ORG-01` §57.2 gate logging; added downstream link to `BD-328` (`GATE-GYM-RESUME-01` two-chair turn schedule). |
| **BD-158** | Revised + edges | Fixed `beads_check` Check `T` (`missing e2e`) by adding golden fixtures (`debrief01_single_and_two_event.json`) and real-binary E2E script (`gate debrief-01-02`); wired missing upstreams `BD-042` (`P-B06-WP19T-03`) and `BD-331` (`P-B06-WP19T-05`). |
| **BD-159** | Revised + edges | Resolved major graph gap (`P-B06-WP19X-04`) by wiring all 6 missing upstream kernel beads: `BD-171` (`FIX-SIM-1`), `BD-149` (Lessons 4/5/11), `BD-160` (Lesson 1 gas days), `BD-124` (Lesson 10 `cat_`), `BD-126` (Lessons 9/10 refunds/trackers), and `BD-167` (Lessons 6/12 deviations/floors); aligned Lesson 8 (`E-WIDE`) with R5 AM-36 & AM-43 and Lesson 9 (`NL-18`) with `222 LegalStatusInsufficient` / `223 Laundering`. |

---

## 2. Beads created (8 new beads, `BD-324`–`BD-331`)

All 8 records are mirrored in `planning/beads/polish/PR1/B06-created.jsonl`:
1. **`BD-324` (`fpl-bd-324-ewwj`, task, WP-13, serves `BD-136`):** Prospective Hub EIA weekly storage-change and CER monthly forecasters (`OB-FCREG`). Deps: `BD-038, BD-045, BD-058`. Protects shallow chain depth for Sat 2027-05-22.
2. **`BD-325` (`fpl-bd-325-izo3`, task, WP-13, serves `BD-136`):** Prospective Q2 and Q3 2027 Form 3-Q forecasters (`OB-FCREG`). Deps: `BD-038, BD-045, BD-055, BD-057`. Wires quarterly FilingFacts cleanly without delaying Hub's EIA deadline.
3. **`BD-326` (`fpl-bd-326-p3hr`, task, WP-15, serves `BD-138`):** EBB Index of Customers (`ebb.ioc`) snapshot harvester under `OPEN-EBB-HARVEST`. Deps: `BD-050, BD-063`. Owns keyless 284.13(c) snapshot ingest/parsing for GTN/NNG/pilot hosts.
4. **`BD-327` (`fpl-bd-327-lo3d`, task, WP-17, serves `BD-144`):** Stamp Form 2 p.520 and pp. 508–509 pure-function renderers and edit checks (`fpline-stamp`). Deps: `BD-091, BD-053, BD-162`. Separates implementation from `BD-144`'s `[test]` gate suite.
5. **`BD-328` (`fpl-bd-328-y3ck`, test, WP-19, serves `BD-147`):** `[fault] GATE-GYM-RESUME-01: crash and resume across gateway, scorer, and agent with two-chair OrgSpec`. Deps: `BD-147, BD-148, BD-149, BD-157, BD-042`. Resolves the circular ordering paradox between `BD-147` and downstream `BD-149`/`BD-157`.
6. **`BD-329` (`fpl-bd-329-3d17`, task, WP-19, serves `BD-148`):** `fpline-gym-verify` crate and `fpline gym verify` M1 verifier slice (§35.8, §42.3). Deps: `BD-146, BD-147, BD-148, BD-042`. Owns Stage-1 sealed verification and Stage-2 post-retirement offline replay.
7. **`BD-330` (`fpl-bd-330-cty4`, task, WP-19, serves `BD-151`):** Interactive Live `auth mint`, `effect review register`, and in-process Live-advisory lab adapter (§44.3). Deps: `BD-149, BD-034, BD-045`. Owns the M1 `admin` verbs and Live lab adapter tested by `GATE-CORE-04`.
8. **`BD-331` (`fpl-bd-331-livt`, task, WP-19, serves `BD-156`):** Minimal T1 toy world instance (3-node gas and LP commercial layer) for M1 null arms and debrief (§34.4). Deps: `BD-147, BD-148, BD-149`. Owns the four pinned M1 toy presets consumed by `BD-153`, `BD-154`, `BD-156`, `BD-158`, and `BD-174`.

---

## 3. Edges added (55 cycle-free `blocks` edges total)

All 55 edges have a B06 or newly created bead as the dependent (child) so zero external batches' `beads_check` Check `X` is disturbed:

- **On newly created beads (27 edges):**
  - `BD-324 -> BD-038, BD-045, BD-058` (3)
  - `BD-325 -> BD-038, BD-045, BD-055, BD-057` (4)
  - `BD-326 -> BD-050, BD-063` (2)
  - `BD-327 -> BD-091, BD-053, BD-162` (3)
  - `BD-328 -> BD-147, BD-148, BD-149, BD-157, BD-042` (5)
  - `BD-329 -> BD-146, BD-147, BD-148, BD-042` (4)
  - `BD-330 -> BD-149, BD-034, BD-045` (3)
  - `BD-331 -> BD-147, BD-148, BD-149` (3)
- **On existing B06 beads (28 edges):**
  - `BD-136 -> BD-324, BD-325` (2) — integrate split prospective-forecaster slices
  - `BD-138 -> BD-058, BD-326` (2) — Keystone CER committed-volume seed & `ebb.ioc` snapshot harvester
  - `BD-139 -> BD-089` (1) — `fpline-tariff` M0 slice per §42.3
  - `BD-143 -> BD-162` (1) — Prover `R_physical` for M1 `KA-MEAS-06` with pinned `σ` (§14.7)
  - `BD-144 -> BD-327` (1) — pure-function p.520/pp. 508–509 renderers
  - `BD-147 -> BD-042` (1) — §57.2 logging contract
  - `BD-149 -> BD-034` (1) — `fpline-authz` M0 slice extended by `BD-149`
  - `BD-151 -> BD-330` (1) — interactive Live `auth mint` & lab adapter
  - `BD-153 -> BD-329, BD-331` (2) — `fpline-gym-verify` & T1 toy presets
  - `BD-154 -> BD-148, BD-149, BD-331` (3) — scorer `GYM-E7`/`E13`, approver `GYM-E8`/`E12`, toy world
  - `BD-155 -> BD-149, BD-329` (2) — `SimAct`/approver identity invariance & verifier manifest checks
  - `BD-156 -> BD-149, BD-331` (2) — effect automaton/`B_ep` & pinned T1 toy world
  - `BD-157 -> BD-042` (1) — §57.2 logging for `GATE-ORG-01`
  - `BD-158 -> BD-042, BD-331` (2) — §57.2 logging for `GATE-DEBRIEF-01/-02` & debrief toy presets
  - `BD-159 -> BD-171, BD-149, BD-160, BD-124, BD-126, BD-167` (6) — `FIX-SIM-1` and all owning lesson kernels

---

## 4. Proposals for the lead (cross-batch edges, splits, & re-prioritisation outside B06)

Because concurrent workers own batches outside B06 (and adding an edge onto an external bead without updating its
description fails `beads_check` Check `X`), the following cross-batch graph updates are proposed for lead consolidation:

1. **Wire M1 acceptance (`BD-184`) to `BD-328` (`GATE-GYM-RESUME-01`):** Add `BD-184 -> BD-328` (and optionally
   `BD-184 -> BD-329` for direct visibility, though `BD-329` is already transitively in `BD-184` via `BD-153`/`BD-155`,
   and `BD-324..327`, `BD-330`, `BD-331` are already transitively in `BD-184` via `BD-136`, `BD-138`, `BD-144`, `BD-151`,
   `BD-156`/`BD-158`). Also consider `BD-180 -> BD-328` so M1 fault injection builds on verified crash cuts.
2. **Decouple `BD-111` (`WatchRule` vs `GATE-DIFF-02`) to protect `BD-135`'s 2027-04-19 deadline (`P-B06-WP19X-01`):**
   Currently `BD-135 -> BD-111 -> BD-152 -> BD-157 -> BD-149 -> BD-148/147`, forcing April 2027 T-1 filing-season
   resolution to wait on the entire gym scorer/wall stack. Split `BD-111` into (a) `WatchRule`/`OB-WATCH` core (for
   `BD-135`) and (b) `GATE-DIFF-02` wall-filtered diff gate (depending on `BD-152`).
3. **Cross-batch Firm consumers (`P-B06-WP15-04`):** Add `BD-171 -> BD-139` (synthetic company v0 contract book uses
   Firm algebra) and `BD-160 -> BD-139` (Gasday scheduler reads Firm priority classes and exercisable quantities `X_r`).
4. **Cross-batch WP-19 downstream consumers:**
   - Add `BD-190 -> BD-158` (`GATE-DEC-03` on RegCo Manifold records reuses `BD-158`'s counterfactual attribution
     identity).
   - Add `BD-201 -> BD-159` (`GATE-ROBOT-01` uses `BD-159`'s 12 `TRK-TUTOR-01` lessons as its mandatory regression set).
   - Add `BD-174 -> BD-331` (T1 `KILL-GYM-MEANING` directly consumes the pinned T1 toy world; currently reached
     transitively via `BD-156`).
5. **Other minor missing owners outside M1 base scope (from `B06-proposals.md`):**
   - `P-B06-WP13-01`: confirm `BD-193` explicitly resolves the M0 July 2027 index-multiplier nowcast (`BD-095`).
   - `P-B06-WP13-05`: add Epping to `BD-063` or `BD-192` eTariff monitoring so July 2027 filings are not missed.
   - `P-B06-WP15-05`: assign an M2/M4 owner for `fpline firm renewal-value run` (deferred from M1).
   - `P-B06-WP19T-06`: decompose the M2 board `α`-spending ledger (§35.9, `613`) inside M2 scoring epics (e.g., `BD-187`/
     `BD-193`).
   - `P-B06-WP17-01`: add a neutral intent struct in `fpline-formats` or pull `fpline-fa-bridge -> fpline-books` forward
     from M2–M3 to M1 so D-30's M1 outbox obeys layer rule L-1 (`K` must not depend on `V`).

---

## 5. `[DESIGN, proposed at polish PR1]` items

Every design choice newly introduced at polish PR1 is explicitly tagged `[DESIGN, proposed at polish PR1]` in its bead
body and summarized here:
- **`BD-324` / `BD-325` / `BD-136`:** Decomposition boundary splitting Hub EIA/CER (`BD-324`) from Form 3-Q (`BD-325`),
  plus E2E cadence scripts `e2e/bd324_hub_cadence.sh` and `e2e/bd325_form3q_cadence.sh`.
- **`BD-326`:** `ebb.ioc` standalone harvester scope, `e2e/bd326_ebb_ioc_harvest.sh`, and schema-exact synthetic mirror
  fallback if host terms disallow fixture replay.
- **`BD-139`:** Two-layer reconciliation testing `FPLINE-REF-103` at `fpline-firm` temporal-support boundaries and
  `FPLINE-REF-180` at `fpline-units` `PerDay<K>` arithmetic until §16.5 and §38.2 are aligned.
- **`BD-140`:** Six named deterministic unit test cases preceding the `10^4` randomized property campaign.
- **`BD-143`:** Eight named deterministic unit test cases covering `KA-MEAS-06` (a)–(e) and close guards.
- **`BD-327`:** Standalone pure-function p.520/pp. 508–509 renderer task and `e2e/bd327_stamp_p520_p508.sh`.
- **`BD-145`:** Frozen golden pin manifest (`fixtures/wp18/ask_packet_pins_20261127.json`) and offline E2E verifier
  (`e2e/bd145_verify_ask_packet.sh`).
- **`BD-146`, `BD-148`, `BD-149`, `BD-156`, `BD-158`:** Real-binary E2E verification scripts
  (`e2e/bd146_contract_v0_roundtrip.sh`, `e2e/bd148_scored_custody.sh`, `e2e/bd149_worlds_automaton.sh`,
  `e2e/bd156_null_arms_toy.sh`, `gate debrief-01-02`), named unit tests in `BD-156`, and golden fixture paths in
  `BD-156`/`BD-158`.
- **`BD-155`:** Three explicit Property/metamorphic tests (noninterference, keyed-BLAKE3 domain separation, multi-target
  `log₂ M` monotonicity) and two golden fixture files (`philox_kat_v1.json`, `seal01_planted_leaks.ndjson`).
- **`BD-328`, `BD-329`, `BD-330`, `BD-331`:** Decomposition boundaries, mutation controls in `BD-328`, `e2e/bd329_gym_verify.sh`,
  `e2e/bd330_live_lab_auth.sh`, and the four named T1 toy preset filenames in `BD-331` (`toy_t1_base`,
  `toy_t1_uprate_6e`, `toy_t1_debrief_single`, `toy_t1_debrief_two_event`).

---

## 6. Plan defects found (do NOT edit the plan — recorded for lead triage)

1. **Appendix F.2 stale bead ID `(BD-128)` (`COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md` L22080):** Row `"Three-repo
   asupersync 0.7.0 move (BD-128)"` cites `BD-128`, which is the `RateBasis` classifier (L20653). The actual ask-packet
   bead is `BD-145` (L20685, L20321).
2. **Form 549B dataset 34 keyless contradiction (§16.4 L6192 & §16.10 L6299 vs §28.2 L12165 & §46.3 / `BD-056`):**
   §16.4/§16.10 describe FERC Form 549B dataset 34 as "keyless", while §28.2 L12165 states `data.ferc.gov` serves
   dataset 34 "with a free API key" and `BD-056` gates it under `OPEN-DATA-KEY`. `BD-138` and `BD-326` fail safe by
   refusing key-gated dataset-34 routes (`342`) under the `OPEN-DATA-KEY` default and closing M1 on posted 284.13(c)
   snapshots.
3. **Mixed-`TimeBasis` refusal code conflict (§16.5 L6224 vs §38.2 L14320):** §16.5 assigns `FPLINE-REF-103
   SupportMismatch` to mixing `TimeBasis` without a conversion operation, whereas §38.2 assigns `FPLINE-REF-180
   BasisMismatch` to mixed `PerDay<K>` `TimeBasis` arithmetic (both agree on `186` for gas-day boundary mismatches).
   `BD-139` and `BD-140` explicitly test both codes at their respective layers pending plan harmonization.
4. **`fpline-gym-contract` & `fpline-gym-verify` dependency table mismatch (§29.8 L12450, L12456 vs §42.3 L15622,
   L15628):** §29.8 lists `fpline-gym-contract` deps as "`fpline-core` types only" and `fpline-gym-verify` as
   `contract; runner; score`, whereas §42.3 (the authoritative crate registry per §0.8 item 4) lists `claim, forecast`
   for `fpline-gym-contract` and `gym-world` for `fpline-gym-verify`.
5. **Missing ID prefixes in §0.3 register (§6.10 L1947–1959 vs §0.3):** `OrgSpec` and memo/crossing prefixes `org_`,
   `dir_`, `rpt_`, `esc_`, and `pub_` are load-bearing in §6.10 (`BD-157`) but omitted from §0.3's master prefix table.
6. **`fpline-fa-bridge -> fpline-books` M2–M3 timing tension (§25.9 / §42.3 vs D-30 M1):** §42.3 schedules the
   `fpline-fa-bridge` (layer V) dependency on `fpline-books` (layer K) for M2–M3, whereas D-30 ships the M1 money-only
   outbox on `fpline-books` (`BD-142`) and rule L-1 forbids `K -> V`. Needs either an M1 `V -> K` edge or a neutral
   intent type in `fpline-formats`.

---

## 7. Batch verdict

**Verdict: `material`**

Batch B06 had 10 concrete `beads_check.py` failures (plus 1 latent unit-test omission in `BD-140`), 8 genuinely
unowned or overloaded M1 deliverables/splits (`BD-324`–`BD-331`), 55 missing upstream dependency edges (including a
circular acceptance paradox on `BD-147` and missing kernel/toy/verifier/Live-adapter dependencies across `BD-136`,
`BD-138`, `BD-139`, `BD-143`, `BD-149`, `BD-151`, `BD-153`–`BD-159`), and R5 binding-amendment refinements (`AM-36`,
`AM-38`, `AM-39`, `AM-43`, `AM-44`, `AM-45`). All issues within B06 are now resolved with 0 checker failures, 0 cycles,
and zero thinning.
