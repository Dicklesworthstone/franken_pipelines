# PR3 B08 bead polish

## 1. Changed beads

Seven of the 47 existing B08 beads were updated surgically for Round-7 rulings (`BDF7-25`, `BDF7-26`, `BDF7-32`, `BDF7-35`, `BDF7-36`, `L7-02`, and `L7-05 Groups 7–8`). All 40 other existing B08 beads — including all 10 unaffected Codex PR2 children (`BD-468`, `BD-471`–`BD-479`), all 12 PR1 children (`BD-348`–`BD-359`), and 18 M2 beads (`BD-186`–`BD-188`, `BD-190`–`BD-192`, `BD-194`–`BD-198`, `BD-200`–`BD-202`, `BD-204`, `BD-234`, `BD-235`, `BD-237`) — were audited out-of-family against the Round-7 reassembled plan and §0.8 binding files (including spot-checking exact formulas, refusal codes `222`/`288`/`745`, PPI-FG index arithmetic `I_y = PPI-FG_{y−1}/PPI-FG_{y−2} − offset_y`, Ruby cash-out fixtures, `FMT-TESTLOG-1` coverage, and `BD-457`/`GATE-CBR-02` parity) and left untouched under PR3 steady-state discipline (zero gratuitous churn).

- **BD-185** (`fpl-bd-185-ib1t`) — Applied `BDF7-26` and `L7-02`: bound the RegCo single-corridor `Q-MKT-02` consumer (`hub spread-value run` → `firm renewal-value run`) to the registered M1 WP-15 `fpline firm renewal-value run <cr_>` compute handler (over `BD-139` `fpl-bd-139-0b7`, §15.1, §16.6, §44.3) on matched `MarketDraw`, `cr_`, expiry `pev_`, governing rate/contract vintages, and capture evidence with §15.3.1 owner/holder allocation, input digests/anchor/replay, typed unavailable scope on mismatch, `OPEN-CAP-3` uncalibrated default, `L→305`, additive evidence, intact M2 firewalls, and ratified `L7-02` M2 `WP-20`/`WP-21` coordination group (`BD-188 → BD-185`, `BD-356 → BD-188`); added targeted Round-7 regression cases.
- **BD-189** (`fpl-bd-189-y1xq`) — Applied `BDF7-35` and `BDF7-36`: pinned exact `registries/legal_propositions.toml` version and frozen RegCo refusal-binding roster digest on `GATE-TRF-06/M2/regco`, restricted `BD-165` (`GATE-TRF-06/M1/synthetic`) citation strictly to consumed M1 output with full carried-forward version ancestry (`supersedes`, `valid_interval`, authority chain, attested fixtures, unresolved disposition), confirmed all M2 `lpr_` fields and `FPLINE-REF-711` pre-valuation versus contextual D-23 separation needed for M4 `fpline tariff proposition show <lpr_> --as-of <date>` and `GATE-TRF-06/M4/full-lineage` replay (`BD-258`/`BD-373`, zero M2→M4/WP-31 edge); added targeted Round-7 regression cases.
- **BD-193** (`fpl-bd-193-8giq`) — Applied `BDF7-25` and `BDF7-32`: explicitly bound the `BD-199` Part F/Q prospective WP-13 registration handoff to declare AM-43 `representation` and `elicited_object` (Winkler for equal-tailed central intervals; CRPS only for a supported predictive distribution with finite first moment under exact or certified scoring; `FPLINE-REF-617` on unsupported distribution claims; separate 1 January UTC target-start and PHMSA publication calendars), and specified the exported versioned qualifying `AmbiguityContract` (`amb_`, `INV-CORE-31`, `GATE-CORE-18`, `FPLINE-REF-204` on unbounded loss, shared-world dominance vs maximin semantics) alongside `BD-198`'s E2 posteriors for X-03 Stage 1 (`BD-247`/`BD-375`) with intact M2 firewalls; added targeted Round-7 regression cases.
- **BD-199** (`fpl-bd-199-xhxg`) — Applied `BDF7-25` and `L7-05 Group 8`: declared on the Part F repair-intensity and Part Q incomplete-record-share annual target-definition handoff to `BD-193` the AM-43 `representation` and `elicited_object` contract (Winkler for central intervals; CRPS only for finite-first-moment predictive distributions; `FPLINE-REF-617` on endpoint-only CRPS claims; separate target-start and PHMSA calendars), and kept five-OPID sharing scoped strictly to eligible annual-report inputs from `BD-408` without adding a broad gate edge; added targeted Round-7 regression cases.
- **BD-203** (`fpl-bd-203-pmx9`) — Applied `L7-05 Group 7`: integrated newly created structural child `BD-588` (`fpl-bd-588-wdkn`) as the durable append-only AM-23 board α-spending ledger and atomic `ReservationReceipt` writer positioned between `BD-469` pre-seed admission (`NOT-RUN` zero-debit/zero-draw) and `BD-148`/`BD-470` draw/rank verification, preserving frozen D-20/D-21/D-24/AM-23 procedures and zero-draw, record-only, withheld-rank, and private-board defaults unchanged.
- **BD-469** (`fpl-bd-469-kui3`) — Applied `L7-05 Group 7`: clarified the strict separation-of-duties boundary with `BD-588` (`fpl-bd-588-wdkn`) so `BD-469` remains purely pre-seed eligibility/budget admission and `GATE-GYM-NULL-01/M2/pilot-status` (`record`, zero debit and zero draws on `NOT-RUN`), handing admitted immutable attempt manifests to `BD-588` for atomic AM-23 slot reservation.
- **BD-470** (`fpl-bd-470-psa4`) — Applied `L7-05 Group 7`: wired `BD-588` (`fpl-bd-588-wdkn`) as a direct prerequisite and required `GATE-GYM-NULL-01/release/rank-admission` (`pass`) verification to check `BD-588`'s signed immutable same-cut AM-23 `ReservationReceipt` alongside the four distinct eligible confirmation role scores and both §33.6 statistics prerequisites, refusing unreserved, unfunded, or mismatched-manifest cuts (`FPLINE-REF-613`/`614`/`620` as applicable).

