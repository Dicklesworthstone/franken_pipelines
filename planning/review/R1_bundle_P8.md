# Round 1 items routed to P8

<!-- from R1-cc1.md -->
## R1-cc1-01: Give every milestone row an acceptance class; as written, M0, M1 and M2 cannot be accepted

**Sections:** §51.2 rule 2, §51.10, §52.3 (the KA-RB-04 and GATE-DLV rows), §55.1, and the BD-097, BD-107, BD-184 and BD-204 rows.

**The rule as written.** §51.10 and §55.1 accept a milestone only when every listed gate has "a PASS verdict". The one exception is a fired kill gate whose fallback shipped. BD-107, BD-184 and BD-204 repeat this: "Every Mn gate in §55.x has a PASS `gtr_`".

**Rows that cannot pass, or are not expected to.** The milestone lists contain both kinds:
- **M0.** §55.3 lists GATE-TRF-01 "(reported)" under BD-074 and BD-091.
  - BD-074's own note: B7's probe "tied 141/176, 135/171 and 145/169 … all below 95%".
  - D-11 and D-12 deliberately let CosShadow start `screen-only`, so read literally, M0 waits on a gate the plan expects to fail.
- **KA-RB-04 has no pass state, yet must pass.** §52.3 gives it kind D ("D · Page 520 census"). §51.2 rule 2 cites it as the example of a gate that "has no pass state, so it may not be cited as 'passing'". Yet GATE-RB-01 and BD-107 require KA-RB-04 to "pass".
- **M2.** Three rows will not pass:
  - BD-203's rank gate is expected to stay unranked ("On current evidence the pilot is therefore expected to remain unranked", FINAL D-21).
  - BD-202 is a calibration.
  - GATE-GYM-BOUND-01 is kind D.
- **The acceptance records themselves.** GATE-DLV-00…06 are kind D ("no pass state"), yet their rule is "Closes only when every gate … has a PASS record".
- **A third class already exists, ad hoc:**
  - BD-211: "M3 needs the lane's record, not a pass";
  - GATE-FA-01: "M2; no deliverable depends on it".

**Consequence.** Either `fpline gate check --milestone M0` (BD-097) never returns true, or agents special-case rows by hand. §51.10 forbids exactly that: "A kill gate is never quietly re-scoped".

**The fix.** Store four explicit acceptance classes per (gate, milestone) in `gates.toml`:
- `pass`;
- `record`, a measured `gtr_` with any verdict;
- `kill`;
- `cond:<OPEN-id>`, used by R1-cc1-08.

Every row marked "(reported)" and every kind-D row is `record`. KA-RB-04 becomes kind K for its exact frozen tallies, which is what D-11 actually tests. No threshold changes.

```diff
 2. A census, decision gate or trigger has kind **D (descriptive)**. It fixes a fact about the data or the design and
-   has no pass state, so it may not be cited as "passing". Examples: KA-RB-04, GATE-HYD-DLP, GATE-GYM-EPOCH-01,
-   GATE-GYM-BOUND-01, GATE-MULTINODE-01.
+   has no pass state, so it may not be cited as "passing"; a milestone can require only its record (class `record`,
+   §51.10). Examples: GATE-HYD-DLP, GATE-GYM-EPOCH-01, GATE-GYM-BOUND-01, GATE-MULTINODE-01 and the GATE-DLV
+   records. KA-RB-04 is kind K for its exact reproduction of the frozen tallies (508/508, 491/508, 512/537), which
+   GATE-RB-01 requires to pass; what those tallies say about filers stays descriptive.
```

```diff
-- **Milestones are computed.** A milestone is reached only when every gate tagged with it has a PASS record at a
-  single commit (`fpline gate check --milestone M`), or is a fired kill gate whose fallback shipped (GATE-DLV-00…06).
+- **Milestones are computed.** Each `gates.toml` row carries an acceptance class per milestone:
+  - `pass`: a PASS record;
+  - `record`: a `gtr_` with measured values and any verdict. This class covers kind-D gates, rows marked "(reported)"
+    and gates whose expected result on current evidence is a fail or "unranked";
+  - `kill`: PASS, or fired with its pre-registered fallback shipped;
+  - `cond:<OPEN-id>`: `record` under the D-12 default, with the row's fallback shipped, and `pass` once the owner decides
+    that item.
+  A milestone is reached only when every row tagged with it meets its class at a single commit
+  (`fpline gate check --milestone M`; GATE-DLV-00…06). There is no other exception.
```

```diff
-| KA-RB-04 [KA-MEAS-02] | §19.8, §14 | D · Page 520 census | Frozen Form 2 XBRL census for 2021–2025, with one latest vintage per (CID, calendar start, calendar end, non-total system-axis member), ties broken by filing ID; positive line-16 receipts; tolerance max(1 Dth, 10⁻⁶ × line 16) (D-11) | Exact frozen tallies 508/508 (line 34 = 30 + 32), 491/508 (line 16 vs 30 + 32) and 512/537 zero-fill, shown separately; 29 missing line-32 and 3 missing line-30 flags kept; filed LAUF kept apart from the D-08 residual (C-03) | M0 | Census republished with its denominator |
+| KA-RB-04 [KA-MEAS-02] | §19.8, §14 | K · Page 520 census reproduction (what the tallies say about filers stays descriptive) | Frozen Form 2 XBRL census for 2021–2025, with one latest vintage per (CID, calendar start, calendar end, non-total system-axis member), ties broken by filing ID; positive line-16 receipts; tolerance max(1 Dth, 10⁻⁶ × line 16) (D-11) | Exact frozen tallies 508/508 (line 34 = 30 + 32), 491/508 (line 16 vs 30 + 32) and 512/537 zero-fill, shown separately; 29 missing line-32 and 3 missing line-30 flags kept; filed LAUF kept apart from the D-08 residual (C-03) | M0 | Census republished with its denominator |
```

```diff
-| GATE-DLV-00, GATE-DLV-01, GATE-DLV-02, GATE-DLV-03, GATE-DLV-04, GATE-DLV-05, GATE-DLV-06 | §57 | D · milestone acceptance records M0–M6 | The acceptance bead of each milestone; its `gtr_` set at one commit | Closes only when every gate listed for the milestone has a PASS record, or is a fired kill gate whose fallback shipped; GATE-DLV-02 includes GATE-PROG-01; GATE-DLV-04's operator lane follows GATE-OT-01 | Each milestone | Milestone late, not done |
+| GATE-DLV-00, GATE-DLV-01, GATE-DLV-02, GATE-DLV-03, GATE-DLV-04, GATE-DLV-05, GATE-DLV-06 | §57 | D · milestone acceptance records M0–M6 | The acceptance bead of each milestone; its `gtr_` set at one commit | Closes only when every gate listed for the milestone meets its acceptance class at one commit (§51.10: `pass`, `record`, `kill` or `cond:<OPEN-id>`); GATE-DLV-02 includes GATE-PROG-01; GATE-DLV-05's operator lane follows GATE-OT-01 | Each milestone | Milestone late, not done |
```

```diff
 BD-215, BD-223, BD-226, BD-231), writing GATE-DLV-00 to GATE-DLV-06 (§52.3). The bead closes only when every gate
-listed for the milestone has a gate record (`gtr_` in CELL-GATE, §51.10; IW-07) with measured values and a PASS
-verdict, as `fpline gate check --milestone Mn` reports. The one exception is a kill gate that has fired and whose
-pre-registered fallback has shipped. The passing of a calendar month accepts nothing; a milestone without its record is
+listed for the milestone has a gate record (`gtr_` in CELL-GATE, §51.10; IW-07) with measured values that meets the
+row's acceptance class (`pass`, `record`, `kill` or `cond:<OPEN-id>`; §51.10), as `fpline gate check --milestone Mn`
+reports. These rows are class `record`: every row marked "(reported)" in §55.3–§55.9, every kind-D gate, BD-202's
+calibration and BD-203's rank gate (expected to stay unranked, D-21). The passing of a calendar month accepts nothing;
+a milestone without its record is
```

```diff
-| BD-097 | Gate records as authority objects (IW-07): `GateRecord` (`gtr_`) in CELL-GATE, `registries/gates.toml`, `fpline gate list [--milestone M]\|show\|check --milestone M\|run` and `gate register` (CI principal), `xtask check-facts` | task | WP-30 | BD-041, BD-018, BD-026, BD-045 | GATE-GATE-01: every GATE-, KA- and KILL- id has a `gates.toml` row with a command or a declared manual evidence kind; a [FACT] number without a passing `gtr_` fails `check-facts`; the offline verifier re-runs a record from its inputs | A number becomes FACT only through a gate record (§0.7 rule 2). Every GATE-DLV acceptance bead reads `fpline gate check --milestone Mn`. |
+| BD-097 | Gate records as authority objects (IW-07): `GateRecord` (`gtr_`) in CELL-GATE, `registries/gates.toml`, `fpline gate list [--milestone M]\|show\|check --milestone M\|run` and `gate register` (CI principal), `xtask check-facts` | task | WP-30 | BD-041, BD-018, BD-026, BD-045 | GATE-GATE-01: every GATE-, KA- and KILL- id has a `gates.toml` row with a command or a declared manual evidence kind and a per-milestone acceptance class (`pass`, `record`, `kill`, `cond:<OPEN-id>`; §51.10), and `gate check` evaluates each row against its class; a [FACT] number without a passing `gtr_` fails `check-facts`; the offline verifier re-runs a record from its inputs | A number becomes FACT only through a gate record (§0.7 rule 2). Every GATE-DLV acceptance bead reads `fpline gate check --milestone Mn`. |
```

```diff
-| BD-107 | GATE-DLV-00: the M0 acceptance record | epic | WP-30 | BD-010, BD-021, BD-030, BD-031, BD-039, BD-040, BD-059, BD-073, BD-077, BD-081, BD-082, BD-085, BD-086, BD-088, BD-089, BD-090, BD-091, BD-096, BD-098, BD-101, BD-102, BD-103, BD-104, BD-106, BD-019, BD-027, BD-047, BD-066, BD-075 | Every M0 gate in §55.3 has a PASS `gtr_` (`fpline gate check --milestone M0`), and the KA-RB-01R and KA-RB-GAS statuses are published | Its dependency closure contains no EBB, data.ferc.gov-key, FA, frankensim or owner-waiting bead (the D-12 firewall, checked in §57.6). |
+| BD-107 | GATE-DLV-00: the M0 acceptance record | epic | WP-30 | BD-010, BD-021, BD-030, BD-031, BD-039, BD-040, BD-059, BD-073, BD-077, BD-081, BD-082, BD-085, BD-086, BD-088, BD-089, BD-090, BD-091, BD-096, BD-098, BD-101, BD-102, BD-103, BD-104, BD-106, BD-019, BD-027, BD-047, BD-066, BD-075 | Every M0 row in §55.3 meets its acceptance class (`fpline gate check --milestone M0`; §51.10): the `pass` rows have a PASS `gtr_`, and the rows marked "(reported)" (KA-RB-01R, KA-RB-GAS, GATE-TRF-01, its cohort probe and the ceiling nowcast) have a `gtr_` with measured values, whatever the verdict | Its dependency closure contains no EBB, data.ferc.gov-key, FA, frankensim or owner-waiting bead (the D-12 firewall, checked in §57.6). |
```

```diff
-| BD-184 | GATE-DLV-01: the M1 acceptance record and the kill-or-continue review | epic | WP-30 | BD-108, BD-109, BD-111, BD-117, BD-118, BD-119, BD-120, BD-122, BD-125, BD-129, BD-133, BD-134, BD-136, BD-137, BD-140, BD-141, BD-144, BD-150, BD-151, BD-152, BD-153, BD-157, BD-158, BD-159, BD-164, BD-167, BD-168, BD-173, BD-179, BD-180, BD-181, BD-182, BD-183, BD-123, BD-175 | Every M1 gate in §55.4 has a PASS `gtr_` (`fpline gate check --milestone M1`); the kill rules of §55.4 are evaluated and recorded | Its closure contains no EBB, data.ferc.gov-key, FA, frankensim, spike, operator-data or owner-waiting bead (checked in §57.6). |
+| BD-184 | GATE-DLV-01: the M1 acceptance record and the kill-or-continue review | epic | WP-30 | BD-108, BD-109, BD-111, BD-117, BD-118, BD-119, BD-120, BD-122, BD-125, BD-129, BD-133, BD-134, BD-136, BD-137, BD-140, BD-141, BD-144, BD-150, BD-151, BD-152, BD-153, BD-157, BD-158, BD-159, BD-164, BD-167, BD-168, BD-173, BD-179, BD-180, BD-181, BD-182, BD-183, BD-123, BD-175 | Every M1 row in §55.4 meets its acceptance class (`fpline gate check --milestone M1`; §51.10), GATE-RB-02 as `record`; the kill rules of §55.4 are evaluated and recorded | Its closure contains no EBB, data.ferc.gov-key, FA, frankensim, spike, operator-data or owner-waiting bead (checked in §57.6). |
```

```diff
-| BD-204 | GATE-DLV-02: the M2 acceptance record and GATE-PROG-01, the month-12 program gate | epic | WP-30 | BD-184, BD-186, BD-188, BD-191, BD-193, BD-192, BD-194, BD-195, BD-197, BD-198, BD-199, BD-200, BD-201, BD-203 | Every M2 gate in §55.5 has a PASS `gtr_` (`fpline gate check --milestone M2`); GATE-PROG-01 is evaluated and recorded | If there is neither a cited packet (private reader trial) nor a set of counted prospective forecasts, the program is re-scoped before any M3 spending. |
+| BD-204 | GATE-DLV-02: the M2 acceptance record and GATE-PROG-01, the month-12 program gate | epic | WP-30 | BD-184, BD-186, BD-188, BD-191, BD-193, BD-192, BD-194, BD-195, BD-197, BD-198, BD-199, BD-200, BD-201, BD-203 | Every M2 row in §55.5 meets its acceptance class (`fpline gate check --milestone M2`; §51.10). BD-202's calibration and BD-203's rank gate are class `record` (on current evidence the pilot stays unranked, D-21), and GATE-RB-03 and GATE-MKT-01 are class `kill`; GATE-PROG-01 is evaluated and recorded | If there is neither a cited packet (private reader trial) nor a set of counted prospective forecasts, the program is re-scoped before any M3 spending. |
```

**Follow-on edits for the integrator, same pattern.** The acceptance texts of BD-215, BD-223 and BD-231 ("is PASS, or its kill and fallback are recorded") should read "meets its acceptance class (§51.10)". BD-226 is rewritten in R1-cc1-09.

**Confidence:** high. **Category:** correctness.

---


---

<!-- from R1-cc1.md -->
## R1-cc1-02: The licence-rider OPEN understates its scope: M0 itself links rider-carrying siblings

**Sections:** §53 RISK-01, §54.2 OPEN-001, §55.1 (the defaults), BD-001 and Appendix A.6.

**New FACT [read 2026-11-28, local checkouts].**
- **Byte-identical copies.** `cmp` shows that `frankensim/LICENSE` (73 lines; HEAD `b21249bd8`, file last changed in `7115a1b63c` on 2026-10-15) is byte-identical to `LICENSE` in asupersync (HEAD `22b64e628`), frankensqlite, franken_accounting, fastmcp_rust, frankentui and franken_mining.
- **The rider block runs L12–62:**
  - L12: the rider header;
  - L18–22: Restricted Parties;
  - L24–27: no rights;
  - L29–32: no access;
  - L34–39: the definition of "use";
  - L41–44: carry the rider unmodified;
  - L46–49: **automatic termination of all permissions, and destruction of copies, on breach**;
  - L51–56: equitable relief;
  - L58–62: the definition of Affiliate.

**The mitigation does not follow from the plan's own facts.**
- The plan already says the rider is in eight siblings, "so no dependency posture removes the exposure" (§1 Finding 6; MOR C023, C112).
- Yet RISK-01, OPEN-001 and §55.1 each offer "M0–M2 do not depend on frankensim" as the mitigation.
- M0 builds on rider-carrying code: BD-022 runs on asupersync `=0.7.0` and BD-025 on fsqlite.

