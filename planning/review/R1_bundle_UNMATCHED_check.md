# Round 1 items routed to UNMATCHED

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
## R1-cc1-07: 21 register gates tagged M0–M2 have no building bead; make tags and closures agree

**Sections:** §52.3 (GATE-GATE-01 and the retagged rows) and §57.8.

**The orphans.** §51.10 computes each milestone from the register's tags. These §52.3 ids, tagged M0–M2, appear nowhere in Part VIII, neither in a bead row nor in a §55 acceptance table:
- **M0:** KA-MEAS-05, GATE-FILE-05, KA-SUB-13 and KA-DATA-10;
- **M1:** KILL-TRF-ORDER, KA-STOR-01, KA-STOR-02, KA-CRYO-01, KA-HOOP-06, KA-CON-02, KA-BLOW-02 and GATE-BLOW-02;
- **M2:** KA-MKT-01, KA-SCHED-03, KA-SCHED-05, GATE-GIRTH-REPRO-01, GATE-FA-01, KILL-FA-SCALE, KILL-FA-FIT, GATE-GYM-AUDIT-01 and GATE-GYM-BOUND-01;
- **every release:** GATE-GYM-REPLAY-01.

Each one either blocks its milestone for ever or is silently ignored, and the §55 tables disagree with the register.

**Some orphans are substantive:**
- **GATE-GYM-AUDIT-01, the D-23 conduct audit,** is a precondition of BD-203 ("after a D-23 audit of every auxiliary episode") and of KILL-RLPIPE. No bead builds the violator arms.
- **GATE-GYM-BOUND-01** supplies H_hi for interval G.
- **KA-STOR-01, KA-STOR-02 and KA-CRYO-01** are tagged M1, but Cushion and Cryo ship as M4 scoped modules (BD-222).

**Rows in later milestones.** 17 M3, 6 M4 and 2 M5 rows are also unnamed by any epic. That is expected until each epic is decomposed (§57.1), and the extended check catches them at that round.

**The fix:**
- GATE-GATE-01 gains a two-way check between tags and closures;
- a new §57.8 item assigns each orphan to a bead;
- the rows whose delivery lies elsewhere are retagged.

I am confident about the defect. Each proposed home is a proposal for the owning section to confirm.

```diff
-| GATE-GATE-01 | §39.8, §52 | K · every id has a gate row (IW-07) | `registries/gates.toml` against every GATE-, KA- and KILL- id in the assembled plan | Every id has a row with a command or a declared `manual{evidence_kind}`; 0 orphans; 0 duplicate definitions | M0 | Milestone not computable; `xtask check-facts` blocks |
+| GATE-GATE-01 | §39.8, §52 | K · every id has a gate row (IW-07) | `registries/gates.toml` against every GATE-, KA- and KILL- id in the assembled plan, and against the §57 bead rows | Every id has a row with a command or a declared `manual{evidence_kind}`; 0 orphans; 0 duplicate definitions. Tags and closures agree both ways: every row tagged Mn names a bead in the closure of that milestone's GATE-DLV bead that writes its `gtr_`, and every gate in a §55 acceptance table is tagged with that milestone (epic milestones are checked at their decomposition round) | M0 | Milestone not computable; `xtask check-facts` blocks |
```

```diff
-| KA-SUB-13 | §43 | K · allocation exactness | 10⁶ random splits | Exact | M0 | Commit blocked |
+| KA-SUB-13 | §43 | K · allocation exactness | 10⁶ random splits | Exact | M1 (BD-160; no M0 bead allocates) | Commit blocked |
```

```diff
-| KA-STOR-01 | §20 | K · ratchets | Hand-built ratchet case | Exact | M1 | Ratchets off |
-| KA-STOR-02 | §20 | K · intrinsic storage value | Two-period LP | Spread × min(capacity, ratchets), exact | M1 | Storage value not shown |
-| KA-CRYO-01 | §20 | K · keep-whole arithmetic | DR ethane example | $6,880 and −$20,120 a day, exact | M1 | Cryo economics off |
+| KA-STOR-01 | §20 | K · ratchets | Hand-built ratchet case | Exact | M4 (BD-222) | Ratchets off |
+| KA-STOR-02 | §20 | K · intrinsic storage value | Two-period LP | Spread × min(capacity, ratchets), exact | M4 (BD-222) | Storage value not shown |
+| KA-CRYO-01 | §20 | K · keep-whole arithmetic | DR ethane example | $6,880 and −$20,120 a day, exact | M4 (BD-222) | Cryo economics off |
```

```diff
-| GATE-CRYO-01 | §20 | R · plant balance | Synthetic plants; Alliance/Aux Sable as SYS-GAS-1 | Closure | M1 synthetic; M4 Alliance | Cryo synthetic only |
+| GATE-CRYO-01 | §20 | R · plant balance | Synthetic plants; Alliance/Aux Sable as SYS-GAS-1 | Closure | M4, synthetic and Alliance (BD-222; no M1 bead builds Cryo) | Cryo synthetic only |
```

```diff
-| KA-DATA-10 | §47, §48 | K · EBB retention probe | Bisection over GTN's recorded responses on a pinned replay; a live re-probe | Replay returns 2015-06-01 as the first served gas day, exactly; a live probe records the same floor or a moved one as a FACT | M0 replay; live probe only under OPEN-EBB-HARVEST | Retention floor `Assumed` |
+| KA-DATA-10 | §47, §48 | K · EBB retention probe | Bisection over GTN's recorded responses on a pinned replay; a live re-probe | Replay returns 2015-06-01 as the first served gas day, exactly; a live probe records the same floor or a moved one as a FACT | Class `cond:OPEN-EBB-HARVEST` (BD-068); WP-06 work sits outside every acceptance closure, so no milestone tags it | Retention floor `Assumed` |
```

```diff
   the two INT ids, and P3b and P7 agree GATE-TRF-02's milestone.
+- **OPEN-DLV-12 (register gates with no builder; proposed homes).** A script over §52.3 and Part VIII found 21 ids
+  tagged M0–M2 that no bead row or §55 table names. GATE-GATE-01 now checks this both ways. Proposed homes, for the
+  owning sections to confirm:
+
+  | Gate (register tag) | Proposed home | Note |
+  |---|---|---|
+  | KA-MEAS-05 (M0–M1) | BD-084 | The cross-schedule screen already computes it; add the id to its acceptance |
+  | GATE-FILE-05 (M0) | BD-019 | Add Stamp's flag-content rows to the 300-pair corpus |
+  | KA-SUB-13 (M0) | BD-160, retagged M1 | No M0 bead allocates |
+  | KA-DATA-10 (M0 replay) | BD-068, `cond:OPEN-EBB-HARVEST` | WP-06 sits outside every closure |
+  | KILL-TRF-ORDER (M1) | BD-233 (R1-cc1-11) | Needs D-38's reconstructable case book |
+  | KA-STOR-01, -02; KA-CRYO-01; GATE-CRYO-01's M1 half | BD-222, retagged M4 | Cushion and Cryo are M4 scoped modules (D-39 item 8) |
+  | KA-HOOP-06 (M1) | BD-166, BD-167 | Join §55.4's KA-HOOP-01..04 row |
+  | KA-CON-02 (M1) | BD-168 | Detector run lengths for the console automata |
+  | GATE-BLOW-02 (M1) | BD-165 | An instance of GATE-REG-02, which BD-165 passes |
+  | KA-BLOW-02 (M1) | BD-166, or BD-222 retagged M4 | §24 decides whether W-14A/B is an M1 regime card |
+  | KA-MKT-01 (M2) | Retag M3 | No bead harvests EIA-923 or EIA-930; Hub's demand nodes are M3 (§15.9) |
+  | KA-SCHED-03, -05 (M2) | BD-188 | Bumping and cash-out are in its automaton |
+  | GATE-GIRTH-REPRO-01 (M2) | BD-199 | The profile's rebuild check |
+  | GATE-FA-01, KILL-FA-SCALE, KILL-FA-FIT (M2) | BD-196, class `record` | "No deliverable depends on it" |
+  | GATE-GYM-AUDIT-01 (M2) | BD-187 | BD-203's D-23 audit needs the violator arms; they are scripted arms like the nulls |
+  | GATE-GYM-BOUND-01 (M2) | BD-187, class `record` | N-OMNI is the bound (Appendix A.5); kind D |
+  | GATE-GYM-REPLAY-01 (every release) | BD-177 and every later release bead | `fpline gym verify` on each rank-feeding bundle |
```

