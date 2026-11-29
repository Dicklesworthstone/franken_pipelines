# PR3 B06 bead polish

## 1. Changed beads

Five of the 34 existing B06 beads were updated surgically for Round-7 rulings (`BDF7-25`, `BDF7-26`, and `L7-05 Group 7`). All 29 other existing B06 beads (`BD-135`–`BD-137`, `BD-140`, `BD-142`–`BD-147`, `BD-149`–`BD-159`, `BD-324`–`BD-331`) were audited out-of-family against the Round-7 reassembled plan, §0.8 binding files, §7.6 refusal table, and live `.beads/beads.db` (verifying `FMT-TESTLOG-1`, `BD-111 → BD-152` removal & `BD-184 → BD-432` wiring, `BDF7-23`/`BDF7-24` dispositions, `L7-02` M1 coordination witnesses on `BD-149`/`BD-152`, and `L7-05 Group 6` non-invention rules on `OB-FCREG`, `GYM-E11`, and `G-FA-3`/`G-FA-8`) and left untouched under PR3 steady-state discipline (zero gratuitous churn).

- **BD-138** (`fpl-bd-138-zfv`) — Applied `BDF7-26`: recorded newly created separate M1 WP-15 producer `BD-564` (`fpl-bd-564-95j7`) as downstream consumer of `BD-138`'s pinned keyless `cr_` and expiry `pev_` scope (with source vintages and typed `unknown`/unavailable states preserved for bounded `Q-CAP-01` valuation without relaxing M1 keyless `284.13(c)` or `342` rules).
- **BD-139** (`fpl-bd-139-0b7`) — Applied `BDF7-26`: resolved stale `P-B06-WP15-05` / lead-pending notes by assigning `fpline firm renewal-value run <cr_>` (`firm.renewal-value.run`), shared CLI/MCP registry binding, and `GATE-VERBS-01` replay to separate M1 WP-15 producer `BD-564` (`fpl-bd-564-95j7`) consuming `BD-139`'s time-aware Firm algebra while keeping `BD-139`'s algebra, `KA-CAP-01`/`KA-CAP-03`, `BDF-098` guards, and existing verbs/fixtures unchanged.
- **BD-141** (`fpl-bd-141-2gg`) — Applied `BDF7-26`: recorded sibling M1 WP-15 producer `BD-564` (`fpl-bd-564-95j7`) as owner of the bounded `firm renewal-value run` step of `Q-CAP-01`, confirming that `BD-141` retains its scoped keyless ladder pilot (`KA-CAP-02` and `GATE-CAP-01` dry run, class `record`) and existing M1 acceptance rules unchanged, and that `Q-CAP-01` still returns `BD-141`'s available ladder and `BD-139`'s ROFR outputs whenever `BD-564` records typed unavailable renewal scope.
- **BD-148** (`fpl-bd-148-6tr`) — Applied `L7-05 Group 7`: replaced stale undecomposed M2 board-writer references with explicit citation of assigned M2 structural child `BD-588` (`fpl-bd-588-wdkn`, under `BD-203` `fpl-bd-203-pmx9`) as owner of the durable append-only AM-23 board α-spending ledger and `ReservationReceipt` writer, preserving **zero** M1→M2 dependency edge, intact M1 firewall, `FPLINE-REF-613` (exit 7) unfunded-draw refusal, and zero-draw default.
- **BD-444** (`fpl-bd-444-v296`) — Applied `BDF7-25` (out-of-family audit of Codex's PR2 child): completed the AM-43 representation-specific scoring contract across early filing registrations and downstream `BD-199`/`BD-193` Part F/Q target handoffs — declaring **Winkler** for equal-tailed central intervals and **CRPS** only for a supported predictive distribution with finite first moment under the exact or certified numerical scoring contract, refusing unsupported/endpoint-only distribution claims with `FPLINE-REF-617` (`ImproperScoringRule`), adding concrete unit/negative coverage (`am43_representation_score_binding` and `617`), and preserving all D-26 timing, dual-cutoff, and registration evidence unchanged.

## 2. Created beads

One structural M1 WP-15 producer bead was created from the PR3 B06 pool (`BD-564`..`BD-575`), recorded in `planning/beads/polish/PR3/B06-created.jsonl`:

- **BD-564** (`fpl-bd-564-95j7`, `task`, P1, labels `lane-base,m1,plan-57,polish-pr3,wp-15`, serves `BD-139`) — *Shared `fpline firm renewal-value run` compute handler, registry binding and GATE-VERBS-01 replay*. Directly fulfills `BDF7-26` (`L7-01`, `R7-bead-actions.md ## B06` L56; §§16.1, 16.3.5, 16.6, 44.3, 55.4, 56.3) by delivering one shared CLI/MCP compute handler (`effect: none`; `G` on policy-visible fixtures, `S` on authorized pinned evidence, `L→305`; `602` out-of-access-class with zero leakage; `301`/`302`/`543` where applicable) over `BD-138` (`cr_`/`pev_`), `BD-139` (time-aware Firm algebra & `TimeBasis` guards), `BD-124` (`CaptureAttribution` `cat_`), `BD-045` (shared verb registry), `BD-048` (`Q-CAP-01`), and `BD-042` (`FMT-TESTLOG-1` CAS JSONL + exit-8 validator), evaluating §16.3.5 alternatives separately with `OPEN-CAP-3` `uncalibrated_default`, recording typed unsupported/unavailable scope and causes on missing inputs without blocking `Q-CAP-01`'s ladder/ROFR outputs, and supplying the exact registered handler reused downstream by M2 `Q-MKT-02` (`BD-185`) and M4 (`BD-216`).

## 3. Added edges

Six prerequisite edges were added on newly created `BD-564` (all M0 or M1 inside existing M1 acceptance closure, adding zero cycles and zero firewall violations):

- **BD-564** (`fpl-bd-564-95j7`) → **BD-042** (`fpl-bd-042-c2s`): `FMT-TESTLOG-1` structured JSONL harness, CAS receipts, and exit-8 validator.
- **BD-564** (`fpl-bd-564-95j7`) → **BD-045** (`fpl-bd-045-q8j`): shared `fpline-cli` verb registry, `--schema`, exit codes, and CLI/MCP parity.
- **BD-564** (`fpl-bd-564-95j7`) → **BD-048** (`fpl-bd-048-qc4`): reader-question registry (`registries/questions.toml`) carrying `Q-CAP-01`.
- **BD-564** (`fpl-bd-564-95j7`) → **BD-124** (`fpl-bd-124-ykn`): `CaptureAttribution` (`cat_`, `INV-TRF-01`) required for every renewal capture leg.
- **BD-564** (`fpl-bd-564-95j7`) → **BD-138** (`fpl-bd-138-zfv`): pinned keyless `CapacityRight` (`cr_`) and expiry `PositionEvent` (`pev_`) records.
- **BD-564** (`fpl-bd-564-95j7`) → **BD-139** (`fpl-bd-139-0b7`): time-aware `fpline-firm` algebra (`KA-CAP-01`, `KA-CAP-03`, `INV-CAP-06`, `TimeBasis` guards).

## 4. Proposals for the lead

- **Edges to remove, re-prioritization, title/label/status changes:** None. (Confirmed live that Group 5's `BD-111 → BD-152` edge was already migrated and `BD-184 → BD-432` is wired.)
- **Cross-batch consumer wiring for `BD-564` (`BDF7-26`, outside B06):**
  1. Add `BD-185` (`fpl-bd-185-ib1t`, M2, B08) → `BD-564` (`fpl-bd-564-95j7`) so RegCo's `Q-MKT-02` M2 composition depends directly on the registered M1 WP-15 `firm.renewal-value.run` handler (firewall-clean M2→M1 edge).
  2. Add `BD-216` (`fpl-bd-216-hdyq`, M4, B09) → `BD-564` (`fpl-bd-564-95j7`) so the M4 full 549B ladder reuses the registered handler directly on qualified inputs.
  3. Optional (lead discretion under `L6-04`): add `BD-184` (`fpl-bd-184-v6sm`, B07) → `BD-564` (`fpl-bd-564-95j7`) or `BD-183` → `BD-564` if the lead wants M1 acceptance / M1 E2E to depend directly on the additive bounded M1 WP-15 producer while keeping `BD-141`'s scoped pilot and original M1 acceptance rules unchanged. (Note: `BD-564`'s closure is 77 beads, strictly M0/M1 keyless scope with 0 firewall violations; `BD-564 → BD-124` links M1 `WP-15` to M1 `WP-16` matching §42.3 `fpline-firm → tariff` while keeping the bead DAG acyclic under `L7-02`.)
- **Registry items carried for milestone decomposition (`L7-05 Group 6`, no invention):**
  - `OB-FCREG`: retained on `BD-136`/`BD-324`/`BD-325` as an enrichment proposal (`[DESIGN, from enrichment; P-B06-WP13-02]`) for M1 obligation-registry decomposition rather than inventing an unratified plan registry row.
  - `GYM-E11` (`BD-147`/`BD-154`) and `G-FA-3`/`G-FA-8` (`BD-142`): retained as start-time / guard refusals without inventing unallocated numeric refusal codes (`L6-05`/`L7-01`).

## 5. `[DESIGN, proposed at polish]` items

None newly proposed in PR3. `BD-564` and all five surgical updates directly implement ratified Round-7 plan sections (§§15.1, 16.1, 16.3.5–16.3.6, 16.6, 21.13, 33.7, 35.9, 44.3, 55.4, 56.3) and Round-7 lead decisions (`L7-01`–`L7-05`), keeping frozen statistics (`D-21`, `D-24`, `AM-23`, `AM-43`), owner defaults (`OPEN-CAP-3`, `OPEN-DATA-KEY`, `OPEN-GYM-7`), and M0–M2 firewalls intact.

## 6. Plan defects found

None in B06's Round-7 scope. Every checked Round-7 plan passage and §0.8 binding file agreed across `COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md` and `R7_LEAD_DECISIONS.md`.

## 7. Verification and verdict

- **Checker:** `python3 planning/tools/beads_check.py` over all 35 B06 beads (`BD-135`–`BD-159`, `BD-324`–`BD-331`, `BD-444`, `BD-564`) passed **35/35 clean**, `failures_by_check: {}`, `nodes_in_cycles: 0`.
- **Graph & alerts:** `br dep cycles --lock-timeout 60000` reported **0 cycles**; `bv --robot-alerts` reported **0 critical, 0 warning**.
- **Body parity:** All 6 written PR3 body files in `planning/beads/polish/PR3/B06/` (`BD-138`, `BD-139`, `BD-141`, `BD-148`, `BD-444`, `BD-564`) matched live `br show` output **6/6 byte-for-byte**.
- **§57.6 Delivery Firewalls:** Verified against live `.beads/beads.db` across all 7 delivery epics + `BD-240` + `BD-564` with **0 violations**: `BD-107` (124), `BD-184` (231), `BD-204` (279), `BD-215` (296), `BD-223` (306), `BD-226` (308), `BD-231` (313), `BD-240` (92), and `BD-564` (77, strictly M0/M1 keyless scope); `BD-148` retains sole direct dependencies `['BD-046', 'BD-146']` with zero M1→M2 edge.

**Verdict:** `material` — allocated the dedicated M1 WP-15 producer `BD-564` (+6 edges) required by `BDF7-26` for the shared `firm.renewal-value.run` compute handler, registry binding, and `GATE-VERBS-01` replay, and applied targeted Round-7 updates (`BDF7-25`, `BDF7-26`, `L7-05 Group 7`) to 5 existing B06 beads while leaving 29/34 existing B06 beads untouched to avoid churn.