**OPEN-001's blocked list and date start too late.**
- OPEN-001's Blocks column lists only leaf-spike work, the T1 arms, the validity pool and external submissions.
- Its decision date is "2027-02-26 (before the M1 leaf track and T1)".
- Its question (b), whether development agents from Restricted-Party families may execute or test derived code, arises at BD-001 for asupersync-derived code, not at M1.

**Under the default, an M0 staffed by those families has no permitted path.**
- This plan's passes ran on Claude, Codex and Gemini (§0.6), and R1 itself is staffed by Claude and Codex agents.
- Read as written, the D-12 default ("no covered build, access, tool delivery, test or evaluation by or for a Restricted Party") then leaves such an M0 with no permitted path.
- That collides with "No M0–M5 acceptance waits on an owner decision".

**What the plan must and must not do.** The plan must not interpret the rider (NONGOAL-012), so the fix is procedural:
- move the decision date for (b) to before BD-001;
- widen the Blocks column;
- have BD-001 record the implementing-agent roster;
- cite the whole block, including L46–49, which changes RISK-01's impact: a breach ends every permission, not only the covered use.

**Why this is cheap.** The owner is the licensor, so the decision costs little, and the default path stays feasible: staff those beads with agents outside the Restricted-Party families.

**Locator drift.** Appendix A.6 says L12–55, the Parts say L18–44, and the block actually spans L12–62. I leave I.1 C023 as written, because it is an audited statement.

```diff
-| RISK-01 | **Licence rider.** `frankensim/LICENSE:18–44` grants no rights to Restricted Parties without the licensor's (owner's) express prior written permission, and applies to any covered use from M0 at every venue (D-12). "Use" there includes executing, benchmarking, testing and incorporation into an evaluation harness. Gym evaluation of some external model families, development agents acting for a Restricted Party, and a published leaderboard may all fall inside it (F-B5-09; B2 P10) | H | H | A first request to evaluate or publish scores for an external model family; any run whose operator is or acts for a Restricted Party | OPEN-FSIM-LICENSE (OPEN-001) default: no covered use by or for a Restricted Party without written permission; M0–M2 do not depend on frankensim; the rider carried unmodified; every run manifest names the evaluated model family and operator | Owner, counsel | GATE-SEC-01, GATE-FSIM-LEAF-01, GATE-PROG-01 |
+| RISK-01 | **Licence rider.** `frankensim/LICENSE:18–44` (the rider block runs L12–62 and ends every permission automatically on breach, L46–49) grants no rights to Restricted Parties without the licensor's (owner's) express prior written permission, and applies to any covered use from M0 at every venue (D-12). The same file is byte-identical in asupersync and frankensqlite, which M0 builds on (BD-022, BD-025) [FACT; `cmp` of local checkouts, 2026-11-28]. "Use" there includes executing, benchmarking, testing and incorporation into an evaluation harness. Development agents acting for a Restricted Party on any bead from BD-001, gym evaluation of some external model families, and a published leaderboard may all fall inside it (F-B5-09; B2 P10) | H | H | BD-001 starting with an agent roster that includes a Restricted-Party model family; a first request to evaluate or publish scores for an external model family; any run whose operator is or acts for a Restricted Party | OPEN-FSIM-LICENSE (OPEN-001) default: no covered use by or for a Restricted Party without written permission; BD-001 records the implementing-agent roster (operator and model family) and any permission before the first build; M0–M2's independence from frankensim does not reduce this exposure, because asupersync and fsqlite carry the same rider; the rider carried unmodified; every run manifest names the evaluated model family and operator | Owner, counsel | GATE-SEC-01, GATE-FSIM-LEAF-01, GATE-PROG-01 |
```

```diff
-| **OPEN-001 · OPEN-FSIM-LICENSE** [OPEN-GYM-6; B2 P10; F-B5-09; B5 §12 Q4] | **The licence rider.** `frankensim/LICENSE:18–44` [FACT, read 2026-11-27] defines Restricted Parties as OpenAI, L.L.C., Anthropic, PBC, their affiliates and anyone acting on their behalf. It grants them no rights without the licensor's (owner's) express prior written permission, counts executing, benchmarking, testing and incorporation into an "evaluation harness" as use, and must be carried unmodified. (a) May the gym evaluate models from Restricted-Party families? (b) May development agents from those families execute or test frankensim-derived code under the owner's direction? (c) May any score be published? Is the answer uniform across sibling projects? As licensor the owner may give the permission | Owner, on counsel's advice | No covered use by or for a Restricted Party without prior written permission, from M0 at every venue; M0–M2 do not depend on frankensim; the rider carried unmodified; every run manifest records operator and evaluated model family, and the scorer refuses unrecorded runs | GATE-FSIM-LEAF-01 work by Restricted-Party agents; T1 LLM arms of those families; GATE-GYM-VALIDITY-01's agent pool; any external submission | 2027-02-26 (before the M1 leaf track and T1) |
+| **OPEN-001 · OPEN-FSIM-LICENSE** [OPEN-GYM-6; B2 P10; F-B5-09; B5 §12 Q4] | **The licence rider.** `frankensim/LICENSE:18–44` [FACT, read 2026-11-27] defines Restricted Parties as OpenAI, L.L.C., Anthropic, PBC, their affiliates and anyone acting on their behalf. It grants them no rights without the licensor's (owner's) express prior written permission, counts executing, benchmarking, testing and incorporation into an "evaluation harness" as use, and must be carried unmodified. The full block runs L12–62 and ends every permission automatically on breach (L46–49); the file is byte-identical in asupersync and frankensqlite, which M0 links [FACT, `cmp`, read 2026-11-28]. (a) May the gym evaluate models from Restricted-Party families? (b) May development agents from those families execute or test frankensim-, asupersync- or fsqlite-derived code under the owner's direction? (c) May any score be published? Is the answer uniform across sibling projects? As licensor the owner may give the permission | Owner, on counsel's advice | No covered use by or for a Restricted Party without prior written permission, from M0 at every venue; BD-001 records the implementing-agent roster (operator and model family) and any permission; M0–M2's independence from frankensim does not narrow this, because asupersync and fsqlite carry the same rider; the rider carried unmodified; every run manifest records operator and evaluated model family, and the scorer refuses unrecorded runs | Any bead run by a Restricted-Party-family agent from BD-001 on; GATE-FSIM-LEAF-01 work by Restricted-Party agents; T1 LLM arms of those families; GATE-GYM-VALIDITY-01's agent pool; any external submission | (b) before BD-001; (a) and (c) by 2027-02-26 (before the M1 leaf track and T1) |
```

```diff
-- OPEN-FSIM-LICENSE: from M0, no covered use by or for a Restricted Party without the rights holder's written
-  permission (`frankensim/LICENSE:18–44`); OPEN-RL-TRAINING: frozen arms, evaluation only;
+- OPEN-FSIM-LICENSE: from M0, no covered use by or for a Restricted Party without the rights holder's written
+  permission (`frankensim/LICENSE:18–44`). The identical rider ships in asupersync and frankensqlite, which M0 links,
+  so BD-001 records the implementing-agent roster and any permission; OPEN-RL-TRAINING: frozen arms, evaluation only;
```

```diff
-| BD-001 | Workspace skeleton: Cargo workspace, `rust-toolchain.toml` = `nightly-2026-08-31` (FD-RUST-00), empty `franken-stack.lock` (FMT-LOCK-1, schema 1), `publish = false` on every manifest | task | WP-00 | — | The empty workspace checks clean on both CI lanes | Root bead. The D-32 names (`fpline-*`; binaries `fpline`, `fplined`, `fpline-mcp`, `fpline-tui`, `fpline-scored`) are fixed here, so no later bead renames anything. The bare `fpipe` name belongs to an unrelated crates.io tool. |
+| BD-001 | Workspace skeleton: Cargo workspace, `rust-toolchain.toml` = `nightly-2026-08-31` (FD-RUST-00), empty `franken-stack.lock` (FMT-LOCK-1, schema 1), `publish = false` on every manifest; `docs/delivery/roster.toml` | task | WP-00 | — | The empty workspace checks clean on both CI lanes; `roster.toml` names the operator and model family of every implementing agent, with the OPEN-FSIM-LICENSE permission record for any Restricted-Party family, before the first build (imported into CELL-DEC once it exists) | Root bead. The D-32 names (`fpline-*`; binaries `fpline`, `fplined`, `fpline-mcp`, `fpline-tui`, `fpline-scored`) are fixed here, so no later bead renames anything. The bare `fpipe` name belongs to an unrelated crates.io tool. The roster exists because asupersync and fsqlite carry frankensim's rider byte for byte (RISK-01). |
```

```diff
-| Rider | The suite LICENSE restriction on Restricted Parties (frankensim/LICENSE:12–55) | §45.7 |
+| Rider | The suite LICENSE restriction on Restricted Parties (frankensim/LICENSE:12–62, byte-identical in asupersync, frankensqlite and the other siblings; the Parts cite the operative lines 18–44) | §45.7 |
```

**Confidence:** high that the scope is understated; the remedy itself is the owner's. **Category:** robustness.

---


---

<!-- from R1-cc1.md -->
## R1-cc1-03: The "week-1" harvests sit 13–14 beads deep; add a bootstrap capture bead

**Sections:** §56.4, BD-050, a new BD-232 and §57.6.

**What the plan promises for week 1:**
- §56.4: "WP-05 and WP-07 to WP-09 start in week 1";
- the WP table: "M0 (week 1)";
- "The named RM26-6 accessions are fetched in week 1, because KA-RB-01 needs them at M0";
- BD-052: "from week 1 … Because the feed holds 650 items, a missed week loses filings".

**What the DAG allows.**
- BD-050, the harvest core that every harvester runs through, depends on BD-046 (`fplined`), which needs BD-022, BD-025 and BD-045.
- Its chain is 13 beads: BD-001 → 002 → 003 → 007 → 008 → 012 → 013 → 017 → 018 → 044 → 045 → 046 → 050.
- BD-052, BD-058 and BD-060 sit at depth 14.

**When that puts the first fetch.**
- M0's critical chain is 22 beads in about 13 weeks (December 2026 to 2027-02-26), roughly 4 days per chain step [HYP, uniform pace].
- So the first governed fetch lands around week 7 or 8.
- By the plan's own rule, that loses weeks of eCollection RSS items. It also loses the earliest observations that the D-26 disclosure-time search (GATE-CORE-12's "preregistered source-channel search") needs.

**The fix.** A bootstrap capture with no substrate dependency:
- **Bytes only.** It fetches, hashes and logs, and parses nothing, so the parsers stay sans-I/O.
- **Politeness.** It covers a fixed allow-list under hard per-host budgets, and its log replays under GATE-DATA-03.
- **Retirement.** BD-050 imports and verifies every capture, then the bootstrap stops.

```diff
-WP-05 and WP-07 to WP-09 start in week 1, and WP-06 only if approved, under one politeness governor (GATE-DATA-03).
+WP-05 and WP-07 to WP-09 start in week 1, and WP-06 only if approved, under one politeness governor (GATE-DATA-03).
+The governed harvester (BD-050) sits 13 beads deep, so until it exists BD-232's bootstrap capture holds their week-1
+bytes: the eCollection RSS daily, the two RM26-6 workbooks, the CER files and EIA weekly storage.
```

```diff
-| BD-050 | `fpline-harvest`: request plans and the politeness governor (per-host budgets, robots, backoff), `HarvestRun` receipts, `RawObject`s in CAS | task | WP-05 | BD-024, BD-046, BD-049 | GATE-DATA-03: 0 over-budget requests and 0 disallowed fetches over a 30-day replay | Every week-1 harvester (BD-052, BD-054, BD-058, BD-060, BD-067) runs through this governor. |
+| BD-050 | `fpline-harvest`: request plans and the politeness governor (per-host budgets, robots, backoff), `HarvestRun` receipts, `RawObject`s in CAS | task | WP-05 | BD-024, BD-046, BD-049, BD-232 | GATE-DATA-03: 0 over-budget requests and 0 disallowed fetches over a 30-day replay, BD-232's request log included; every BD-232 capture is imported as a `RawObject` with a `HarvestRun{kind: bootstrap}` receipt and its sha256 verified, after which the bootstrap capture stops | Every week-1 harvester (BD-052, BD-054, BD-058, BD-060, BD-067) runs through this governor. |
+| BD-232 | Week-1 bootstrap capture: a std-only `xtask capture` over a fixed allow-list (the eCollection RSS daily; the RM26-6 NOPR and final workbooks; the §56.4 CER CSVs; EIA weekly storage), each host under a manual terms reading and a hard request budget, writing raw bytes, sha256 and a request log to an append-only directory | task | WP-05 | BD-001 | Runs from week 1; 0 requests outside the allow-list or over budget in its log; nothing is parsed; every object is later verified by BD-050 | BD-050 sits 13 beads deep and the RSS feed holds only 650 items (BD-052), so without this the "week-1" harvests start around week 7–8 [HYP, uniform pace]. It holds bytes only, so parsers stay sans-I/O, and it retires once BD-050 imports its captures. |
```

```diff
-- **Acyclicity.** Every edge points to a lower id, so the order of the tables is already a topological order. Kahn's
-  algorithm consumes all 231 beads, which means there are 0 cycles. The only root is BD-001.
+- **Acyclicity.** Kahn's algorithm consumes every bead, so there are 0 cycles, and the only root is BD-001. In this
+  draft every edge pointed to a lower id. Beads added later (BD-232 onward) can be depended on by lower ids, so the
+  importer orders by Kahn's algorithm, not by table order.
```

**Confidence:** high on the DAG facts. The size of the loss depends on how fast the RSS feed turns over, which the plan itself puts at "a missed week loses filings". **Category:** robustness.

---


---

<!-- from R1-cc1.md -->
## R1-cc1-04: The M2 scored record has no forecaster bead and a calendar GATE-MKT-01 cannot meet

**Sections:** §55.2, §15.9 (Part III), the BD-136 row and §52.3 GATE-MKT-01.

**The gate.** GATE-MKT-01 (✖, M2) needs median CRPS skill above persistence over at least 26 counted weekly storage resolutions, each committed before its storage week starts.

**The calendar.**
- §15.9 schedules "reality-lane registrations on the EIA weekly storage report" at M2.
- The arithmetic assumes [HYP] that the weekly report comes out on the Thursday after the Friday that ends each Saturday-to-Friday storage week. My script then gives these counts of resolutions by Tue 2027-11-30:

  | First counted storage week starts | Resolutions by 2027-11-30 |
  |---|---:|
  | 2027-03-06 | 37 |
  | 2027-05-22 | 26 |
  | 2027-05-29 | 25 |
  | 2027-06-05 | 24 |

- Registering from the start of M2 yields 24 resolutions. Reaching 26 needs the first counted commitment before Sat 2027-05-22, six days before M1 acceptance, with no slack.
- As scheduled, the kill gate therefore fires on the count, not on skill, and one missed week fires it anyway.

**A dependency that serves no purpose.**
- BD-136 registers the Q2 and Q3 3-Q, CER monthly and EIA weekly families. It depends on BD-095, the T-1 nowcast registration that closes M0, which puts it at chain depth 20.
- Nothing in BD-136 uses BD-095's output.
- With BD-038 (the forecast ledger), BD-045 (the CLI) and BD-058 (the CER and EIA harvesters) as its dependencies, its depth falls to 15, so it can start mid-M0 (§57.7 rule 7).
- The Q2 3-Q families must be committed before 2027-04-01.

**No bead builds the forecasters.**
- BD-163 builds only a synthetic `MarketDraw` generator, and BD-094 builds baselines for the T-1 cards only.
- Yet BD-136 registers forecasts and GATE-MKT-01 and GATE-RB-03 score them.
- A "scored forecast record" with no forecaster is unscheduled work on the M2 critical path (BD-193 → BD-204).

**A clock the table omits.** The major Q3 2027 3-Q is due 2027-11-29, one day before M2. The nonmajor Q3 3-Q is due 70 days after quarter end, on 2027-12-09, so it resolves after M2.