**Confidence:** high on the defect; medium on each home. **Category:** correctness.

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
## R1-cc1-10: OPEN-SUB-4 has no workable default, so GATE-STORE-01 cannot pass at M0

**Sections:** §54.3 OPEN-SUB-4 and §52.3 GATE-STORE-01. The §39 SLO table header in Part V says "[TARGET, on the OPEN-SUB-4 reference host]".

**The defect.**
- GATE-STORE-01 is an M0 kill gate (✖ KILL-FSQL path) whose F half is SLO-SUB-03: a rebuild in at most 10 minutes "on the OPEN-SUB-4 reference host".
- OPEN-SUB-4 is an owner item. Its interim state is "SLOs reported per host and not certified".
- So under owner silence the F half can never pass. In the worst case a missing hardware decision fires a storage-engine kill.
- D-19's GATE-PHYS-THRU ("on one core") has the same exposure from M3.

**The fix.** Default to a pinned CI reference runner, described by a hardware manifest; an owner-named host later re-runs every F half.

```diff
-| OPEN-SUB-4 | The reference host hardware behind every §39 SLO | Owner | Owner names the host | SLOs reported per host and not certified | M0 | Open |
+| OPEN-SUB-4 | The reference host hardware behind every §39 SLO | Owner | Owner names a host; until then the default is the CI reference runner, fixed by a hardware manifest (CPU model, cores, RAM, storage class, OS image) pinned in `gates.toml` by BD-097 | SLOs certified on the pinned runner, never on an unrecorded machine; a later owner-named host re-runs every F half | M0 | Open (default applies; non-blocking) |
```

```diff
-| GATE-STORE-01 | §39 | K and F · rebuildable projections | Ratebase facts 2020–2025 from log and CAS | Identical digests on two rebuilds, within SLO-SUB-03 | M0 | ✖ KILL-FSQL path |
+| GATE-STORE-01 | §39 | K and F · rebuildable projections | Ratebase facts 2020–2025 from log and CAS | Identical digests on two rebuilds, within SLO-SUB-03 on the pinned reference host (OPEN-SUB-4 default) | M0 | ✖ KILL-FSQL path |
```

**Confidence:** medium-high. **Category:** robustness.

---


---

<!-- from R1-cc1.md -->
## R1-cc1-11: KILL-TRF-ORDER is an M1 kill gate on the first bet, with no bead and without D-38's reconstructability rule

**Sections:** §52.3 KILL-TRF-ORDER, §57.4 (a new BD-233) and BD-184.

**Why the gate matters.** KILL-TRF-ORDER decides the build order behind BET-01, and when it fires the operational optimisers are "moved earlier".

**The defects.**
- No bead computes it (R1-cc1-07).
- Its register row compares "Event stakes vs operations capture" as a ratio of at least 3.
- FINAL D-38 removed the unreconstructable event multiples (F58) and allows "event-to-operations multiples" only with "a reconstructable numerator, denominator, scope and cohort".
- Part III §19 (line 4360) and BET-01 (line 699) already carry that condition; the register does not.

**The fix.**
- Add the condition to the register row.
- Add one M1 bead that freezes the case book before any ratio is computed.
- BD-184's Depends on gains BD-233. Apply this on top of R1-cc1-01's edit to the same row.

```diff
-| KILL-TRF-ORDER | §19 | R · build order (D-38) | Event stakes vs operations capture, 10 gas and 5 crude pipelines | Ratio ≥ 3 for > 70% of pipelines | M1 | ✖ Operational optimisers moved earlier |
+| KILL-TRF-ORDER | §19 | R · build order (D-38) | A reconstructable public case book (BD-233): 10 gas and 5 crude pipelines, each ratio's numerator, denominator, scope and cohort frozen and receipted before any ratio is computed (D-38; B7 F58) | Ratio ≥ 3 for > 70% of pipelines | M1 (class `kill`; class `record` until the case book is frozen) | ✖ Operational optimisers moved earlier |
```

```diff
 | BD-139 | `fpline-firm` algebra: release, recall, segmentation, flexible points and ROFR; KA-CAP-01 | task | WP-15 | BD-138 | Each hand-built case per numbered provision of 284.8, 284.12(b)(1)(ii) and 284.221(d) matches its regulatory outcome | `fpline-firm` first ships at M1 (P5 §42.3); the full ladder is M4 (BD-216). |
+| BD-233 | Position-event case book for KILL-TRF-ORDER (D-38): 10 gas and 5 crude pipelines; per pipeline, the dated events (expiries and ROFR, rate events, open seasons) with their stakes, and the owner-captured operations value under CaptureAttribution | task | WP-15 | BD-088, BD-138, BD-084 | Before any ratio is computed, the cohort, scope, numerator and denominator definitions are frozen and receipted (GATE-CORE-12); each ratio cites its filings; KILL-TRF-ORDER recorded; detailed logging | D-38 (B7 F46, F58, F63) removed unreconstructable event multiples; this bead makes the M1 build-order kill computable on the same terms. The ≤ 2.5% figure enters only as a labelled scenario for in-kind systems, and the roughly 19% of filers without in-kind recovery follow OPEN-THESIS-1. |
```

**Confidence:** medium. **Category:** correctness.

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
## R1-cc1-14: GATE-DATA-08 freezes a slot forever if B7's quickie figures do not reproduce

**Sections:** §52.3 GATE-DATA-08 and §55.3. It is an M0 acceptance item through BD-059 and BD-087.

**The defect.**
- GATE-DATA-08 must reproduce B7's BoundaryCoverage values to within 0.1 pp, and its fallback is "Slot frozen until reproduced".
- If the reproduction from raw bytes differs, for example after a CER file revision or a vintage choice [HYP], M0 waits indefinitely on a number from an earlier planning run.
- Viking's whole margin is 0.66 pp, so a disagreement of more than 0.1 pp can change whether the slot qualifies.

**The fix.** A recorded adjudication path. It changes no part of D-14 now; it says what happens if new evidence arrives.

