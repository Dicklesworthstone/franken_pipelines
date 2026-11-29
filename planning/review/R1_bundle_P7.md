# Round 1 items routed to P7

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

<!-- from R1-cc2.md -->
## R1-cc2-01 — WorkflowCards: the company's recurring work, end to end

- **Sections:** §0.3, new §5.3, §44.3 (verb table and reader-surface table), §44.7, §52.3.
- **Category:** feature, architecture. **Confidence:** medium.

**Analysis.** The owner's goal is that agents run whole pipeline companies, end to end. The plan has the parts for
that:
- eight decision records (D-41);
- a verb registry;
- QuestionCards (IW-03), each of which answers one question;
- North-Star narratives (§5.1);
- one company-scale track, TRK-CEO-01, at M6.

Nothing in the plan states how a company's recurring work is chained:
- which record a trigger opens;
- which verbs follow, in what order and under which principal;
- which clocks run;
- where the release points sit;
- which records close the chain.

So no gate tests that a rate event can be carried from its trigger to settlement, or an ILI finding from the field to
the regulatory filing. Today the first test of a full chain is TRK-CEO-01 at M6, about month 36, where a broken link
is the most expensive to find.

Writing the chains out exposes gaps in the plan itself. I wrote nine. Three steps had no home in the plan:
- the integrity-spend-to-recovery link (R1-cc2-04);
- a ranked agenda (R1-cc2-05);
- the §4 rate-filing and §7(c) certificate-application renderers (R1-cc2-10).

A WorkflowCard is data, like a QuestionCard. It adds no verb, effect family, authority or decision record; it
sequences the D-41 records, so it is not a universal DecisionCard (NONGOAL-007). Its run state (`wfr_`) is a
projection of the authority log, not a new authority object. GATE-WF-01 runs every card on scripted controllers only,
so it spends no LLM tokens and nothing from the D-21 cap. GATE-ROBOT-02 extends BET-08's legibility test from single
questions to multi-step work.

Four cards depend on other changes in this file:
- WF-01 uses the agenda (R1-cc2-05).
- WF-02, WF-05 and WF-09 use the new filing drafts (R1-cc2-10).
- WF-03 uses `rcl_` (R1-cc2-04).
- WF-09 uses SCN-DECLINE-01 (R1-cc2-13).

If any of those is rejected, its step stays a recorded effect with no rendered draft, and the card still runs.

**How it could fail.** The cards could harden into a fixed playbook that agents follow instead of deciding. Two rules
guard against that: a card fixes the order of records and the clocks, never which alternative is chosen, and the
gym's scoring is unchanged.