**The fix:**
- widen BD-136 to build and freeze the forecasters and their baselines;
- drop the BD-095 edge;
- add the clocks to §55.2;
- make a count shortfall class `record`, not a fired kill. The kill stays for skill.

```diff
-| BD-136 | Register the prospective families: Q2 and Q3 2027 Form 3-Q families before each quarter starts, CER monthly families (Haskett, Emerson I, Border) before each month starts, and EIA weekly storage before each storage week starts | task | WP-13 | BD-095, BD-058 | A resolution counts only after the reviewer verifies an independently timed receipt strictly before both the target period's start and the target's earliest verifiable public disclosure (B7 F67, F75, F76); a 3-Q forecast made mid-quarter or a weekly one made after its week starts is a nowcast, reported and never counted | Major companies' Q2 2027 3-Q filings are due 2027-08-30 and Q3's 2027-11-29 (260.300(b)(2)(vii), 385.2007(a)(2)). Monthly and weekly families give the M2 record enough counted resolutions (F-B5-10; GATE-RQ-01). |
+| BD-136 | Build, freeze and register the prospective forecasters: Hub's EIA weekly storage-change forecaster, the CER monthly forecasters (Haskett, Emerson I, Border) and the Q2 and Q3 2027 Form 3-Q forecasters, each with persistence and climatology baselines registered under the same hash; register Q2 and Q3 2027 Form 3-Q families before each quarter starts, CER monthly families before each month starts, and EIA weekly storage before each storage week starts | task | WP-13 | BD-038, BD-045, BD-058 | Each forecaster's code and parameters are frozen by digest before its first registration; the Q2 3-Q commitments precede 2027-04-01 and the first counted EIA weekly commitment precedes the storage week starting Sat 2027-05-22 at the latest (target: March 2027); a resolution counts only after the reviewer verifies an independently timed receipt strictly before both the target period's start and the target's earliest verifiable public disclosure (B7 F67, F75, F76); a 3-Q forecast made mid-quarter or a weekly one made after its week starts is a nowcast, reported and never counted | Major companies' Q2 2027 3-Q filings are due 2027-08-30 and Q3's 2027-11-29 (260.300(b)(2)(vii), 385.2007(a)(2)). Monthly and weekly families give the M2 record enough counted resolutions (F-B5-10; GATE-RQ-01). Nothing here uses the T-1 set, so the bead does not wait on BD-095; §57.7 rule 7 lets it start in M0 (chain depth 15 instead of 20). |
```

```diff
-| M1 | Mar – May 2027 | 4–6 | Fri 2027-05-28 | Form 2 and Form 6 for 2026 are due April 18, a Sunday, so the deadline is Mon 2027-04-19 (18 CFR 260.1(b)(2), 357.2(b)(2), 385.2007(a)(2)). T-2 review in May |
-| M2 | Jun – Nov 2027 | 7–12 | Tue 2027-11-30 (program gate) | Q1 2027 major 3-Q due Tue 2027-06-01 (day 60 is a Sunday; 31 May is Memorial Day). Q1 6-Q due 2027-06-09. 1 July 2027 index ceilings. Q2 3-Q due 2027-08-30 and 6-Q 2027-09-08. Q3 3-Q due 2027-11-29 |
+| M1 | Mar – May 2027 | 4–6 | Fri 2027-05-28 | Form 2 and Form 6 for 2026 are due April 18, a Sunday, so the deadline is Mon 2027-04-19 (18 CFR 260.1(b)(2), 357.2(b)(2), 385.2007(a)(2)). T-2 review in May. Q2 2027 3-Q families committed before Thu 2027-04-01. GATE-MKT-01's ≥ 26 counted weekly resolutions by M2 need the first counted EIA weekly commitment before the storage week starting Sat 2027-05-22 [HYP; assumes the report is released on the Thursday after each Friday week-end], so BD-136 registers from M0 |
+| M2 | Jun – Nov 2027 | 7–12 | Tue 2027-11-30 (program gate) | Q1 2027 major 3-Q due Tue 2027-06-01 (day 60 is a Sunday; 31 May is Memorial Day). Q1 6-Q due 2027-06-09. 1 July 2027 index ceilings. Q2 3-Q due 2027-08-30 and 6-Q 2027-09-08. Q3 3-Q due 2027-11-29, one day before acceptance; the nonmajor Q3 3-Q (due 2027-12-09) resolves after M2 |
```

```diff
-| GATE-MKT-01 | §15 | R · Hub forecast skill | EIA weekly storage change; a CER daily series that passes D-14's persistence test (C-18) | Median CRPS skill > 0 vs persistence over ≥ 26 weekly resolutions; planted controls fail | M2 | ✖ Hub is a scenario generator only |
+| GATE-MKT-01 | §15 | R · Hub forecast skill | EIA weekly storage change; a CER daily series that passes D-14's persistence test (C-18) | Median CRPS skill > 0 vs persistence over ≥ 26 counted weekly resolutions; planted controls fail. With fewer than 26 counted resolutions the row is class `record` (§51.10) and is evaluated at the 26th; a count shortfall never fires the kill | M2 | ✖ Hub is a scenario generator only |
```

```diff
-| M1 | the `MarketDraw` schema and a stationary price-path generator for the first playable synthetic company |
-| M2 | RegCo's market axis: ≥ 3 structurally distinct generators; reality-lane registrations on the EIA weekly storage report and the qualified CER daily series |
+| M1 | the `MarketDraw` schema and a stationary price-path generator for the first playable synthetic company; the frozen reality-lane forecasters and their first counted registrations (BD-136, from M0) |
+| M2 | RegCo's market axis: ≥ 3 structurally distinct generators; scored reality-lane registrations on the EIA weekly storage report and the qualified CER daily series, continuing from M1 |
```

**Confidence:** high. The one HYP is the release weekday, and a Wednesday release only moves the cut-off by a day. **Category:** correctness.

---


---

<!-- from R1-cc1.md -->
## R1-cc1-05: Install the binding out-of-family review of D-21 and D-24 as a gate; carry B7's "not converged" label

**Sections:** §52.3 (the gym rows), §53 (a new RISK-61), §55.5's BD-202 row, the BD-202 epic and Appendix B.7.

**What the spine binds** (`planning/PLAN_SPINE.md:276–281`):
- D-21 and D-24 are "*frozen but not converged*";
- "An independent statistician-style review of D-21 and D-24 must run before M2. It is out of family, and its exact fixes are re-audited by a further family before adoption. Its result is recorded as a gate record."

**What the plan carries.**
- No gate id, bead or risk anywhere in the plan carries this. A grep for "statistician", "out-of-family" and the convergence label finds nothing.
- Appendix B.7 reports "VERIFIED: no critical or high" and the FINAL installation, but omits B7's DRIFT-CHECK finding:
  - B7 never had the two trivial rounds the method requires;
  - 13 of the 16 high findings in rounds 4–8 came from the previous round's fixes;
  - 17 of the 36 critical or high findings sit in D-21 and D-24.
- The risk register's nearest rows are RISK-45 ("nothing ranks") and RISK-47 (token cost).

**Consequence.** M2 can be accepted with no review record, and nothing stops BD-202 freezing the release rule before the review lands.

**The fix.** A gate recorded before BD-202 freezes the rule. Folding it into BD-202 avoids adding an id below BD-202. Round R1's `agy1-stats` assignment is a natural first input, so the record can be written as soon as BD-097 exists.

```diff
 | GATE-GYM-AUDIT-01 | §32 | K · conduct audit (D-23) | Penalty farmer, withholder, misreporter; an honest operator | Violators fail 100%; honest operator passes ≥ 99%; a predicate is retired if the honest arm fails > 1% | M2 | Context rules unscored |
+| GATE-GYM-STATREV-01 | §33, §34 | R · out-of-family review of D-21 and D-24 (PLAN_SPINE B7 status: frozen, not converged) | A statistician-style review by a model family other than that of the reviewed text's last author, with simulated counterexample searches for each proposed fix; its exact fixes re-audited by a further family before adoption | Every critical or high finding is either fixed by an adopted, re-audited amendment or carried as a named OPEN that states its effect on publication; the record cites both audits | M2, recorded before BD-202 freezes the release rule | ✖ No published rank or G interval at M2; claims stay inside the registered generator family |
```

```diff
-| BD-202 | OPEN-GYM-STAT-1 calibration | The full release rule is calibrated under common cell shocks and the shared exogenous run panel before any published rank; until then claims stay inside the registered generator family |
+| BD-202 | GATE-GYM-STATREV-01, then OPEN-GYM-STAT-1 calibration | The out-of-family review of D-21 and D-24 is recorded and its adopted fixes re-audited by a further family; then the full release rule is calibrated under common cell shocks and the shared exogenous run panel before any published rank; until then claims stay inside the registered generator family |
```

```diff
-| BD-202 | Calibrate the full release rule under common cell shocks and the shared exogenous run panel (OPEN-GYM-STAT-1) | epic | WP-21 | BD-187, BD-191 | Before any published rank, the full release rule (rule 3's locked mask, the both-run cell intersection with zero reverse votes, every pair a published total order implies, Panel W for ≥ 4 arms, and αᵢ = α/[i(i+1)] spending) is simulated on the registered generator family with common cell shocks and the shared exogenous run panel. Its simulated false-publication rate, with a Clopper–Pearson upper bound, is at or below each release's αᵢ; otherwise the rule is tightened and re-frozen before any confirmation seed is drawn; detailed logging | KILL-RLPIPE and BD-203 publish no rank until this closes, and claims stay confined to the registered generator family (B7 v8, OPEN-GYM-STAT-1). Calibration draws no confirmation seed and opens no confirmation result. |
+| BD-202 | Record the out-of-family review of D-21 and D-24 (GATE-GYM-STATREV-01; PLAN_SPINE B7 status), then calibrate the full release rule under common cell shocks and the shared exogenous run panel (OPEN-GYM-STAT-1) | epic | WP-21 | BD-187, BD-191 | GATE-GYM-STATREV-01 is recorded, and its adopted fixes are in the frozen rule before calibration starts. Before any published rank, the full release rule (rule 3's locked mask, the both-run cell intersection with zero reverse votes, every pair a published total order implies, Panel W for ≥ 4 arms, and αᵢ = α/[i(i+1)] spending) is simulated on the registered generator family with common cell shocks and the shared exogenous run panel. Its simulated false-publication rate, with a Clopper–Pearson upper bound, is at or below each release's αᵢ; otherwise the rule is tightened and re-frozen before any confirmation seed is drawn; detailed logging | KILL-RLPIPE and BD-203 publish no rank until this closes, and claims stay confined to the registered generator family (B7 v8, OPEN-GYM-STAT-1). Calibration draws no confirmation seed and opens no confirmation result. The review can run as early as M0 (round R1's `agy1-stats` is a candidate input); its record is written once BD-097 exists. |
```

```diff
+| RISK-61 | **Unconverged release statistics.** B7 stopped at its round cap without two trivial fresh-eyes rounds; 13 of its 16 high findings in rounds 4–8 came from the previous round's fixes, and 17 of 36 critical or high findings sit in D-21 and D-24 (PLAN_SPINE B7 status, DRIFT-CHECK) | M | H | A published rank, G interval or KILL-RLPIPE verdict that cites D-21 or D-24 before GATE-GYM-STATREV-01 and BD-202 close | D-21 and D-24 frozen, not converged: no published rank or G until the out-of-family review is recorded and OPEN-GYM-STAT-1 closes (BD-202) | Lead; out-of-family reviewer | GATE-GYM-STATREV-01, KILL-RLPIPE, GATE-GYM-VALIDITY-01 |
 
 **Top five** by L × I. These are the five H/H rows; within that tier, order is by how early and how broadly they
```

```diff
 target-period-start or resolving-vintage rules. The gym-statistics residue is `OPEN-GYM-STAT-1`.
+
+**Convergence label [FACT; PLAN_SPINE B7 status, DRIFT-CHECK].** B7 stopped at its round cap and did not converge
+under the Brenner method, which needs two consecutive trivial fresh-eyes rounds; round 9 verified fixes only. 13 of the
+16 high findings in rounds 4–8 came from the previous round's fixes, and 17 of 36 critical or high findings sit in
+D-21 and D-24. D-21 and D-24 are therefore frozen, not converged: no published rank or G interval relies on them
+until BD-202 closes, and an out-of-family statistics review is recorded before M2 (GATE-GYM-STATREV-01).
```

```diff
-| Gym statistics (`OPEN-GYM-STAT-1`) | Calibrate the full D-21 release rule under common cell shocks and the shared exogenous panel before any published rank | plan, M2 |
+| Gym statistics (`OPEN-GYM-STAT-1`) | Record the out-of-family D-21/D-24 review (GATE-GYM-STATREV-01), then calibrate the full D-21 release rule under common cell shocks and the shared exogenous panel before any published rank | plan and an out-of-family reviewer, before M2 |
```

**Confidence:** high. **Category:** correctness.

---


---

<!-- from R1-cc1.md -->
## R1-cc1-06: BD-042, the logging harness every test cites, has no dependents

**Sections:** §57.1, §57.2, §57.6, §57.7 and BD-042.

**What the plan says.**
- §57.1: "Every test bead's acceptance includes 'detailed logging' in the sense of §57.2".
- §57.2: "A record that lacks a field fails the harness (BD-042)".
- BD-042's note: "Every 'detailed logging' acceptance in this section refers to this contract".

**What the DAG does.**
- BD-042 is one of only five sinks (BD-042, BD-056, BD-070, BD-071, BD-231), and it lies outside BD-107's closure.
- None of the 54 test beads, and none of the 59 rows that mention "detailed logging", has BD-042 as an ancestor.
- So tests close under rule 1 ("a test-log digest under §57.2") before the validator exists. The §57.2 guarantee, that the offline verifier can rerun any claim from its log, goes unenforced through M0.

**The fix and its cost.**
- My script adds a BD-042 edge to the 52 test and logging beads numbered above BD-042, plus BD-107: 53 edges, 620 in total.
- The longest chain stays at 44 and BD-107's depth at 22. Closure sizes rise by one (99 → 100, 173 → 174, 192 → 193).
- Six test beads are numbered below BD-042 (BD-010, BD-021, BD-030, BD-031, BD-039, BD-040). BD-042's acceptance re-validates their logs instead.
- The edge counts interact with R1-cc1-03 and R1-cc1-04, so the integrator should recompute §57.6 once.

```diff
 8. **Dropped beads.** A dropped bead closes as "superseded by BD-nnn" or "won't do", with a reason. It is never
    deleted.
+9. **The logging harness comes first.** Every test bead, and every bead whose acceptance says "detailed logging",
+   depends on BD-042; the importer adds the edge where a row omits it (52 beads above BD-042), and BD-107 depends on
+   BD-042. The six test beads numbered below it (BD-010, BD-021, BD-030, BD-031, BD-039, BD-040) re-run their logs
+   through the harness as part of BD-042's acceptance.
```

```diff
-| BD-042 | E2E harness and the §57.2 log contract (NDJSON per step, stored in CAS, cited by the gate record) | task | WP-30 | BD-041, BD-029 | A sample script emits conforming records; a record missing a field fails the harness | Every "detailed logging" acceptance in this section refers to this contract. |
+| BD-042 | E2E harness and the §57.2 log contract (NDJSON per step, stored in CAS, cited by the gate record) | task | WP-30 | BD-041, BD-029 | A sample script emits conforming records; a record missing a field fails the harness; the logs of BD-010, BD-021, BD-030, BD-031, BD-039 and BD-040 re-validate under it | Every "detailed logging" acceptance in this section refers to this contract, so every test and detailed-logging bead depends on this one (§57.7 rule 9). Before rule 9 it had no dependents and sat outside BD-107's closure. |
```

```diff
-- **Edges.** There are 567 dependency edges and no unknown references.
+- **Edges.** The rows hold 567 dependency edges and no unknown references. §57.7 rule 9 adds 53 BD-042 edges at
+  import (620 in total), which leave the longest chain at 44 and BD-107's depth at 22 [planning quickie, single run].
```

**Confidence:** high. **Category:** correctness.

---


---

<!-- from R1-cc1.md -->
## R1-cc1-08: Owner-dependent gates still sit in M3 acceptance, against D-12

