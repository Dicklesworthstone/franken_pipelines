# Round 2 dispositions: P5 (Part V, substrate, suite and engineering, §38–§45)

Integrator: Claude subagent (P2 + P5). Bundle: `planning/review/R2_bundle_P5.md`, 18 items:
- R2-agy1-01 to -07, -09 to -12, -14 to -18 and -20;
- R2-cc2-01.

The P2 side of the six shared items (02, 05, 10, 14, 15, 16) is in `R2-dispositions-P2.md`.

**Binding sources.**
- The §0.8 order: FINAL D_B7, then R1_STATS AM-01 to AM-14, then ADR-LEAD-01 to -07, then PLAN_SPINE §D.
- The round-1 rulings. `question run` and `workflow run` still stop at the first `prepare` or `record` step.
- R2_LEAD_DECISIONS. L2-01 governs R2-agy1-11 and L2-03 governs R2-cc2-01. Both are marked LEAD, with my own view in
  the Reason column.

**How I worked.**
- The §44.3 verb list stays closed. No new verb word: `gym debrief` becomes `gym debrief show`, and credentials are
  issued by `gym start` or deployment configuration, not by an `issue` or `revoke` verb.
- Before each change I grepped P2 and P5 for every other copy of the rule.
- Plan text cites FINAL D-12 and Appendix H.3, never a review id.

**Sources I checked myself.**
- SQLite "Datatypes In SQLite" §4.1 sort order (sqlite.org, accessed 2026-11-28): INTEGER and REAL before TEXT before
  BLOB, and BLOBs compared by memcmp.
- `franken_mining/registries/lifts.toml:17-23` and `:25-31` @ `1ea859e77`, re-read 2026-11-28.
- The §42.3 crate rows, recounted by script: 75 crates, 653 kLOC.
- P3d GATE-CAPX-02 at M4.
- P8 WP-03 and the P8 M4 crate list (l. 600–602).

Line numbers refer to the integrated file.