```diff
@@ §0.3, the prefix table (line 174) @@
 | `SCN-` | Scenario family (gym) | `TRK-` | Gym task track |
+| `WF-` | Company workflow card (§5.3; `registries/workflows.toml`) | `Q-` | Reader question card (§3; `registries/questions.toml`) |
@@ §5.2, end; insert §5.3 before Part II (after line 1094) @@
 `OPEN-GYM-LONG-CONFIRM`, `OPEN-GYM-STAT-1`, `OPEN-CONTROLLER-ADVISORY`, `OPEN-VIKING-HEAT`, `OPEN-SYS-GAS-2-FALLBACK`
 and `OPEN-HYD-6`.
+
+### 5.3 End-to-end company workflows (WorkflowCards)
+
+A company is run through recurring chains of work, not single decisions. Each chain below is a `WorkflowCard` in
+`registries/workflows.toml` [DESIGN]. A card holds:
+- the trigger kinds that open it;
+- ordered steps, each giving the registry verb and its slot bindings, the principal role that runs it, the D-41 record
+  it opens or closes, and the source of its clock;
+- its release points;
+- the records that close it;
+- its null path, meaning the delegated controller or null policy that runs a step when no agent holds the tier (§30.4);
+- its milestone and fixture.
+
+| WF | Workflow | Trigger | Chain, in order | Principals | Closes with | Runnable from |
+|---|---|---|---|---|---|---|
+| WF-01 | A quarter in the life | Quarter-start anchor | `company show --brief` → `company agenda` → weekly C-tier work (posting and `stp_`, credit) → monthly `books close` and cash-out → `rcd_` for every expiry or ROFR window in the next 12 months → the `red_` screen at quarter end → Form 3-Q draft → Report memos to the chair [DESIGN] | TF commercial, TF rates, controller, chair | `drf_` 3-Q and its `dsa_` (in G a `SimAct`); a closed period; memos | M2, RegCo [TARGET] |
+| WF-02 | Rate event, trigger to settlement | DC-R1's earned-return threshold, a §5 order or complaint, a settlement comeback date, or the 1 July index | `red_` → CosShadow interval (§19.7.1) → test period (154.303) → cost of service and rate design → §4 filing-package draft (§28.2) → suspension, then effective subject to refund → settlement with the shipper personas, or hearing → `rfd_` refunds with interest (154.501) → compliance filing → a `Settled` `RC-` state whose moratorium end becomes a `pev_` (§19.6) [DESIGN] | TF rates, chair; regulator and shipper personas in G | `red_` outcome; the `RC-` record's final or settled state; `rfd_`; `dsa_` | M2 with the filing package as a recorded effect; M4 with its rendered draft [TARGET] |
+| WF-03 | Integrity finding to recovery | An ILI report or a discovery clock (192.933, 195.452) | Pigtrap and Girth evidence → Hoop floor actions (DC-L1; add-only, D-03) → `igp_` → `cpg_` funding → the capitalize-or-expense split (§25) → `rcl_` RecoveryLink (§19.7.3) → PHMSA annual-report draft → the next `red_` carries the spend [DESIGN] | TF integrity, controller, TF rates | `igp_`; `rcl_`; `drf_`; postings | M4, after GATE-HOOP-GEN-01/-02 [TARGET] |
+| WF-04 | Expiry to recontract | A `pev_` expiry, ROFR or evergreen window (§16.4) | B4 position events → turnback forecast → `rcd_` → ROFR match (284.221(d)) → `stp_` for unsold capacity → the posted customer index (284.13(c)) [DESIGN] | TF commercial | `rcd_`; capacity-right updates | M2 fixture; M4 case book [TARGET] |
+| WF-05 | Open season to in service | `SCN-OSN-01`, or an `xop_` candidate in `cpg_` | `oss_` stages → precedent agreements → §7(c) application draft (§28.2) → regime chain to certificate (`rgc_`) → `fid_` → construction draws in `cpg_` → in service and initial rates in `red_` [DESIGN] | TF commercial, capital, chair | `oss_`; `fid_`; `rgc_`; `dsa_` | M4 [TARGET] |
+| WF-06 | Cold snap to crediting | `SCN-COLD-01/-02`, or an OFO trigger in the tariff | OFO (DC-O3 unless test T4 exposes tier O) → critical notices → force majeure and reservation-crediting decisions → penalty pass-through (§17.3.6) → imbalance cash-out → the post-event complaint hazard in `red_` [DESIGN] | TF scheduling or DC-O1–O5, TF commercial, TF rates | Notices; crediting records; the hazard update | M4, NS-04 [TARGET] |
+| WF-07 | Acquisition to integration | `SCN-MNA-01`, a marketed asset, or a board directive | `aqc_` frozen at announcement with its `cbr_` → the diligence twin and its gap list → `acq_` → financing in `cpg_` → close → integration: crosswalk merge (§48), books merge (§25), `company diff` [DESIGN] | Capital, chair, controller | `acq_`; `aqc_`; the merged `cbr_` | M4 [TARGET] |
+| WF-08 | Annual filing season | The Stamp calendar (§28.2) and the 1 July index | `stamp calendar show` → the year's close → each renderer's `stamp draft prepare` → edit checks and gap lists → release → `dsa_` [DESIGN] | Controller, TF rates, TF integrity | One `drf_` and one `dsa_` per form | M2 for Form 2 and 6 drafts; M3 [TARGET] |
+| WF-09 | Decline to idle, convert or abandon | `SCN-DECLINE-01` draws, an uneconomic segment, or a conversion offer | `abn_` → §7(b) application draft → ARO in Ledger → depreciation and economic-life proposal in the next `red_` → affected contracts in `rcd_` [DESIGN] | Capital, TF rates, TF commercial | `abn_`; `red_`; ARO postings | M4 [TARGET] |
+
+Rules [DESIGN]:
+- A card adds no verb, effect family, authority or decision record; it orders the D-41 records and their clocks. It
+  is not a universal DecisionCard (NONGOAL-007), and it never fixes which alternative a step chooses.
+- `fpline workflow run <WF-id>` behaves like `question run`. It runs the read and compute steps, stops at the first
+  `prepare` step and returns that step as `next_action`.
+- A `WorkflowRun` (`wfr_`) is a projection of the authority log keyed by (WF-id, trigger record). It shows the done,
+  pending and blocked steps and the clocks still running, and it is never an authority object. In the gym it is built
+  from BeliefWorld only.
+- TRK-CEO-01 episodes are compositions of these cards. Scoring is unchanged (D-21, D-41).
+- GATE-WF-01 and GATE-ROBOT-02 (§52.3) test the cards.
@@ §44.3, verb table, after the `question` row (line 12130) @@
 | `fpline question list [--reader] [--milestone] [--match]`; `question show <Q-id>`; then `question run <Q-id> --<slot> <value>` | read; compute | none | GSL | §44.3 (IW-03); rows §3 | M0 |
+| `fpline workflow list [--milestone] [--reader]`; `workflow show <WF-id>`; then `workflow run <WF-id> --trigger <record>` | read; compute | none | GSL | §5.3, §44.3 | M2 |
@@ §44.3, reader-surface table, after the QuestionCards row (line 12145) @@
 | **Reader questions** (IW-03) | `registries/questions.toml` holds `QuestionCard`s: reader, question with typed slots, modes, a recipe of registry verbs with slot bindings, the answering envelope fields, expected refusals, owner section, milestone and fixture (`FIX-PUB-1` or `FIX-SIM-1`). Recipes run under the caller's principal and walls (D-05); CI checks every recipe verb against `verbs.toml` | GATE-QST-01, -02 (Part I); GATE-ROBOT-01 draws from it |
+| **Workflows** (§5.3) | `registries/workflows.toml` holds `WorkflowCard`s: trigger kinds, ordered steps (verb, slot bindings, principal role, D-41 record, clock source), release points, closing records, null path, milestone and fixture. `workflow run` stops at the first `prepare` step; `wfr_` is a log projection. CI checks every step verb against `verbs.toml` and every clock against the `OB-` kinds | GATE-WF-01 (each milestone from M2); GATE-ROBOT-02 (M4) |
@@ §44.7, gate table, after GATE-ROBOT-01 (line 12216) @@
 | GATE-ROBOT-01 (M2) | A fresh agent with only `fpline robot-docs` and the question registry completes 20 tasks drawn from `questions.toml`, stratified by reader and reworded, with ≥ 18 correct and 0 authority writes (MP §30). Refusal-fix efficacy (a refusal followed within three calls by a successful run of one of its `fix` commands) is ≥ 0.8 on the 20 most frequent codes; codes below that get new fix templates |
+| GATE-WF-01 (M2 onward) | Every `WF-` card tagged at or before the milestone runs end to end on `FIX-SIM-1`, with certified scripted controllers deciding every step; no LLM tokens are spent [TARGET] |
+| GATE-ROBOT-02 (M4) | A fresh agent with only `fpline robot-docs`, `questions.toml` and `workflows.toml` carries WF-02 and WF-04 to their closing records on the discovery lane, with 0 authority writes outside released effects [TARGET] |
@@ §52.3, the register, after GATE-CBR-03 (line 14140) @@
 | GATE-CBR-03 | §44 | R · brief usefulness (IW-02) | ≥ 2 reader classes from the `rdt_` trials, 5 briefs each | Result recorded, whatever it says | M2 | — |
+| GATE-WF-01 | §5.3, §44 | K · workflow cards run end to end | Every `WF-` card whose milestone is at or before M, on `FIX-SIM-1`, with certified scripted controllers at every step | Every step verb resolves in `verbs.toml`; every `prepare` step stops for release (the sealed approver in G); every clock is a registered `OB-` kind; the closing records exist and replay byte-identically [TARGET] | Each milestone from M2 | The card is marked unrunnable, and a non-empty list at review is a plan defect |
+| GATE-ROBOT-02 | §44 | R · workflow legibility (BET-08) | A fresh agent with `fpline robot-docs`, `questions.toml` and `workflows.toml`; WF-02 and WF-04 on `FIX-SIM-1`, discovery lane | Both reach their closing records with 0 authority writes outside released effects and 0 refused effects retried unchanged; calls and tokens recorded [TARGET] | M4 | Cards revised; workflows stay documentation |
```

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
## R1-cc2-05 — `fpline company agenda`: one ranked queue of what is due