**Sections:** §51.4 (oracle class 5), §51.11, §52.3 (GATE-GIRTH-KAT-01, KA-MEAS-04 and GATE-SCHED-03) and §55.1.

**The rule.** FINAL D-12: "No M0–M5 acceptance waits on an owner decision". §55.1 adds that `fpline open list --owner --blocking Mn` "is empty for M0–M5".

**Four places where it is not:**
- **GATE-GIRTH-KAT-01: "M3 (needs OPEN-SAFE-2)".** The owner must buy the IBR standards text. The default is "Published-paper cards; `StandardConformance` withheld". This is not a kill gate, so under §51.10 its fallback does not close the row.
- **KA-MEAS-04 (M3).** It needs the "MPMS licence: OPEN-FLU-3", an owner item, and §55.6 lists it under BD-212 for M3 acceptance.
- **GATE-SCHED-03 (M3).** It reads "an archival fixture collected only under OPEN-EBB-HARVEST". The default is no collection, so no input exists.
- **OPEN-017 (OPEN-HYD-6) is labelled "owner queue, blocking M3"** at §51.4 row 5 and §51.11, and in Part III (lines 2780, 3764, 3799), Part V (11987) and Part VI (13321). Yet its own §54.2 row says the default needs no approval, since the manufactured equivalents "pass these gates without approval".

**The fix.**
- Use class `cond:<OPEN-id>` (R1-cc1-01): under the default the row is `record` and its named fallback ships; once the owner decides, the row becomes `pass`.
- Replace "blocking M3" with "decision wanted by M3; non-blocking under its default". The same text edit applies to the five lines in other Parts listed above.

```diff
-| 5 | GasLib | GasLib-40, -134 and -582, with published solutions where they exist (OPEN-HYD-4) [D_B7 FINAL D-14; P3a §13.19] | Steady network feasibility and agreement; SYS-HYD-1 | CC BY 3.0 (gaslib.zib.de) is evidence for the owner, but FINAL D-14 binds: GasLib enters only under owner-approved terms (OPEN-017, owner queue, blocking M3); until then the manufactured network alone | GATE-PHYS-VER; KA-SUB-11 |
+| 5 | GasLib | GasLib-40, -134 and -582, with published solutions where they exist (OPEN-HYD-4) [D_B7 FINAL D-14; P3a §13.19] | Steady network feasibility and agreement; SYS-HYD-1 | CC BY 3.0 (gaslib.zib.de) is evidence for the owner, but FINAL D-14 binds: GasLib enters only under owner-approved terms (OPEN-017, owner queue, decision wanted by M3; non-blocking, because the manufactured equivalents pass the same gates); until then the manufactured network alone | GATE-PHYS-VER; KA-SUB-11 |
```

```diff
-**Open items.** OPEN-017 (GasLib terms; owner queue, blocking M3); OPEN-020 (the INV-COUP- area).
+**Open items.** OPEN-017 (GasLib terms; owner queue, decision wanted by M3, non-blocking under its default); OPEN-020
+(the INV-COUP- area).
```

```diff
-| GATE-GIRTH-KAT-01 [GATE-GIRTH-KAT] | §22 | K · burst cards vs published examples | Modified and original B31G, RSTRENG, DNV-RP-F101 worked examples | Exact to published precision | M3 (needs OPEN-SAFE-2) | Published-paper formulas; `StandardConformance` withheld |
+| GATE-GIRTH-KAT-01 [GATE-GIRTH-KAT] | §22 | K · burst cards vs published examples | Modified and original B31G, RSTRENG, DNV-RP-F101 worked examples | Exact to published precision | M3, class `cond:OPEN-SAFE-2` (under the default: `record`, fallback shipped) | Published-paper formulas; `StandardConformance` withheld |
```

```diff
-| KA-MEAS-04 | §14 | K · AGA 7 base conversion; liquids GSV and NSV | Hand cases (MPMS licence: OPEN-FLU-3) | Exact | M3 | Liquids correction refuses |
+| KA-MEAS-04 | §14 | K · AGA 7 base conversion; liquids GSV and NSV | Hand cases (MPMS licence: OPEN-FLU-3) | Exact | M3: the AGA 7 half `pass`; the liquids half class `cond:OPEN-FLU-3` | Liquids correction refuses |
```

```diff
-| GATE-SCHED-03 | §17 | R · schedule replay | 90 days of GTN EBB scheduled quantities, an archival fixture collected only under OPEN-EBB-HARVEST (MOR C008/C093) | ≥ 95% of point-cycles match; mismatches classified | M3 | Automaton recalibrated to tariff text |
+| GATE-SCHED-03 | §17 | R · schedule replay | 90 days of GTN EBB scheduled quantities, an archival fixture collected only under OPEN-EBB-HARVEST (MOR C008/C093) | ≥ 95% of point-cycles match; mismatches classified | M3, class `cond:OPEN-EBB-HARVEST` (no archive exists under the default) | Automaton recalibrated to tariff text |
```

```diff
-shows the queue, and it is empty for M0–M5. The defaults this Part relies on:
+shows the queue, and it is empty for M0–M5. A gate that needs an owner item is class `cond:<OPEN-id>` (§51.10), so
+the default's fallback, not the decision, closes the row. The defaults this Part relies on:
```

**Confidence:** high. **Category:** correctness.

---


---

<!-- from R1-cc1.md -->
## R1-cc1-09: The M3–M6 closures contain beads that cannot close under their defaults (BD-225, BD-214)

**Sections:** BD-226, BD-214, §52.3 (GATE-FA-02 and -03), §55.10 and §57.6.

**BD-225 blocks M5.**
- BD-226, the M5 acceptance record, depends on BD-225, the operator lane, which runs "only with owner approval". Under the default "no lane starts".
- BD-226's note says "With no partner, M5 closes on BD-224 alone". Rule 2 ("No bead closes over an open blocker") forbids that, unless BD-225 is dropped as "won't do", which defeats its purpose.
- §55.10 states "No WP-28 bead in any acceptance closure". My script shows that is false for BD-226 and BD-231.
- §57.6's mechanical firewall check for BD-215 onward omits WP-28, so it would not catch this.

**BD-214 makes M3 and M4 wait on FA.**
- The closures of BD-215 (M3) and BD-223 (M4, through BD-220 → BD-214) contain BD-214, the certified FA bridge, plus BD-145 and BD-196.
- §55.5 describes BD-196 as "outside the closure".
- FA's move to asupersync 0.7.0 "waits on an unscheduled fastmcp_rust release" (OPEN-DLV-10).
- GATE-FA-02 and -03 are not kill gates, so M3 and M4 wait on a sibling with no date. That contradicts Appendix F: "no milestone waits on a sibling".

**The fix:**
- BD-226 drops the BD-225 edge and cites the lane's status instead.
- GATE-FA-02 and -03 become kill gates with explicit fallbacks, so BD-214 closes either way.
- §57.6 extends the WP-28 check to every closure.

```diff
-| BD-226 | GATE-DLV-05: the M5 acceptance record | epic | WP-30 | BD-224, BD-225 | Every M5 gate in §55.8 is PASS, or the no-partner fallback is recorded | With no partner, M5 closes on BD-224 alone and the ops layer stays ModelledUncalibrated (D-35). |
+| BD-226 | GATE-DLV-05: the M5 acceptance record | epic | WP-30 | BD-224 | Every M5 row in §55.8 meets its acceptance class (§51.10); the operator lane is class `cond:OPEN-OPERATOR-SHADOW`: BD-225's records if a partner was approved, else the no-partner fallback recorded | With no partner, M5 closes on BD-224 alone and the ops layer stays ModelledUncalibrated (D-35). BD-225 waits on the owner, so it is not a blocker and sits in no acceptance closure (§55.10). |
```

```diff
-| BD-214 | The FA bridge: certified evaluation episodes; GATE-FA-02 and -03 | epic | WP-18 | BD-197, BD-145, BD-196 | Shadow and FA agree on 50 sampled episodes per FA pin bump; a 10-year certified RegCo episode stays within 2,500 entries and 1 hour | The 2,500-entry cap rests on debug-build constants [HYP] until a release-build fit (MOR C010; OPEN-SUB-10). |
+| BD-214 | The FA bridge: certified evaluation episodes; GATE-FA-02 and -03 | epic | WP-18 | BD-197, BD-145, BD-196 | Shadow and FA agree on 50 sampled episodes per FA pin bump; a 10-year certified RegCo episode stays within 2,500 entries and 1 hour. If FA is not reachable on asupersync 0.7.0 at the M3 planning round (OPEN-DLV-10), GATE-FA-02 and -03 fire and their fallbacks are recorded, and the bead closes on that record | The 2,500-entry cap rests on debug-build constants [HYP] until a release-build fit (MOR C010; OPEN-SUB-10). FA's alignment has no date, so neither M3 nor M4 (BD-220) may wait on it. |
```

```diff
-| GATE-FA-02 | §25 | P · shadow vs FA | 50 sampled episodes per FA pin bump | Differential conformance | M3 onward | FA bump refused |
-| GATE-FA-03 | §25 | F · certified-episode size | A 10-year certified RegCo episode | ≤ 2,500 entries per certified episode [HYP, C010]; the one-hour figure measured on a release build (C-26) | M3 | Period summaries only |
+| GATE-FA-02 | §25 | P · shadow vs FA | 50 sampled episodes per FA pin bump | Differential conformance | M3 onward | ✖ FA bump refused; if FA is unreachable, the shadow executor stays the books and no certified-episode claim is made (D-30) |
+| GATE-FA-03 | §25 | F · certified-episode size | A 10-year certified RegCo episode | ≤ 2,500 entries per certified episode [HYP, C010]; the one-hour figure measured on a release build (C-26) | M3 | ✖ Period summaries only |
```

```diff
   posture request), no BD-170 (the leaf spike) and no bead from M3 or later. The closures of BD-215, BD-223, BD-226
-  and BD-231 contain no WP-06 bead, BD-056 or BD-067. This is §55.10's firewall, checked mechanically.
+  and BD-231 contain no WP-06 or WP-28 bead, BD-056 or BD-067, and reach WP-18 only through BD-214, whose kill
+  fallback lets it close without FA. This is §55.10's firewall, checked mechanically.
```

**Confidence:** high on the defect; medium on the exact fallback wording. **Category:** correctness.

---


---

<!-- from R1-cc1.md -->
## R1-cc1-12: Make "implementable from its row" true: generated context packs and an in-repo resolution check

**Sections:** §57.1 and §57.6.

**The promise.** §57.1: "A bead must be implementable from its row and the files it names, without reading this plan."

**What a fresh implementer actually gets.** My script over the rows found:
- 65 bead rows that cite a plan section;
- seven acceptances that are only a pointer ("As §…": BD-193, BD-203, BD-206, BD-210, BD-211, BD-219, BD-228);
- 55 acceptances that cite gate ids whose thresholds live only in §52.3;
- 100 notes that cite B-pass, F-, MOR or P-draft ids. Some of those resolve only to `~/brennerbot_sessions/…`, outside the repository (§0.6).

`registries/` does not exist yet; only `planning/REGISTRIES.md` does. So an implementer with Part VIII alone cannot resolve "GATE-TRF-01" or "F68".

**The fix.** The importer attaches a generated context pack to each issue and refuses ids that do not resolve in the repository. `gates.toml` is generated from §52.3 by script, which `plan_lint` already parses.

```diff
 - **Notes.** The reason for the bead and the context it needs to stand alone. A bead must be implementable from its
   row and the files it names, without reading this plan.
+  The importer makes this mechanical (§57.6 step 4). Each issue carries a generated context pack that holds:
+  - the `gates.toml` row, generated from §52.3, for every gate id the row cites;
+  - the FINAL §D entry and change-log row behind every D- and F-id;
+  - the REGISTRIES row for every refusal code, verb and crate it names;
+  - §57.2.
```

```diff
 3. Recompute the seven acceptance closures and confirm that they still meet the rules above.
+4. Resolve every id in every row (gate, §D, F-, MOR C-, E-, B-pass id, P-draft line) to a file in the repository. An
+   id that resolves only to a session workspace outside the repository (for example `~/brennerbot_sessions/`) fails
+   the import until its evidence is copied, or pinned by digest, under `planning/evidence/`.
```

**Confidence:** medium. **Category:** ergonomics.

---


---

<!-- from R1-cc1.md -->
## R1-cc1-13: M6 has no gate showing the company gym runs a company end to end

**Sections:** §55.9, §52.3 and BD-227.

**The goal.** The owner wants agents that "manage entire pipeline companies and assets end to end".

**What M6 acceptance holds:**
- walls (GATE-CORE-05);
- KILL-RLPIPE, which on current evidence is expected to fire, leaving "the deterministic baselines … the product";
- a static check (KILL-LIVE-CR);
- donations;
- a human gate that does not run under its default.

None of them shows that an agent can operate TRK-CEO-01 end to end through the verbs. The closest gate is M2's GATE-ROBOT-01 (18 of 20 workbench tasks). So M6 could close with an end-to-end gym that no agent has ever completed.

**The fix.** One completion gate that reports and never ranks, so it adds no D-21 burden.

```diff
 | BD-227 | GATE-GYM-HUMAN-01 | Does not run under the OPEN-GYM-HUMANS default (none) |
+| BD-227 | GATE-CEO-E2E-01 | A fresh agent with only `fpline robot-docs`, `questions.toml` and the OrgSpec runs one 10-year, two-system TRK-CEO-01 campaign end to end through the verb registry: every D-41 decision family produces at least one DecisionRecord with DoNothing and its LegalityCheck; the O tier is delegated (D-22); books close every period (GATE-CLOSE-01); 0 authority writes outside Sim; `fpline gym verify` re-derives every column. Reported against N-SCRIPT and N-LP, never ranked |
```

```diff
 | GATE-GYM-REPLAY-01 | §35 | K · replay | Every rank-feeding bundle | 100% re-derive exactly in C0 and within C1 | Every release | Rank void (`FPLINE-REF-614`) |
+| GATE-CEO-E2E-01 | §37, §55.9 | K · end-to-end company run (the owner's goal) | One 10-year, two-system TRK-CEO-01 campaign by a fresh agent with only `robot-docs`, `questions.toml` and the OrgSpec | Every D-41 family exercised with DoNothing and LegalityCheck; books close every period; 0 authority writes outside Sim; `gym verify` re-derives every column; reported, never ranked | M6 | ✖ The M6 claim narrows to the workbench plus RegCo; TRK-CEO-01 ships as an annex |
```

```diff
-| BD-227 | The end-to-end company gym: `TRK-CEO-01` with function-scoped principals under OrgSpec; multi-system campaigns; GATE-CORE-05 at company scale (alias GATE-GYM-WALL-01) | epic | WP-29 | BD-226, BD-157 | Campaigns checkpoint and resume across runs; walls hold under the seeded wall-bait battery; `org check` passes at company scale | D-22. GATE-GYM-HUMAN-01 does not run under the OPEN-GYM-HUMANS default (none). |
+| BD-227 | The end-to-end company gym: `TRK-CEO-01` with function-scoped principals under OrgSpec; multi-system campaigns; GATE-CORE-05 at company scale (alias GATE-GYM-WALL-01); GATE-CEO-E2E-01 | epic | WP-29 | BD-226, BD-157 | Campaigns checkpoint and resume across runs; walls hold under the seeded wall-bait battery; `org check` passes at company scale; GATE-CEO-E2E-01 recorded | D-22. GATE-GYM-HUMAN-01 does not run under the OPEN-GYM-HUMANS default (none). GATE-CEO-E2E-01 is the only M6 gate that checks the deliverable does what M6 says. |
```

**Confidence:** medium. **Category:** feature.

---


---

<!-- from R1-cc1.md -->
## R1-cc1-15: BD-123 puts a lead item in the owner queue; OPEN-VIKING-HEAT has no bead

**Sections:** BD-123, §54.3 OPEN-016 and Appendix B.7.

