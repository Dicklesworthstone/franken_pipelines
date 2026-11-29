# PR4 B05 bead polish (cross-model round, Claude)

Batch B05 has 39 beads: BD-109 to BD-134, BD-233, BD-312 to BD-321, BD-432 and BD-433. This pass was split across
seven read-only reviewers (G1 to G7). One integrator checked every proposed edit against the plan, the §0.8 binding
files, MOR, the R8 rulings and the live graph before applying it.

Every `br` call used `--lock-timeout 60000`. Long text went through a Python subprocess argument list. Each edit
replaced an exact string that occurs once in the live field, and every write was read back with `br show`. Each saved
body in `PR4/B05/` equals the live description. All 39 beads changed (225 + 1 replacements). No bead was thinned, and
no feature, check, fixture, OPEN or kill criterion was dropped. No title, label, priority or status changed, and no
edge was removed.

Rulings applied:
- L8-01 to L8-06 (keeping L6-02..L6-06 and L7-01..L7-05): statistics stay frozen, owner-gated items stay
  owner-gated, and changes are additive M0–M2 changes only. Firewalls stay intact, and the existing registries are
  reused: no refusal code was invented or borrowed.
- L8-07: 272 codes. No B05 bead cites a count.

The checker was clean on all 39 beads at the start, and it is clean at the end.

## 1. Beads changed

### R8 actions (B05 section of `R8-bead-actions.md`)

- **BD-133 and BD-317 (BDF8-14, check/retain).** Checked and retained. Both still keep `NumericalStatus`
  (`Exact` | `MonteCarlo{se, gap}`) separate from `VoiStatus` (`Positive` | `Negative` | `Indeterminate{se}`), as
  §26.5 requires, and no PR4 edit touches the split. The changes listed below are fresh findings.

### G1: core contexts, watches, audit and the wall witness

- **BD-109.** The Purpose now runs a crash at every applicable registered boundary, plus one no-fault run per CI
  seed 0..999. Before, it read as a single crash per run, which disagreed with §39.9, §52.3 and BD-029.
  - PO-TRENCH-7's FA verification (INT-FA-PL-001) is stated as M2, outside BD-184's closure.
  - New edge to BD-097 (CELL-GATE and `gates.toml`).
- **BD-110.**
  - CELL-GATE is now credited to BD-097, not BD-026 (§39.12).
  - The context-writer lists are corrected. BD-147 depends directly on BD-110, and BD-143 reaches it through
    BD-112.
  - The OB-row ownership is split by owner: OB-CLOSE and OB-EP rows here, the OB-PPA clock in BD-112, and OB-SEAL in
    BD-024 [DESIGN].
  - The e2e logs carry `gate` (null).
  - New edges to BD-028, BD-046 and BD-146, each named in Dependencies.
- **BD-111.**
  - The proposed watch key is amended so that two owners in one lane, or a register and a withdraw, never share a
    slot. The register subject binds the owning principal, and `withdraw` is keyed by the target `wch_` revision
    [DESIGN]. The old key failed the PR3 same-lane, two-owner fixture.
  - Three named tests for that fixture, with expected outcomes.
  - The description's acceptance list gains the watch-verb item that the AC field already had.
  - The GATE-ORG-01 crossing golden is attributed to BD-432, because BD-111 depends on neither BD-152 nor BD-157
    (L6-06).
  - The e2e `gate` is null, so the GATE-DIFF-02 witness stays independent.
- **BD-112.**
  - GATE-CORE-11 was mislabelled a ✖ kill gate. It is now a fallback, since §52.3 gives it no ✖, and this matters
    under the §57.7 rule-6 freeze.
  - The D-24 `K` wording is restored to the frozen D-08 6 + 3-month window (B7 F49, L6-02).
  - The integrated close witness is moved to downstream BD-143, since BD-112 cannot replay through a dependent.
  - The `window_resolves_shoshone` expected values are pinned.
  - New `window_boundary_unresolved_held` test [DESIGN].
  - The v0/v1/v2 vintage numbering is aligned with Example 8-C.