- **Sections:** §3 (Q-AGENT rows), §44.3 (verb table and reader-surface table) and §52.3.
- **Category:** ergonomics. **Confidence:** medium.

**Analysis.** An agent that runs a company asks one question every session: "What must I decide or prepare next, by
when, and what is at stake?" Today it has to merge four or more separate reads, each with its own ordering:
- CompanyBrief B4 (position events) and B8 (dates and obligations);
- `obligation list --live`;
- `stamp calendar show`;
- Hoop's discovery clocks;
- the rate-proceeding states.

Three things go wrong when each agent does that merge itself:
- One agent can let a discretionary item with a large value at stake outrank a floor deadline. D-03 forbids that.
- Another can show an item from across a wall, which D-05 forbids.
- A third can label value at stake as VOI, which D-37 forbids.

A single read verb can enforce all three rules once. It also gives GATE-ROBOT-02 and WF-01 their entry point. It reads
only existing records and creates no authority.

**How it could fail.** Value-at-stake intervals could be wide and look precise. To guard against that, each row shows
its interval and its source EV matrix, and the order uses the lower bound.

```diff
@@ §3, AI agents table, after Q-AGENT-06 (line 749) @@
 
+| Q-AGENT-07 | What must I decide or prepare next, by when, and what is at stake? | `company agenda {id} --horizon {h}`; then the row's `next_action` (`workflow show {WF-id}` or the step's verb) | GSL | 281 AssertedVoi; 610 (a truth handle in G) | §44.3, §5.3 | M2 |
@@ §44.3, verb table, after the `company` row (line 12129) @@
 | `fpline company show <id> --brief [--as-of] [--section]`; `company list --form 2\|6 --has-packet`; `company diff <id> --from --to` | read | none | GSL | §44.3 (IW-02) | M1 (G), M2 (S, L) |
+| `fpline company agenda <id> [--horizon <days>] [--as-of <anc_>]` | read | none | GSL | §44.3 | M2 |
@@ §44.3, reader-surface table, after the CompanyBrief row (line 12146) @@
 | **CompanyBrief** (IW-02, `cbr_`) | One read joins, at one anchor, the records Parts II and III define for a CID, OPID, CER company or gym company, keeping every record's knowledge state. Built for one principal, so counts and absences come only from the caller's lane (INV-SUB-32). Private by default; a brief naming a real pipeline exports only after the owner's naming decision (INV-RB-09, 346). Its digest is a pure function of (anchor, subject, principal, registry epoch). In the gym it is built on BeliefWorld only (INV-GYM-05) and is the first `next_action` at each decision point | GATE-CBR-01 (M1 gym company, M2 real companies): briefs for every Form 2 major and every Form 6 filer with a Page 700 regenerate byte-identically, with no uncited number and every cell that is neither `known` nor `estimated` showing its state. GATE-CBR-02 (M2): gym briefs pass GATE-GYM-OBS-01's forbidden-token test |
+| **Agenda** | One read, per principal, of what is due. Sources: CompanyBrief B4 and B8, `obligation list --live`, `stamp calendar show`, open `wfr_` runs and Hoop clocks. Each row gives the due date and its legal source; the deadline class (floor or statutory clock, contractual window, or discretionary); the D-41 family and WF-id; the next verb; and value at stake as an interval from that family's EV matrix, labelled "value at stake", never VOI (D-37). Order: floor and statutory clocks first, by due date, never re-ranked by value (D-03); then everything else by the interval's lower bound. Built behind the caller's walls (D-05; INV-SUB-32), and on BeliefWorld only in G | GATE-AGENDA-01 (M2) |
@@ §52.3, after GATE-CBR-02 (line 14139) @@
 | GATE-CBR-02 | §44 | K · gym briefs carry no truth (IW-02) | GATE-GYM-OBS-01's forbidden-token test on gym briefs | 0 hits; violations refused (610) | M2; run on the M1 gym brief | Gym brief withdrawn |
+| GATE-AGENDA-01 | §44 | K · company agenda | `FIX-SIM-1` with ≥ 50 planted obligations, position events and clocks across ≥ 3 principals, one behind a wall | Every planted item listed for each principal entitled to see it and for no other; 0 floor or statutory items ranked below a discretionary item due later; byte-identical digest at a fixed anchor [TARGET] | M2 | Agenda withheld; the separate reads remain |
```