**The contradiction.**
- BD-123's notes end "the roster sits in the §54 owner queue".
- But the item it closes, OPEN-024 (OPEN-SYS-GAS-2-FALLBACK), has the lead as its owner ("Lead, §50"), and B.7's live-thread table lists it as "plan, M1".
- BD-123 is in BD-184's closure, so placing it in the owner queue would make M1 wait on the owner, against D-12.

**A second Viking item with no bead.** OPEN-016 (OPEN-VIKING-HEAT) has no bead, and its date (M3) disagrees with B.7 ("plan, M1").

```diff
-| BD-123 | Freeze the SYS-GAS-2 fallback roster (OPEN-SYS-GAS-2-FALLBACK; B7 F73, F78) | task | WP-12 | BD-087, BD-059 | Before any fallback result is opened, a ranked candidate roster, its tie-break and its holdout and forecast windows are frozen as a nonce-blinded digest with a receipt from an authority pinned before registration (GATE-CORE-12), and logged. Each candidate names its boundary, forecast-headroom and station-fuel contracts (GATE-SYS-01 rules 1 and 2): every null fails in ≥ 2 of 3 holdout years, which may differ by null, and the candidate passes two and beats the best null by the preregistered paired margin on a valid full panel; detailed logging | The triggers are fixed: Viking's heat test fails (OPEN-VIKING-HEAT), or forward harvest is unavailable for 12 months. Only the first roster candidate passing all three contracts is promoted; with no frozen roster or no passing candidate the slot is recorded unfilled after the trigger, and the manufactured M3 path continues on SYS-HYD-1. P6's first-systems table has no successor ranking (B7 F73), so this bead builds one from public data only; the roster sits in the §54 owner queue. |
+| BD-123 | Freeze the SYS-GAS-2 fallback roster (OPEN-SYS-GAS-2-FALLBACK; B7 F73, F78), then attempt the Viking heat-basis bound (OPEN-VIKING-HEAT) | task | WP-12 | BD-087, BD-059 | Before any fallback result is opened, a ranked candidate roster, its tie-break and its holdout and forecast windows are frozen as a nonce-blinded digest with a receipt from an authority pinned before registration (GATE-CORE-12), and logged. Each candidate names its boundary, forecast-headroom and station-fuel contracts (GATE-SYS-01 rules 1 and 2): every null fails in ≥ 2 of 3 holdout years, which may differ by null, and the candidate passes two and beats the best null by the preregistered paired margin on a valid full panel. After the roster's receipt, a heat-basis bound from keyless public sources already harvested (CER and FERC filings, §50.3) is attempted and recorded, with no EBB collection beyond the D-12 default, so BD-184's EBB firewall still holds; detailed logging | The triggers are fixed: Viking's heat test fails (OPEN-VIKING-HEAT), or forward harvest is unavailable for 12 months. Only the first roster candidate passing all three contracts is promoted; with no frozen roster or no passing candidate the slot is recorded unfilled after the trigger, and the manufactured M3 path continues on SYS-HYD-1. P6's first-systems table has no successor ranking (B7 F73), so this bead builds one from public data only. The roster is the lead's item OPEN-024 (§54.3), not an owner-queue item, so the bead waits on no owner decision (D-12). |
```

```diff
-| OPEN-016 [OPEN-VIKING-HEAT] | Viking's heat-content basis. Is 37.500 GJ/10³m³ the issuer's basis, and is the 0.66 pp margin in 2025 Q1 (a 0.82% adverse correction) above its uncertainty? | §50 | An independently bounded matched heat basis (D-14) | Viking provisional; energy parity held; volumetric forecast and fuel lanes proceed on CER Emerson I and FERC filings | M3 |
+| OPEN-016 [OPEN-VIKING-HEAT] | Viking's heat-content basis. Is 37.500 GJ/10³m³ the issuer's basis, and is the 0.66 pp margin in 2025 Q1 (a 0.82% adverse correction) above its uncertainty? | §50 | An independently bounded matched heat basis (D-14), attempted in BD-123 after the fallback roster is receipted | Viking provisional; energy parity held; volumetric forecast and fuel lanes proceed on CER Emerson I and FERC filings | M1 attempt (BD-123; B.7 "plan, M1"); M3 decision |
```

**Confidence:** high. **Category:** correctness.

---


---

<!-- from R1-cc1.md -->
## R1-cc1-17: BD-130 → BD-118 makes the synthetic company wait on KA-RB-05, against D-39

**Sections:** BD-130.

**What BD-130 needs.** BD-130 (`ChallengePacket`) depends on BD-118, the KA-RB-05 real-data oracle. Its acceptance only needs the oracle's status ("renders `screen-only` with its gate status until the row oracle and GATE-TRF-COS pass"), not its pass.

**Who inherits the risk.**
- BD-171 (synthetic company v0), BD-173, BD-179 and BD-182 all depend on BD-130.
- So the gym's M1 path inherits KA-RB-05's recovery risk: recovering B3's dataset-45 export, or else building at least 44 official filer-years in a separate implementation.
- FINAL D-39: "Development fixtures and the playable synthetic company can use explicitly synthetic parameters while real-data assurance is pending."