- **BD-312.**
  - The Gym exchange journal is attributed to BD-147's episode log (reached through BD-149).
  - The `AccessEvent` fields beyond §45.3 are labelled as polish proposals.
  - The acceptance items that only downstream beads could meet (binding into BD-152 and BD-432) are restated as
    pinned golden receipts plus a schema digest that the downstream beads consume.
- **BD-432.**
  - The 358.6 no-conduit rule is quoted as FACT. Treating shared memory and existence signals as a conduit is
    marked D-05 DESIGN, and OPEN-SOC-AI is cited.
  - The comparison normalization is defined: it removes only `ts` and `elapsed_ms`, aligns `anc_`, and never
    removes counts, `complete` flags or visible `(seq, digest)` heads [DESIGN].
  - New seq-gap probe mutant [DESIGN].

### G2: MCP, TUI, UntrustedText, check twins and parser wiring

- **BD-113.**
  - `gate decision register` is added to the 309 no-MCP list, in both the description and the AC.
  - The KILL-MCP transport wording now matches §44.5 and §52.4. The old "conflict" note is resolved, and its
    enrichment DESIGN tag now points to the plan.
  - BD-092 (packet prepare and the Ratebase reads) is named and reached through BD-116.
- **BD-114.**
  - BD-028 is named as the obligations-view producer, with a new edge.
  - The e2e is scoped to views whose producers are in the closure. Packet, memo and episode views run on pinned
    envelopes, and live at BD-183.
- **BD-115.**
  - The Out list names BD-313 as the parser-exit wiring owner, and Downstream adds BD-313 and BD-468.
  - The consumers-without-edges list is corrected.
  - The e2e uses a fixture parse step, renders through `fplined`, and inspects the generated MCP definitions.
  - New `historical_receipt_replays_under_pinned_registry` test and an L7-05 pinning acceptance clause.
  - New edge to BD-046.
- **BD-116.**
  - Twins are required for the prepare-class rows whose word is not `prepare`: `gym step` and
    `survey pack register` [DESIGN].
  - The e2e is scoped to handlers in the closure (`packet prepare` and `repair prepare`), and BD-181 covers the
    rest.
  - The Gym no-time-advance check is made structural.
  - The two IW-10 metrics are named separately: refusal-fix efficacy (§33) and refusal recovery (§7.7).
  - The Q-AGENT-04 expectations are 402 in `preconditions[]` and 302 at authorization.
  - New edge to BD-092.
- **BD-313.** BD-055, BD-408 and BD-326 are named as the producers of the parser text it wraps (new edges). It also
  gains 240 `NoSourceCard` and the 340 and 342 names, among other consistency fixes.

### G3: KA-RB gates

- **BD-117.** Wording fixes:
  - the BDF8-09 multiplier sign rule (offset = −a; RM26-6 offset = 0.0055);
  - the `gate run` lab-lane modes (G, S; L→305), with `gate register` in S;
  - the K.3 five-year statistics alongside their annualised forms;
  - a missing endpoint fact refuses 270 `incomplete`, not a silent exclusion [DESIGN];
  - CID relabelling only on synthetic pairs, so sealed BD-060 workbooks are never edited.
- **BD-118.** The official-builder check names the KA-RB-05 separate-implementation closure (`fpline-cos` or
  `fpline-filing`), not GATE-COUP-01. Lab-lane modes are added, and a keyed pull refuses 342 `AccessControlPresent`.
- **BD-119.** A covered mismatch is now a recorded outcome with a signed residual, never reclassified `undecidable`.
  This applies to the AC, the NGPL item and the evidence. Lab-lane modes are added, and the exact-tie rounding rule
  lives in the `tolerance_id` row [DESIGN].