| Item | Verdict | What changed (§, lines) | Reason |
|---|---|---|---|
| R2-agy1-01 | somewhat | §44.3 workflow row (L1425): adds `workflow list --open` and `workflow status <wfr_>`, to match P1 §5.3.<br>Recipe execution (L1439–1450): `workflow run` starts from the run's first unfinished step visible to the caller at the pinned anchor. Its `next_action` carries `workflow_ref: {wf_id, occurrence, step_id}` in the body, never in the key (§44.4).<br>Workflows row (L1455): closing records for acting, declining, doing nothing and supersession. `wfr_` is built behind the caller's walls: a step beyond them shows as an external dependency, with no restricted count or timing (INV-SUB-32). | I agree with all four defects. P1 §5.3 (l. 749–760, applied by the P1 integrator) owns the step-completion evidence rule, so P5 points to §5.3 instead of copying it. I kept the round-1 ruling that a run stops at the first `prepare` or `record` step. |
| R2-agy1-02 | somewhat | §44.3 memo row (L1429): `--kind directive\|report\|escalation\|service_request`.<br>§45.3 Channel records (L1630): memos keep their label. A crossing or a lowered label is a released effect, never a memo:<br>- the service-request answer (b);<br>- `PublicRelease` (a)(1);<br>- the disclosure notice (a)(2);<br>- consented disclosure (c);<br>- the recorded exchange (h);<br>- `EmergencyExchange`.<br>Without a token, release is 304; any other lowering is 384. | Same as P2. Release without a token is 304 (P2 §6.4), not the bundle's 384, and the service-request answer is an effect too. 18 CFR 358.7 checked on LII. |
| R2-agy1-03 | agree | §44.3 release-docket row (L1421):<br>- It lists caller-visible `Prepared` and `InfoRequested` effects, each with `witness_stale`.<br>- In G it is built on BeliefWorld for the preparer, an in-wall superior or the `AgentOfficer` holding the role, and never shows approver state (INV-GYM-06).<br>- Modes become `G, L; S→305`; milestone `M1 (G), M2 (L)`. | G→305 broke D-01 mode parity and blinded the AgentOfficer. Shadow has no minter, so 305 stays there. |
| R2-agy1-04 | somewhat | §44.3 Fields (L1388–1390): `mcp_cluster` is `none` for `admin`, and also for the two `record` verbs reserved to non-agent principals. Those rows (`gate register` L1412, `open resolve` L1431) say "no MCP tool".<br>§44.5 MCP (L1487–1500):<br>- `verbs.toml` gives each agent-callable verb exactly one cluster. CI fails a cluster above seven tools, or such a verb without one.<br>- The first clusters add `governance`, `company` and `authority`.<br>- A cluster that would pass seven splits by noun, and each Part III noun joins a named cluster when it ships.<br>- Dispatch refuses those calls from an MCP credential. | I agree that a fixed seven-cluster list cannot hold the registry, and that privileged `record` verbs must not become MCP tools. Where I departed from the bundle:<br>- I kept ≤ 7 tools per cluster, not 8–10, because CI now enforces the cap.<br>- I named no M3+ clusters ahead of their nouns.<br>- `survey roster register` stays MCP-eligible: P6 names no reserved principal for it (see Cross-Part notes). |
| R2-agy1-05 | agree | §44.4 (L1462–1473): the world segment is `sim.<scenario>.<seal8>`, `shp.<dep>`, `sho.<dep>.<opid>` or `live.<dep>.<opid>`, where `<dep>` is the server-assigned slug, and two deployments never share a segment. The typo "(§44.4 [DESIGN]:" now reads "(§6.4) [DESIGN]:". | One grammar with P2 §6.4. It needs the registry and lint changes below. |
| R2-agy1-06 | somewhat | §39.11 F1 (L597–600): with `fplined` down, the CLI serves only a pre-exported Public-lane snapshot. The snapshot is explicitly stale, with cut and provenance, and holds no walled, shipper-confidential, CEII or SSI row. Every other read and every write refuses with exit 4.<br>§44.5 `fplined` (L1506–1516):<br>- Credentials are issued only when an OrgSpec is instantiated (`gym start`; deployment configuration in Shadow and Live).<br>- They reach each process as an inherited socket end, never a file or an environment variable.<br>- Where principals share a uid, the harness sandbox bars each process from inspecting another. Shadow and Live run one uid per agent principal.<br>- An entitlement or policy-epoch change ends the affected sessions at once. | I agree with both holes. I used no `credential issue` or `revoke` verbs, which the closed list lacks. Issuance rides on the existing `gym start` and configuration acts. |
| R2-agy1-07 | agree | §39.2 CELL-QUAR (L320): uploads stay unprojected until adopted. Memos, active `WatchRule`s and effects awaiting release get fsqlite views per principal lane, with no index across a wall (INV-SUB-32). | "none until adopted" blocked the round-1 `memo`, `watch`, docket and agenda reads. |
| R2-agy1-09 | somewhat | §39.9 tree (L518–541):<br>- NodeRegion becomes one_for_one.<br>- A new StorageRegion (rest_for_one) holds AuthorityRegion, with `LedgerWriterRegion{context}*`, the new CombinerRegion and ObjectStoreRegion, followed by ProjectionRegion.<br>- OperationsRegion is `<1,1,1,1,0>` and is `fplined`'s only RANDOM-capable region: session credentials, Live token and forecast-commitment nonces, each journaled where it is used.<br>- New: `ProcessRegion(fpline-scored, role = scorer) <1,1,1,1,0>`.<br>Supervision bullet (L552–556): a storage restart leaves OperationsRegion serving 540, 541, exit 4 and doctor. | I agree with the blast radius, the combiner and the scorer. I did not give RANDOM to the ledger writers and EffectRegion as the bundle did. Writers must stay replay-deterministic, so each nonce is drawn in one region and journaled, and the writer only records it. |
| R2-agy1-10 | agree | §45.3 Gym physics (L1618–1622): principals are `TF`, `MF` or `Neither` (P2 §6.10). A crossing refuses with 301 or 302, and 381 is tombstoned into 301.<br>§39.8 GATE-DIFF-02 (L507): content, counts and absences are tested at M1 under GATE-CORE-05's fuzzed sessions, and timing side channels by GATE-WALL-01 at M4.<br>§44.3 `auth mint` → M1 (L1420).<br>§45.8 milestones (L1706–1708): M0 has lanes, worlds and principals, and GATE-SEC-01. M1 has tokens and `auth mint`, walls, OrgSpec, channel records, GATE-CORE-05 and GATE-ORG-01. | There is one enum and one wall code. The M1 and M4 split matches P7 C-21 (content at M1, side channels at M4), and putting tokens at M1 matches P8 WP-03 and P2 §6.13. |
| R2-agy1-11 | LEAD (L2-01: somewhat) | §39.4 (L380–383): `hash` wraps crates.io `blake3`, built portable. A switch waits for M3 and OPEN-FSIM-LICENSE, plus a 10⁴-input golden test.<br>§40.2 new row FD-CORE-00 (L713), [DESIGN], with licences admitted by `deny.toml`.<br>§41.1 (L825), §41.7 (L934–947): the mining precedent stays FACT (re-read). The rows read "Not lifted; rider-free crate used" with their M3 conditions, and no `lifts.toml` row.<br>§41.10 (L991).<br>§42.2 S0 (L1024), §42.3 `fpline-core` (L1064).<br>§43.4 (L1278–1282): `det` is a pinned `libm` or in-house code, chosen by ADR-SUB at BD-012. GATE-DET-01 runs at M0 (KA-SUB-12), and `libm` outside `det` is disallowed.<br>§45.7 (L1687–1692): GATE-SCOPE-01 verifies that no frankensim code enters M0–M2. It does not certify the closure rider-free, because asupersync and fsqlite carry the rider (Appendix H.3), so OPEN-FSIM-LICENSE (b) is still decided before BD-001. | Applied as ruled. I agree with the ruling wholeheartedly. Dropping the lifts honours FINAL D-12, and rejecting "unblocks BD-001" is right: the M0 substrate carries the same rider. |
| R2-agy1-12 | agree | §39.5 (L390–397): an indexed `ExactQty` or `Money` column holds one order-preserving key: 16 big-endian bytes with the sign bit flipped, stored as a BLOB, at a registered scale that represents every admitted value exactly. A column never mixes storage classes (SQLite datatype3 §4.1, [FACT] checked). Sums run in Rust i128.<br>§39.12 GATE-STORE-01 (L622): ordering and range queries across the i64 boundary. | The old out-of-range fallback would have sorted a large negative value above +100. I checked the SQLite rule myself. |
| R2-agy1-14 | agree | §44.7 header (L1553): P2 §6.5 and §7.7 own GATE-WORD-01 and GATE-CHECK-01.<br>GATE-ROBOT-02 (L1561): 0 unauthorized authority writes, and no unchanged retry of a refused effect. Authorized `record` calls and released effects carry their own receipts. | The old "0 authority writes outside released effects" would fail WF-02's and WF-04's legitimate `record` steps. P2 §7.7 is synced. |
| R2-agy1-15 | agree | §40.4 (L778): KA-FLU-07 becomes KA-FLU-04 (P3a l. 816).<br>§42.1 heading (L1011): "(§42.3)".<br>§44.3 (L1414): `gym debrief show <ep_>`.<br>The P2 leftovers are in P2. | All verified. `debrief` is not a verb word. |
| R2-agy1-16 | somewhat | §44.3 ownership sentence (L1434–1437): Part II owns the Plumb rows (§6.12: world, principal, wall, effect; §8.8: claim, legal, filing; §10.7: forecast, calibration, monitor, case, refclass), except `auth mint` and the release docket. | Same as P2. I did not reclass `effect withdraw` and `effect reconcile` to `record`. |
| R2-agy1-17 | agree | §44.5 TUI (L1501–1505): connects with a session credential and shows only the active principal's lanes.<br>- M1 views: health, anchors, obligations, Ratebase packets, the memo inbox and the episode viewer.<br>- M2 views: CompanyBrief, agenda, open workflow runs and the release docket.<br>Minting stays `fpline auth mint`. | Every non-admin verb declares a `tui_view`. Each view is staged at its verb's milestone. |
| R2-agy1-18 | somewhat | §42.2 (L1036–1038): `fpline-service` and `fpline-coupon` reach later crates only through additive features named for each milestone profile, so every profile resolves through GATE-SCOPE-01.<br>§42.3 rows: `fpline-service` (L1128) "R; V, E and K behind milestone-profile features (§42.2)"; `fpline-coupon` (L1133) "all, behind milestone-profile features". | I agree with the rule. I did not fix feature names or a `default` set; BD-012-era beads name them. `fpline-verbs` depends only on registry and envelope, so it needs no gate. |
| R2-agy1-20 | somewhat | §39.12 SLO-SUB-06 (L662): measured to the first framed byte authored by a warm `fplined`, after connect, auth and anchor pin, ≤ 50 ms. `fplined` start-up is reported apart.<br>§39.8 anchor diff (L507): each page scans within its budget. Its terminal line holds prefix counts with `complete: true\|false` and a pinned continuation, and the counts are totals once `complete` is true. | I agree with both. SLO-SUB-09's wording already reports full traversal apart, so only §39.8 changed for it. |
| R2-cc2-01 | LEAD (L2-03: agree) | §42.3 `fpline-dealroom` (L1105): M4 (`aqc_` and the diligence twin, GATE-CAPX-02).<br>§42.4 table (L1149–1155): M4 7/37/653, M5 0/0/653, M6 0/0/653. The totals stay 75 crates and 653 kLOC.<br>Timing rule (L1157–1164): "M6 is empty too". | Applied as ruled. I agree wholeheartedly: WF-07 and GATE-CAPX-02 are M4 (P1, P3d l. 1307). The new counts match P8 l. 600–602 and l. 735. |