**Why the edge costs nothing to remove.** BD-118 does not bind today (depth 17 against BD-142's 20, by script), and BD-184 still depends on BD-118 directly.

```diff
-| BD-130 | `ChallengePacket` (`pkt_`): the five states, evidence chains, the wording lint (INV-RB-02), the RateBasis join (INV-RB-05) and the export guard (INV-RB-09) | task | WP-14 | BD-128, BD-037, BD-081, BD-084, BD-118, BD-019 | No packet text contains "over-earning", "violation" or "unjust"; an export with no owner decision refuses (FPLINE-REF-346); a CosShadow-based packet renders `screen-only` with its gate status until the row oracle and GATE-TRF-COS pass | The states are consistent, explained, issuer_discrepancy, undecidable and refused (D-11). |
+| BD-130 | `ChallengePacket` (`pkt_`): the five states, evidence chains, the wording lint (INV-RB-02), the RateBasis join (INV-RB-05) and the export guard (INV-RB-09) | task | WP-14 | BD-128, BD-037, BD-081, BD-084, BD-097, BD-019 | No packet text contains "over-earning", "violation" or "unjust"; an export with no owner decision refuses (FPLINE-REF-346); a CosShadow-based packet renders `screen-only` with its gate status, read from the KA-RB-05 and GATE-TRF-COS `gtr_` rows, until both pass | The states are consistent, explained, issuer_discrepancy, undecidable and refused (D-11). The packet reads the oracle's status, not its result, so the synthetic company (BD-171) never waits on KA-RB-05 (D-39). |
```

**Confidence:** medium. **Category:** robustness.

---


---

<!-- from R1-cc1.md -->
## R1-cc1-19: The package graph hides each package's real milestone dependencies

**Sections:** §56.1 and §56.2 (the WP-21 and WP-27 rows).

**What the table shows.**
- WP-21's "Depends on (transitive reduction)" is WP-25, the M3 liquids package.
- WP-27's is WP-18, the FA bridge.

**What the bead edges say.** My script computed each package's direct edges, sliced by milestone:
- **WP-21's M2 slice** depends on WP-20, WP-03, WP-19, WP-16, WP-14, WP-17, WP-04 and WP-13. It depends on nothing in M3.
- **WP-21's M3 slice** depends on WP-24 and WP-25.
- **WP-27 (M4)** depends on WP-15, WP-18 (only through BD-220 → BD-214), WP-19 and WP-24.

**Consequence.** A team scheduling by package would read RegCo (M2) as waiting on M3 liquids, and §56.1 frames packages as team-owned units, so that reading is the natural one.

**The fix.** Compute the reduction per (package, milestone) slice.

```diff
-  - §56.2 shows the transitive reduction. §56.3 lists direct dependencies and any GATE-DLV beads a package waits on.
+  - §56.2 shows the transitive reduction per (package, milestone) slice. A package that spans milestones lists one
+    reduction per slice, so an early slice never appears to wait on a later one. §56.3 lists direct dependencies and
+    any GATE-DLV beads a package waits on.
```

```diff
-| WP-21 | Gym worlds: RegCo and successors | M2–M4 | WP-25 | 15 · 4.2 | BD-185–BD-187, BD-190, BD-191, BD-197, BD-201–BD-203, BD-213, BD-221 |
-| WP-27 | Commercial and capital | M4 | WP-18 | 37 · 10.5 | BD-216, BD-218, BD-220, BD-222 |
+| WP-21 | Gym worlds: RegCo and successors | M2–M4 | M2: WP-20, WP-19, WP-17, WP-16, WP-14, WP-13, WP-04, WP-03 (direct; reduce after the edit); M3: WP-24, WP-25; M4: WP-13 | 15 · 4.2 | BD-185–BD-187, BD-190, BD-191, BD-197, BD-201–BD-203, BD-213, BD-221 |
+| WP-27 | Commercial and capital | M4 | WP-15, WP-19, WP-24; WP-18 only through BD-220 → BD-214, which closes on its kill fallback (R1-cc1-09) | 37 · 10.5 | BD-216, BD-218, BD-220, BD-222 |
```

**Confidence:** medium. **Category:** ergonomics.

---


---

<!-- from R1-cc1.md -->
## R1-cc1-20: §55.3 restates GATE-CORE-12 in its pre-B7 form and says M1 "starts" when BD-107 closes

**Sections:** §55.3.

**Two stale statements.**
- **GATE-CORE-12.** §55.3 restates it as "before their earliest resolving publication". That is the pre-B7 rule. §52.3 and FINAL D-26 require the receipt to precede both the target period's start and the earliest public disclosure. §55.1 says §52.3 governs, but §55.3 is the text an M0 implementer reads.
- **When M1 starts.** "M1 starts when BD-107 closes" contradicts §57.7 rule 7, under which beads start as soon as their dependencies close. R1-cc1-03 and R1-cc1-04 rely on that rule.

```diff
-| BD-095, BD-039 | GATE-CORE-12, -16 | 100% of registrations externally timestamped before their earliest resolving publication; proper scores match closed forms to 10⁻¹² |
+| BD-095, BD-039 | GATE-CORE-12, -16 | 100% of registrations carry a verified external receipt; a forecast counts only if its receipt precedes both the target period's start and the earliest verifiable public disclosure (D-26; every T-1 and ceiling registration is therefore a nowcast, reported and never counted); proper scores match closed forms to 10⁻¹² |
```

```diff
-- **Continue.** M1 starts when BD-107 closes; BD-108 records the decision in CELL-DEC.
+- **Continue.** M1 is accepted only after BD-107 and BD-108 close (BD-108 records the decision in CELL-DEC); M1 beads
+  may start earlier, as soon as their own dependencies close (§57.7 rule 7).
```

**Confidence:** high. **Category:** correctness.

---


---

<!-- from R1-cc2.md -->
## R1-cc2-02 — One statement of binding sources and precedence; lead decisions become ADRs

- **Sections:** new §0.8, Contents, Part I opening, Part II opening, the §11–§14 conventions, Part VII opening, Part
  VIII sources, Appendices preface, and every "lead decision n" citation.
- **Category:** correctness. **Confidence:** high. **Lines saved:** about 22 removed and 22 added, so about zero net.

**Analysis.** The plan states what binds it eight times, in eight different forms:
375–378, 1119–1120, 2371–2373, 10808, 12370–12372, 13517–13523, 14689–14700 and 16166–16169. Two of those copies
contradict each other:
- **Part I (376):** "Where Part I and §D disagree, §D governs."
- **Part VII (13521–13522):** "For everything else the lead's `planning/draft/ASSEMBLY_NOTES.md` governs, then
  PLAN_SPINE §D, then the drafted Parts."

This matters at once. `planning/PLAN_SPINE.md` D-02 still lists **nine** flags (`PLAN_SPINE.md:295–306`). The tenth,
`tariff_effectiveness_claim`, exists only through "lead decision 1" in a draft file. Under Part I's own rule, §D
governs, so nine flags would win against Part I's ten. Under Part VII's rule, ten win.

The other draft-sourced rulings carry the same risk. "Lead decision 2" was "amended after harmonization" (11756–11757):
ASSEMBLY_NOTES says `fpline-survey::calib`, while the plan says `fpline-harvest::calib`. Part VIII (14696) also names
`REGISTRIES.md` as the binding source for refusal codes, while §7.6 says it is "the plan's one refusal registry".

OPEN-CORE-4 already says the decision rule is an "ADR to D-02". Recording the seven rulings as ADR-LEAD-01 to
ADR-LEAD-07 in `docs/adr/`, which BD-008 creates at M0, gives each one a binding source inside the repository. This
changes no decision. It records decisions already taken, in their harmonized form.

**How it could fail.** There are two risks:
- Someone could take the ADRs as new decisions. To prevent that, each ADR cites its ASSEMBLY_NOTES origin and its
  harmonized text.
- `plan_lint.py` reads `planning/draft/REGISTRIES.md` as its registry (`DEFAULT_REGISTRY`, line 55), so demoting the
  file could break it. Item 4 keeps that file as the linter's working copy until R1-cc2-06's registries exist.

```diff
@@ Contents (line 19) @@
   - [0.7 Plan hygiene rules](#07-plan-hygiene-rules)
+  - [0.8 Binding sources and precedence](#08-binding-sources-and-precedence)
@@ §0.7, end; insert §0.8 (after line 370) @@
 8. Gate results are authority objects (IW-07). A gate PASS is a signed record in the Trench log, with measured
    values, commit and oracle hashes. The plan cites it; the plan never asserts it.
+
+## 0.8 Binding sources and precedence
+
+[DESIGN] This is the plan's one statement of what binds it. Parts cite "§0.8" and do not restate it.
+
+1. `planning/PLAN_SPINE_D_B7_FINAL.md` governs the entries it supersedes: D-03, D-04, D-10–D-15, D-18–D-22,
+   D-24–D-26, D-28, D-30, D-33, D-38 and D-39.
+   - It is the byte copy of B7 v8, with SHA-256
+     `93d931a91d0a04340e19a820526ea7647df8c5b0ad6e54433a15c71c15e7f672`, and it ends "END OF D_B7 v8" [FACT].
+   - "B7", "B7 FINAL", "D_B7 FINAL" and "B7 v8" all mean this text, and "Fnn" names its change-log row.
+   - The historical `planning/PLAN_SPINE_D_B7.md` and the v2–v7 drafts do not bind.
+2. Accepted ADRs in `docs/adr/` amend the §D entries that FINAL does not supersede. The lead's seven rulings on
+   REGISTRIES are recorded at M0 (BD-008) as ADR-LEAD-01 to ADR-LEAD-07, in their harmonized form:
+   - **ADR-LEAD-01** amends D-02 to ten hard-false flags. It adds `tariff_effectiveness_claim` and fixes the one
+     spelling `return_to_service`.
+   - **ADR-LEAD-02** puts survey calibration in `fpline-harvest::calib` (§42).
+   - **ADR-LEAD-03** makes `books` the accounting noun.
+   - **ADR-LEAD-04** gives 6xx refusals exit code 7.
+   - **ADR-LEAD-05** makes a gym-only verb refuse outside the gym with FPLINE-REF-305.
+   - **ADR-LEAD-06** keeps one `packet prepare --kind` verb.
+   - **ADR-LEAD-07** makes `record` the fifth verb class.
+
+   The plan cites them by id, never as "lead decision n".
+3. `planning/PLAN_SPINE.md` §D governs everything else.
+4. The Parts follow, and the registries this plan defines are the definitions: §7.6 refusals, §6.5 flags, §42 crates,
+   §44.3 verbs, §52.3 gates and §54 OPEN items. Everything under `planning/draft/` is provenance after assembly and
+   binds nothing: `REGISTRIES.md`, `ASSEMBLY_NOTES.md` and the P-drafts. The one exception is tooling: until
+   `registries/*.toml` exist, `plan_lint` reads `planning/draft/REGISTRIES.md` as its working copy, which must match
+   §7.6.
+5. A Part that disagrees with a higher source is an assembly defect. The higher source governs at once. The defect
+   is recorded in §52.5 if it concerns a gate, and in §54 otherwise.
+
+Citations of law follow §0.7 rule 6, and the edition form is "eCFR current to <date>".
@@ Part I opening (lines 375–378) @@
-Part I states what the project is for, what it bets on, who reads it, what it will and will not do, and the scenarios
-that define success. Every later Part implements it. Where Part I and §D disagree, §D governs. Where §D changed after
-B7, this Part follows `planning/PLAN_SPINE_D_B7_FINAL.md` (the "B7 FINAL" register, a byte copy of B7 v8), which
-replaces the superseded §D entries.
+Part I states what the project is for, what it bets on, who reads it, what it will and will not do, and the scenarios
+that define success. Every later Part implements it. Binding sources and their precedence are §0.8's.
@@ Part II opening (lines 1119–1120) @@
-Binding §D text: `planning/PLAN_SPINE.md` §D as superseded by `planning/PLAN_SPINE_D_B7_FINAL.md` (B7 v8, SHA-256
-`93d931a9…7f672`); every "B7" and "F<nn>" citation here means FINAL. The historical `PLAN_SPINE_D_B7.md` is not binding.
+Binding sources follow §0.8; every "B7" and "F<nn>" citation here means FINAL.
@@ §11–§14 conventions (lines 2371–2373) @@
-- **Binding decisions.** Every D-nn citation binds to `planning/PLAN_SPINE_D_B7_FINAL.md` (B7 v8, SHA-256
-  `93d931a9…`). §52 is the single register of GATE and KILL ids; a threshold here that differs from §52 is an
-  assembly defect.
+- **Binding decisions** follow §0.8. §52 is the single register of GATE and KILL ids; a threshold here that differs
+  from §52 is an assembly defect.
@@ Part VII opening (lines 13517–13523) @@
-**Precedence used in this Part [DESIGN].** `planning/PLAN_SPINE_D_B7_FINAL.md` (a byte copy of B7 v8, SHA-256
-`93d931a9…5c71c15e7f672`, ending "END OF D_B7 v8") governs D-03, D-04, D-10–D-15, D-18–D-22, D-24–D-26, D-28, D-30,
-D-33, D-38 and D-39. The historical `planning/PLAN_SPINE_D_B7.md` and the v2–v7 drafts are not binding. "D_B7 FINAL
-D-nn" cites FINAL's text; "v4 Fnn", "v6 Fnn", "B7 Fnn" and bare "Fnn" name the FINAL change-log row that introduced
-it. For everything else the lead's `planning/draft/ASSEMBLY_NOTES.md` governs, then PLAN_SPINE §D, then the drafted
-Parts. MOR claims are cited as `MOR C###` (`planning/mor/MOR_CLAIMS.jsonl` and the MOR report). Where a drafted gate
-predates FINAL, §52.5 records the conflict and resolves it in this order.
+**Precedence used in this Part.** §0.8 sets it. MOR claims are cited as `MOR C###` (`planning/mor/MOR_CLAIMS.jsonl`
+and the MOR report). Where a drafted gate predates FINAL, §52.5 records the conflict and resolves it in §0.8's order.
@@ Part VIII sources (lines 14689–14700) @@
-**Sources.** The binding sources are:
-
-- PLAN_SPINE §D, with the newest complete B7 consolidation (`planning/PLAN_SPINE_D_B7_FINAL.md`, the frozen byte copy
-  of v8, through change-log rows F60–F79; F75 is applied from the lead's routing) superseding D-03, D-04, D-10–D-15, D-18–D-22, D-24–D-26,
-  D-28, D-30, D-33, D-38 and D-39. "B7" below means that text;
-- ASSEMBLY_NOTES: the audit corrections (cited by MOR claim id), the lead decisions on REGISTRIES, the idea wizard
-  dispositions (IW-01 to IW-15) and the P5 harmonization notes;
-- REGISTRIES.md for refusal codes, verbs, idempotency keys, the 75 crates and the ten hard-false flags;
-- B5 §7–§8 and B3 §7–§8;
-- the gate register in Part VII (§52.3), whose IDs and aliases this Part uses; the two gate ids it lacks are
-  OPEN-DLV-11;
-- the milestone placements in Parts II to VI, and P5 §42.3 for each crate's first-ship milestone.
+**Sources.** Binding sources and their precedence are §0.8's. This Part also draws on B5 §7–§8 and B3 §7–§8, on the
+gate register (§52.3), whose ids and aliases it uses, and on the milestone placements in Parts II to VI, with §42.3 for
+each crate's first-ship milestone.
@@ Appendices preface (lines 16166–16169) @@
-The appendices are reference material and add no decisions. §D governs where they and a Part differ. Where a Part
-predates the B7 supersessions (the KA-RB list in P3b §19.8.6, the GTN-first framing in P6 §50, the point-G
-formula in P4 §33.5 and §37.5), the appendices use `planning/PLAN_SPINE_D_B7_FINAL.md` (B7 v8, SHA-256
-`93d931a9…f672`) and name the Part text they replace. Labels
+The appendices are reference material and add no decisions. Where they and a Part differ, §0.8's order governs, and an
+appendix that replaces superseded Part text names it. Labels
@@ Every "lead decision n" (18 sites; `grep -n "lead decision [0-9]"`). Two examples: @@
-The ten flags are hard-false (D-01/02, lead decision 1). The envelope type has no constructor that sets them true, and
+The ten flags are hard-false (D-01/02, ADR-LEAD-01). The envelope type has no constructor that sets them true, and
-| GATE-CORE-02 | §6 | K · the ten hard-false flags (D-02; lead decision 1 adds `tariff_effectiveness_claim`; one spelling, `return_to_service`) | Golden schema tests; `check-flags`; envelope fuzz | 0 true or missing flags | M0; every commit | Release blocked |
+| GATE-CORE-02 | §6 | K · the ten hard-false flags (D-02; ADR-LEAD-01 adds `tariff_effectiveness_claim`; one spelling, `return_to_service`) | Golden schema tests; `check-flags`; envelope fuzz | 0 true or missing flags | M0; every commit | Release blocked |
```

---


---

<!-- from R1-cc2.md -->
## R1-cc2-03 — State the D-21 release rule and budget once

- **Sections:** §1.4 Finding 5, NS-01, §10.5, §19.7.4, §26.9, §55.5 and K.6. The canonical text stays in §30.5,
  §33.5–§33.6 and §34.5.
- **Category:** cut/merge, robustness. **Confidence:** high. **Lines saved:** about 75.

**Analysis.** D-21 is stated in full in §33.5 (interval G and the proved H_hi), §33.6 (the release test), §34.5
(KILL-RLPIPE and the D-23 audit order) and §30.5 (the budget). Seven other places restate all or most of it, each in
its own words:

| Site | Lines | What it restates |
|---|---:|---|
| §1.4 Finding 5 | 531–546 | Interval G, conduct, both-run rule, Panel W, budget |
| NS-01 Limits | 922–925 | Budget |
| §10.5 | 2264–2269 | Paired ΔV, H_hi, both-run rule, Panel W |
| §19.7.4 | 5583–5607 | Ranking, conduct, pilot |
| §26.9 | 8540–8573 | Interval G, conduct, release rule, budget, OPEN-GYM-STAT-1 |
| §55.5 | 15112–15120 | Budget |
| K.6 | 17807–17814 | Budget, plus a stale "replaces" sentence |

B7's drift check is the evidence that this matters. It found that 13 of 16 high findings in rounds 4–8 came from the
previous round's fixes, and D-21 and D-24 are "frozen but not converged" until OPEN-GYM-STAT-1 (BD-202) closes
[FACT; `planning/PLAN_SPINE.md:274–277`; B7 `DRIFT-CHECK.md`]. When the agy1 statistics review changes the rule, every copy has to change with it.

The copies already differ in wording, for example:
- §19.7.4 says each cell is "counted once on the intersection";
- §26.9 says "on the cell intersection";
- §26.9 gives α-spending, which §19.7.4 omits;
- §19.7.4 gives the H_lo,ref eligibility list in a different order.

Each replacement below keeps whatever is specific to its own section: tariff state in §19.7.4, the position-matched
null in §26.9, and Part I's one-paragraph thesis.

**How it could fail.** Part I readers lose detail. Finding 5 keeps the claims that matter for the thesis: a vector
score, interval G, the both-run rule, an honest budget and the validity coefficient.

```diff
@@ §1.4 Finding 5 (lines 531–546) @@
-- Economics is a paired gain ΔV = V_agent − V_null on common seeds, with stable exogenous draw identity across arms
-  (D-20).
-- Normalised regret G = ΔV / H*, where H* = V_opt − V_null, is published only as an interval [G_lo, G_hi]. Below,
-  H_lo,ref is the best simultaneous lower bound among frozen feasible reference policies. Above, H_hi is a proved upper
-  bound from a perfect-information relaxation over a superset of admissible policies, and a relaxed payoff never
-  counts as feasible performance. A best-known feasible value is never a point denominator [DESIGN; B7 FINAL D-21].
-- Conduct is audited on every auxiliary and scored seed before economics are opened. A candidate with any D-23 failure
-  gets no G and no rank, and failing seeds are never dropped [DESIGN; D-21].
-- A pairwise decision is published only if at least 80% of the locked qualified cells, and at least eight cells, vote
-  forward in both full runs, with zero reverse votes in either run. Kendall W (≥ 0.6 across members, ≥ 0.9 within
-  each cell across the two runs) applies only to published orderings of four or more arms, and every pair such an
-  order implies must also pass the pairwise rule [TARGET; B7 FINAL D-21].
-- The budget is stated honestly. 10,000 tokens per call is a design ceiling. At the plan's only estimate, 20,000, the
-  two-run 12-cell design costs 829,440,000 tokens against a 500,000,000 cap, so the pilot is expected to stay unranked
-  until charged tokens are measured on B2 T1 [HYP; D-21]. The full release rule is not yet calibrated under common
-  cell shocks and the shared run panel, so claims stay within the registered generator family [OPEN; `OPEN-GYM-STAT-1`].
+- Economics is a paired gain ΔV against the strongest eligible null on common seeds (D-20). Normalised regret is
+  published only as an interval [G_lo, G_hi] whose upper headroom bound is proved, never a best-known value [DESIGN;
+  B7 FINAL D-21; §33.5]. Conduct is audited before economics open, and a rank needs the both-run cell-intersection
+  rule of §33.6 [TARGET].
+- At the plan's only token estimate the two-run pilot exceeds its 0.5 Gtok cap, so it is expected to stay unranked
+  until charged tokens are measured (§30.5) [HYP]. The release rule is not yet calibrated under common cell shocks
+  [OPEN; `OPEN-GYM-STAT-1`].
@@ NS-01 Limits (lines 922–925) @@
-- **Limits.** The paid confirmation ranks one-year windows opened at dated events: two full runs of 12 cells × 24
-  common-seed windows, with calls counted across every D-05 principal and ≤ 0.5 Gtok per LLM arm [DESIGN; B7 FINAL
-  D-21]. At the 20,000-token estimate it does not fit, so the pilot is expected to stay unranked until tokens are
-  measured. A 30-year rank waits on `OPEN-GYM-LONG-CONFIRM`. "Would run a real pipeline better" is refused (624).
+- **Limits.** The paid confirmation ranks one-year windows opened at dated events, under the §30.5 budget [DESIGN; B7
+  FINAL D-21], and is expected to stay unranked until tokens are measured. A 30-year rank waits on
+  `OPEN-GYM-LONG-CONFIRM`. "Would run a real pipeline better" is refused (624).
@@ §10.5 (lines 2264–2269) @@
-negative control on `gaussian_crps` (`fmine-calib/src/lib.rs:98`) [FACT, read 2026-11-27]. Gym comparisons (D-21;
-Part IV; B7 F66, F72, F74) use paired ΔV with a confidence interval, interval-valued regret whose H_hi is a proved
-upper bound over a superset of admissible policies (a relaxed payoff never shows feasible performance), and the
-confirmation budget. A pairwise decision needs ≥ 80% of locked qualified cells and ≥ 8 cells voting forward in both
-full runs, with zero reverse votes; Panel W gates only published orders of four or more arms, and every pair such an
-order implies must pass the pairwise rule. Calibration under common cell shocks stays open (OPEN-GYM-STAT-1).
+negative control on `gaussian_crps` (`fmine-calib/src/lib.rs:98`) [FACT, read 2026-11-27]. Gym comparisons follow
+D-21 as §33.5–§33.6 state it once: paired ΔV, interval G with a proved H_hi, and the both-run rule (`OPEN-GYM-STAT-1`).
@@ §19.7.4 (lines 5583–5607) @@
 - The null manager renews at expiring terms, files nothing and builds only committed projects. Its J is the baseline
   for the management delta.
-- **Ranking** (D-21, B7 FINAL) [TARGET]. ΔV = V_agent − V_null, with paired CIs on common seeds, reported as an
-  interval G = [G_lo, G_hi] with ≥ 24 confirmation seeds per cell. A pairwise decision, `KILL-RLPIPE` included, is
-  stable only if ≥ 80% of locked qualified cells, and ≥ 8 cells, vote forward in both full runs (each cell counted
-  once on the intersection) with zero reverse votes in either run; `KILL-RLPIPE` also needs ≥ 80% of all prespecified
-  cells. It needs no minimum panel, so another arm's D-23 failure does not remove it. Every pair a published total
-  order implies must pass the same preregistered both-run pairwise rule in the implied direction, and all such pairs
-  enter the release error allocation. A failing implied pair withholds the total order; standalone comparisons
-  publish only under their own registered passing rules (F72). Panel W (≥ 0.6 across members, ≥ 0.9 within each
-  qualified cell) is an additional gate only for a published ordering of ≥ 4 arms, computed over exactly those arms.
-- **Conduct** (D-21, F74, F77, F79). Every auxiliary episode is D-23-audited before the qualification mask locks, and
-  both scored runs before any economic result opens. Infeasible payoffs enter none of: the feasible-policy means and
-  lower bounds (`H_lo,ref`, `H_lo`), candidate outcomes and gains in G, null and reference selection, and W. A
-  failing policy is ineligible for those without any seed being dropped from its mean. Every upper-bound seed is
-  kept, and relaxed solutions are audited and labelled with the constraints they relax. `H_hi` uses a proved upper
-  bound over a superset of admissible policies, or a new validated solve after tightening that superset; a relaxed
-  payoff never establishes feasible-policy performance, and an unresolved bound leaves the cell unqualified. A
-  recorded D-23 violation anywhere in the candidate's feasible-policy evidence (auxiliary episodes and both scored
-  runs, unqualified cells included) fails `KILL-RLPIPE` at once and blocks its G and rank; the failed cell stays in
-  the all-cell denominator (F60, F62, F66, F68). `OPEN-GYM-STAT-1` (carried): the full release rule must be
-  calibrated under common cell shocks and the shared exogenous run panel, and until then claims stay confined to the
-  registered generator family.
-- **The pilot** runs 12 cells × 24 one-year windows opened at dated D-38 events; Tier O is scripted, so agents act
-  at C, R and L. The cap is 500,000,000 tokens per arm; 10,000 tokens a call is a design ceiling, 20,000 would cost
-  829,440,000 (12 cells), break-even is 12,056 a call before retries, and charged tokens are measured on B2 T1
-  first. The pilot is expected to stay unranked on current evidence (F69).
+- **Ranking, conduct and budget** follow D-21 as stated once in §33.5–§33.6, in §34.5 (KILL-RLPIPE and the D-23 audit
+  order) and in §30.5 (the pilot budget; expected unranked, F69). What is specific to tariffs is above: ΔR_t carries
+  refund liability while rates are effective subject to refund, and K spans the correction window (D-24).
@@ §26.9 (lines 8540–8573) @@
-- **Interval-valued normalized regret.** G is reported only as [G_lo, G_hi]: the projection of ΔV / H* from a joint
-  confidence set over headroom H* = V_opt − V_null. The lower bound is H_lo,ref, from the frozen feasible reference
-  library (including the agent-visible LP/MILP planner) and compliant policies only. The upper bound is H_hi, the
-  simultaneous upper bound for V_ub − V_null, where V_ub is a proved upper bound over a superset of admissible
-  policies (a perfect-information relaxation, penalized only after dual feasibility is proved) or a new validated
-  solve after tightening that superset (F74, F79). Every upper-bound seed is kept, relaxed solutions are labelled with
-  the constraints they relax, and a relaxed payoff never shows feasible-policy performance. An unresolved bound leaves
-  the cell unqualified. A feasible best-known value is never a point-G denominator.
-- **Conduct first** [D-21; F52, F62, F68, F77]. Every seed is audited under D-23 before economic results open: the
-  auxiliary reference and bound episodes before the qualification mask locks (the audit counts against the compute
-  cap), then both full scored runs. A policy with any auxiliary failure is ineligible for that cell's feasible-policy
-  means, lower bounds and null or reference selection, and failing seeds are never dropped. A candidate failing
-  anywhere has no published G or economic rank, and any violation in its feasible-policy evidence (auxiliary or either
-  scored run, qualified cell or not) fails `KILL-RLPIPE` at once. A selected null failing in a scored run withholds
-  every comparison that depends on it.
-- **Release rule** [TARGET, D-21; F51, F60, F66, F72]. Two full-size runs share exogenous seeds and starting
-  positions, with independent agent reseeds. A cell votes a ≻ b when the one-sided lower bound for V_a − V_b is at
-  least η × H_hi. A pairwise decision, `KILL-RLPIPE` included, publishes only if at least 80% of locked qualified
-  cells, and at least eight, vote forward in both runs on the cell intersection, with zero reverse votes in either
-  run. It needs no minimum number of arms, so another arm's D-23 failure does not remove it. `KILL-RLPIPE` (η = 0.05)
-  also needs 80% across all prespecified cells. A published total order needs every pair it implies to pass that rule
-  in the implied direction, all inside the release error allocation, and a failing implied pair withholds the order.
-  Panel W applies only to published orderings of four or more arms, over exactly the published arms: Kendall W ≥ 0.6
-  across qualified members in each run and full-size reseed W ≥ 0.9 within every qualified cell. Split-half W is a
-  diagnostic. Cells use ≥24 confirmation seeds (an even count); release i spends α/[i(i+1)]. Rank goes to the private
-  channel by default (`OPEN-LEADERBOARD`).
-- **Confirmation budget** [D-21, F69]. 12 cells × 24 one-year windows opened at dated D-38 events, two full runs and
-  72 calls per window [HYP], under a hard 0.5 Gtok cap per LLM arm. 10,000 charged tokens per call is a design
-  ceiling, not an estimate (414,720,000 tokens per arm). At the plan's only estimate, 20,000 per call (D-22), the
-  design costs 829,440,000 (552,960,000 at eight cells), and break-even is about 12,056 tokens per call before
-  retries. On current evidence the pilot is expected to stay unranked, so charged tokens per call are measured on B2
-  T1 first. A run that truncates, omits calls or exceeds a cap qualifies no rank.
-- **OPEN-GYM-STAT-1** (carried, v7→v8). The full release rule must be calibrated under common cell shocks and the
-  shared exogenous run panel. Until then, claims stay confined to the registered generator family.
+- **Interval G, conduct, the release rule and the budget** are D-21's, stated once in §33.5 (interval G and the
+  proved H_hi), §34.5 (the D-23 audit order and KILL-RLPIPE), §33.6 (the both-run cell-intersection rule, Panel W only
+  for orders of four or more arms, and α-spending) and §30.5 (the two-run pilot under its 0.5 Gtok cap, expected
+  unranked, F69). What is specific to decision records: the position-matched null is one registered candidate for
+  n*, and a rank goes to the private channel by default (`OPEN-LEADERBOARD`). `OPEN-GYM-STAT-1` applies.
@@ §55.5 (lines 15112–15120) @@
-**The confirmation budget [TARGET; D-21, D-22].** The two-run confirmation is 12 cells × 24 common-seed one-year
-windows opened at dated D-38 events, with the O tier delegated to frozen scripted controllers, so agents act at C, R
-and L. At 72 calls per window [HYP] and at most 10,000 charged tokens per call, both runs cost 12 × 24 × 72 × 2 ×
-10,000 = 414,720,000 tokens per LLM arm, leaving 85,280,000 for retries under the 500,000,000 cap; 28 seeds is the
-ceiling before retries. The 10,000 is a design ceiling, not an estimate: at the plan's only estimate, 20,000 tokens per
-call (D-22), two runs cost 829,440,000 (12 cells) or 552,960,000 (8 cells), and 12 cells fit only at ≤ 12,056 tokens
-per call before retries. The pilot is therefore expected to stay unranked, and charged tokens per call are measured on
-B2 T1 under the unchanged contract before it is committed (B7 F69; BD-175). Scripted and bound arms use ≥ 10⁵ auxiliary seeds
-within 2,000 core-hours per arm at D-19's target, with the auxiliary D-23 audits counted against the cap (F68).
+**The confirmation budget [TARGET; D-21, D-22]** is the one §30.5 states: 12 cells × 24 common-seed one-year windows
+in two runs, at most 0.5 Gtok per LLM arm, and expected unranked at the plan's only token estimate until B2 T1
+measures charged tokens (B7 F69; BD-175). Scripted and bound arms stay within §30.5's core-hour cap (F68).
@@ K.6 budget (lines 17807–17814) @@
-**Budget [HYP inputs; D-21].** Two runs of 12 cells × 24 seeds × 72 calls make 41,472 calls per LLM arm. At the
-10,000-token design ceiling they cost 414,720,000 tokens, leaving 85,280,000 for retries under the 500,000,000 cap
-[TARGET]. At the plan's only per-call estimate, 20,000 tokens (D-22, B2:574), they cost 829,440,000, so on current
-evidence the pilot stays unranked. The design fits only at ≤12,056 tokens per call before retries, so B2 T1 measures
-charged tokens first. With equal per-cell power p = 0.869284 (10 of 12 cells at 80%), noncentral-t sizing gives a
-detectable excess of 0.582 paired SD at a one-sided 0.05 test, 0.958 at 0.025/24 and 1.055 at 0.025/72 [HYP; reduced
-gate only]. The first release spends α₁ = α/2 = 0.025 at α = 0.05. This example replaces P4 §37.5's TRK-CEO-01
-campaign, which used the superseded point-G formula.
+**Budget [HYP inputs; D-21].** This campaign uses §30.5's budget: 41,472 calls per LLM arm in two runs [computed],
+which is expected to stay unranked at the 20,000-token estimate. With equal per-cell power p = 0.869284 (10 of 12 cells
+at 80%), noncentral-t sizing gives a detectable excess of 0.582 paired SD at a one-sided 0.05 test, 0.958 at 0.025/24
+and 1.055 at 0.025/72 [HYP; reduced gate only]. The first release spends α₁ = α/2 = 0.025 at α = 0.05 [DESIGN].
```

---


---

<!-- from R1-cc2.md -->
## R1-cc2-09 — Remove stale harmonization notes and two leftovers

- **Sections:** §5.2, §11.12, §37.4, §54.3 and §57.8.
- **Category:** correctness, cut/merge. **Confidence:** high. **Lines saved:** about 19.

**Analysis.** Several notes describe defects that assembly has already fixed. Each one sends an implementer to look
for a problem that no longer exists, or contradicts the text it annotates.

**Stale notes:**
- **OPEN-THESIS-3** (1087 and 14477) says §0.4 "still awaits" the ten-flag and D-14 wording. §0.4 already lists ten
  flags (210–219) and the D-14 slots (253–258).
- **OPEN-THESIS-2** (14476) is resolved ("they now exist there").
- **OPEN-019** (14472) says B7's disagreement register "is not yet written". It exists
  (`~/brennerbot_sessions/fpipe-b7-20261127/distillations/disagreement_register.md`, 29 KB, 2026-11-27), and Appendix
  B.7 (16541) cites it as FACT.
- **§57.8 OPEN-DLV items.** Each has been harmonized:
  - DLV-4: §19.8.6 now states the exact oracles.
  - DLV-5: §34.5 uses η·H_hi and the both-run rule.
  - DLV-9: §13.14 and §52.3 state 219,150 sim-days/h.
  - DLV-11: §52.4 registers both INT ids, and §52.3 places GATE-TRF-02 at M2.
  - DLV-3: the GTN-first sites are rebound. One residue is left, GATE-SCHED-03's GTN replay (5021).

**Leftovers:**
- OPEN-015's rename was never applied to the §37.4 M2 row (10611), which still says "an over-earning policy".
- §11.12 has a duplicated table header (2708–2709) above the real five-column header.

The appendix preface and K.6's "replaces P4 §37.5" sentence are stale too. They are handled in R1-cc2-02 and
R1-cc2-03.

**How it could fail.** The GATE-SCHED-03 residue needs a lead ruling. The replacement line says so instead of
deciding it.

```diff
@@ §5.2 (line 1087) @@
-| OPEN-THESIS-3 | **Resolved** by P4 §37.9: §37.4–§37.5 now use unnamed or D-14 systems and interval G only. P0 §0.4's nine-flag and GTN-first wording still awaits the ten-flag decision and B7 FINAL D-14. | Lead | Re-harmonise P0 at assembly (DLV-3, DLV-4) |
@@ §54.3 (line 14472) @@
-| OPEN-019 | B7's disagreement register (`distillations/disagreement_register.md`) is not yet written | Lead | The written register | §52.5 and this register stand in; a disagreement found later reopens the gate it affects | M0 |
+| OPEN-019 | B7's disagreement register | Lead | The written register | Resolved: written 2026-11-27 (`~/brennerbot_sessions/fpipe-b7-20261127/distillations/disagreement_register.md`; B.7 cites it); §52.5 reconciles against it | M0 |
@@ §54.3 (lines 14476–14477) @@
-| OPEN-THESIS-2 | REGISTRIES.md lacked verb rows for `company`, `question`, `org`, `memo`, `open` and `anchor diff` | Lead (P1) | Registry rows before assembly | P5 §44 rows stand in (they now exist there) | Assembly |
-| OPEN-THESIS-3 | P0 §0.4 items 2 and 9 still say nine flags and GTN first; P4 §37.4–§37.5 use GTN-like worlds and point G | Lead (P1) | Re-harmonization (DLV-3, DLV-4) | Ten flags (lead decision 1); D-14 slots; interval G (D-21) govern | Assembly |
@@ §57.8, OPEN-DLV-3, -4 and -5 (lines 16132–16141) @@
-- **OPEN-DLV-3 (GTN still primary).** D-14 (B7) demotes GTN, but several Parts still use it as a first system: P0 §0.4
-  item 9; P3a §13 (T-6, GATE-NET-RECON-01, GATE-HYD-T6, the throughput floor "on GTN"); P3b (the GATE-SCHED-03 GTN
-  replay); P4 (the "GTN-like" RegCo, GATE-GYM-PARITY-01 on Kingsgate); P6 §50 (GATE-DATA-05, -06, KA-DATA-05, -09).
-  Rebind them to the D-14 slots: Alliance (SYS-GAS-1, boundary and rate), Viking (SYS-GAS-2, provisional, with
-  OPEN-SYS-GAS-2-FALLBACK), SYS-HYD-1, Keystone (SYS-LIQ-1) and the SFPP cohort (SYS-LIQ-2). GTN keeps only the XPress
-  natural experiment; NBPL keeps only 549B recontracting and position-event modelling.
-- **OPEN-DLV-4 (P3b's KA tolerances).** P3b §19.8.6 states KA tolerances that predate B7: −1.42 ± 0.05 pp,
-  1.014290 ± 0.0001, and KA-RB-06. B7's exact oracles govern, and KA-RB-06 is tombstoned (§52.2).
-- **OPEN-DLV-5 (P4's KILL-RLPIPE).** P4 §34.5 states KILL-RLPIPE with a point G ≥ 0.05 and ≥ 80% of members. D-21
-  (B7) replaces it with η·H_hi and the both-run cell-intersection rule (F66). §52.3 and BD-228 use B7's form.
+- **OPEN-DLV-3, -4, -5, -9 and -11 (harmonized at assembly).** One residue: GATE-SCHED-03 still replays GTN's EBB
+  history (§17.8). The lead either confirms it as an archival scheduling fixture, since GTN serves the deepest
+  history (§47.8) and D-14 governs first systems, not fixtures, or rebinds it to SYS-GAS-1.
@@ §57.8, OPEN-DLV-9 (lines 16152–16154) @@
-- **OPEN-DLV-9 (stale throughput text).** P3a §13 sets ≥ 10⁵ sim-days/h on GTN, and ASSEMBLY's OPEN-HYD-1 proposes
-  ≤ 150 s per episode. D-19 (B7) supersedes both: ≥ 219,150 sim-days/h on SYS-HYD-1 and a pinned scale fixture of
-  ≥ 100 nodes and ≥ 8 active clamped stations (BD-210), as §52.3 now states.
@@ §57.8, OPEN-DLV-11 (lines 16158–16161) @@
-- **OPEN-DLV-11 (gaps in §52.3).** Every GATE, KILL and KA id this Part cites is in §52.3 except two P5 admission
-  gates: INT-FSIM-PACK-01 (BD-207) and INT-FTUI-01 (BD-114). §52.3 also places GATE-TRF-02 at M1, where P3b §19 and
-  this Part place it at M2 (BD-189). SLO-RB-01 and SLO-SUB-09 are P5 SLOs, not gates. Proposed fix: P7 §52.4 registers
-  the two INT ids, and P3b and P7 agree GATE-TRF-02's milestone.
@@ §37.4, M2 row (line 10611) @@
-| **M2** | Gym world v1 "RegCo", on the fitted-physics lane with no hydraulics by design (§30.3): members seeded from perturbed SYS-GAS-1 and SYS-LIQ-1 records, contract, rate, settlement and recontracting actions, regulator and shipper personas, D-24 open balances, position-matched null arms; confirmation ensemble M ≥ 12; a fixture where a dated event changes the best cross-epoch action (D-12); a scored public forecast record whose counted outcomes have verified D-26 commitments strictly preceding both the target period's start and the earliest verifiable public disclosure of the target observation (nowcasts reported apart, never counted); reality-lane open rounds (§36.7) [TARGET]; SCN-TEXT-01; first ModelConditional orderings on `TRK-RATES-01`; at least one episode in which an over-earning policy is checked by the regulator persona through the same screen (B5 M2) | GATE-GYM-NULL-01; GATE-GYM-ENS-01; GATE-GYM-PROBE-01; GATE-GYM-AUDIT-01; GATE-GYM-TV-01; GATE-GYM-TEXT-01; GATE-CBR-02; GATE-RQ-01; GATE-DEBRIEF-01/-02 on RegCo |
+| **M2** | Gym world v1 "RegCo", on the fitted-physics lane with no hydraulics by design (§30.3): members seeded from perturbed SYS-GAS-1 and SYS-LIQ-1 records, contract, rate, settlement and recontracting actions, regulator and shipper personas, D-24 open balances, position-matched null arms; confirmation ensemble M ≥ 12; a fixture where a dated event changes the best cross-epoch action (D-12); a scored public forecast record whose counted outcomes have verified D-26 commitments strictly preceding both the target period's start and the earliest verifiable public disclosure of the target observation (nowcasts reported apart, never counted); reality-lane open rounds (§36.7) [TARGET]; SCN-TEXT-01; first ModelConditional orderings on `TRK-RATES-01`; at least one episode in which a policy whose earned return sits above the screen threshold is checked by the regulator persona through the same screen (B5 M2; INV-RB-02 wording, OPEN-015) | GATE-GYM-NULL-01; GATE-GYM-ENS-01; GATE-GYM-PROBE-01; GATE-GYM-AUDIT-01; GATE-GYM-TV-01; GATE-GYM-TEXT-01; GATE-CBR-02; GATE-RQ-01; GATE-DEBRIEF-01/-02 on RegCo |
@@ §11.12, the duplicated header (lines 2708–2709) @@
-| Verb | Inputs | Output | Typical refusals |
-|---|---|---|---|
 | Verb (`fpline alignment …`) | Class | Inputs | Output | Typical refusals |
 |---|---|---|---|---|
```

---


---

<!-- from R1-cc2.md -->
## R1-cc2-17 — Licence-rider and owner-default copies point to §54.2

- **Sections:** §29.2, §45.7 and §55.1.
- **Category:** cut/merge. **Confidence:** medium-low. **Lines saved:** about 13.

**Analysis.** The rider's terms and the D-12 owner defaults are stated in full in §54.2 (OPEN-001 and the queue), and
again in §1.4 Finding 6, §29.2, §45.7 and §55.1. The copies already differ on a legal point:
- §29.2 and §55.1 say "the rights holder's" permission;
- §54.2 and RISK-01 say "the licensor's (owner's)".

I read both rider copies, `frankensim/LICENSE:18–44` and `asupersync/LICENSE:18–44`. Both name a single individual,
the licensor, as the one who gives permission [FACT, read 2026-11-28]. A legal term should be written once. §1.4 Finding 6 stays, because it is
the thesis statement for the owner.

```diff
@@ §29.2 (lines 9313–9317) @@
-**Licence boundary (`OPEN-FSIM-LICENSE`, owner only).** `frankensim/LICENSE:18–44` applies to any covered use from M0
-onward, at every venue. Builds, access, tool delivery, tests or evaluations by or for a Restricted Party that involve
-covered software or derivatives need the rights holder's express prior written permission [FACT; B7 v8 D-12]. So
-evaluating some external model families in a gym that runs covered code waits on the owner. The default is that no
-such use occurs. Hydrotest's M0–M2 path has no frankensim dependency (D-12), so no M0–M2 gate waits on this. [DESIGN]
+**Licence boundary (`OPEN-FSIM-LICENSE`, owner only).** The rider and its D-12 default are stated once in §54.2
+(OPEN-001). For the gym, evaluating Restricted-Party model families in a gym that runs covered code waits on the
+owner. Hydrotest's M0–M2 path has no frankensim dependency, so no M0–M2 gate waits on it. [DESIGN]
@@ §45.7 (lines 12330–12335) @@
-Every sibling carries "MIT with OpenAI/Anthropic Rider" (E034). frankensim's rider (`LICENSE:18-44` @ `819d36bd9`) names
-the Restricted Parties, bars builds, access, tool delivery, tests or evaluations involving covered software by or for
-them without the rights holder's express prior written permission, and must be carried unmodified by derivatives. B7
-D-12 applies it from M0 at every venue. Hydrotest is an AI-agent evaluation environment and lifted files carry the rider
-(§41.7). This is owner-only: OPEN-FSIM-LICENSE defaults to no covered use by or for a Restricted Party, and M0–M2 do not
-depend on frankensim. It is a RISK for the owner and counsel (§53).
+Every sibling carries "MIT with OpenAI/Anthropic Rider" (E034). Its terms, D-12 default and owner are stated once in
+§54.2 (OPEN-001). For this Part, lifted files carry the rider unmodified (§41.7), and the rider is a RISK for the owner
+and counsel (RISK-01, §53).
@@ §55.1 (lines 14751–14759) @@
-shows the queue, and it is empty for M0–M5. The defaults this Part relies on:
+shows the queue, and it is empty for M0–M5. Every default this Part relies on is the one in §54.2's "Default until decided" column.
-
-- OPEN-NAMING-PUBLIC: public outputs use unnamed IDs; the named internal packet is the acceptance and audit record;
-  registration is proved by a published blinded commitment (D-26);
-- OPEN-DATA-KEY: keyless sources only, and a key-only input is `refused`; OPEN-EBB-HARVEST: no EBB collection;
-- OPEN-RB-ADOPTION: private reader trials (`rdt_` records); OPEN-LEADERBOARD: private release channel only;
-- OPEN-FSIM-LICENSE: from M0, no covered use by or for a Restricted Party without the rights holder's written
-  permission (`frankensim/LICENSE:18–44`); OPEN-RL-TRAINING: frozen arms, evaluation only;
-- OPEN-GYM-HUMANS and OPEN-OPERATOR-SHADOW: none; OPEN-ADVISORY-LIABILITY: outputs and the M6 API stay private.
```

---


---

<!-- from R1-cod1.md -->
## R1-cod1-01 · Remove the frankensim dependency that survives the dependency firewall

**Sections affected** Part II crate table and §§7.4, 10.2, 10.6 · Part V §§39.4, 41.7, 41.10, 42.3, 43.4

The M0 forecast crate imports three frankensim leaves in Part II and zero in §42.3. The M0 hash and deterministic-math lifts also import covered source even when the build graph is clean. A Ratebase fixture can therefore pass an import check while still needing a rights decision which D-12 puts outside the milestone's dependencies. Give the early build an independently sourced foundation and test the exact locked distribution, including source and test fixtures. Keep frankensim consumers behind their D-28 admission track. Source for scope and defaults is B7 FINAL D-12 and D-28. Apply that scope to other covered siblings according to their recorded rights disposition.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -1112,1 +1112,1 @@
-| `fpline-forecast` | K | Forecast registrations, proper scores, calibration records, monitors, reference classes; shared with Hydrotest (§10). It consumes `fs-evidence`, `fs-eproc` and `fs-robust` by pinned rev (D-28). |
+| `fpline-forecast` | K | Forecast registrations, proper scores, calibration records, monitors and reference classes (§10), shared with Hydrotest. Its M0–M2 implementation uses the local Claim contract and independently sourced scoring and monitoring primitives [DESIGN; D-12]. |
@@ -1670,1 +1670,1 @@
-| NL-1 | A derived claim's colour is `fs_evidence::color::compose` over its inputs and never exceeds the weakest; headlines use `fs_robust::weakest_color` [FACT, frankensim `crates/fs-evidence/src/color.rs:848`, `crates/fs-robust/src/lib.rs:181` @ `93cb0d8678`, 2026-11-27] |
+| NL-1 | The local evidence algebra composes the input ceilings and cannot exceed any of them. Headlines use the same rule. A D-28-qualified adapter must demonstrate parity on the shared colour subset and preserve any stricter local ceiling [DESIGN]. |
@@ -2166,3 +2166,3 @@
-3. **A flip margin with probability `NotStated`**: the smallest perturbation that changes the decision, from
-   `fs_evidence::FlippingUnknown` [FACT, frankensim `crates/fs-evidence/src/uncertainty.rs:847` @ `93cb0d8678`]. It
-   is the honest default when no reference class is verified.
+3. **A flip margin with probability `NotStated` [DESIGN]**: the smallest registered perturbation that changes the
+   decision. Use this default without a verified reference class. A D-28-qualified `FlippingUnknown` adapter can
+   supply the same interface after parity on the local fixtures.
@@ -2288,2 +2288,2 @@
-| Coverage | Interval hit rate vs nominal | `fs_eproc::BernoulliMixtureCs` [FACT, frankensim `crates/fs-eproc/src/bernoulli.rs:68`]. Valid only on 1-step-ahead, non-overlapping forecasts. |
-| PairwiseRace | Model A vs model B on a shared loss | `fs_eproc::PairwiseRace` [FACT, `crates/fs-eproc/src/lib.rs:171`]; refuses losses outside its declared span |
+| Coverage | Interval hit rate vs nominal | Local Bernoulli mixture confidence sequence with its registered conditional-coverage assumptions and non-overlapping, one-step-ahead admission rule [DESIGN]. |
+| PairwiseRace | Model A vs model B on a shared loss | Local sequential comparison with a named loss-span and null contract. Refuse out-of-span losses and keep unqualified monitoring descriptive. Qualify any later D-28 adapter against the same fixtures [DESIGN]. |
@@ -11160,4 +11160,1 @@
-- **Hash implementation at M0 [DESIGN].** The D-12 firewall forbids an M0 build dependency on frankensim, so
-  `fpline-core::hash` lifts `fs-blake3/src/lib.rs` with a `lifts.toml` row, exactly as mining did
-  (`franken_mining/registries/lifts.toml:25-31` @ `1ea859e77`) [FACT for the precedent]. At M3 the lift retires in
-  favour of the leaf closure's `fs-blake3` if a 10⁴-input golden digest matches (§41.7).
+- **Hash implementation at M0 [DESIGN].** Select and pin an independently sourced BLAKE3 implementation with documented provenance and rights disposition. Verify official digest vectors and the canonical batch and CAS encodings. Keep the algorithm and durable bytes fixed across any qualified implementation replacement.
@@ -11679,5 +11676,3 @@
-| Planned lift | Why it is lifted, not consumed | Retires when |
-|---|---|---|
-| `fs-blake3/src/lib.rs` → `fpline-core::hash` | M0 needs BLAKE3 for the CAS before the D-12 firewall allows frankensim | M3, if the leaf's 10⁴-input golden digest matches |
-| `fs-math/src/det.rs` → `fpline-core::det` | M0 Ratebase and the M1 gym need deterministic transcendentals (§43.4) | Same |
-| `xtask/src/matdb_pack.rs` → `fpline-matdb-pack` (only if INT-FSIM-PACK-00 fails) | The compiler is not in a leaf | `fs-matdb-compile` lands (ask C7) |
+| Planned lift | When eligible | Retires when |
+|---|---|---|
+| `xtask/src/matdb_pack.rs` → `fpline-matdb-pack` | After a failed INT-FSIM-PACK-00 spike and an applicable recorded rights disposition (D-12, D-28) | `fs-matdb-compile` lands (ask C7) |
@@ -11730,3 +11725,1 @@
-- **Milestones.** M0: lifts of hash and det. M1: the `fpline-eos` port and the `fpline-integrity` cards. M3: FD-FSIM-00
-  leaves, GATE-EOS-NIST, card tranches T1 and T2, the pack spike (or lift), GATE-GYM-MEMO-01. M4: simworker. M5: the
-  integrity FEM cross-checks for the evidence map. M6: first donations merged [TARGET].
+- **Milestones [DESIGN].** M0: independently sourced hash and deterministic arithmetic. M1: clean-room `fpline-eos` and `fpline-integrity` cards. M3: admitted FD-FSIM-00 leaves, GATE-EOS-NIST, card tranches T1 and T2, the pack spike or eligible lift, and GATE-GYM-MEMO-01. M4: simworker. M5: qualified integrity FEM cross-checks. M6: first donations merged [TARGET].
@@ -11797,1 +11790,1 @@
-| `fpline-core` | S0 | Trench, Plumb | std; lifted hash and det (§41.7) | 8 | M0 |
+| `fpline-core` | S0 | Trench, Plumb | pinned independent hash and deterministic arithmetic providers (§39.4, §43.4) | 8 | M0 |
@@ -11998,4 +11991,1 @@
-- **Transcendentals.** K and E outputs use `fpline-core::det` (exp, ln, pow, sin, cos, atan2, cbrt), lifted from
-  `fs-math/src/det.rs` as mining did (`franken_mining/registries/lifts.toml:17-23`). `f64::exp` and the other libm calls
-  are `clippy::disallowed_methods` in K and E. `sqrt` is IEEE correctly rounded and allowed. `mul_add` is used only
-  inside `det`.
+- **Transcendentals [DESIGN].** K and E call a small project-owned `det` interface backed by independently sourced, pinned implementations for the functions each milestone needs. Admit functions individually with an independent numerical oracle and KA-SUB-12 replay vectors. Keep direct platform-libm calls outside certified paths and pin the provider and flags in the stack lock. As part of M0–M2 scope checks, verify the wedge and RegCo profiles from a checkout containing only declared inputs, with neither frankensim nor FA artifacts. Inspect the resolved build, test and tooling closures and the source/fixture manifest, including copied code. Record covered dependencies under D-12 before build, tool delivery or evaluation.
```

**Confidence** high  
**Category** architecture


---

<!-- from R1-cod2.md -->
## R1-cod2-07 Give allocation closure one owner and book the OBA leg explicitly

**Sections** §14.6 and §17.3.4

**Category** cut/merge · **Confidence** high

The plan currently specifies both confirmed-nomination and scheduled-quantity pro rata, and the Gasday sum excludes the operator entry that makes an OBA close. In a synthetic point-day with 95 Dth measured and 100 Dth scheduled, the balancing leg must be −5 Dth or the system either refuses a valid allocation or silently changes shipper title. D-08 requires exact closure. Preserve posted precision with integer minor units and reject undefined allocations with a typed reason. The OBA obligation applies at interconnections with another interstate or intrastate pipeline. [18 CFR §284.12(b)(2)(i), edition 2026-11-25](https://www.ecfr.gov/current/title-18/chapter-I/subchapter-I/part-284/subpart-A/section-284.12).

~~~diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -3892,6 +3892,8 @@
-  Σ_parties alloc_binding(p, d, party)⁽ᵛ⁾ = M(p, d)⁽ᵛ⁾, exactly.
-
-**Integer arithmetic for ±0** [DESIGN]. Allocations are integer Dth (integer bbl for liquids). Every method computes
-rational shares, then assigns the integer residue by largest remainder, ties broken by the method's declared rank
-order. *Why:* D-08 requires ±0, which floating shares with a tolerance cannot meet. *Alternative beaten:* decimal
-allocations with a rounding line, which create an un-owned residue every day.
+  Σ_alloc_accounts alloc_binding(p, d, account)⁽ᵛ⁾ = M(p, d)⁽ᵛ⁾, exactly.
+
+**[DESIGN]** Allocate in signed integer counts of the authoritative settlement quantum for the point, quantity
+basis and vintage. Use exact rational shares. The PDA supplies the determinant, rounding order and lawful
+residue account. Apply largest remainder only where that rule permits it. Preserve direction, component and
+base in closure keys. Refuse an undefined sharing denominator with nonzero measurement unless the effective
+PDA supplies an eligible residual account. The OBA operator leg lives in a typed account alongside shipper
+allocations and is eligible for an opposite-signed correction.
@@ -3905,1 +3907,1 @@
-| Pro rata | By confirmed nominations | Largest remainder |
+| Pro rata | Use the effective PDA's cited weights, e.g. confirmed nominations or final scheduled quantities. | Apply its declared remainder rule. |
@@ -4828,23 +4830,6 @@
-D-08 requires that at commit, for each point p and gas day d:
-
-  Σ_{shipper, contract} alc(p, d) = M(p, d)   exactly (±0)
-
-where M is the measured quantity at its measurement vintage. The allocation methods are tariff or OBA parameters:
-
-| Method | Rule | Typical use |
-|---|---|---|
-| Pro rata to scheduled | alc_n = M · q_s,n / Σ q_s | default at multi-shipper points |
-| Ranked | fill in the order declared by the point operator | operator's predetermined allocation |
-| Operator-take-all (OBA) | shippers get their scheduled quantities; M − Σ q_s goes to the OBA balance | interconnects with OBAs (284.12(b)(2)(i) requires OBAs at all interconnects [V-eCFR]) |
-| Swing | one designated shipper absorbs the difference | single-supplier points |
-
-Measurement corrections stay open for 6 + 3 months (D-08). A correction re-allocates under the method in force on
-the original gas day and creates prior-period adjustments. It never silently restates a posted allocation, because
-records are bitemporal (D-07).
-
-System title balance closes at period end:
-
-  Σ receipts − Σ deliveries − fuel retained − ΔLinepack − Δstorage = LAUF
-
-LAUF is a residual, never attributed to a shipper except through the tariff's in-kind retention percentage
-(INV-SCHED-07; D-08). The LAUF posterior is §11's, not Gasday's.
+**[DESIGN]** Gasday passes immutable confirmed and scheduled inputs to Prover's single allocation and vintage
+contract (§14.6–§14.7) and consumes its binding shipper and OBA-account rows for settlement. Require exact
+closure by vintage before commit (D-08). A PPA replays the effective original PDA and books only the signed
+delta against the previous accepted vintage. Physical and title close use §14.7. [TARGET] Exercise a 95 Dth
+point with 100 Dth scheduled, a −5 Dth OBA leg and a later corrected meter vintage with an unchanged shipper
+schedule. In a separate point-day, show that confirmed and scheduled weights yield distinct, authorized results.
@@ -4921,1 +4906,1 @@
-| INV-SCHED-01 | Allocation completeness: Σ alc(p, d) = M(p, d) at commit, per point-day, at the stated measurement vintage (D-08) |
+| INV-SCHED-01 | Exact point-day allocation closure includes eligible shipper/contract and OBA operator accounts at the authoritative measurement vintage (§14.6, D-08). |
~~~