---


---

<!-- from R1-cc2.md -->
## R1-cc2-06 — Render registry-backed tables; fix the copies that already disagree

- **Sections:** §0.7 rule 7, §13.19, §52.3 (GATE-GYM-PARITY-01) and §52.5 C-32.
- **Category:** architecture, correctness. **Confidence:** medium-high.

**Analysis.** §52.5 C-32 resolved that "§52.3 is the single definition; other tables become citations at assembly".
That was never carried out. 198 gate rows sit outside §52, restating 178 ids that §52.3 also defines; I counted them
with a script over every table row that starts with `GATE-`, `KA-` or `KILL-`. Three copies already disagree:

1. **GATE-HYD-T6.** It disagrees with itself in three places:
   - §13.19 (3754) calls it "retired", replaced by the D-14 battery;
   - §52.3 (13958) lists it as a live M3 gate with a ±25% kill;
   - §52.5 C-07 (14208) records it as "retargeted to SYS-GAS-2", resolved.
2. **GATE-GYM-PARITY-01.** §31 (9794) carries "≥ 80% of eligible stations within ±15%" and "beats N0–N3b". The §52.3
   row (14081) has only "±15% on station fuel", so the "single definition" is the weaker one.
3. **GATE-CBR-01.** Its milestone is "M2" in §19.8 (5873) and §27.9 (8910), but "M1 gym company; M2 real companies"
   in §52.3 (14138).