## 2. Created beads

One structural child bead was created from the PR3 B08 pool (`BD-588`..`BD-599`), recorded in `planning/beads/polish/PR3/B08-created.jsonl`:

- **BD-588** (`fpl-bd-588-wdkn`, `task`, P2, labels `lane-base,m2,plan-57,polish-pr3,wp-21`, serves `BD-203`) — *Durable append-only AM-23 board α-spending ledger and reservation writer*. Fulfills R7 ruling `L7-05 Group 7` (`R7_LEAD_DECISIONS.md` L36–38; `PR2/LEAD.md` L101; `PR2/B06-notes.md` L72; `BD-148` M1-to-M2 board-writer handoff) by assigning a dedicated structural owner for exact-rational `α_i = α/[i(i+1)]` and pre-attempt finite-schedule (`≥ α_min`) serialized ledger transactions, immutable `ReservationReceipt` emission verified by `fpline-scored` (`BD-148`) and `BD-470`, idempotent same-bytes crash resume, permanent non-refund across failed/withheld/retest attempts, lifetime non-reset across epochs, `FPLINE-REF-613` (exit 7) on exhaustion/`< α_min`, and `FMT-TESTLOG-1` CAS logging via `tests/e2e/bd588_am23_ledger.sh`.

## 3. Added edges

Seven edges were added, all strictly within `wp-21` or to `wp-30` (`BD-042`), adding zero new cross-package edges, zero cycles, zero new package-slice SCCs, and zero firewall violations:

- **BD-588** (`fpl-bd-588-wdkn`) → **BD-042** (`fpl-bd-042-c2s`): `FMT-TESTLOG-1` structured JSONL harness, CAS receipts, and exit-8 log validator.
- **BD-588** (`fpl-bd-588-wdkn`) → **BD-148** (`fpl-bd-148-6tr`): M1 `fpline-scored` draw-admission reservation verification interface and `613` enforcement.
- **BD-588** (`fpl-bd-588-wdkn`) → **BD-202** (`fpl-bd-202-0e4a`): same-rule `OPEN-GYM-STAT-1` calibration witness required before live reservation.
- **BD-588** (`fpl-bd-588-wdkn`) → **BD-234** (`fpl-bd-234-ounh`): `GATE-GYM-STATREV-01` independent statistics review witness required before live reservation.
- **BD-588** (`fpl-bd-588-wdkn`) → **BD-469** (`fpl-bd-469-kui3`): pre-seed admission gate ensuring `NOT-RUN` dispositions consume zero debit and zero draws.
- **BD-203** (`fpl-bd-203-pmx9`) → **BD-588** (`fpl-bd-588-wdkn`): M2 ranked-release integrating epic consumes the durable AM-23 board reservation writer.
- **BD-470** (`fpl-bd-470-psa4`) → **BD-588** (`fpl-bd-588-wdkn`): four-score rank-admission verifier checks `BD-588`'s immutable same-cut `ReservationReceipt`.