- **BD-120.**
  - The logging fields are completed.
  - Lab-lane modes are added.
  - The channel consumers are named: BD-130, BD-131 and BD-173 (CompanyBrief B2).
  - New edges to BD-131 and BD-173, so that the AC-4 channel check waits for real channels. Packet construction
    still never waits for T-4.
  - New 271 cause `T-4:unqualified` [DESIGN].
- **BD-123.** New T1 boundary fixture (0.8192 × 0.9765625 = 0.8000000 exactly) and new `t2_boundary` fixture
  [DESIGN]. A pre-receipt computation is a harness stop, never asserted as 254.
- **BD-315.** 342 named. The cause token becomes `docket_record_missing`. The `respondent_unmapped` and
  `page_absent` causes map to BD-119's `undecidable{missing_filing}` [DESIGN]. The NGPL rows carry locators or typed
  causes, and the denominator metamorphic test is reworded.

### G4: fuel and retention ledger, capture, GATE-TRF-03 panel

- **BD-121.**
  - The p.520 source gap is stated: BD-055 prints lines 16, 30, 32 and 34 only. Filed retained-in-kind terms are
    stored as `Reported{ff_}` beside the tariff-arithmetic `retained` and never substituted for it [DESIGN].
  - The meaning of retained − actual is split by mechanism: a tracker increment, a fixed-retention in-kind
    difference kept by the owner (§19.4), or unknown.
  - The non-in-kind clause is carried.
  - 181 (no Mcf→Dth constant) is added, with tests for 180 and 181.
  - `tariff capture show` modes are added.
- **BD-122.**
  - E104 is narrowed to MOR C088's verified scope: NBPL and GTN in 2021–2025, Alliance in 2022–2025. Alliance 2021
    (−0.73 MMDth under retained-LAUF tagging) is pinned and reported outside the claim. This applies to the
    description and the AC.
  - Each manifest case pins which retained term it uses [DESIGN].
  - 181 is added, and 180, 221 and 250 get named tests.
  - A zero matched denominator gives `unqualified` [DESIGN].
  - The BD-038 receipt role is stated.
- **BD-124.**
  - The non-in-kind `cat_` routing is made consistent with BD-121.
  - The arithmetic is fixed: 10% of $60.4M is $6.04M, which is 1.89%. Asserting 6.0M fails.
  - The Purpose table lists all direct consumers.
- **BD-125.**
  - d_y now uses the filed p.520 retained-in-kind quantity, as §19.4 and §52.3 name it. The tariff-arithmetic
    `retained` is a `Derived` diagnostic. The old text called Σ rate × determinant `Reported{ff_}`, which
    contradicted itself [DESIGN, in the description and the AC].
  - The panel and mechanism come from BD-314 and BD-121, with no second classifier.
  - The freeze is taken from BD-314's pre-ledger BD-038 receipt and must match it field for field. Before this, the
    bead could start only after the ledger existed (§57.7 rule 7) [DESIGN].
  - The 256 pre-freeze code is used.
  - The incomplete-case metamorphic test is made precise.
  - "Unqualified" is the outcome in the 60–70% band.
  - 187 has a test.
  - The rule for a d_y = 0 year is frozen before the freeze [DESIGN].
  - The NBPL near-zero mean is −0.04 MMDth, and the tolerance row must cover it.
  - Outcome-exposed members are disclosed [DESIGN].
  - The non-in-kind and electric-drive counting is made consistent [DESIGN].
- **BD-314.**
  - A `non_in_kind_clause` is captured, not missing.
  - The fourth mechanism value is removed in favour of BD-121's three-value enum.
  - The pre-ledger declaration is committed through BD-038 with a receipt that BD-125 verifies [DESIGN, in the
    description and the AC; new edge to BD-038].
  - Rows are keyed per filer-year.
  - The primary ordering and the 20-of-~105 selection are stated.

### G5: billing, hazards, KILL-TRF-ORDER