```diff
-| GATE-DATA-08 | §50 | R · BoundaryCoverage reproduction | Raw CER and FERC bytes for the §50.3 systems | Within 0.1 pp of the D_B7 FINAL D-14 values: Alliance minimum 87.57% (2024 Q3), Viking minimum 80.66% (2025 Q1), GTN 78.38% and 79.26% (2024, 2025 receipts) [FACT]; NBPL 0/12 quarters | M0 | Slot frozen until reproduced |
+| GATE-DATA-08 | §50 | R · BoundaryCoverage reproduction | Raw CER and FERC bytes for the §50.3 systems | Within 0.1 pp of the D_B7 FINAL D-14 values: Alliance minimum 87.57% (2024 Q3), Viking minimum 80.66% (2025 Q1), GTN 78.38% and 79.26% (2024, 2025 receipts) [FACT]; NBPL 0/12 quarters | M0 | On a larger difference, both values and the classified cause (source vintage, heat basis, calendar window, entity match) are recorded; the lead re-applies D-14's rule to the reproduced values as `RE-OPEN D-14` evidence, and the slot follows that result. The slot is never frozen indefinitely |
```

**Confidence:** medium. **Category:** robustness.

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
## R1-cc1-16: OPEN-006 names GATE-DLV-04 for the operator lane; the lane is M5 (GATE-DLV-05)

**Sections:** §54.2 OPEN-006.

**The defect.**
- GATE-DLV-00…06 map to M0…M6, and the operator lane is M5: §55.8, BD-225, and GATE-OT-01 "before any M5 operator lane".
- WP-28's "after GATE-DLV-04" is correct, since the lane starts after the M4 record.
- But OPEN-006's "GATE-DLV-04's partner lane" names the wrong record. The same slip in the §52.3 GATE-DLV row is fixed in R1-cc1-01.

```diff
-| **OPEN-006 · OPEN-OPERATOR-SHADOW** [OPEN-SAFE-3, OPEN-SAFE-9; B5 §12 Q6] | Any real-operator shadow deployment or data partner, including offering AOC scenarios; needs a written data agreement | Owner | None; M5 is the public-data evidence map only; operations scores `ModelledUncalibrated` | GATE-DLV-04's partner lane (after GATE-OT-01) | 2028-11-30 |
+| **OPEN-006 · OPEN-OPERATOR-SHADOW** [OPEN-SAFE-3, OPEN-SAFE-9; B5 §12 Q6] | Any real-operator shadow deployment or data partner, including offering AOC scenarios; needs a written data agreement | Owner | None; M5 is the public-data evidence map only; operations scores `ModelledUncalibrated` | GATE-DLV-05's partner lane (after GATE-OT-01), class `cond:OPEN-OPERATOR-SHADOW` | 2028-11-30 |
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
## R1-cc1-18: Appendix F defines P0 as "blocks a milestone gate" and also says no milestone waits on a sibling

**Sections:** Appendix F preamble and F.1 (UA-FSIM-02).

**The contradiction.**
- Two sentences in the preamble contradict each other.
- UA-FSIM-02 is P0 "(GATE-FSIM-LEAF-01, end of M1)", but that spike (BD-170) is "outside every acceptance closure".
- Read with the current definition, P0 asks would make M1 wait on frankensim, which D-12 forbids.

```diff
-[DESIGN] for the request. Priority: **P0** blocks a milestone gate, **P1** removes a fallback or a local
-duplicate, **P2** is a convenience. Every ask has a local fallback (§41.3, §40.2), so no milestone waits on a
-sibling.
+[DESIGN] for the request. Priority: **P0** means that without the ask a named gate runs on its local fallback
+(§41.3, §40.2). The gate still closes, so no milestone waits on a sibling. **P1** removes a fallback or a local
+duplicate; **P2** is a convenience.
```

```diff
-| UA-FSIM-02 leaf contract | D-28 leaf list; fs-matdb closure is 7 crates, fs-thermochem 8 (MOR C097, E110) | A per-leaf CONTRACT.md stating closure, features and supported toolchain, kept current at each rev | P0 (GATE-FSIM-LEAF-01, end of M1) |
+| UA-FSIM-02 leaf contract | D-28 leaf list; fs-matdb closure is 7 crates, fs-thermochem 8 (MOR C097, E110) | A per-leaf CONTRACT.md stating closure, features and supported toolchain, kept current at each rev | P0 (GATE-FSIM-LEAF-01, end of M1; the spike BD-170 is in no acceptance closure) |
```

**Confidence:** high. **Category:** correctness.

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

<!-- from R1-cc1.md -->
## R1-cc1-21: Checked, no change: Appendices C, D, E.12–E.14 and K

**Sections:** Appendices C, D, E and K.

**Appendix D.** I recomputed every card's EV, EVPI, EVSI, posteriors and flip points (D.1–D.8). All reproduce, including these:

| Card | Figures |
|---|---|
| D.1 | 182 / 216 / 230; EVPI 12.0; EVSI 4.40; flip at p = 65/85 |
| D.3 | EVSI = 166.5a − 99; the prior threshold 135/153 |
| D.4 | 148; 66.47; and, with the 2.5× tail, 121.0, EVSI 6.00 and q = 0.419 |
| D.5 | 13.4; 5.64; 3.17 |
| D.6 | −30.4; 4.80; 2.88 |
| D.7 | P* = 0.00299; F3's flip at 0.398 |
| D.8 | 0.4725 / 0.72; EVPI 0.1575 |

**Appendices E.12–E.14:**
- P[Bin(12, 0.869284) ≥ 10] = 0.79999;
- the adjacent-swap W = 0.90 at k = 4;
- the e-values 2.6955 (62/90) and 20.22 (103/150);
- the exact Spearman tails at n = 8: 4,358/40,320 for Σd² ≤ 42 and 1,939/40,320 = 0.04809 for Σd² ≤ 30.

**Appendix K:**

| Section | Figures |
|---|---|
| K.1 | The largest-remainder allocation 558,577 / 299,237 / 41,561 / 8,312 / 13,715 sums to 921,402; imbalances −2,348 |
| K.2(a) | AΣAᵀ = 3.512×10⁹; χ² = 0.114; σ = 59,263; adjustments −14,236 / +3,453 / +2,278 / +33 |
| K.5 | PVs 383.15, 871.63 and 598.63 |
| K.6 | Every G interval, τ, vote, both-run intersection and leg share; W = 0.964 and 0.936 |
| K.7 | Margins and the heat range |

**Appendix C** is consistent with the IW homes the Parts use.

**Not checked:** Appendix J's holdings against the eCFR, which belong to the cod2 and cod3 lanes. **Appendix H** is an acknowledged placeholder for this fold-in.

**Confidence:** high. **Category:** none; no change.


---

<!-- from R1-cc2.md -->
## R1-cc2-19 — Checked: no change needed

- **Category:** none. **Confidence:** high.

I checked each of these for duplication or a missing workflow, and each holds as written:
- **Counterparty credit** is covered: `CreditPosition`, PL05-8 collateral, SCN-CREDIT-01 and DC-C4.
- **§3's reader questions against the sections' own Q-tables.** They use distinct ids and do not duplicate one
  another.
- **Appendix D against §26.3.** D gives worked EV matrices, and §26.3 gives the record schemas. They complement each
  other.
- **The verb registry** is legitimately spread across its owning sections, with §44.3 as the index.
- **Billing** is covered by the §19.3 invoice formula, and **O&M capture** by the COS-embedded class (§19.7.3).
- **K.6 against §37.5.** K.6 is the only worked example of Panel W on a four-arm order, and the only one where a
  candidate passes the qualified-cell leg but fails KILL-RLPIPE's all-cell leg. §37.5 is the end-to-end campaign. Keep
  both; R1-cc2-03 trims only K.6's budget restatement and its stale sentence.
- **The §57 bead tables** are cc1's lens. I left them out.


---

<!-- from R1-cod1.md -->
## R1-cod1-14 · Keep operative legal terms and derived calculations distinct

**Sections affected** Part II §§8.3–8.5, 8.7–8.8

The single finality number cannot say whether an instrument still applies after a remand without vacatur. The arithmetic example also turns a rate and MDQ into a LegalFact, although INV-CORE-14 requires an act and §6 forbids the system creating one in Shadow and Live. Treat every calculation as a claim over effective terms until an issuer's actual record establishes a further legal act. Gate use on the applicable status dimensions together, with the refund exposure carried as a linked claim. This preserves D-07's four distinguishing statuses.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -1866,1 +1866,1 @@
-| `status`, `status_history` | §8.4 automaton for the kind | History is a chain of superseding records |
+| `status`, `status_history` | §8.4 automaton for the kind, with explicit operability, refund condition and review/finality facets [DESIGN] | History is a chain of superseding records |
@@ -1902,2 +1902,4 @@
-**Meet rule** [DESIGN]. A derived LegalFact (a charge from a rate and an allocation) takes the *minimum* finality of
-its inputs, so a charge at an `EffectiveSubjectToRefund` rate is subject to refund and carries an NL-18 exposure Claim.
+**Composition [DESIGN].** Evaluate operability at the queried effective interval and knowledge cut. Carry every material
+refund condition forward and preserve review/finality and vacatur as separate facets. When operative sources conflict
+and the rule cannot choose, return an unresolved legal basis. Calculation alone creates a Claim citing those facets
+and the underlying instruments. A subsequent authorized issuer act can establish a LegalFact linked to it.
@@ -1924,1 +1926,1 @@
-| Bill in the gym | `EffectiveSubjectToRefund` or `Final` | 222 |
+| Bill in the gym | Operative at billing time under the pinned knowledge cut, with applicable refund condition preserved and its exposure recorded | 222 |
@@ -1948,2 +1950,3 @@
-1. **LegalFact × LegalFact → LegalFact.** A reservation charge is rate × MDQ × days. Its status is the meet (§8.4).
-   No evidence class appears.
+1. **Calculation on LegalFacts → Claim [DESIGN].** Rate × MDQ × days produces an exact computed charge with its
+   input status facets and exposure, pending a named issuer's billing act. A filed, billed or adjudicated charge can
+   be ingested as a LegalFact when its act and instrument are present.
@@ -1964,1 +1967,1 @@
-- Reservation: 0.40 × 500,000 × 31 = $6,200,000. It is a pure LegalFact and no correction touches it.
+- Reservation: 0.40 × 500,000 × 31 = $6,200,000, an exact charge calculation. An issued charge references the operative rate and MDQ and the simulated or ingested billing act.
@@ -1970,1 +1973,1 @@
-- If the usage rate is `EffectiveSubjectToRefund`, every usage line above carries that status (rule 1).
+- Under `EffectiveSubjectToRefund`, the calculated and issued usage lines both preserve the applicable refund condition and link its exposure Claim.
@@ -1986,1 +1989,1 @@
-| INV-CORE-15 | A derived LegalFact's finality is the meet of its inputs'; revenue collected subject to refund carries an exposure Claim. |
+| INV-CORE-15 | Revenue collected subject to refund carries an exposure Claim. Calculation preserves each operative input's restrictions, with a separate issuer act required for any resulting LegalFact. GATE-CORE-06 includes an effective rate under review, a remand without vacatur, a supersession and a computed-only charge [TARGET]. |
```