## 4. Proposals for the lead

- **Edges to remove, re-prioritization, title/label/status changes:** None.
- **Cross-batch edge handoff (`BDF7-26`):** Once B06 creates the separate M1 WP-15 producer bead for `fpline firm renewal-value run <cr_>` (over `BD-139`), add the single firewall-clean M2→M1 direct edge `BD-185 (fpl-bd-185-ib1t) → <M1 WP-15 firm.renewal-value.run producer>` (and record its `BD-nnn` ID in `BD-185` at M2 decomposition; currently `BD-185` reaches `BD-139` transitively through `BD-475` and `BD-171`). No PR3 bead existed in B06's pool (`BD-564`..`BD-575`) at verification time, so no speculative ID was cited.
- **Cross-batch B06 note (`L7-05 Group 7`):** `BD-148` (`fpl-bd-148-6tr`) in B06 can optionally cite `BD-588` (`fpl-bd-588-wdkn`) in its prose/notes as the assigned M2 AM-23 board-writer owner (no M1→M2 edge — keep M1 firewall intact!).
- **Milestone decomposition carry-forward:** Retain PR2's remaining M2/M3/M4/M6 decomposition allocations (for `BD-185`–`BD-204` remaining implementation children, `BD-258`/`BD-373` `GATE-TRF-06/M4/full-lineage` roster freeze at M4 decomposition under `L7-03`, and `BD-201`'s M3/M4 `ivq_` parity handoff to `BD-246`/`BD-263` with no M2→WP-31 edge).

## 5. `[DESIGN, proposed at polish]` items

None newly proposed in PR3. `BD-588` and all seven surgical updates directly implement ratified Round-7 plan sections (§10.6, §15.1, §16.6, §19.6.1, §19.9–§19.10, §21.13, §33.7, §35.3, §35.9, §44.3, §52.3, §55.5) and Round-7 lead decisions (`L7-01`–`L7-05`), preserving all frozen statistics (`D-21`, `D-24`, `AM-23`, `AM-43`), owner-gated defaults (`OPEN-CAP-3`, `OPEN-GYM-7`, `OPEN-GYM-STAT-4`, `OPEN-GYM-STAT-6`, `OPEN-NAMING-PUBLIC`), and M0–M2 firewalls unchanged.

## 6. Plan defects found

None in B08's Round-7 scope. Every checked Round-7 plan passage and §0.8 binding clause agreed across `COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md` and `R7_LEAD_DECISIONS.md`. (Verified also that the earlier §57.4 `BD-173` table note referencing `BD-194` was already corrected to `BD-195` in the Round-7 reassembled plan.)

## 7. Verification and verdict

- **Checker:** `python3 planning/tools/beads_check.py` over all 48 B08 beads (`BD-185`–`BD-204`, `BD-234`, `BD-235`, `BD-237`, `BD-348`–`BD-359`, `BD-468`–`BD-479`, `BD-588`) passed **48/48 clean**, `failures_by_check: {}`, `nodes_in_cycles: 0`.
- **Graph & alerts:** `br dep cycles --lock-timeout 60000` reported **0 cycles**; `bv --robot-alerts` reported **0 critical, 0 warning**.
- **Body parity:** All 8 written PR3 body files in `planning/beads/polish/PR3/B08/` (`BD-185`, `BD-189`, `BD-193`, `BD-199`, `BD-203`, `BD-469`, `BD-470`, `BD-588`) matched live `br show` output **8/8 byte-for-byte**.
- **§57.6 Delivery Firewalls:** Verified against live `.beads/beads.db` across all 7 delivery epics + `BD-240` with **0 violations**: `BD-107` (124, unchanged), `BD-184` (231, unchanged), `BD-204` (279, +1 strictly `BD-588`), `BD-215` (296), `BD-223` (306), `BD-226` (308), `BD-231` (313), `BD-240` (92, unchanged); `BD-235` retains sole direct prerequisite `BD-097`; `BD-196` and all M3+/WP-31/WP-06/WP-18/WP-28 beads remain excluded from M0–M2 delivery closures.

**Verdict:** `material` — assigned the structural M2 AM-23 board α-spending ledger and reservation writer (`BD-588`, +7 edges) required by `L7-05 Group 7` and applied concrete Round-7 correctness and interface bindings (`BDF7-25`, `BDF7-26`, `BDF7-32`, `BDF7-35`, `BDF7-36`, `L7-02`, `L7-05 Group 8`) to 7 beads while leaving 40/47 existing B08 beads untouched to avoid churn.