- **BD-126.**
  - It had "four" known-answer gates and now has three.
  - An agreement, shipper or scope mismatch prepares no `bil_`. It goes to the §7.6 registry disposition, with no
    code invented or borrowed [DESIGN]. The AC adds 221.
  - BD-320 `undecidable{missing_witness}` refuses 222.
  - Refund = B_T + A_T. Only this reproduces Example 8-A's $5,751,441.17; B_T alone is $5,654,103.12 (recomputed
    in exact rationals).
  - The 30-day report is required.
  - /365 is frozen as the fixture convention, and production reconciles to the order.
  - The hand-case values for the quarter-boundary and leap-day cases are pinned and were recomputed [DESIGN].
  - New `tracker_capped_rate` fixture (80 Dth recovery, B_close −10) [DESIGN].
  - The code names 561 and 305 are spelled out.
  - The `curt_` tests run on a pinned `FMT-CURTAIL-1` fixture, and BD-456 replays the live lifecycle.
- **BD-127.**
  - A missing refund-exposure Claim is a load-time test failure, not a borrowed 151.
  - 601 `SealedTruthAccess` is added to the verb's `refusals` list.
- **BD-233.**
  - The rule now has three outcomes: pass, trigger (≥ 30% confirmed below 3×) or `unresolved` (BDF-092, §52.3).
  - The panel tests now use BD-433's count order (`10/4/1` → unresolved, `11/4/0`, `10/5/0`).
  - A zero denominator is `indeterminate`. It stays in the denominator and counts only toward the upper bounds.
  - The evidence fields now include all statuses, the bounds and the disposition.
  - The EBB operational archive is distinguished from the admitted `ebb.ioc` route.
  - The header table lists every live upstream, plus BD-433.
  - Refusal code names are spelled out.
- **BD-320.** Until a storage type is registered, it uses existing record kinds (Claims citing LegalFacts) [DESIGN].
  `missing_witness` refuses 222 in billing, and the cited LegalFact's `retroactivity` is carried.
- **BD-433.**
  - Permutation and scaling invariance is stated on ratios, statuses and disposition. The digest is compared only on
    same-freeze replay, because a rescaled case book is a new freeze.
  - New `15/0/0` boundary case.
  - The BD-184 → BD-433 edge is recorded as present, in the description and the notes.

### G6: RateBasis, T-3, packets

- **BD-128.**
  - The RateBasis enumeration owner is BD-409, not BD-089 (WP-16, BDF-071).
  - The per-reason partition fields are given for BD-129 [DESIGN].
  - The status wording, 307, 221 and the unqualified reporting follow §55.4.
  - The fuzz smoke is tied to GATE-SEC-01 and `fuzz_targets.toml` (description and AC).
  - The Risks pointer is resolved.
  - New edges to BD-081 (Keystone revenue/COS negative control) and BD-098 (GATE-CORE-06 records).
- **BD-129.**
  - The D.9 arithmetic is fixed: 4.0 < 5.0, so the result is not "still first".
  - `other_unknown` is defined as a published partition. Whether it can count as impossible stays with
    OPEN-GYM-STAT-2 [DESIGN]. The AC and notes are updated to match.
  - The middle band is "neither pass nor kill".
  - The registered search and the `gates.toml` thresholds are stated.
  - BD-316 owns the freeze.
- **BD-130.** BD-264 is named as the owner of the 300-pair wording corpus.
- **BD-131.**
  - Ceiling recipe flags are fixed (`--index-year`).
  - T-4 unqualified ⇒ no rank.
  - The vintage policy is inherited from BD-129 [DESIGN].
  - The tie-break direction is stated.
  - The KA-MEAS-05 exception denominator is defined [DESIGN].
- **BD-316.** The OPEN-GYM-STAT-2 denominator scope and the middle outcome are aligned with BD-129. 221 and 208
  are corrected.

### G7: Manifold

