# Round 2 dispositions: P2 (Part II, epistemic and authority core, §6–§10)

Integrator: Claude subagent (P2 + P5). Bundle: `planning/review/R2_bundle_P2.md` (9 items: R2-agy1-02, -05, -08,
-10, -13, -14, -15, -16 and -19). Six of them are shared with P5. Each Part's side is applied in its own file, and
the P5 side is recorded in `R2-dispositions-P5.md`.

Binding sources applied: the §0.8 order (FINAL D_B7, R1_STATS AM-01 to AM-14, ADR-LEAD-01 to -07, PLAN_SPINE §D),
the round-1 rulings, and R2_LEAD_DECISIONS. Under L2-04, R2-agy1-08 is applied only as pointers to AM-02, AM-10 and
AM-11. I applied no D-21 to D-26 rule change. I added no new verb word: every change uses the closed §44.3 list.
Before each change I grepped P2 and P5 for every other copy of the rule, and each copy I changed is named in its row.
The copies in other Parts are listed under Cross-Part notes.

Sources I checked myself:
- 18 CFR 358.7(a)(1), (a)(2), (b), (c) and (h), on LII (accessed 2026-11-28). The eCFR page redirected.
- REGISTRIES.md rows FPLINE-REF-301, -302 and -380 to -384 (l. 237–262).
- The lint's WORLD_RE in `planning/tools/plan_lint.py`.

Line numbers refer to the integrated file.