Counts: 8 agree (03, 05, 07, 10, 12, 14, 15, 17), 8 somewhat (01, 02, 04, 06, 09, 16, 18, 20), 0 disagree,
2 LEAD (11 under L2-01, cc2-01 under L2-03), 0 LEAD-STATS.

## Registry requests

These are for `planning/draft/REGISTRIES.md`, the lint and P7/P8's registers. I edited none of them.

1. **FD-CORE-00** (new stack-lock row): crates.io `blake3`, built portable, and `libm` only if ADR-SUB at BD-012 picks
   it.
   - Confined to `fpline-core`.
   - Gates: GATE-DET-01 and the official BLAKE3 vectors.
   - Fallback: in-house code.
   - Versions and checksums are pinned at BD-012.
2. **Tombstone FPLINE-REF-381** into 301 (REGISTRIES l. 260; also P2's request 1). That gives 266 canonical codes.
3. **Key grammar and lint**, also P2's requests 2 and 3:
   - REGISTRIES §3.1 (l. 783, l. 810–815): `shp.<dep>`, `sho.<dep>.<opid>`, `live.<dep>.<opid>`.
   - Lint WORLD_RE gains `shp\.[^:\s]+`.
4. **Memo kind `service_request`**, and the effect families for the wall crossings (P2's requests 4 and 5).
5. **`verbs.toml` CI check** (no new gate id): fail on a cluster above seven tools, or an agent-callable verb with no
   cluster. Fold it into GATE-VERBS-01's pass condition.
6. **Verb row `gym debrief show <ep_>`** replaces `gym debrief <ep_>` (P4 owns the row).
7. **Verb rows `workflow list [--open]` and `workflow status <wfr_>`** are read rows under the existing words.

No new gate, OPEN, OB or bead id.

## Cross-Part notes

Line numbers are as of 2026-11-28 14:35. Search by text, because other integrators are still editing.

- **P1 §5.3 (l. 749–760):** it already has `workflow list --open`, `workflow status` and `workflow_ref`. P5 now
  matches it, so P1 needs no change.
- **P3a l. 371, P3c l. 986, P3d l. 273, P6 l. 358:** world examples use `sho.<dep>.<opid>` and `shp.<dep>`, after
  Registry request 3 (see `R2-dispositions-P2.md`).
- **P3b l. 1693:** `fpline-wording` becomes `fpline-registry::wording`.
- **P3d §27.13:** `aqc_`, `dgp_` and the diligence twin at M4 (L2-03; P5 §42.3 agrees).
- **P4 l. 416 and l. 1261:** `gym debrief <ep_>` becomes `gym debrief show <ep_>`.
- **P6 §50.10:** if only an owner principal may freeze a `FallbackRoster`, say so. §44.3 would then give
  `survey roster register` `mcp_cluster = none`, as it does for `gate register` and `open resolve`.
- **P7** (the P7+P8 sync pass, L2-06):
  - **GATE-DIFF-02 (l. 638):**
    - Method: GATE-CORE-05's fuzzed sessions, not "GATE-WALL fuzzing".
    - Pass: 0 leaks of walled records, counts or absences.
    - Timings move to GATE-WALL-01 at M4, matching C-21 (l. 749).
  - **OPEN-021 (l. 421, l. 1006):** close it, because P5 §40.4 now cites KA-FLU-04.
  - **GATE-CHECK-01 (l. 450):** the owner is P2 §7.7.
  - **GATE-ROBOT-02 (l. 667):** "0 unauthorized authority writes and 0 refused effects retried unchanged". Authorized
    `record` calls and released effects carry their own receipts.
  - **OPEN-FSIM-LICENSE (l. 979):** it already keeps "before BD-001", as L2-01 requires.
  - **GATE-SCOPE-01 (l. 655):** the §45.7 closure inspection verifies that no frankensim code is in M0–M2. It does
    not certify the closure rider-free.
  - **GATE-STORE-01 (l. 635):** add ordering and range queries across the i64 boundary.
  - **GATE-VERBS-01 (l. 657):** add the cluster check from Registry request 5.
- **P8** (sync pass):
  - WP-01 (l. 799) and BD-012 (l. 1005) already reflect L2-01, and the M4 crate list (l. 600–602, l. 735) already
    reflects L2-03. Their plan text cites "L2-01" and "L2-03" by review id. P5 cites FINAL D-12 instead.
  - BD-034 (l. 1037): the `WorldId` list becomes `shp.<dep>`, `sho.<dep>.<opid>`, `live.<dep>.<opid>`.
  - BD-158 (l. 1285): `gym debrief show <ep_>`.
  - BD-018 (l. 1011): 266 codes.
  - Any bead that builds the release docket: the G slice ships at M1.
- **P9 Appendix H (l. 1209):** "The lifts of hash and det remain, as copies" is superseded by L2-01. Under L2-05 I
  left it alone, and the lead's H.7 should record the change.

## Lines before → after

`planning/draft/P5_substrate_suite_engineering.md`: 1660 → 1711 (+51, +3.1%; limit 1792). Nothing was deferred for
length.

`python3 planning/tools/plan_lint.py planning/draft/P5_substrate_suite_engineering.md`: 0 errors. The only warnings
are XREF-NOT-IN-SET and the NUM-UNLABELLED heuristic. Lines 414 and 1157 are over the width limit, but they were over
before this round.