- **BD-132.**
  - It now implements `fpline manifold trial register <trial>`: class `record`, record → `rdt`, private Shadow
    only, G/L → 305, MCP → 309 (§44.3 line 16596). BD-178 already attributed it here, and BD-134 exercises it.
  - The verb modes are corrected. Not every verb is GSL read or compute.
  - The header schema and codec are BD-396's (M0), and this bead runs over them.
  - The header table lists all eight upstreams.
  - The M0 timing claims for BD-038 and BD-396 are fixed.
  - Q-DEC-05 belongs to BD-158.
  - The pre-receipt guard logs its injected class and catching control, with no code invented [DESIGN].
- **BD-133.**
  - "Jointly calibrated" contradicted OPEN-GYM-STAT-3 ("the current test stands") and is removed.
  - The KA-DEC-02 ends are exact rationals (−201/625, 416/625). The net values are −204/125 and 247/125, and the
    crossing is 131/902.
  - "Affine" becomes "positive affine".
  - The header table adds BD-097.
  - The proposals pointers name `planning/beads/enrich/B05-proposals.md`.
- **BD-134.** The test checks the `decision_changing` field. The writer is BD-132, and the blinding pointer is
  named.
- **BD-317.** Expired alternatives are removed from the feasible set, with a test. The owner VOI "≈ 0" is
  rephrased as an equality with a mechanical expected value.
- **BD-318.**
  - 346 is restated to fire when an output names a real pipeline without `odr_`, not on an "unnamed" export.
  - New edge to BD-038 (the late-registration 608 used by its negative test).
- **BD-319.** The M1 timing is fixed: BD-038 and BD-396 are M0 (§52.3 GATE-OSN-REGIME).
- **BD-321.** The cause for the permit-expiry fixture is pinned as `jump`, consistent with BD-132 AC 8
  (description and AC) [DESIGN].

## 2. Beads created

None. `B05-created.jsonl` is empty. No B05 verification was large enough to need its own test bead, and the
allocated ids BD-672 to BD-683 are unused.

## 3. Edges added

All 16 edges are additive (child → parent). Each one was checked before it was added:
- No cycle. `br dep cycles` also reports none after adding.
- Every §57.6 firewall holds. The BD-107, BD-184 and BD-204 closures contain no WP-06, WP-18, WP-28, BD-056, BD-067,
  BD-170 or M3+ bead. No GATE-DLV closure contains a WP-31 bead. BD-135 reaches neither BD-152 nor BD-432. BD-240's
  closure has no WP-17, WP-18 or WP-19 bead, and neither BD-090 nor BD-142.
- The closure sizes are unchanged: BD-107 124, BD-184 232, BD-204 280, BD-240 93, BD-135 86.
- The depths are unchanged: BD-184 36, BD-135 28.
- Each new upstream is named in its child's Dependencies section (checker X).

| Child | Parent | Why |
|---|---|---|
| BD-120 | BD-131 | AC-4 channel-regression check renders real packets (reaches BD-130) |
| BD-120 | BD-173 | AC-4 checks the CompanyBrief B2 channel |
| BD-128 | BD-081 | AC-2 Keystone revenue/COS negative control |
| BD-128 | BD-098 | Golden fixtures use the GATE-CORE-06 status-history records |
| BD-116 | BD-092 | Twin-parity e2e runs `packet prepare` and, through BD-046, `repair prepare`; BD-113 reaches it via BD-116 |
| BD-114 | BD-028 | Obligations view producer (`obligation list`) |
| BD-115 | BD-046 | e2e renders through `fplined` |
| BD-313 | BD-055 | XBRL narrative text it wraps |
| BD-313 | BD-408 | `phmsa.files` TXT captures it wraps |
| BD-313 | BD-326 | `ebb.ioc` free-text fields it wraps |
| BD-110 | BD-028 | Obligation rows and Petri conservation on the automata substrate |
| BD-110 | BD-046 | `fplined` hosts the contexts; doctor's 541 path |
| BD-110 | BD-146 | CELL-EP stores `CampaignManifest` and `SealReceipt` digests |
| BD-109 | BD-097 | Writes its `gtr_` in CELL-GATE and reads `gates.toml` (as sibling BD-432 does) |
| BD-318 | BD-038 | Late-forecast negative test uses BD-038's 608 |
| BD-314 | BD-038 | Pre-ledger panel declaration receipt [DESIGN] |