**Confidence** high  
**Category** correctness


---

<!-- from R1-cod1.md -->
## R1-cod1-25 · Preserve exact per-point EOS qualification and the direct compute boundary

**Sections affected** Part V §§38.8, 41.6, 43.5

The EOS table and tolerance registry permit an absolute tolerance for small nonzero values. B7 FINAL D-18 requires relative parity at every nonzero published comparison point, with a separate exact-zero check. §38.8 can also send thermodynamic fallback work to the simworker without distinguishing an offline job from a call in a Newton loop. Apply the binding D-18 comparison on the original point mapping and D-28's direct-call boundary so a numerically loose or slow fallback cannot inherit an admitted receipt.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -11007,3 +11007,3 @@
-- **If `generic_const_exprs` regresses** on the suite toolchain, only the adapters are affected. They move to a
-  satellite workspace on frankensim's toolchain, or thermodynamic queries go through the simworker (KILL-LEAF, §41.3).
-  The upstream ask is UA-FSIM-03 (the documented stable fallback) [DESIGN].
+- **Toolchain fallback [DESIGN; D-28].** Keep the confined adapter on a qualified direct constellation or select a
+  qualified local implementation when the leaf fails admission. Reserve subprocesses for whole jobs under §41.8.
+  UA-FSIM-03 tracks the upstream stable fallback.
@@ -11651,1 +11651,1 @@
-| `fpline-eos` | GERG-2008 (Kunz and Wagner, 2012; the basis of ISO 20765-2 and AGA Report No. 8 Part 2) and AGA-8 DETAIL, ported clean-room only from NIST's public-domain C, Fortran and VB sources; the unlicensed contributed Rust directory is never ported (OPEN-FLU-2) | `fs-gerg` | GATE-EOS-NIST: relative error ≤ 1 × 10⁻⁸ at every published NIST comparison point (D-18), and absolute error ≤ 10⁻⁸ where the reference value is below a zero threshold recorded in the tolerance row before the run (OPEN-FLU-1: relative error is undefined near zero); exact zeros checked explicitly | M1 port; gate by M3 |
+| `fpline-eos` | GERG-2008 and AGA-8 DETAIL, ported clean-room from eligible NIST public-domain references (OPEN-FLU-2) | `fs-gerg` | GATE-EOS-NIST [TARGET; B7 FINAL D-18]: pinned mixture/state/unit mapping and relative error ≤ 1 × 10⁻⁸ on every nonzero published comparison. Check exact zero explicitly with the frozen numerical convention. Qualify application domains independently of reference parity. | M1 port; gate by M3 |
@@ -12012,3 +12012,3 @@
-  rows: mass conservation ≤ 10⁻¹² relative per step (GATE-PHYS-VER); route metamorphic QoI invariance ≤ 10⁻⁹ (D-17);
-  GERG-2008 and AGA-8 DETAIL versus NIST ≤ 1 × 10⁻⁸ relative, and ≤ 10⁻⁸ absolute below the row's recorded zero
-  threshold (D-18, OPEN-FLU-1); allocation identity exactly 0 (§39.6).
+  rows [TARGET]: mass conservation ≤ 10⁻¹² relative per step (GATE-PHYS-VER), route metamorphic QoI invariance ≤ 10⁻⁹
+  (D-17), GATE-EOS-NIST per-point relative error ≤ 1 × 10⁻⁸ on nonzero references with their pinned units, explicit
+  exact-zero checks with the frozen convention (D-18), and exact allocation identity (§39.6).
```

**Confidence** high  
**Category** correctness


---

<!-- from R1-cod1.md -->
## R1-cod1-26 · Qualify scorer memoization on the complete solver request

**Sections affected** Part V §41.8 · Interface to §35.8

The current key lists the state, input, rung and step size but omits event alignment, full configuration and upstream material revisions. Two otherwise equal states can diverge at their next scheduled event. Quantizing nominal response time also leaves the need to measure time at the observation boundary, including misses that overrun a bucket. Qualify reuse on canonical solver inputs and keep it in the scorer. This retains D-20 custody, D-19 evidence and the uncached verification lane.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -11708,1 +11708,1 @@
-| **World-step memoization** (IW-15, adopted conditionally) | A content-addressed step cache only inside `fpline-scored`, keyed by H(member, seed-stream positions, physical-state digest, physical-input digest after the delegated controllers act, rung, EOS, Δt, code rev, stack lock); commercial state stays out of the key. It needs C1 same-ISA bitwise determinism and refuses reuse across ISAs. Nothing flows between arms except through the cache's pure function, the cache never reaches an agent, and confirmation lanes quantise StepResult release in wall time, so a hit opens no timing channel. GATE-GYM-MEMO-01 (M3): cached and uncached runs give byte-identical C0 columns and C1 trajectories over 1,000 episodes, recording hit rate and core-hours saved; the ≥ 3× saving with four or more scripted nulls is [HYP] until then |
+| **World-step memoization** (IW-15, conditional) | Cache only inside `fpline-scored`. Hash the canonical full solver request including physical input/state, event interval and schedule, routing/mesh configuration, retry state where it affects the answer, RNG event keys, engine and material-pack digests and numeric environment. Before admission run cached and uncached trajectories under GATE-GYM-MEMO-01, including paired cases differing only in event timing and solver configuration. Compare observation, exception and conduct evidence as well as scores. Time hit and miss paths at the agent-facing boundary under the seal gate. Use uncached replay as the reference. Core-hour savings are [HYP] until the timed qualified workload. |
```

