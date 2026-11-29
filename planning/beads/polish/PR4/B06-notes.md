# PR4 B06 bead polish (cross-model round, Claude)

Batch: 35 beads (BD-135–159, BD-324–331, BD-444, BD-564; WP-13, WP-15, WP-17/18, WP-19). R8 actions for B06: none
(`R8-bead-actions.md`). L8-01..L8-07 were applied as standing rulings: statistics stay frozen, owner-gated items stay
owner-gated, M0–M2 changes are additive, the firewalls hold, and registry codes are reused (272 codes; no number was
invented). The PR3 carried items (`OB-FCREG` kind id, GYM-E11's refusal code, G-FA-3/8) stay with their owners.
`beads_check.py` was clean before (35/35) and after (36/36 with BD-684). `br dep cycles` finds no cycles, and the
longest chain is unchanged at 66.

Method: five read-only cross-model reviewers (WP-13; WP-15; WP-17/18; WP-19 A, B, C) plus my own pass. Every
finding was checked against the plan text by line number before it was applied. Findings I could not verify, and
stylistic ones, were dropped. BD-141 and BD-158 had no verified finding and are unchanged.

## 1. Beads changed (33)

**WP-13 (Ratebase and Hub forecasting)**
- **BD-135.** GTN XPress followed a superseded reading: the three XPress items were "resolved under their frozen rule".
  §50.7 (line 18371) and BD-095 withhold them from T-1 registration, so they now appear only as BD-095's explicit
  exclusions, are never resolved or scored, and any GTN T-1 row keeps its doubtful flag. Fixed in Scope, Report,
  acceptance 6, RISK-28 and the ACCEPTANCE field. Added negatives for the listed refusals 270, 241, 255 and 560, plus
  `gtn_xpress_not_resolved`. Added prerequisite BD-092 (`forecast resolve`, `screen run`). The 2 h Survey share is now
  tagged [TARGET] with its §46.3 `ferc.ecollection` source.
- **BD-136.** Integrates the new BD-684 daily slice (Purpose, series list, Scope, cutoffs, placement, acceptance 1–2,
  tests, fixtures, e2e, Upstream, ACCEPTANCE field). The Q4-2027 `q4_only` cutoff (BD-325) was added. The CER 7–8 week
  quarterly-batch lag now applies to the gas key points' daily file, and Haskett's monthly liquids keep their own
  calendar (AM-45; BD-324 already said so). `q2_cutoff` now pins the filer's zone and adds a US Pacific contrast case.
- **BD-137.** Added negatives for the listed refusals 221 and 560. Added prerequisites BD-039 (Brier and log kernels)
  and BD-092 (`forecast register` handler).
- **BD-324.** The daily Viking registration now belongs to BD-684; BD-193 keeps its review and scoring.
  `cer_asof_persistence_respects_batch_lag` separates the gas key points' quarterly batches from Haskett's monthly
  calendar. `eia_register_before_week` now says "counted candidate … counts only after first-disclosure proof" (D-26),
  as BD-136 does. Added negatives 221, 241 and 561. Added prerequisites BD-039 and BD-028 (the obligations registry and
  `fpline-automata`, to which the `OB-FCREG` kind is added).
- **BD-325.** The cutoffs said "strictly before 2027-04-01 UTC" in acceptance but used "the filer's documented zone" in
  the design. `q3_cutoff_boundary` called `2027-07-01T00:01Z` a nowcast, although a US Eastern filer's Q3 starts at
  `04:00Z`. Acceptance 2, the tests (now with a pinned fixture zone and `cutoff_zone_pinned`) and the ACCEPTANCE field
  now use the zone rule. Added the unowned Q4-2027 `q4_only` instance (§50.7 line 18362, "Q4-2027 as `q4_only`",
  committed before 1 October) as the quarterly obligation's next instance, with `q4_only_card_2027`. Added negatives
  241 and 561 and prerequisites BD-039 and BD-028.
- **BD-444.** The Q1 scope now names the quarterly-analogue lines: 3-Q p.520 fuel and LAUF, and 6-Q operating revenue.
  COS and barrel-miles are annual only (§50.7 line 20972). Added prerequisite BD-039.

**WP-15 (capacity rights)**
- **BD-138.** Added `729 TermInadmissible` (G-CAP-GRAMMAR at load, §16.5). Added seeded negatives: a ROFR-eligible right
  missing its window refuses 151 (with a ROFR-unknown control); an inadmissible term refuses 729; an exceeded grant
  refuses 344. The GTN golden now cites the §46.3 `tcplus.com/GTN/IndexOfCustomers` observation (MOR C092(iv)) through
  BD-326's `ebb.ioc` route, not the §46.4 Historical OAC archive receipt.
- **BD-139.** `flex` now states its precondition and the G-CAP-ENVELOPE recheck (INV-CAP-09, else 203). `recall` below
  EPSQ refuses 742. `permanent` lowers the former parent's E by E_c, per the §16.3 table, so roots do not double-count.
  The KA-CAP-03 fallback is stated. Two stale notes are marked superseded (BD-564 owns them, BDF7-26).
- **BD-140.** Lane equality now compares canonical log digests, with `ts` and `elapsed_ms` excluded. The permanent test
  checks that the parent's E falls. Added mutation controls (parent E unchanged, EPSQ skipped) and a 742 negative.
- **BD-326.** Refusals and negatives now include 341 `RobotsDisallowed` and 347 `CeaseActive`, the latter with a stop
  within 24 h (INV-DATA-07). Added seeded 241 and 208 negatives. The GTN fixture is an `ebb.ioc` capture. Added
  prerequisites BD-051 (242, `ff_`) and BD-115 (G-TEXT).
- **BD-564.** Completed the §44.3 registry fields: refusals, idempotency, two examples with exits, `mcp_cluster` and
  `tui_view` [DESIGN PR4]. Added prerequisites BD-141 (the ladder show step the e2e runs) and BD-312 (CELL-AUD, 543).

**WP-17/18 (Prover, filing, decisions)**
- **BD-142.** Added prerequisite BD-162: the Prover period-close claim, close task 1 (§25.8, §25.4.6). Seeded the
  listed but untested codes 510, 511, 513, 515, 516 and 518. For 510, a typed `deferred{M3, BD-214}` disposition is
  recorded where no M1 path can raise it [DESIGN PR4].
- **BD-143.** The ACCEPTANCE field now lists 141, 142 and 146, matching the description's negatives.
- **BD-144.** Scope said BD-144 implements BD-327's renderers. It now verifies them, matching its Purpose and
  Dependencies.
- **BD-145.** Added prerequisites BD-042 (its e2e writes FMT-TESTLOG-1; rule 9) and BD-026 (CELL-DEC context). Both
  are M0, so the WP-18 firewall membership is unchanged.
- **BD-327.** Renderers now resolve a Form 2 `FilingSpec` (`fsp_`, 18 CFR 260.1, due April 18, G-FILE-3), with the
  test `fsp_required_form2`. The pure renderer lists an `issuer_discrepancy` edit-check failure instead of preparing a
  packet (INV-FILE-02). Added prerequisite BD-090 (ShadowUncertified folds, INV-FILE-06).

**WP-19 (gym)**
- **BD-146.** Added prerequisites BD-042 (rule 9) and BD-115 (`UntrustedText` in `Observation.untrusted`). The stale
  "plan discrepancy" risk was replaced: §29.8 and §42.3 now agree on `claim, forecast`.
- **BD-147.** Took the last unowned §30.9 session verbs into scope [DESIGN PR4]: `gym task list [--track]`,
  `gym delegation prepare` and `gym takeover prepare` (606). Added tests. BD-159 and BD-174 call `gym task list`.
- **BD-148.** 609 `EstimateMissing` moved to the `gym start` admission, and `gym budget check` refuses 606, per §30.9.
  Added the 602 out-of-class read test. The SealReceipt golden is verified by this bead's own test; BD-329 is
  downstream.
- **BD-149.** Added §6.4's two ShadowPublic edges, `RegisteredForecast` and `AnalysisOnly{202}`, to the automaton, with
  the test `shadow_edges_in_table` (BD-151 relies on them). OPEN-CORE-13 now states its real question and default.
- **BD-150.** Every cross-world negative names its first decisive refusal (305). `neg_cross_mode` covers all 12
  ordered mode pairs. OPEN-CORE-13 is corrected.
- **BD-151.** The Live leg is now verified through `fpline effect status` (§6.12); the Live `effect list
  --awaiting-release` docket ships at M2 (§44.3). Claim kind P is named. OPEN-CORE-13 is corrected. Added prerequisite
  BD-113 (MCP catalog, dispatch-side 309).
- **BD-152.** Added prerequisite BD-113: the e2e runs on the MCP server for the relayed-request cases.
- **BD-153.** The static assertion names each crate with its first milestone: `fpline-hydro` M3, `fpline-prover` M1,
  `fpline-gym-shadow` M2. The misplaced parenthetical read as if `fpline-gym-shadow` were `fpline-authz`. It also
  records the direct-versus-transitive open point (§6).
- **BD-154.** Added E2, E3 and E12 mutants, so every GYM-E rule has the negative case that acceptance 1 requires. Named
  BD-328 as the issuer of the GATE-GYM-RESUME-01 record.
- **BD-155.** The SEAL-01 pass rule's pairing clause (line 19352) is now an acceptance item: events are paired by stable
  window seed and event identity, BD-154's E13 receipt is cited, and the pairing map stays sealed until retirement.
  Kind K is named, in both the description and the ACCEPTANCE field.
- **BD-156.** The arm freeze now uses §35.3's C_agent = BLAKE3(build ‖ config ‖ committed_at) with an external
  timestamp (`gym agent register`). KILL-GYM-MEANING is restored to its full §34.4 condition: every T1 panel member,
  every §33.7 rule.
- **BD-157.** Added on-system sales to the 358.3(c)(2) exclusions, so they now read (iii)–(v) (§6.10), with a one-chair
  case. Acceptance 6's fuzzed memo-channel check now has the property test `memo_channel_fuzz_zero_crossings`. The
  crossing-trace consumer is corrected to BD-432.
- **BD-159.** Stated an M1 host for the TRK-TUTOR-01 card [DESIGN PR4], since `fpline-gym-shadow` ships at M2. Lessons 1
  and 9 now have single-valued graded outcomes: 186, and 222 (Q-RATES-04's code). Lesson 4 is split into two one-mistake
  sub-arms. Added prerequisites BD-039 (lesson 8 scores) and BD-158 (`gym debrief show`, which the graded run calls).
- **BD-328.** Removed the stale "proposed" text: the BD-184 → BD-328 edge is live, and BD-180 is an independent preview.
  The gate record now names claim kind K, with its acceptance class taken from `gates.toml`.
- **BD-329.** Added prerequisite BD-149 (receipts, `SimActAudit`, and the effect staging that Stage 2 replays). The
  `gym verify` `verbs.toml` refusal row must also carry 305, 307 and 612 beyond §30.9's main refusals [DESIGN PR4].
- **BD-330.** `review register` now covers InfoRequested → Rejected, and request_info on an InfoRequested effect
  refuses 561 (§6.4 Live review), with a test. The lab read path is named (`effect status`). The MCP exclusion is
  verified against BD-113 (new prerequisite). OPEN-CORE-13 is corrected in both places.
- **BD-331.** Determinism now asserts C0 across lanes but C1 same-ISA only (§30.7). The stale "proposed" BD-174 edge is
  noted as present.

## 2. Beads created (1)

- **BD-684** (`fpl-bd-684-2sak`, task, P1, `lane-base,m1,plan-57,wp-13,polish-pr4`): daily CER Viking Emerson I
  next-day and 30-day throughput forecasters (SYS-GAS-2, provisional) for GATE-MKT-01's daily leg.
  - **Why it was needed.** §19.8.7's registration table (line 8071) assigns this registration to BD-136, but nothing
    produced it. BD-136 and BD-324 sent "daily CER/Viking series" to BD-193, and BD-193 scores the daily families "that
    BD-136 registered". A missed D-26 cut cannot be repaired.
  - **Shape.** It is split out like BD-324, so BD-324's EIA chain to Sat 2027-05-22 is unchanged.
  - **Contents.** Slot check against BD-087's `sys_` record, with a typed `withheld` disposition when the slot is
    unfilled; gas-day UTC cutoffs; as-of `N-PERSIST` under the quarterly-batch `ObservationOperator`; `OB-FCREG`;
    reused refusals only; a full test set with FMT-TESTLOG-1 logging.
  - Recorded in `B06-created.jsonl`.

## 3. Edges added (32)

All are `blocks`. Each was checked before it was added: acyclic, the longest chain still 66, the BD-107/BD-184/BD-204
closures free of WP-06/18/28 beads, BD-056/067/170 and M3+ beads, WP-18 membership of the M3–M6 closures still
{BD-145, BD-196, BD-214}, the BD-240 closure unchanged, and no BD-152/BD-432 in BD-135's closure. Each is named in the
child's Upstream.

- **BD-146 → BD-042, BD-115.** Rule 9 harness; `UntrustedText`.
- **BD-145 → BD-042, BD-026.** Rule 9 harness; CELL-DEC.
- **BD-142 → BD-162.** Prover period-close claim.
- **BD-327 → BD-090.** ShadowUncertified folds.
- **BD-151, BD-152, BD-330 → BD-113.** MCP catalog, relay and 309.
- **BD-329 → BD-149.** Receipts and effect staging.
- **BD-159 → BD-039, BD-158.** Lesson 8 scores; debrief show.
- **BD-135 → BD-092.** `forecast resolve`, `screen run`.
- **BD-137 → BD-039, BD-092.** Brier and log kernels; `forecast register`.
- **BD-324 → BD-039, BD-028.** Scoring kernels; obligations registry.
- **BD-325 → BD-039, BD-028.** Scoring kernels; obligations registry.
- **BD-444 → BD-039.** Scoring kernels.
- **BD-326 → BD-051, BD-115.** 242 and `ff_`; G-TEXT.
- **BD-564 → BD-141, BD-312.** Ladder show; CELL-AUD 543.
- **BD-684 → BD-038, BD-042, BD-045, BD-058, BD-087, BD-028, BD-039.**
- **BD-136 → BD-684.**

Depth effects: BD-136 rises from 26 to 28 through BD-684 (BD-087 is deep). BD-151 rises from 28 to 31 and BD-152 from
24 to 30 through BD-113. Neither lengthens the longest chain. BD-684 → BD-016 was dropped as transitively redundant.

## 4. Proposals for the lead (edges outside the batch, or trade-offs)

1. **BD-193 → BD-684 direct edge, and BD-193 text.** Today the link is transitive via BD-136. BD-193's "families that
   BD-136 registered" should name BD-684 and the Q4-2027 `q4_only` instance (pending at M2). BD-193 is outside B06.
2. **BD-211 (M3) → BD-684.** BD-211's daily-lane "prospective registration packet" could cite BD-684's registrations.
3. **BD-325 title.** It now also carries the Q4-2027 `q4_only` instance. Retitling is outside the polish rules.
4. **BD-331 domain-engine edges** for the toy's 106, 402 and `pev_` channels (BD-160 or BD-139). Not added: they put
   about 7 more levels on the T1 KILL-GYM-MEANING path.
5. **BD-444 → BD-055/BD-057/BD-093** (cohort and concept sources). Not added because of BDF-120 timing: the M0
   attempt must finish before 2027-01-01.
6. **BD-564 → BD-165** (OB-REGWATCH). Uncertain need; left to the lead.
7. **BD-145 CELL-DEC record operation.** Which verb writes the receipt record is unowned at M1.
8. **BD-139 → BD-330** (Live-advisory 560 coverage). Rejected: it lengthens the longest chain to 69. Coverage stays via
   BD-149 and BD-151.
9. **BD-150 harness location.** Notes only.
10. **BD-159 interim TrackCard host** (see §6.3). The lead may prefer to move the TrackCard type into
    `fpline-gym-contract` at M1.

## 5. `[DESIGN, proposed at polish PR4]` items

- **BD-147.** The unowned §30.9 session verbs: `gym task list`, `gym delegation prepare`, `gym takeover prepare`.
- **BD-142.** A typed `deferred{M3, BD-214}` disposition for 510 where no M1 path raises it.
- **BD-564.** `mcp_cluster` (Firm) and `tui_view` (Firm view).
- **BD-329.** The `gym verify` `verbs.toml` refusal row carries 305, 307 and 612.
- **BD-159.** An interim M1 host for the TRK-TUTOR-01 card in `fpline-gym-world`, and the lesson 4a/4b sub-arms.
- **BD-325.** The Q4-2027 `q4_only` instance on the quarterly obligation.
- **BD-684.** The bead itself, its idempotency key shape and the 2027-04-01 start target. The timing figures are [HYP]
  derived from the 7–8 week lag.

## 6. Plan defects

1. **Stale code count.** The plan still says "all 268 codes" (line 2303) and "the 268 codes in §7.6" (line 21326).
   L8-07 sets 272. The reassembly predates L8-07.
2. **Daily Viking ownership.** The §57 BD-136 row (line 21597) omits the daily Viking Emerson I registration that
   §19.8.7 (line 8071) assigns to BD-136 and GATE-MKT-01 (line 5838) requires. No §57 row owns it. BD-684 fills the gap.
3. **TrackCard placement.** `TrackCard` lives in `fpline-gym-shadow` (lines 12662, 14326), which ships at M2 (§42.3),
   but TRK-TUTOR-01 and GATE-TUTOR-01 are M1 (line 14344).
4. **Q4-2027 `q4_only` owner.** The first counted SYS-GAS-2 set includes Q4-2027 as `q4_only` (line 18362), but no §57
   row owns its registration (before 2027-10-01). It was added to BD-325.
5. **Direct or transitive dependency?** §6.11 / GATE-CORE-14 (lines 2040–2041) says `fpline-hydro`, `fpline-prover`
   and the Shadow generator "may not depend on" `fpline-authz`, but not whether that is direct or transitive. §42.3
   gives `fpline-gym-shadow → fpline-gym-world → domain K` crates, and BD-149 places token-bearing effect staging in
   `fpline-gym-world`. Recorded as an open point in BD-153.
6. **No §57 contradiction for GTN XPress.** The §57 BD-135 row (line 21596) does not contradict §50.7. The defect was
   only in the bead.

## 7. Verification and verdict

- `python3 planning/tools/beads_check.py --bead …` (the 35 batch beads plus BD-684):
  `{"checked": 36, "clean": 36, "failures_by_check": {}}`. A simulated run with the bodies and pending edges was clean
  before anything was applied.
- **Parity.** Every live description equals its applied record in `PR4/B06/`, and every acceptance and notes field
  equals its work file. Snapshots matched the live text before applying, so there was no concurrent edit.
- **Graph checks.** `br dep cycles`: none. The firewall re-check on live data has no violations, and the longest chain
  is 66.
- **Not changed.** No status, priority, label or title was changed on an existing bead, and no edge was removed.
- **Verdict: material.** The batch gains one bead closing a genuinely unowned D-26 registration. Two more unowned or
  wrong timing items are fixed: Q4-2027 `q4_only`, and BD-325's zone-inconsistent cutoff test. BD-135's GTN XPress
  handling contradicted §50.7 and is corrected. There are 24 prerequisite edges, several of them rule 9, and
  correctness fixes across the gym and capacity beads.