## 4. Proposals for the lead

- **Edges outside the batch (not added).**
  - BD-165 → BD-126. BD-165 must enumerate every law-based refusal of the M1 company's verbs, and BD-126 owns the
    `tariff bill/true-up prepare` lists (700, 705, 708–710). Not reached and no cycle. The lead should check whether
    other M1 verb owners need the same edge.
  - BD-181 → BD-308. BD-181's roster names `replay bundle prepare`, which BD-308 owns, but does not reach it.
  - BD-183 → BD-120 is an alternative to BD-120 → BD-131/173 if the lead wants the M1 e2e to exercise the
    recorded `GATE-RB-07/M1/t4` stage. Not reached and no cycle.
- **Candidate edges into the batch that were not added (evidence too weak or the lead's call).**
  - BD-126 → BD-160. PR2 avoided serialising these two, and BD-456 integrates both. BD-126 now runs its `curt_`
    tests on a pinned `FMT-CURTAIL-1` fixture instead.
  - BD-132 → BD-048, for the Q-DEC-04 recipe rows. BD-131, BD-134 and BD-184 already reach BD-048.
  - BD-318 → BD-396. This is needed only if BD-318 keeps minting `fid_`/`red_` ids itself rather than binding to
    BD-132's.
  - BD-109 → BD-107 (low confidence). AC4 shares the BD-107 manifest. The alternative is to reword AC4 to read the
    manifest from BD-031 and BD-046.
  - BD-111 → BD-052 (moderate). Hit receipts carry eCollection first-fetch times. The lead should check whether a
    fixture CELL-SRC receipt suffices.
- **Redundant edge (recorded, not removed).** BD-109 → BD-312 is also reached through BD-111 → BD-312. It is harmless
  under the direct-producer convention.
- **Schedule.** BD-135's path now runs BD-135 → BD-111 → BD-312 → BD-149 → BD-147 and BD-148, which puts the gym
  world-step loop and scorer on the April 2027 path. PR3 checked only BD-152 and BD-157. No edge change is proposed,
  but the lead should weigh this.
- **Cross-batch text.**
  - BD-055's concept map needs the p.520 fuel-used and retained-in-kind lines (MOR C088's retained-for-fuel and
    retained-LAUF elements). Without them, BD-121, BD-122 and BD-125 hold those terms as missing.
  - The corpus-wide `e2e/` vs `tests/e2e/` path should be normalised in one place (§51.5 says `tests/e2e/`).
    BD-112's `e2e/bd112_correction_windows.sh` was left alone for this reason.
- **Registry.** Register an agreement, shipper or scope mismatch code through the §7.6 disposition (PR3 carry item).
  Until it exists, KA-TRF-01's mismatch leg cannot pass, because §44.3 lets a verb emit only the codes in its
  registered refusals list.

## 5. `[DESIGN, proposed at polish PR4]` items

- BD-110: OB-row ownership split (OB-CLOSE and OB-EP here; the OB-PPA and OB-SEAL hooks only).
- BD-111: the owner-bound register subject and `withdraw` keyed by `wch_` revision; the three same-lane tests.
- BD-112: `window_boundary_unresolved_held`.
- BD-115: the lab-fixture effect in the e2e.
- BD-116: twins for `gym step` and `survey pack register`.
- BD-117: a missing endpoint fact refuses 270 `incomplete`.
- BD-119: exact-tie rounding in the display-precision `tolerance_id` row.
- BD-120: 271 cause `T-4:unqualified`.
- BD-123: the T1 exact-boundary and `t2_boundary` fixtures.
- BD-315: the mapping of `respondent_unmapped` and `page_absent` to `undecidable{missing_filing}`.
- BD-121, BD-122, BD-125: filed p.520 retained-in-kind (`Reported{ff_}`) is kept beside the tariff-arithmetic
  `retained` (`Derived`). d_y uses the filed term, and each BD-122 case pins its term.