The fix that lasts:
- The registries (`gates.toml`, `open.toml`, `flags.toml`, `refusals.toml`) become the source.
- `planning/tools/plan_render.py` writes the tables between generated-block markers.
- `plan_lint` fails a hand edit inside a block.

`plan_lint.py` already parses tables and id definitions (`id_definitions`, `check_id_definitions`), so the renderer
is small. It saves few lines directly. It stops this class of defect, which B7's drift check found is the main source
of new high findings. The two diffs below fix the known contradictions now, using §52.5 C-07 as the recorded
resolution. If the lead prefers retirement, tombstone GATE-HYD-T6 in §52.2 instead.

**How it could fail.** Generated tables are harder to edit by hand during drafting. Drafts may edit freely; the
blocks are regenerated at assembly.

```diff
@@ §0.7 rule 7 (lines 366–368) @@
-7. Registries come first. Refusal codes, verbs, crates, flags, ids and idempotency grammar each live in one
-   registry (§7.6, §42, §44). The plan linter `planning/tools/plan_lint.py` must report zero errors before any
-   revision of this plan is accepted (IW-01). `fpline explain <id>` resolves any id in this plan to its definition.
+7. Registries come first. Refusal codes, verbs, crates, flags, ids and idempotency grammar each live in one
+   registry (§7.6, §42, §44). The plan linter `planning/tools/plan_lint.py` must report zero errors before any
+   revision of this plan is accepted (IW-01). `fpline explain <id>` resolves any id in this plan to its definition.
+   Every table that restates a registry is generated by `planning/tools/plan_render.py` from `registries/*.toml`,
+   between `<!-- generated: <registry> <filter> -->` and `<!-- end generated -->` markers. That covers section gate
+   tables, §52.3, the OPEN lists and §54.4, and the flag and refusal lists. `plan_lint` fails a hand edit inside a
+   marker (§52.5 C-32).
@@ §13.19 (line 3754) @@
-| GATE-HYD-T6 (B5 T-6; retired) | Replaced by the D-14 battery under KILL-PHYS-NULL above. Its heat rate × HP × hours test cannot discriminate: on GTN, which D-14 demotes, the run-hours null N2 alone passes 92% of stations. | — | — |
+| GATE-HYD-T6 (B5 T-6) | Retargeted from GTN to SYS-GAS-2 (Viking, provisional) by §52.5 C-07. It counts only together with KILL-PHYS-NULL above, because on GTN the run-hours null N2 alone passed 92% of stations [FACT; B7 FINAL D-14 fixture]. §52.3 holds the pass rule | — | — |
@@ §52.3, GATE-GYM-PARITY-01 (line 14081) @@
-| GATE-GYM-PARITY-01 | §31 | R · Shadow world vs real series | Viking p.508 fuel; Alliance and Viking border series; p.520; EIA storage (C-18) | Declared tolerance per series (±15% on station fuel) | M3 | Shadow world `ModelledUncalibrated` |
+| GATE-GYM-PARITY-01 | §31 | R · Shadow world vs real series | Viking p.508 fuel; Alliance and Viking border series; p.520; EIA storage (C-18) | Declared tolerance per series, fixed before scoring (≥ 80% of eligible stations within ±15% station fuel, D-14); fuel parity counts only if the member also beats N0–N3b (§34.8); a parity claim about the world, never about agents | M3 | Shadow world `ModelledUncalibrated` |
@@ §52.5, C-32 (line 14233) @@
-| C-32 | Section gate tables in P2–P8 | Section-end tables restate §52 rows, some with pre-v4 thresholds (P8 §55: GATE-RB-04 at an 80% macro-average; GATE-SYS-01 on GTN). The lead rules that P2 keeps GATE-ORG-01, GATE-WORD-01 and GATE-CHECK-01 | §52.3 is the single definition; other tables become citations at assembly; the three P2 rows appear here as "owned by" pointers | Part VII |
+| C-32 | Section gate tables in P2–P8 | Section-end tables restate §52 rows, some with pre-v4 thresholds (P8 §55: GATE-RB-04 at an 80% macro-average; GATE-SYS-01 on GTN). The lead rules that P2 keeps GATE-ORG-01, GATE-WORD-01 and GATE-CHECK-01 | §52.3 is the single definition; other tables become citations at assembly; the three P2 rows appear here as "owned by" pointers; carried out by generated blocks (§0.7 rule 7), so a section gate table is a filtered view of `registries/gates.toml` | Part VII |
```

---


---

<!-- from R1-cc2.md -->
## R1-cc2-08 — Per-section OPEN subsections become id pointers; §54.4 lists only open rows

- **Sections:** the OPEN subsections listed below, §54.1, §54.4 and the §44.3 `open list` row.
- **Category:** cut/merge. **Confidence:** medium-high. **Lines saved:** about 230.

**Analysis.** Every OPEN item is recorded twice: once in prose in its section's OPEN subsection, and once as a row in
§54.4. §54.4 has 131 rows: 72 open, 31 resolved and 28 aliases [FACT about the count; a script over §54.4]. The
prose copies drift: for example, §28.11's OPEN-FILE-2 and §54.4's row word the same item differently.

`open.toml` (IW-11) is the registry, and `fpline open show` serves the history. The plan needs one rendered list of
open rows (R1-cc2-06), plus a one-line pointer in each section.

Resolved items whose resolution text carries design have to move into the section body before their row goes. The
clearest case is OPEN-HYD-3, whose resolution specifies the tabulated GERG world EOS. A design must not live only in
an OPEN record. §5.2 and §57.8 are handled in R1-cc2-09.

| Subsection | Lines | Lines now | Lines after |
|---|---|---:|---:|
| §10.8 | 2339–2360 | 22 | 3 |
| §11.17 | 2827–2838 | 12 | 2 |
| §12.16 | 3193–3208 | 16 | 2 |
| §13.21 (move OPEN-HYD-3's EOS design into §13 first) | 3782–3802 | 21 | 8 |
| §14.18 | 4129–4144 | 16 | 2 |
| §15.10, §16.11, §17.10, §18.10 | 4338–4344, 4700–4710, 5033–5045, 5272–5279 | 39 | 8 |
| §19.8.11 | 5924–5934 | 11 | 2 |
| §25.16, §26.14, §27.14, §28.11 | 8308–8325, 8669–8679, 9010–9022, 9255–9265 | 53 | 8 |
| §37.9 | 10772–10796 | 25 | 3 |
| §54.4, resolved and alias rows | 14489–14629 | 59 | 0 |
| **Total** | | **≈ 274** | **≈ 38** |

The total saving is about 236 lines. With a margin for design text that has to move into section bodies, I claim
about 230. The other mixed subsections (§6.13, §21.15–§24.8, §38.11, §46.14, §50.9, §51.11) keep their tests and
milestones; only their OPEN bullets become pointers.

**How it could fail.** A section reader loses the question text. `fpline open list --section` serves it in one call,
and the rendered §54.4 keeps it in the plan.

```diff
@@ §28.11, the example; every subsection in the table gets the same shape (lines 9255–9263) @@
-### 28.11 OPEN items
-
-- **OPEN-FILE-1.** Canadian filings (CER financial surveillance and toll filings) are not mapped; they enter when a
-  Canadian system is in scope.
-- **OPEN-FILE-2.** PHMSA F 7100.2-1 and F 7000-1.1 part letters must be read from the data dictionaries before
-  GATE-FILE-03.
-- **OPEN-FILE-3.** The final status of the GHGRP rescission and the Subpart W suspension proposal (IW-08 watch).
-- **OPEN-FILE-4.** Naming real pipelines in investor-channel outputs is `OPEN-NAMING-PUBLIC` (owner, §D-I); the
-  default is stable unnamed IDs, with the named internal packet as the record of acceptance (D-12).
+### 28.11 OPEN items
+
+Open: OPEN-FILE-1 to OPEN-FILE-4, as §54.4 states them (`fpline open list --section 28`).
@@ §54.4, resolved and alias rows; examples (lines 14489, 14490, 14492) @@
-| OPEN-CORE-1 | Against D-01: many effect families have no 49 CFR "qualified individual" | Lead | ADR to D-01 | The role the operator's RoleRegistry names (§6.6) | M1 | Resolved (lead): accepted |
-| OPEN-CORE-2 | Does Part 358 bind AI agent principals? | Counsel | OPEN-011 | As OPEN-011 | — | → OPEN-011 |
 | OPEN-CORE-3 | Which regulation anchors `custody_transfer_certified`? | §14 | A primary measurement rule, read | Flag kept false (D-02) | M1 | Open |
-| OPEN-CORE-4 | Should `tariff_effectiveness_claim` be a tenth hard-false flag? | Lead | ADR to D-02 | — | Assembly | Resolved (lead decision 1): yes, the tenth flag; one spelling `return_to_service` |
@@ §54.1, the reading notes (line 14434) @@
-with the resolution. Those rows stay in the register, because the closing record cites them (§54.5).
+with the resolution. Those rows stay in `open.toml`, because the closing record cites them (§54.5); §54.4 renders only open rows, `fpline open show <OPEN-id>` serves the rest, and each section's OPEN subsection is a one-line pointer.
@@ §44.3, `open list` (line 12135) @@
-| `fpline open list [--owner] [--blocking M]`; `open show <OPEN-id>` | read | none | GSL | §54 (IW-11) | M0 |
+| `fpline open list [--owner] [--blocking M] [--section <n>] [--status open\|resolved\|alias]`; `open show <OPEN-id>` | read | none | GSL | §54 (IW-11) | M0 |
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

<!-- from R1-cod1.md -->
## R1-cod1-19 · Give watches a durable cursor and a checkable daily-screen receipt

**Sections affected** Part I §5.1 NS-03 · Part V §§39.7, 39.8

The watch rule promises a filing-season rerun but currently resolves on acknowledgement or recipe invocation. A failed recipe can leave the cursor advanced while the filer forever shows a stale screen. Superseding filings or watch edits can also redeliver the same case. Track a replayable boundary between observed and processed items without claiming that a late fetch meets the publication SLO. This makes the wedge's unattended behavior testable.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -955,3 +955,3 @@
-  a filer's XBRL appears on data.ferc.gov, a standing watch reruns its screens, moves packet states and resolves its
-  registrations, and `anchor diff` shows each principal what changed. Scores are CRPS, Winkler or Brier against
-  persistence on the same information.
+  a filer's XBRL appears on data.ferc.gov, an eligible filing vintage opens a durable watch item. Its receipt links
+  the screen refresh, packet transition and any independent forecast-resolution result, including pending or refused
+  items. `anchor diff` shows each principal its eligible changes. Compare CRPS, Winkler or Brier with a same-input baseline.
@@ -11238,1 +11238,1 @@
-| OB-WATCH | New records between anchors match a `WatchRule` (IW-05) | Acknowledged by the owning principal, or its recipe (IW-03) run | §39.8 |
+| OB-WATCH | A visible committed record matches a versioned WatchRule | Record the result for each required obligation leg, a terminal refusal or a durable next attempt. Acknowledgement only records who saw the item. | §39.8 |
@@ -11289,1 +11289,1 @@
-| **Watch rule** (IW-05, `wch_`) | A subject filter and record kinds, a predicate (for example "any CELL-FIL fact for one CID at Form 2 p.520"), the owning principal and an action hint (a question id, §44.3). A match raises OB-WATCH. A watch only raises an obligation: an effect still needs its own `prepare` and, in Live, a human mint (D-01). Ratebase's filing-season watches drive SLO-RB-01 (§19.8) | M1 with OB-WATCH |
+| **Watch rule** (IW-05, `wch_`) | Freeze subject, predicate, principal, action hint and effective input anchor. On the visible log, advance the scanning cursor only in the same batch that records the matched items, keyed by watch revision and source event identity. Reruns resume from the outstanding set. A qualified recipe can run read/compute steps. Effects retain independent prepare and authorization (D-01). Each SLO-RB-01 receipt includes publication evidence, first-fetch and scored/served times, with unresolved sources and pending downstream work visible. Exercise crash before and after enqueue, equivalent source retries and a superseding filing vintage [DESIGN]. | M1, OB-WATCH |
```

**Confidence** high  
**Category** robustness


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