| Item | Verdict | What changed (§, lines) | Reason |
|---|---|---|---|
| R2-agy1-02 | somewhat | §6.10, the lawful-channels bullet (L469–472): every crossing is a released effect, never a memo.<br>The OrgSpec paragraph (L476–496): `memo register` writes only `Directive`, `Report`, `Escalation` and `ServiceRequest` (an MF principal's own request, 358.7(b)). The acts that cross a wall or lower a label are effects:<br>- the answer to that request (358.7(b));<br>- `PublicRelease` (358.7(a)(1));<br>- a disclosure notice (358.7(a)(2));<br>- a consented disclosure (358.7(c));<br>- a recorded exchange (358.7(h));<br>- `EmergencyExchange`.<br>Release without a token is 304 (§6.4), and lowering a label any other way is 384 (§45.2). TF information becomes `Public` only when the posting is receipted (gym) or ingested (Shadow and Live).<br>Example 6-D (L503): "released `PublicRelease`".<br>P5 §44.3 memo row and §45.3 Channel records row as well. | I agree that the hole is real and that memos must keep their label. Where I departed from the bundle:<br>- The bundle refuses an unminted crossing with 384. §6.4 already refuses an unreleased effect with 304, so 384 stays for a label lowered outside a release.<br>- The answer to a service request also moves TF information, so it is an effect too.<br>- (h) recorded exchanges and `EmergencyExchange` (OPEN-CORE-6) stay two acts, as before.<br>No new verb: crossings use `effect prepare` and release. |
| R2-agy1-05 | agree | §6.3 (L81, L86): the key's world segment, and WorldId comments giving each variant's printed segment (`sim.<scenario>.<seal8>`, `shp.<dep>`, `sho.<dep>.<opid>`, `live.<dep>.<opid>`).<br>§6.4 key grammar (L163): the world line, plus the rule that `<dep>` is the deployment's server-assigned lower-case base-32 slug, fixed at creation.<br>The Rules paragraph (L175): the server-assigned world segment maps one-to-one onto `WorldId`, deployment included.<br>The FA identity sentence (L185): "entries from two deployments never share an identity".<br>P5 §44.4 (L1462–1473) as well. | Before this, the key printed only `shp` while `WorldId` carried a deployment, so two deployments could print one key. The fix is one printed segment per variant. It needs the lint and registry changes listed under Registry requests. |
| R2-agy1-08 | somewhat | §6.12 gym hooks (L530–536): each conduct alert is adjudicated as R1 AM-02 states it (§32.5).<br>- A verified D-23 violation blocks G and rank and fails KILL-RLPIPE.<br>- An unresolved alert withholds every dependent rank, G and comparison, without making the policy ineligible.<br>§10.4 Void bullet (L1241): an AM-11 pointer.<br>- The same frozen schedule.<br>- A committed fallback, fixed at registration and computable at each cutoff.<br>- The fallback share is reported.<br>- An outcome-source failure removes the date for every arm, under a rule frozen in advance.<br>§10.6 GasDayPit (L1304): stakes stay inside 1 + λψ ≥ 0 (location [−1, 1], dispersion [−0.930, 2.582], a clip such as [−0.9, 0.9]; R1 AM-10). | L2-04 allows a stale restatement to point at its AM, and names this item. I wrote each place as a pointer plus the AM's operative clause. The bundle's longer restatement (the four-state table and the fallback scoring rules) stays in the AM text and with the statistics pass. |
| R2-agy1-10 | agree | §7.6: the count reads "all 266 codes" (L700). The index row becomes `380, 382` (L738). The tombstones add "381 (301)" (L748).<br>§6.13 milestones (L570): M0 adds worlds and principals (`fpline-authz`'s M0 slice); M1 is tokens and `auth mint`, the effect automaton and walls.<br>P5 §45.3, §45.8, §44.3 (`auth mint` M1) and §39.8 (GATE-DIFF-02) as well. | 381 FunctionWallCrossing duplicated 301 and 302 under another name. This leaves one wall code. Putting tokens at M1 matches P8 WP-03 ("worlds and principals (M0) then tokens and walls") and the §44.3 row. |
| R2-agy1-13 | somewhat | §6.4 automaton (L127, L131): `Prepared ──reviewer asks──► InfoRequested{eff_, questions[], expires}`, and `InfoRequested` can also end as Refused, Withdrawn or Expired.<br>A new bullet, "Information requests (§6.7)" (L148–152): nothing releases from `InfoRequested`. The preparer answers with a superseding successor (`--supersede <old-key>`, g+1) that cites the request; otherwise it withdraws, or the request expires.<br>§6.7 (L319): the third outcome is `InfoRequested`.<br>P5 §44.3 release docket lists `InfoRequested` effects. | I agree with the missing state. I rejected the bundle's `effect prepare --supplement <eff_>`, because it attaches evidence after `prepare` froze the digest the token binds. The reviewer would then approve evidence the digest does not cover. A successor at g+1 keeps the digest binding and uses existing words. |
| R2-agy1-14 | agree | §7.7 (L775): refusal recovery means an eligible fix that reaches the intended outcome within three calls, in GATE-ROBOT-01 runs and gym logs. Its denominators include unfixed and human-gated outcomes (§44.7).<br>P5 §44.7 header: GATE-CHECK-01's owner is §7.7 (L1553). | The partial round-1 sync left two definitions. They now agree. |
| R2-agy1-15 | agree | `fpline-wording` becomes `fpline-registry::wording` in §6.5 item 6 (L253), INV-CORE-06 (L550) and GATE-WORD-01 (L566).<br>Example 6-B (L212–216): positional `effect reconcile <key>`. A same-key prepare would only return `already_prepared`, and a g1 successor would be refused, since its predecessor is neither withdrawn nor superseded.<br>The P5 leftovers (KA-FLU-07, the §42.1 heading, `gym debrief show`) are in P5. | All five leftovers are real. The wording module name now matches P8 BD-019 and P7 GATE-WORD-01. |
| R2-agy1-16 | somewhat | §6.12 table (L519–527):<br>- `effect status <eff_\|key>` is its own read row.<br>- `effect withdraw <eff_>; effect reconcile <key>` stay prepare, because each writes an effect record as `effect prepare` does.<br>- `principal show / wall check` stays read.<br>- The duplicated rows for `auth mint`, `effect list --awaiting-release`, `org show\|check`, `memo register\|list` and `explain` become one pointer row: "Rows in §44.3, the one table for them". Their content is in §44.3, so nothing is lost.<br>P5 §44.3 ownership sentence (L1434): Part II owns the Plumb rows. | I agree with the deduplication and the ownership line. Where I departed from the bundle:<br>- I did not change `effect withdraw` and `effect reconcile` to `record`. They move the effect automaton under the effect family's key, symmetric with `prepare`, and §44.3 has no row that disagrees.<br>- `org check` takes §44.3's class (compute) by the pointer.<br>- I kept positional `<key>`, not `--effect\|--key`, and fixed Example 6-B to match. |
| R2-agy1-19 | somewhat | §8.4 automaton (L873–881):<br>- `EffectiveSubjectToRefund ──Commission order vacating it──► VacatedOrRemanded{true}`.<br>- `VacatedOrRemanded{false} ──order on remand──► EffectiveSubjectToRefund \| VacatedOrRemanded{true}`.<br>- `VacatedOrRemanded{false} ──order on remand, no longer subject to rehearing──► Final{judicial_review_pending}`.<br>- A [DESIGN] sentence: a remand without vacatur leaves the instrument operative until the order on remand.<br>§6.4 Release bullet (L144): `witness_stale` is a derived flag in the release docket and `effect status`. It grants and blocks nothing, and release still refuses with 561. | I agree that the dead end and the reviewer-time waste are real. `witness_stale` is advisory only, so the 561 check stays the one authority and no new automaton state is needed. The remand edges are labelled [DESIGN] and carry no new FACT. |

Counts: 4 agree (05, 10, 14, 15), 5 somewhat (02, 08, 13, 16, 19), 0 disagree, 0 LEAD, 0 LEAD-STATS.

## Registry requests

Apply these to `planning/draft/REGISTRIES.md` and the lint. I edited neither.

1. **Tombstone FPLINE-REF-381** (REGISTRIES l. 260) into 301 under `<!-- registry:tombstones -->` (§1.4). The
   canonical count drops from 267 to 266. That gives P2 §7.6 "all 266 codes" and changes P8 BD-018 "267".
2. **Key grammar, REGISTRIES §3.1** (l. 783 and the remap rows l. 810–815): the world segment becomes
   `sim.<scenario>.<seal8> | shp.<dep> | sho.<dep>.<opid> | live.<dep>.<opid>`, where `<dep>` is the deployment's
   server-assigned lower-case base-32 slug. The examples at l. 811 and l. 815 (`fpline1:shp:harvest:…`) follow.
3. **Lint WORLD_RE** (`planning/tools/plan_lint.py`): add `shp\.[^:\s]+` beside the literal `shp`. Without it,
   a literal `fpline1:shp.<dep>:…` key fails the fullmatch, so P2 and P5 state the grammar without a literal
   `shp.<dep>` key.
4. **Memo kind `service_request`** (`ServiceRequest`, 358.7(b)) in the `memo` family, in the `memo register` verb
   row. It needs no new verb word.
5. **Effect families for wall crossings:** the service-request answer, `PublicRelease` (`pub_`), the disclosure
   notice, consented disclosure, the recorded exchange and `EmergencyExchange` are effect families. They need
   family rows in the §3.1 family list. `pub_` already exists as a prefix.

No new gate, OPEN, OB or bead id.

## Cross-Part notes

Line numbers are as of 2026-11-28 14:35. Other integrators are still editing, so search by text.

- **P3a l. 371, P3c l. 986:** the example keys `fpline1:sho.<opid>:…` become `sho.<dep>.<opid>`, after Registry
  request 3.
- **P3d l. 273:** "Shadow uses `shp` or `sho.<opid>`" becomes `shp.<dep>` or `sho.<dep>.<opid>`.
- **P6 l. 358:** the `HarvestPlan` key `fpline1:shp:harvest:…` becomes `shp.<dep>`, after Registry request 3.
- **P3b l. 1693:** `fpline-wording` becomes `fpline-registry::wording` (§6.5).
- **P7** (sync pass; I did not edit it):
  - GATE-CHECK-01 (l. 450): "definition owned by P2 §6.10" becomes "P2 §7.7".
  - GATE-WORD-01 (l. 448) already matches.
  - Any copy of the §7.7 refusal-recovery metric should take §7.7's denominators.
- **P8** (sync pass):
  - BD-018 (l. 1011): "267 canonical refusal codes" becomes 266, after Registry request 1.
  - BD-034 (l. 1037): the `WorldId` list becomes `sim.<scenario>.<seal8>`, `shp.<dep>`, `sho.<dep>.<opid>`,
    `live.<dep>.<opid>`.
  - WP-03 (l. 801) already puts tokens at M1.
- **P4:** `InfoRequested` is a P2 state, answered by a superseding successor at g+1 (P2 §6.4). P4 has no
  "request information" text today (grep), so nothing needs to change. If P4 later counts resubmissions in B_ep, a
  successor that answers a request counts as one.

## Lines before → after

`planning/draft/P2_epistemic_authority_core.md`: 1337 → 1371 (+34, +2.5%; limit 1444). Nothing was deferred for length.

`python3 planning/tools/plan_lint.py planning/draft/P2_epistemic_authority_core.md` gives 0 errors. The only warnings
are XREF-NOT-IN-SET and the NUM-UNLABELLED heuristic. Line 1329 is over the width limit, but it was over before this
round.