- BD-122: a zero matched denominator gives `unqualified`.
- BD-125 and BD-314:
  - the pre-ledger declaration and BD-038 receipt;
  - the d_y = 0 year rule;
  - outcome-exposure disclosure;
  - non-in-kind and electric-drive counting.
- BD-126:
  - agreement mismatch held pending registry disposition;
  - the quarter-boundary and leap-day hand values ($20,014.80; $30,011.51);
  - `tracker_capped_rate`.
- BD-128: the per-reason partition fields for BD-129.
- BD-129: the `other_unknown` partition.
- BD-131: vintage inheritance and the KA-MEAS-05 exception denominator.
- BD-132: the pre-receipt guard logging (no code).
- BD-320: existing record kinds until a storage type is registered.
- BD-321: the `jump` cause for the permit-expiry fixture.
- BD-432: the comparison normalization rule and the seq-gap probe.
- BD-312: the `AccessEvent` fields beyond §45.3 are relabelled as polish proposals. This is not new design.

## 6. Plan defects

1. **§14.10 (line 5341), §14.16 (5446), §52.3 KA-MEAS-03 (19177) and §55.4 (20458): the E104 FACT is overstated.**
   MOR C088 (VERIFIED) holds NBPL and GTN in every year but Alliance only in 2022–2025. Alliance 2021 is tagged under
   retained-LAUF (12.14 MMDth) and gives −0.73 MMDth. The binding B7 FINAL has no such caveat.
2. **"Retained" names two quantities.** §14.10 (line 5327) defines retained = Σ_z rate_z × determinant_z (tariff
   arithmetic, `Derived`). §19.4 (7458) and §52.3 GATE-TRF-03 (19233) test "the p.520 retained-minus-used pattern",
   and E104 used the filed element. Under the §14.10 reading, GATE-TRF-03 would compare the tariff with itself.
3. **§57.4 BD-055 row (line 21423): p.520 lines 16, 30, 32 and 34 only.** §14.15 (5435), KA-MEAS-05 (5447) and §19.4
   also need the fuel-used line and the retained-in-kind lines.
4. **App. D.9 (line 22771): "still first" is wrong.** EV 4.0 is below H-B5-7's 5.0 (line 22763), and B5 has no
   such phrase.
5. **KA-DEC-02 (lines 11757, 19303): −0.322 and +0.666 are display roundings, but the rule says "exact rationals".**
   The exact ends are −201/625 and 416/625.
6. **§8.4 (line 2537): "the balance paid" is ambiguous.** Example 8-A's $5,751,441 reproduces only as B + A at
   payment.
7. **§52.3 KA-RB-GAS (line 19226): "match or `undecidable`" leaves out the covered-mismatch outcome** that its own
   pass rule and §55.3 (20373) imply.
8. **§55.4 (line 20459) and §57.4 (line 21578): the BD-233 summaries still state the pre-BDF-092 two-way rule,**
   with no bounds and no `unresolved` branch.
9. **§19.9 (line 8251) and §52.3 KA-TRF-01 (19236): "refuse … mismatched agreement determinants" has no §7.6
   code.** 221 covers only a missing vintage. With §44.3's refusals CI rule (16527), the leg cannot pass.
10. **§54 OPEN-008 (line 19874) and RISK-09 (19699): "549B and the Index of Customers need no key" is ambiguous**
    (see BDF7-23 and BDF8-16). The Form 549B dataset-34 route needs a key (lines 6466 and 17132, C-27). Only the
    posted 284.13(c) index is keyless.