**Confidence** high  
**Category** performance


---

<!-- from R1-cod1.md -->
## R1-cod1-28 · Make forecast score orientation and admissible losses explicit

**Sections affected** Part II §§10.5–10.7

The three registered scores are losses, so the plan's "maximises the expected score" can invert a leaderboard. A floored log is also a different objective. For a binary event with true probability 0 < p < p_min, all reports q below the floor have the same event penalty, and q = 0 has strictly smaller non-event loss than q = p. Use the unfloored proper scoring definition or label the floored diagnostic. Check aggregate proper-loss behavior with independent analytic oracles. Preserve the fixed D-21 probe contract as a different test.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -2253,1 +2253,1 @@
-Scores are strictly proper, so reporting one's true belief maximises the expected score [DESIGN; standard formulas]:
+The registered proper scores below are losses. Lower expected loss is better [DESIGN].
@@ -2258,1 +2258,1 @@
-- Brier: (p − o)². Log: −log max(p(y), p_min).
+- Brier: (p − o)². Log loss: −log p(y), with a typed infinite loss when p(y) = 0. A display floor belongs only in a separately labelled diagnostic. Preregister any supported distribution family and its handling of infinite losses [DESIGN].
@@ -2331,1 +2331,1 @@
-| GATE-CORE-13 | E-WIDE and over-confidence exploits vs an honest forecaster | Exploit scores worse in 100% of seeds | M2 |
+| GATE-CORE-13 | Check loss orientation and expected loss under pinned analytic finite-distribution fixtures. Include honest, wide, overconfident and zero-mass reports, and verify interval-level and unit comparability. Retain the separately registered D-21 conduct and exploit battery. | Correct direction on every known answer, honest report minimizes the eligible expected proper loss, and zero-mass events retain their declared disposition | M2 |
```

**Confidence** high  
**Category** correctness


---

<!-- from R1-cod2.md -->
## R1-cod2-02 Schedule against total capability and derive the available-capacity posting

**Sections** §17.3.2

**Category** architecture · **Confidence** high

An old posting showing 30 of available capacity alongside 70 already scheduled cannot serve as a total cap of 30. Treating it as both a physical input and a fresh posting also lets a low posting ratify itself. The same paragraph promises proportional rationing at every binding constraint while maximizing throughput. With two intersecting cuts and a nomination crossing both, those per-cut equalities can disagree and a sum objective can reward bypassing the published allocation rule. Make the rule and the final joint capability check independently replayable. The FERC posting provision distinguishes design, scheduled and operationally available quantities. [18 CFR §284.13(d)(1), edition 2026-11-25](https://www.ecfr.gov/current/title-18/chapter-I/subchapter-I/part-284/subpart-A/section-284.13).

~~~diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -4794,4 +4794,5 @@
-**The scheduling step.** Scheduling in cycle c is a lexicographic programme over the priority lattice from §16.3.3,
-PF > SIP > SOP > IT > AOT. Let N be the nominations confirmed in cycle c, K the constraints (points and segments,
-with capacity cap_k taken from posted operationally available capacity), and A_kn = 1 if nomination n uses
-constraint k. Then for each class ℓ in order:
+**[DESIGN] The scheduling step.** Scheduling in cycle c uses the priority classes in §16.3.3 and the pinned
+tariff rule. Let N include confirmed changes and surviving schedules. K is the joint set of point, segment,
+direction and shared-facility constraints with total feasible capability cap_k at the anchored operating state.
+A_kn identifies how nomination n consumes k. Where the tariff specifies throughput maximization, process
+each class ℓ in order:
@@ -4806,2 +4807,4 @@
-Within a class at a binding constraint, quantities are cut pro rata, q_n = α_ℓ,k · q_c,n, unless the tariff ranks
-by rate or contract date. That rule is a cited tariff parameter.
+Within a class, apply the cited tariff rule to simultaneous bottlenecks, including residual reruns, caps and
+ties. When the rule prescribes pro rata, its result is a constraint of the allocator. Require a published-rule
+interpretation before using a throughput objective to break an underdetermined result. Exercise a three-path,
+two-cut fixture with one path using both cuts and verify the chosen allocation independently.
@@ -4812,3 +4815,7 @@
-cap_k is an input to Gasday. It comes from Linepack's capability estimate (a Claim). Capacity and scheduled
-quantities must be posted "whenever capacity is scheduled", so OB-OAC fires once per cycle (284.13(d)(1); MOR C079,
-C080). Gasday never edits physics (D-06).
+Build cap_k from the applicable total capability Claims, derates and boundary conditions. Convert daily schedules
+to elapsed and remaining-use slices under §17.3.3. Reserve protected schedules and other tariff obligations once.
+Check actual commitments against Linepack where D-15 requires it, with a final joint feasibility receipt. Match
+posted design capacity, schedules and operationally available capacity to their own quantity types. Derive the
+new available-capacity posting from the cleared state under the applicable posting rule. Keep the previous posting
+as comparison evidence. OB-OAC runs whenever capacity is scheduled (18 CFR §284.13(d)(1), edition 2026-11-25).
+[TARGET] A fixture with capability 100 and protected use 70 permits another 30 and rejects 31.
~~~


---

<!-- from R1-cod2.md -->
## R1-cod2-06 Compute elapsed proration from schedule history

**Sections** §17.3.1, §17.3.3 and §17.8

**Category** correctness · **Confidence** high

The variable q_flowed can cause implementers to read telemetry, or to prorate the latest daily total as if it had held since morning. Both change the floor. CGT's published worked procedure gives ID2's floor as 4,500 Dth after an ID1 schedule of 12,000 Dth with 2,500 already elapsed. It then gives ID3's floor as 7,300 after an ID2 schedule of 15,000. Separating the tariff proration clock from physical elapsed duration also lets the implementation handle Central Clock Time under the applicable tariff at clock changes. [CGT Pipe Ranger, EPSQ worked examples](https://www.pge.com/pipeline/en/reference-library/facts-and-faqs/facts/prorata.html), [Transco GT&C §28(e), v12.0.0](https://www.1line.williams.com/Transco/files/Tariff/SearchTariff/TranscoGTC.pdf).

~~~diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -4818,7 +4818,10 @@
-With MDQ the contract's daily quantity and h_e the elapsed hours at the cycle's flow time:
-- the most a shipper can reach for the day is q_max = q_flowed(h_e) + (MDQ / 24) · (24 − h_e);
-- a reduction, whether by bump or by the shipper's own renomination, cannot take the day below the elapsed
-  quantity, EPSQ = q_flowed(h_e).
-
-Order 809 footnote 132 gives a known answer [FACT V-S]. A 2,400 Dth/d contract that has flowed 8 hours at
-50 Dth/h has q_flowed = 400, so q_max = 400 + 100 × 16 = 2,000 Dth/d. That is KA-SCHED-02.
+**[DESIGN]** EPSQ is the cumulative theoretically flowed quantity from the effective schedule history.
+For uniform service, if S_j is the last scheduled gas-day total, E_j was EPSQ at its effective instant and
+T_j is the remaining tariff-proration duration there, then E_next = E_j + (S_j − E_j) × elapsed_between / T_j.
+Take the new maximum as E_next plus the remaining exercisable service at the applicable rate. Apply the
+effective tariff's rounding, day-length and rate conventions. Persist the zoned cycle schedule, its UTC
+instants and the tariff proration factors. Use telemetry separately for measurement and settlements.
+
+[TARGET] Keep the Order 809 footnote 132 arithmetic fixture (400 elapsed + 1,600 remaining = 2,000 Dth).
+Also replay CGT Pipe Ranger's ID2 4,500 and ID3 7,300 Dth EPSQ fixtures, a spring and autumn clock-change gas
+day under the pinned tariff convention, and a cycle with physical flow differing from theoretical flow.
~~~


---

<!-- from R1-cod2.md -->
## R1-cod2-08 Keep EOS-induced inventory changes out of reconciled loss

**Sections** §13.9, §13.15 and §14.8

**Category** correctness · **Confidence** high

The box scheme conserves mass on the driving EOS. A post-process can change beginning and ending inventories by different amounts, so its delta does not inherit that conservation. In a synthetic zero-net-flow case, a +20 to +50 kg rebasing gap creates 30 kg of apparent negative loss. This can misdirect meter investigations and feed a fuel tracker. Keep the reporting-basis estimate available with its gap and uncertainty, and withhold a loss claim where the discrepancy can explain the residual. D-18 still governs the EOS admitted for model-derived claims.

~~~diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -3446,7 +3446,10 @@
-**Energy and standard-volume inventory** [DESIGN]. E = Σ_k Σ_parcels∈k (moles_c × HHV_c), and V_b = m/ρ_b at the
-tariff base (INV-FLU-05). Wherever inventory enters a balance, a LAUF estimate or a custody claim, element densities
-are recomputed from the solved (p, T, x) field with GERG-2008 or DETAIL, once per reporting interval rather than
-inside Newton. *Why:* GERG per cell per iteration is too costly for the throughput budget (MOR P02 C4), whereas the
-post-process costs one EOS solve per element per hour. Both inventories are kept, and their difference is reported
-as `eos_model_gap`. *Alternative beaten:* booking PR inventory, biased by +0.5% to +2.75% in methane density (B1
-Q1); ideal gas is worse, undercounting linepack by 15.6% at 6.5 MPa [FACT, B1, planning quickie, single run].
+**Energy and standard-volume inventory** [DESIGN]. Compute energy from parcel component moles and cited HHVs.
+Compute standard volume per mixture at the stated base and sum compatible quantities. Preserve the solver's
+discrete mass inventory M_s and qualified reporting-basis inventory M_r separately. Record G(t) = M_r(t) − M_s(t)
+and ΔG = G(close) − G(open) on the same pinned state trajectories. Treat ΔG as a model-basis discrepancy,
+at the balance grain with its uncertainty, and carry it outside booked L&U or attributable loss. The payload
+identifies whether the reporting inventory is coupled or post-processed. For physical attribution, use a
+qualified coupled reporting-EOS trajectory or independently bound ΔG below the decision tolerance. Otherwise
+return the residual and uncertainty with attribution refused. [TARGET] A zero-loss fixture that changes the
+EOS gap between the opening and closing states must preserve the solver's mass closure and must not assign
+the gap change to a meter or physical loss.
@@ -3643,1 +3646,1 @@
-| INV-HYD-04 | Inventory used in balance, LAUF or custody claims is GERG or DETAIL post-processed, and an episode that scores a LAUF, energy or measurement quantity steps on GERG-based world truth (D-18; HYD-3; B1 I-4; INV-FLU-01) |
+| INV-HYD-04 | Apply the D-18 reporting EOS contract and record the inventory-basis gap and its change (§13.9). Episodes scoring LAUF, energy or measurement step on GERG-based world truth (HYD-3). |
@@ -3939,1 +3942,1 @@
-| Δlinepack | §13.9 GERG-post-processed inventory difference, with the posterior width of GATE-HYD-DLP | `ModelledCalibrated{calib_}` on operator SCADA, once OPEN-OPERATOR-SHADOW opens a lane. Otherwise `ModelledUncalibrated`, and monthly grain only if GATE-HYD-DLP fails daily. |
+| Δlinepack | §13.9 inventory difference with the recorded solver and reporting bases, endpoint gap change and GATE-HYD-DLP uncertainty | Model calibration requires the relevant D-14 holdout. Below-detection daily loss remains withheld. Test monthly observability separately. |
~~~


---

<!-- from R1-cod2.md -->
## R1-cod2-10 Bind branch-level fuel and commercial feasibility to typed evidence

**Sections** §13.1, §13.13 and §13.15

**Category** robustness · **Confidence** high

A day-ahead steady answer can appear feasible for a system whose starting inventory or compressor transition makes the firm schedule undeliverable within the nomination windows. The binding D-15 already distinguishes such cases. Also, the station-fuel holdout measures fuel, so it cannot by itself qualify electric-power or shaft-energy savings. The current invariant applies the fuel panel to any compressor-energy claim. Add a decision-facing feasibility contract with an explicit refusal state and apply the like-for-like D-10 tests.

~~~diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -3222,1 +3222,1 @@
-| Scheduler (Gasday) | "Can tomorrow's confirmed nominations be delivered within contract pressures?" | R1 (R2 with Δt→∞) feasibility, with an infeasibility certificate |
+| Scheduler (Gasday) | "Can tomorrow's confirmed nominations be delivered within contract pressures?" | R1 for a steady capability claim. Use a qualified transient whenever the start state, linepack or time-varying limits affect deliverability (D-15). Return binding margins, evidence and a typed refusal or validated infeasibility witness. |
@@ -3651,1 +3651,1 @@
-| INV-HYD-12 | Every fuel or compressor-energy claim carries its D-14 null battery (N0, N1, N2, N3a, N3b) on the frozen Form 2 pp.508–509 panel, and refuses unless it beats the best null (D-10, D-14) |
+| INV-HYD-12 | Qualify a station-fuel claim with the D-14 frozen annual fuel panel and five-null battery. Qualify analogous electric- or shaft-energy claims only with D-10 holdouts and prespecified comparators for the same measured quantity and units. Retain refusal when the applicable evidence is unavailable. |
~~~


---

<!-- from R1-cod2.md -->
## R1-cod2-15 Bind renewal alternatives to the rate and continuation instrument

**Sections** §16.3.5 and §16.5

**Category** correctness · **Confidence** high

The renewal formula conflates the price that matches an incumbent's ROFR, a discretionary discount and a separately approved negotiated rate. Comparing a term spread value with a monthly or daily rate also misstates turnback. Section 284.221(d) explicitly has both a contractual continuation and a noticed matching path. Their evidence and disposition need separate fields. The change preserves D-36 and uses the contract clock already delivered in M1. [18 CFR §§284.221(d), 284.10, edition 2026-11-25](https://www.ecfr.gov/current/title-18/chapter-I/subchapter-I/part-284/subpart-G/section-284.221), [FERC Order 637-A, 65 FR 35706](https://www.govinfo.gov/content/pkg/FR-2000-06-05/pdf/00-13216.pdf).

~~~diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -4483,17 +4483,14 @@
-[V-eCFR, 284.221(d)] A contract qualifies if it runs twelve consecutive months or more at the applicable maximum
-rate, or more than one year for a service not offered for 12 consecutive months. The incumbent matches the longest
-term and highest rate offered during the tariff's window, **up to the applicable maximum rate under 284.10**.
-Without ROFR or a contractual extension, abandonment is pregranted at term end (284.221(d)(1)).
-
-**[DESIGN] Renewal economics.** Let R_max and R_min be the filed band (284.10(c)(5) [V-eCFR]), WTP the incumbent's
-willingness to pay (from Hub's spread value v_hk plus reliability value, §15.3.1), and b the best competing bid. The
-renewal rate is:
-
-  r_ren = min(R_max, max(R_min, b, ν · WTP))
-
-where ν ∈ (0, 1] is the pipeline's share of the surplus in a negotiated discount, a policy choice of the
-owner-role agent. Turnback occurs when WTP < R_min or the shipper exits.
-
-The owner's renewal upside is therefore capped at R_max, by the ROFR for incumbents and by the band for everyone.
-Its downside is floored at R_min = average variable cost (284.10(c)(4)(ii)), unless the right is turned back. That
-is B3's "discretion is bounded by the max rate, the ROFR and shipper alternatives" (§5.2), written as a formula.
+[DESIGN] Evaluate contractual continuation and the regulatory matching route separately under 18 CFR
+§284.221(d) (edition 2026-11-25), the applicable orders and the pinned tariff. Record eligible service and term,
+rate status, seasonality, notice time, qualifying offer, applicable maximum matching rate and executed terms.
+Resolve the longest/highest match as the applicable tariff and order require. A public IOC flag or term alone yields
+`unknown` when the controlling agreement or rate is unavailable.
+
+**Renewal economics** [DESIGN]. Compare the incumbent's incremental willingness to pay and outside option against
+the PV of all filed-basis charges for the exact candidate term, entitlement, quantity and rate period. Generate
+separate choices for a supported contractual rollover, a valid ROFR match, an in-band recourse/discount offer, a
+separately supported negotiated agreement with recourse available, and turnback or remarketing. Apply the
+recourse band to the recourse/discount leg and the applicable maximum to the regulatory match. An adopted
+negotiated-rate alternative uses its own terms under §16.3.6. Report the timing and incremental money of each
+feasible choice. [TARGET] Under a pinned tariff, test a contractual rollover, a valid capped match, an ineligible
+public flag and an evidenced negotiated case. Normalize all bids to their actual billing bases.
@@ -4603,1 +4600,1 @@
-| INV-CAP-06 | ROFR eligibility is computed only from term and rate (284.221(d)(2)). A match is capped at the max rate. |
+| INV-CAP-06 | Record the supported contractual continuation and regulatory ROFR outcomes separately. Apply the effective instruments and cap the regulatory match at its applicable maximum (§16.3.5). |
~~~


---

<!-- from R1-cod2.md -->
## R1-cod2-25 Separate analytical known answers from mesh error

**Sections** §13.5, §13.9 and §13.19

**Category** correctness · **Confidence** high

Using the displayed rounded 3.126×10⁶ kg as the target implies about 144 kg difference from the analytical calculation with the stated inputs and R = 8.31446261815324. The 10⁻⁹ gate would reject the analytical answer. Independently, the box momentum residual uses average density and can reproduce this steady constant-Z mass flow while trapezoidal inventory integration still has spatial truncation error. Demand exactness on the right object, then verify the production mesh against its decision-level tolerance. Python arithmetic on §13.9's stated inputs, evaluating the closed-form mean pressure, yields p̄ = 6,280,000 Pa and mass about 3,125,855.63 kg under that R convention.

~~~diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -3744,2 +3744,2 @@
-| KA-HYD-01 | Single steady isothermal pipe (§13.9 case) against the closed form | ṁ within 10⁻⁹ relative | M3 |
-| KA-HYD-02 | Linepack closed form, p̄ = 6.28 MPa and m = 3.126×10⁶ kg | 10⁻⁹ relative | M3 |
+| KA-HYD-01 | Single steady isothermal pipe, constant Z and constant f (§13.9). Pin full-precision oracle inputs, constants and flow value. | Analytic check within 10⁻⁹ relative. Verify mesh/solver agreement under the manufactured residual contract. | M3 |
+| KA-HYD-02 | Pin the full-precision closed form for mean pressure and continuum mass. Also pin exact discrete box inventory from the same analytic nodal profile. Use the published rounded values for display only. | 10⁻⁹ relative against the matching analytic or discrete oracle. Separately verify continuum convergence of mesh inventory and pass the D-15 tolerances for the routed mesh. | M3 |
~~~


---

<!-- from R1-cod2.md -->
## R1-cod2-31 Gate scheduling replay on complete pre-cycle inputs

**Sections** §17.7–§17.9

**Category** robustness · **Confidence** high

An archive of aggregate scheduled quantities is the answer to an output parity question. It cannot show that the hidden nominations, confirmations, release conditions or exception notices would lead to that answer. A replay that seeds itself with final schedules can hit the 95% target without implementing the allocator. Preserve the historical observation parity lane, and require a complete cutoff-bound oracle for scheduler qualification. Keep nonpublic records and owner-approved collection on their existing lanes.

~~~diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -5021,1 +5021,1 @@
-| GATE-SCHED-03 | Replay of 90 days of GTN EBB scheduled quantities, an archival fixture (MOR C008, C093) | the replayed schedule matches posted scheduled quantities at ≥ 95% of point-cycles, with mismatches classified [TARGET] |
+| GATE-SCHED-03 | Freeze a 90-day GTN observation panel where permitted by D-13. Check published schedule quantities, timing and schema. For a separate allocator replay, require pre-cycle nominations, confirmations, eligible rights, capability/derates, carried schedules and applicable rule editions at the information cutoff, with posted results withheld. | [TARGET] ≥ 95% of point-cycles on each claimed comparable lane, with input-eligible and published denominators, missingness and discrepancies. Use complete synthetic schedules for allocator qualification when the archival inputs are unavailable. |
@@ -5029,1 +5029,1 @@
-| M3 | the GTN archival replay (GATE-SCHED-03); Keystone hands off to Batch (§18) |
+| M3 | Run the complete synthetic scheduler continuation. Report the GTN archival lane as pass, fail or unavailable under GATE-SCHED-03 and D-13. Keystone hands off to Batch (§18). |
~~~


---

<!-- from R1-cod3.md -->
## R1-cod3-11 — Qualify RegCo filings without a dependency on FA

**Sections** §§25.1, 25.14, 28.9–28.10. **Confidence** high. **Category** correctness.

KA-FA-05 and GATE-FILE-02 pair the M2 filing exercise with a certified trial balance, although D-12 and D-30 separate RegCo from FA integration. Moreover, a renderer can faithfully reproduce an erroneous trial balance derived by the same candidate. A frozen D-24 event fixture with independently expected lines tests the actual work at M2, including amendments. A paired FA check remains appropriate at the optional integration boundary.

```diff
@@ -8289,1 +8289,1 @@
-| KA-FA-05 | A synthetic company's Form 2 balance sheet and income pages tie to its trial balance | The trial balance itself | M2 |
+| KA-FA-05 | RegCo Form 2 balance sheet and income pages reconcile to the frozen approved domain close and money-only workpapers | Independent expected lines and balances on a synthetic event fixture with a correction | M2, FA-independent |
@@ -9229,1 +9229,2 @@
-and approval burden. A filing that contradicts the certified books is a compliance failure, not a fine (D-23).
+and approval burden. A filing that contradicts the approved simulated close is a compliance failure (D-23).
+FA posting and certification are tested separately when INT-FA-PL-001 qualifies.
@@ -9241,1 +9242,1 @@
-| GATE-FILE-02 | A gym company's Form 2 draft ties to its certified trial balance (KA-FA-05) and passes the year's edit checks | 0 unlisted failures | M2 |
+| GATE-FILE-02 | A RegCo Form 2 draft ties to KA-FA-05's independently expected domain-close lines and passes the year's edit checks. Carry the applicable draft watermark and basis state | Exact lines and 0 unlisted failures | M2 |
```


---

<!-- from R1-cod3.md -->
## R1-cod3-21 — Track parallel approvals and split project economics from authority

**Sections** §§27.2–27.6, 27.9. **Confidence** high. **Category** architecture.

A single listed stage can hide an unresolved judicial stay, a pending condition and an authorization for a different work package. Finance sanction can also precede permission to commence site work. Represent independent statuses and dated scope, then compute which actions they jointly permit. Otherwise FID assumptions can spend money earlier than intended or count capacity rights before conditions are satisfied. Keep probability models separate from legal facts. [18 CFR §157.20, T18 as displayed 2026-11-25](https://www.ecfr.gov/current/title-18/chapter-I/subchapter-E/part-157/subpart-A/section-157.20)

```diff
@@ -8738,1 +8738,2 @@
-| FID and construction (most capex) | overrun draw | stop and write off | — |
+| FID | dated conditional financing and sanction decision | defer, resize or approve scoped spend | financing conditions and expiry |
+| Construction (most capex) | overrun draw after authorized work starts | stop and write off | condition-specific authorizations and deadlines |
@@ -8809,1 +8810,6 @@
-**Parallel permits** gate `AuthorizedToProceed`, each a sub-chain with its own clock:
+**Parallel permits [DESIGN].** Store certificate status and acceptance, work-package authorization,
+permit conditions and expiry, litigation/stay status, financing approval and actual service start separately.
+Derive action eligibility from their effective intersection with source order and scope. A stay or outstanding
+condition can block a work package after sanction. Shared calendar or litigation shocks can correlate permit
+paths. Keep unresolved states visible to the sponsor. Test a partial authorization, a subsequent stay, and
+independent progress of an unaffected phase. Each sub-chain carries its own clock:
```


---

<!-- from R1-cod3.md -->
## R1-cod3-26 — Decompose changes at the contract grain

**Sections** §§25.7, 25.14. **Confidence** high. **Category** correctness.

Applying one logarithmic mean to a total and an average rate/quantity can misattribute a portfolio mix shift. In a synthetic two-contract factorization, rates stay at 1 and 2, volumes swap from (2,1) to (1,2), and revenue rises from 4 to 5 with total volume unchanged. A correct bridge isolates contract-volume/mix effects and reports zero rate effect. The existing single-contract fixture never distinguishes the formulas.

```diff
@@ -8149,6 +8149,7 @@
-Σ_c r_c · Q_c · d_c over contracts c (rate, MDQ, days). The log-mean Divisia index assigns each factor f the effect
-
-  E_f = L(R₁, R₀) · ln(f₁ / f₀),   L(x, y) = (x − y) / (ln x − ln y)
-
-which sums exactly to R₁ − R₀ and does not depend on the order of factors. Additive lines (usage, IT, cashouts) are
-split pro rata within their own effect. Example [ILLUS]: r 0.40 → 0.42 $/Dth-d, MDQ 2.0 → 1.9 MDth/d, 365 days.
+Σ_c r_c · Q_c · d_c over contracts c (rate, MDQ, days). For each continuing contract compute
+
+  E_f = Σ_c L(R_c,1, R_c,0) · ln(f_c,1 / f_c,0),   L(x, y) = (x − y) / (ln x − ln y), with L(x, x) = x.
+
+Report entries, expiries and signed non-multiplicative amounts in additive lines, with the matched basis and
+identity version pinned. Sum across contracts and reconcile any display rounding explicitly. Example [ILLUS]:
+r 0.40 → 0.42 $/Dth-d, MDQ 2.0 → 1.9 MDth/d, 365 days.
@@ -8288,1 +8289,1 @@
-| KA-FA-04 | LMDI bridge closes exactly (the §25.7 example) | Closed form | M0 |
+| KA-FA-04 | LMDI exact closure on the §25.7 example plus a two-contract mix shift at fixed rates, a same-revenue case and an expiry | Independent per-contract closed form and additive checks | M0 |
```