11. **§44.3 `tariff hazard run` (line 16601) lists no refusals,** while Q-EXEC-01 (line 1014) lists 221.
12. **§44.5 (lines 16783–16785): the reserved no-MCP record list is incomplete.** It omits `gate decision register`
    (16572), `survey slot register` (16595) and `manifold trial register` (16596).
13. **§30.9 (line 13080): the gym cluster is "≤ 7 tools",** but the table lists at least 12 session verbs before
    any twins.
14. **INT-AS-001: §40.3 (line 15629) has a clause (d) that the owning §52.4 row (19583) lacks.**
15. **IW-10 has two metrics.** §33 (13704) defines refusal-fix efficacy, while §7.7 (2398–2400) and §52.3 (19401)
    define refusal recovery. App. C (22497) folds them as one.
16. **§7.6 (line 2303) still says "all 268 codes".** L8-07 set the count to 272 (adding 125, 159, 542 and 543, and
    renaming 344 to `GrantConditionsExceeded`). This confirms that the assembled plan lags the registry.
17. **§19.8.8 (lines 8127–8128): the `rdt_` artifact is "(`pkt_` or `cbr_`)",** while §0.3 (210) and §54.1 (19850)
    admit `fid_`/`red_`.
18. **§44.3 (line 16596): the `manifold trial register` row names no implementing bead,** and its scope for `pkt_`
    trials is unclear. §55.4 (20452) says "BD-132 and BD-134 verify", and the §57.4 BD-132 row lacks BD-396.
19. **KA-MEAS-05 (line 19179): BD-300 "freezes the independent case-by-case census" for retained versus used,** but
    BD-300's scope has no such census. The M1 stage therefore has no named adjudicator and no acceptance class.
20. **§44.4 key grammar (line 1628) has no scope for a packet on a filer without a `SYS-` slot,** and no `rsc_`
    subject. Most of BD-131's roster cannot be keyed.
21. **Wording-refusal ambiguity.** §19.8.4 and §6.5 tie 307 to flag content, and §19.8.8 says "307 and 618 for
    wording". The code for a non-flag INV-RB-02 phrase is not stated.
22. **§57.4 BD-089 row (line 21497) still assigns the `RateBasis` enumeration to BD-089.** WP-16 (21117) and BDF-071
    give it to BD-409. This is noted only.
23. **OPEN-CORE-12 has two defaults.** §10.8 (3216) says "between `Measured` and `ModelledCalibrated`", while §54.4
    (19926) says "above `Derived`".
24. **§39.8 and §39.3 versus INV-SUB-32: no per-lane anchor rendering.**
    - FMT-ANCHOR-1 exposes per-context `(seq, digest)` heads (line 15195), and `seq` is dense per context (14947).
    - CELL-QUAR and CELL-AUD are single contexts shared across lanes (14935, 14937), and every envelope names the
      anchor (15199).
    - As written, those heads, and seq gaps between a principal's own records, are count and existence signals over
      walled data (INV-SUB-32, 17021). GATE-WALL-01 defers only timing.
    - A per-lane rendering rule, or per-lane sequence numbering, is needed before GATE-DIFF-02 can pass honestly.
      BD-432 now tests for this but cannot fix it.
25. **§0.3 lacks the `trk_`, `rfd_` and `rhz_` prefixes** that §19.2 and §8 use.

## 7. Verification and verdict

- The checker reports `{"checked": 39, "clean": 39, "failures_by_check": {}}`, with 357 beads, 1449 edges and 0
  nodes in cycles. `br dep cycles` reports no dependency cycles.
- 39 beads changed, 0 created and 16 edges added.
- **Verdict: material.** The structural and correctness changes include:
  - the GATE-CORE-11 kill-class error;
  - the restored frozen D-24 `K`;
  - the BD-233 three-outcome rule;
  - the E104 scope and the retained-term definition;
  - the trial-register implementation owner;
  - the refund B + A rule;
  - 16 missing edges.
