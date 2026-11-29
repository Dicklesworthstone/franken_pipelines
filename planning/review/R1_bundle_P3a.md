# Round 1 items routed to P3a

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
## R1-cc2-12 — One CompanyBrief definition

- **Sections:** §11.12, §19.8.8, §27.9 and §44.3.
- **Category:** cut/merge. **Confidence:** high. **Lines saved:** about 29.

**Analysis.** CompanyBrief (IW-02) is defined in full four times: §11.12 (2730–2746), §19.8.8 (5864–5875), §27.9
(8902–8911) and §44.3 (12146). §30.9 (9673) adds a fifth, shorter copy. The copies already disagree on GATE-CBR-01's
milestone (R1-cc2-06).

The verb table names §44.3 as the owner, so §44.3 becomes canonical, with a section-ownership list. Each other copy
keeps only what its own section owns:
- §11.12: Alignment's B1 and the 248 refusal;
- §19.8.8: Ratebase's B2 and B3;
- §27.9: the frozen copy inside `aqc_`.

```diff
@@ §11.12 (lines 2730–2746) @@
-**CompanyBrief (IW-02)** [DESIGN]. `fpline company show <subject> --brief [--as-of <anc_>] [--section …]` returns a
-read-only `CompanyBrief` (`cbr_`) for a FERC CID, a PHMSA OPID, a CER company or the gym company of an episode. It
-joins, at one anchor, records that Parts II and III already define, and every cell keeps its knowledge state.
-Alignment owns section B1, identity and jurisdiction: the crosswalk links with match confidence (CID, OPID, CER,
-EIA), affiliates and `ParentLink`s, the facility facts for per-transaction jurisdiction (D-09), and whether Part 358
-applies. B5 (throughput, fuel and LAUF as filed) reads §14.10. B9 lists every `unknown`, `not_observable`, `redacted`
-or `conflicted` cell another section needs. Rules:
-- Each section names the decision family it feeds, and a row that feeds none is dropped.
-- A brief is built for one principal, and its digest is a pure function of (anchor, subject, principal, registry
-  epoch).
-- A `conflicted` link refuses in a decision-facing brief (FPLINE-REF-248).
-- A brief naming a real pipeline is private until the owner's naming decision (FPLINE-REF-346).
-- In the gym the same verb builds on BeliefWorld only, from actor-visible records. The EpisodeSpec carries the
-  anchor of the opening brief, and a request naming a truth handle refuses (FPLINE-REF-610).
-
-The sibling reads are `fpline company list --form 2|6 --has-packet` and `fpline company diff <id> --from <anc_> --to
-<anc_>`. GATE-CBR-01..03 are owned by §44. The gym company v0 brief lands at M1, and real-company briefs at M2.
+**CompanyBrief section B1 (IW-02)** [DESIGN]. The brief is defined once in §44.3. Alignment owns B1, identity and
+jurisdiction: the crosswalk links with match confidence (CID, OPID, CER, EIA), affiliates and `ParentLink`s, the
+facility facts for per-transaction jurisdiction (D-09), and whether Part 358 applies. A `conflicted` link refuses in a
+decision-facing brief (FPLINE-REF-248).
@@ §19.8.8 (lines 5864–5875) @@
-**CompanyBrief** [DESIGN, IW-02]. `fpline company show <subject> --brief [--as-of <anc_>] [--section …]` builds a
-read-only `CompanyBrief` (`cbr_`) for a CID, an OPID, a CER company or the gym company. Ratebase owns **B2**
-(regulated economics: the §19.8.5 screens, packets in their five states, both labelled returns) and **B3** (legal
-status of rates: the D-07 lattice, ceilings, movements); §16.4 supplies **B4** (position events over 36 months).
-Other Parts supply B1 identity and jurisdiction, B5 throughput, fuel and LAUF as filed, B6 integrity, B7 forecasts,
-B8 dates and obligations, and B9 what is not known. Each section names the decision family it feeds and keeps every
-record's knowledge state. The brief passes the wording lint with the flags hard-false, is built per principal, and is
-private by default (INV-RB-09; FPLINE-REF-346). Its digest is a pure function of (anchor, subject, principal,
-registry epoch), and in the gym it is built from BeliefWorld only (TruthWorld is FPLINE-REF-610). Companions: `company
-list --form 2|6 --has-packet` and `company diff <id> --from <anc_> --to <anc_>`. Gates at M2 [TARGET]: GATE-CBR-01
-(byte-identical regeneration, zero uncited numbers), GATE-CBR-02 (forbidden-token test, 610) and GATE-CBR-03 (2
-reader classes × 5 briefs).
+**CompanyBrief sections B2 and B3** [DESIGN, IW-02]. The brief is defined once in §44.3. Ratebase owns **B2**
+(regulated economics: the §19.8.5 screens, packets in their five states, both labelled returns) and **B3** (legal status
+of rates: the D-07 lattice, ceilings, movements). GATE-CBR-01..03 are §52.3's.
@@ §27.9 (lines 8902–8911) @@
-**The CompanyBrief** (`cbr_`, IW-02) is one anchored, evidence-labelled read per company, the same in the gym (on
-BeliefWorld only) and on public data: `fpline company show <subject> --brief --as-of <anc_>`. Sections B1 identity
-and jurisdiction, B2 regulated economics, B3 legal status of rates, B4 position events (next 36 months), B5
-throughput, fuel and LAUF as filed, B6 public integrity evidence, B7 forecasts, B8 dates and obligations, B9 what is
-not known. Each names the decision family it feeds (B2 → `red_`, B4 → `rcd_`, B6 → `igp_` and diligence), and rows
-feeding none are dropped. Its digest is a pure function of (anchor, subject, principal, registry epoch), so the
-frozen `aqc_` copy regenerates byte-identically. Real names follow `OPEN-NAMING-PUBLIC`'s unnamed-ID default. §27
-owns the announcement-frozen copy and its diligence use; IW-02 places the rest in §11, §16, §19.8, §21, §30 and §44,
-with gates GATE-CBR-01..03 (M2), M1 for the gym company and M2 for real companies.
-
+**The CompanyBrief** (`cbr_`, IW-02) is defined once in §44.3. §27 owns the copy frozen inside `aqc_` at announcement
+and its diligence use. The digest is a pure function of (anchor, subject, principal, registry epoch), so the frozen
+copy regenerates byte-identically. B2 feeds `red_`, B4 feeds `rcd_`, and B6 feeds `igp_` and diligence.
@@ §44.3, the CompanyBrief row (line 12146) @@
-| **CompanyBrief** (IW-02, `cbr_`) | One read joins, at one anchor, the records Parts II and III define for a CID, OPID, CER company or gym company, keeping every record's knowledge state. Built for one principal, so counts and absences come only from the caller's lane (INV-SUB-32). Private by default; a brief naming a real pipeline exports only after the owner's naming decision (INV-RB-09, 346). Its digest is a pure function of (anchor, subject, principal, registry epoch). In the gym it is built on BeliefWorld only (INV-GYM-05) and is the first `next_action` at each decision point | GATE-CBR-01 (M1 gym company, M2 real companies): briefs for every Form 2 major and every Form 6 filer with a Page 700 regenerate byte-identically, with no uncited number and every cell that is neither `known` nor `estimated` showing its state. GATE-CBR-02 (M2): gym briefs pass GATE-GYM-OBS-01's forbidden-token test |
+| **CompanyBrief** (IW-02, `cbr_`) | One read joins, at one anchor, the records Parts II and III define for a CID, OPID, CER company or gym company, keeping every record's knowledge state. Built for one principal, so counts and absences come only from the caller's lane (INV-SUB-32). Private by default; a brief naming a real pipeline exports only after the owner's naming decision (INV-RB-09, 346). Its digest is a pure function of (anchor, subject, principal, registry epoch). In the gym it is built on BeliefWorld only (INV-GYM-05) and is the first `next_action` at each decision point. Sections, each naming the decision family it feeds (a row that feeds none is dropped): B1 identity and jurisdiction (§11.12); B2 regulated economics and B3 legal status of rates (§19.8); B4 position events over 36 months (§16.4); B5 throughput, fuel and LAUF as filed (§14.10); B6 public integrity evidence (§21.13); B7 forecasts (§10); B8 dates and obligations (§39.7); B9 every `unknown`, `not_observable`, `redacted` or `conflicted` cell another section needs. A request naming a truth handle refuses (610). Companions: `company list --form 2\|6 --has-packet` and `company diff <id> --from <anc_> --to <anc_>` | GATE-CBR-01 (M1 gym company, M2 real companies): briefs for every Form 2 major and every Form 6 filer with a Page 700 regenerate byte-identically, with no uncited number and every cell that is neither `known` nor `estimated` showing its state. GATE-CBR-02 (M2): gym briefs pass GATE-GYM-OBS-01's forbidden-token test |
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
## R1-cod2-04 Fix the tracker sign and distinguish deferred cash from owner capture

**Sections** §14.10 and §19.4

**Category** correctness · **Confidence** high

Under the draft sign convention, collecting 110 Dth against 100 adds 10 to the opening credit balance. Adding that credit to the next requirement would collect another 110 when the next eligible cost is 100, doubling the credit before any settlement. This error rewards the opposite of the intended decision. Track the effective clause, settled amount and carriers' charging bases. Fuel credits may affect cash timing even when eventual principal passes through. Open vintages and unissued credits carry into the existing D-24 continuation.

~~~diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -4001,7 +4001,8 @@
-For system s, month m and tariff path or zone z [DESIGN]: retained_m = Σ_z rate_z × receipts_{z,m}, where the
-rate_z are fuel-reimbursement percentages (LegalFacts from the Statement of Rates); actual_m = fuel_used_m + L&U_m;
-and tracker_{m+1} = tracker_m + retained_m − actual_m, trued up when the tariff's tracker mechanism fires.
-
-At M1 every term comes from FilingFacts (Form 2 p.520 fuel and LAUF in Dth; tracker filings) and tariff arithmetic,
-with no EOS-based or physics-based claim (the D-12 firewall). Every filed term is `Reported{ff_}`. For NBPL, GTN and
-Alliance, retained minus (fuel + LAUF) lies within ±0.65 MMDth [FACT, E104]. The ledger's findings come from
+**[DESIGN]** Key the fuel ledger by system, component, period, service and tariff basis. Compute retention
+only on the eligible receipt or delivery determinant and in the unit named by the cited effective clause.
+Store filed actuals, derived assessments and the posted true-up separately. Tariff owns the balance convention
+and true-up calculation (§19.4). At M1 use matched FilingFacts and tariff arithmetic under the D-12 firewall.
+If the public filings provide an annual actual and no matched monthly or zonal determinant, return the annual
+evidence and a missing-basis status for that slice, with no monthly imputation. Every filed term is `Reported{ff_}`.
+For NBPL, GTN and Alliance, retained minus (fuel + LAUF) lies within ±0.65 MMDth [FACT, E104].
+The ledger's findings come from
@@ -5378,12 +5379,15 @@
-**[DESIGN]** A tracker with true-up sets next period's retention percentage as
-
-  F_{t+1} = (F̂uel_{t+1} + L̂AUF_{t+1} + B_t) / R̂eceipts_{t+1}
-
-The deferred balance carries the over- or under-recovery forward:
-
-  B_{t+1} = B_t + (F_t · Receipts_t) − (Fuel_t + LAUF_t)
-
-The owner's capture from fuel savings under a tracker is therefore zero in expectation: savings flow to shippers
-through the next F. Under a **fixed** retention percentage, the owner keeps the in-kind difference (F · Receipts −
-Fuel − LAUF) until the next rate case. B3 puts NBPL's fuel at about ±$1.2M a year and its power at $0.8M per 10%
-change [HYP, B3 §5.5]. These are the small numbers D-38 describes.
+**[DESIGN]** Use positive B for cumulative over-recovery owed to shippers. For a tariff that liquidates all of
+the opening credit through the next in-kind percentage, the illustrative rule is
+
+  F_next = (forecast eligible cost_next − B_open) / forecast eligible determinant_next.
+
+Roll forward B_close = B_open + eligible recovery − eligible actual cost − separately settled credits. Each
+recovery, cost and separately settled credit enters once. Apply the actual tariff's scope, lag, smoothing,
+interest, floors and carry-forward rules when compiling its tracker. Keep energy and money ledgers separate.
+[TARGET] With a 10 Dth opening credit and 100 Dth of next-period eligible cost, the example recovers 90 Dth and
+returns B to zero. The reverse-sign case recovers 110 Dth. Replay a late PPA and a capped rate that leaves a balance.
+
+Trackers with full true-up return the saving in principal to shippers. Value any timing and interest under the
+cited clause, and carry outstanding amounts into D-24. Under a fixed retention mechanism, recognize the net
+economic position until the next applicable rate event, subject to the exact tariff and contract terms.
+B3's NBPL examples remain scenarios [HYP, B3 §5.5].
@@ -5394,4 +5398,5 @@
-GATE-TRF-03 (B3 GATE-TRF-CAPTURE) tests the mechanism against the data [TARGET]:
-- read eTariff fuel provisions for 20 pipelines and predict the p.520 retained-minus-used pattern: sign flips with a
-  3-year mean near zero for trackers, persistent positive for fixed retention;
-- pass at ≥ 70% correct; kill the mechanism-based capture model below 60%.
+GATE-TRF-03 (B3 GATE-TRF-CAPTURE) tests the mechanism against the data [TARGET]:
+- Freeze the 20-pipeline panel before replay. Keep the original p.520 pattern classifier and its ≥ 70%
+  pass and < 60% kill thresholds on the registered denominator. Report incomplete inputs.
+- Before a cash-capture claim, replay signed filed true-ups, eligible determinants, deferral-account
+  movements and settlement amounts where available. Report coverage and unresolved balances.
@@ -5564,1 +5569,1 @@
-| Tracker with true-up | 0 in expectation | none; the next F returns it | most fuel trackers |
+| Tracker with true-up | Return eligible principal to shippers and value timing and interest under the clause (§19.4). | Until authorized settlement, with open amounts carried under D-24. | fuel trackers |
~~~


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
## R1-cod2-11 Require observable bias contrasts before attributing a loss

**Sections** §14.9 and §14.12

**Category** robustness · **Confidence** high

An arbitrarily strong bias prior or a regularizer can produce low pairwise posterior correlation even when observations cannot identify a requested contrast. The observation-space counterexample is two receipt meters with a constant 50/50 split. Their two bias columns are identical, so the difference is invisible even with infinitely many such periods. A speed-of-sound mismatch may identify a property or acoustic problem without anchoring a flow scale. The negative-λ guard is also unreachable under λ ≥ 0. Apply a declared measurement design check before the existing D-08 refusal diagnostics.

~~~diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -3959,7 +3959,8 @@
-where b̄_R and b̄_D are mean biases under fixed long-run weights, t_j,d are delivery shares and ρ_d = D_tot/R_tot ≈
-1. The loss rate λ and the *common* receipt and delivery bias enter only through λ + b̄_R − b̄_D, and no amount of
-data from the same meters separates them: the absolute LAUF level is not identifiable against a shared meter bias
-(D-08). Only *contrasts* among receipt meters (b_i − b̄_R) and among delivery meters are identifiable, and only as
-far as shares vary over time. An absolute level needs an anchor: a check meter, a witnessed calibration or proving, a
-USM speed-of-sound test against AGA 10, or a reference-gas GC check. This is why "find the bad meter" is often
-unanswerable from balances alone, and why the refusal below exists.
+where b̄_R and b̄_D are mean biases under fixed long-run weights, t_j,d are delivery shares and ρ_d = D_tot/R_tot.
+[DESIGN] Check identifiability on the actual weighted observation design and its declared nuisance subspace,
+including pressure and linepack basis, common GC/reference errors and unknown time-varying loss. A contrast
+requires estimable projection and sufficient resolution under the data covariance before prior information.
+Record the unsupported directions and the projected sensitivity of each proposed anchor. Witnessed
+calibration or a check meter can anchor the scale it actually observes. Speed of sound and reference gas
+update their diagnostic likelihoods and anchor a flow-bias term only with an evidenced observation map.
+[TARGET] Constant shares and an inert anchor must leave the corresponding attribution refused.
@@ -3976,5 +3977,5 @@
-**Refusal and ranking** [DESIGN; D-08]. D-08's identifiability rule: attributing LAUF, or a bias level, to a specific
-cause refuses with FPLINE-REF-104 (NonIdentifiable) when the posterior |corr| between that cause and another term
-exceeds 0.8, or when its posterior variance exceeds half its prior variance (prior-dominated). Otherwise each meter
-is ranked by P(|b_i − b̄| > τ), with τ from the card (for example 0.25%) [HYP], and by revenue at stake, and flagged
-for testing. The value of a test (proving, witness, check meter) is a VOI from Manifold (§26); revenue at stake is
+**Refusal and ranking** [DESIGN; D-08]. Refuse a specific LAUF or bias attribution with FPLINE-REF-104 if it
+fails the observation-design check, posterior |corr| with another term exceeds 0.8, or posterior variance exceeds
+half its prior variance. Below that threshold report the supported contrast, decision sensitivity and evidence.
+Rank eligible meters for testing by P(|b_i − b̄| > τ), with τ from the card (for example 0.25%) [HYP],
+and by revenue at stake. The value of a test (proving, witness, check meter) is a VOI from Manifold (§26). Revenue at stake is
@@ -4044,1 +4045,1 @@
-| G-PROV-1 | Negative posterior λ mass > 0.5 for a system-year | Flag "measurement-dominated". Raise bias-prior widths. Never report a "gain". |
+| G-PROV-1 | A materially negative signed residual after eligible corrections, or a failed predictive check under λ ≥ 0 | Open an unresolved measurement/basis reconciliation case. Check meter, inventory and scope hypotheses and expose prior sensitivity. Preserve the signed observation independently of the constrained loss posterior. |
~~~


---

<!-- from R1-cod2.md -->
## R1-cod2-12 Compile Canadian economic regimes per service at the border

**Sections** §11.8, §18.1, §18.4 and §18.8

**Category** architecture · **Confidence** high

The first Canadian apportionment gate currently reuses code described as ICA-only. A border observation is an excellent measurement input, yet it carries no authority to choose which toll, proration rule or access obligation governs a contract. A narrow Canadian adapter uses the same physical quantities and commercial interfaces, with the governing instruments keyed to the service. CER publishes original and accepted nominations and key-point apportionment for the Enbridge Canadian Mainline, making it a candidate for the existing M2 test. The published aggregates cannot certify customer allocations. [Canadian Energy Regulator Act §§225–239](https://laws.justice.gc.ca/eng/acts/c-15.1/FullText.html), [CER Enbridge Canadian Mainline profile](https://apps.cer-rec.gc.ca/PPS/en/pipeline-profiles/enbridge-canadian-mainline).

~~~diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -2625,3 +2625,6 @@
-- **Canada and Mexico.** Canadian segments carry the CER or a provincial regulator (AER, BCER, Saskatchewan) and the
-  CSA Z662 class scheme as a separate attribute family [UNV, not fetched], never mapped onto 192.5. The Mexico note
-  (§46) records CNE and CENAGAS identifiers as crosswalk schemes only.
+- **Canada and Mexico.** Canadian segments carry the CER or provincial regulator and a separate class scheme under
+  OPEN-NET-2. For a Canadian service, `JurisdictionalBasis` resolves the applicable federal or provincial instrument
+  and effective tariff rather than borrowing the US regime at the cross-border interconnect. [DESIGN] Start with one
+  CER-regulated liquids service for §18.8. Give any unsupported province, service or toll rule `Undetermined`. Save
+  receipt and delivery jurisdictions, contract leg, commodity, effective tariff/order, CAD/GJ or CAD/volume basis
+  and any distinct border energy or volume provenance. Mexico identifiers remain crosswalk schemes (§46).
@@ -5058,5 +5061,5 @@
-An oil pipeline is a common carrier under the ICA, not an open-access contract carrier under the NGA. It must
-transport "upon reasonable request" and may not give undue preference. Capacity is allocated monthly by nomination
-and, when it is oversubscribed, by a filed **prorationing** (apportionment) rule rather than by firm rights. Batch
-also holds the liquids-only commercial records: batches and cycles, linefill, transmix, the quality bank and
-tankage.
+[DESIGN] Use an ICA rule for the covered US movement and the applicable CER tariff and orders for the covered
+Canadian movement. The Canadian Energy Regulator Act distinguishes oil carriage under §239(1) from
+Commission-ordered gas or other commodity carriage under §239(2) [FACT, Canada Justice Laws, Act §§225–239,
+accessed 2026-11-28]. Keep §18.3.6 scoped to the ICA lane. Share nomination, apportionment, position, linefill,
+transmix, quality-bank and tankage types across lanes. Source every rule at its transaction and effective-date grain.
@@ -5203,1 +5206,1 @@
-| INV-LIQ-06 | Contract terms for committed shippers are admissible only with `JurisdictionalBasis = ICA-oil`. The uncommitted reserve follows the filed tariff. |
+| INV-LIQ-06 | A committed service or an uncommitted reserve requires the authorizing agreement, tariff and applicable `JurisdictionalBasis`. An ICA-oil authorization cannot qualify a Canadian service. |
@@ -5256,1 +5259,1 @@
-| KA-LIQ-01 [GATE-LIQ-01] | Reproduce 12 consecutive months of CER-published apportionment for one CER-regulated line, from the filed rule and published nominations and capacity (MOR P03 C12). Keystone cannot serve, because its nominations column is empty and its US-segment proration rules are unread (MOR C081). The line chosen must publish nominations | each month's apportionment % within ±1 pp [TARGET] |
+| KA-LIQ-01 [GATE-LIQ-01] | Freeze 12 consecutive months of one CER-regulated system with matched public nominations, accepted volumes, binding capacity and effective tariff. Start with the CER Enbridge Mainline profile as a candidate. Match key point, class of oil, direction and calendar before comparing. A Keystone volume-only reconciliation stays KA-RB-03. | Each month's comparable apportionment % within ±1 pp [TARGET]. Internal allocations require a shipper-level oracle. |
~~~


---

<!-- from R1-cod2.md -->
## R1-cod2-16 Carry line geometry, custody volume and transmix on compatible bases

**Sections** §13.10 and §18.4

**Category** correctness · **Confidence** high

Geometry is at in-pipe conditions while custody is at a contract base. As a synthetic illustration, a 1,000 m³ geometric section filled with a fluid that expands by 2% from standard to line conditions holds about 980.39 standard m³. It cannot simultaneously hold 1,000 standard m³ merely by sharing a coordinate. Transmix remains material. The current equation subtracts it even if the cut has already entered a tank or delivery. This produces a false loss and potentially an invoice adjustment. Keep exact parcel conservation on each declared basis and close a measured residual against corroborating tickets and uncertainty.

~~~diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -3483,10 +3483,8 @@
-**Batch parcels with exact volume** [DESIGN; D-16]. Parcel boundaries live in a **line-volume coordinate**
-V(m) = ∫₀^m A(s)·ds, the cumulative fill from the origin, held as exact integers in micro-m³ (or micro-bbl, with the
-exact conversion of §38) and in GSV at the tariff base (§14.5). Each step advances every boundary by ΔV = Q·Δt
-between injection and delivery points, which add or remove exact volume at their V. Geometry enters only when a
-parcel's length is needed for hydraulics, through the inverse of V(m), and never feeds back into the volumes. *Why:*
-tracking in length would round at every diameter change, and exact volume is what Batch's linefill and prorationing
-ledgers need (§18; B1 T8). *Alternative beaten:* a volume-of-fluid scheme on the mesh, which smears interfaces and
-conserves only to tolerance. The hydraulics is quasi-steady: each step solves L1 with the current layout of ρ and ν,
-moving pump operating points as heavy and light batches pass. B1's quickie gives a 33-day batch transit on a
-Keystone-like line [FACT, planning quickie, single run].
+**Batch parcels with exact volume** [DESIGN; D-16]. Maintain geometric line occupancy V(m) = ∫₀^m A(s)·ds at the
+L1 reference state and a separate custody/title amount for each parcel on its contract base. Pin reporting and
+tracking quanta, correction cards and a per-transfer conversion/rounding receipt. Integrate directional Q·Δt at
+the hydraulic basis, carry fractional displacement across steps and apportion indivisible quanta conservatively
+at offtakes. One event transaction updates split parcels, mixing cuts, pumps and tank or delivery receivers.
+EOS or volume-correction uncertainty remains explicit. The L1 incompressible approximation does not model thermal
+expansion as title movement. [TARGET] A two-diameter line with two grades and unequal custody corrections conserves
+parcel amount across a reversal, meter cut and restart, independent of step partition at fixed inputs.
@@ -5198,1 +5196,1 @@
-| INV-LIQ-01 | Batch conservation per segment-month: Σ tendered − Σ delivered − ΔLinefill − ΔTank − V_tmx − loss allowance (if the tariff has one) = measurement residual, inside the meter uncertainty band |
+| INV-LIQ-01 | Close the compatible-basis segment period as boundary tenders less outward transfers and the change in owned or held line/tank amounts. Each transmix cut has one destination leg or stays in inventory. Apply a tariff loss allowance only in a separate settlement schedule. Report the physical residual and its meter uncertainty. |
~~~


---

<!-- from R1-cod2.md -->
## R1-cod2-20 Supply a physically admissible zero-flow residual and check-valve law

**Sections** §13.5, §13.6 and §13.8

**Category** correctness · **Confidence** high

Using f = 64/Re and regularizing only |ṁ| gives a signed finite jump as ṁ approaches zero, since Re is proportional to |ṁ|. Newton cannot use the stated smooth extension. In the valve formula, q = 0 accepts any forward differential while all reverse differentials are infeasible. A check valve should hold at reverse pressure and pass forward flow only once the pressure differential reaches the modeled opening condition. Replacing both formulas at the residual seam makes idle, reversal and disconnected-component cases testable. The laminar limit here follows by substituting the plan's Reynolds expression in Darcy–Weisbach. [EPA EPANET 2.2 user manual §3.3](https://19january2021snapshot.epa.gov/sites/static/files/2020-05/documents/epanet_userss_manual_2.2.0.pdf).

~~~diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -3290,9 +3290,8 @@
-- Momentum:
-  R_q,k = (L/(2A·Δt))·[(ṁ_i,k + ṁ_j,k)^{n+1} − (ṁ_i,k + ṁ_j,k)^n]
-          + [p_j − p_i + L·f̄·ṁ̄·s(ṁ̄)/(2D·A²·ρ̄) + L·ρ̄·g·sin α]^θ = 0.
-
-**Friction regularization** [DESIGN]. s(ṁ) = √(ṁ² + ε_ṁ²) replaces |ṁ|. ε_ṁ is a declared fraction of design flow
-(default 10⁻³). *Why:* ṁ|ṁ| has an infinite second derivative scale at zero flow. Newton then stalls on idle
-laterals and flow reversals (B1 pre-mortem items 1–2). The regularized form is C^∞ and changes friction by less
-than 10⁻⁶ relative at design flow. *Alternative beaten:* special-casing zero-flow pipes, which changes the active
-equations between iterations and breaks bitwise replay.
+- Momentum:
+  R_q,k = (L/(2A·Δt))·[(ṁ_i,k + ṁ_j,k)^{n+1} − (ṁ_i,k + ṁ_j,k)^n]
+          + [p_j − p_i + L·φ(ṁ̄)/(2D·A²·ρ̄) + L·ρ̄·g·sin α]^θ = 0.
+
+**Signed friction residual** [DESIGN]. Evaluate φ = f(Re)·ṁ|ṁ| as a single term. The laminar limit is
+φ = 16πDμ·ṁ, including zero. Smoothly join the signed laminar and turbulent expressions over the
+declared transition range, and use the same term in the steady limit. Verify monotonicity, finite analytic
+or automatic derivatives and signed energy dissipation at zero and both sides of a flow reversal.
@@ -3316,3 +3315,2 @@
-**Steady limit.** With θ = 1 and Δt → ∞, the time-difference terms vanish. The residuals become ṁ_j = ṁ_i and
-p_j − p_i + L·f̄·ṁ̄·s(ṁ̄)/(2DA²ρ̄) + Lρ̄g·sin α = 0, which are the steady equations. R1 is therefore this solver with a
-flag, not a second code path (INV-HYD-02).
+**Steady limit.** With θ = 1 and the temporal terms omitted, ṁ_j = ṁ_i and
+p_j − p_i + L·φ(ṁ̄)/(2DA²ρ̄) + Lρ̄g·sin α = 0. R1 uses the same spatial residual (INV-HYD-02).
@@ -3433,1 +3431,1 @@
-| Check valve | ṁ ≥ 0, p_in − p_out ≥ 0, ṁ·(p_in − p_out − Δp_open) = 0 | Smoothed complementarity |
+| Check valve | 0 ≤ ṁ ⟂ Δp_open + Δp_loss(ṁ) − (p_in − p_out) ≥ 0, with Δp_loss(0) = 0 and a monotone forward resistance card. | Verify reverse hold, just below/above cracking pressure and a positive-flow drop. A smoothed solve must pass the declared final leakage/pressure tolerances. |
~~~


---

<!-- from R1-cod2.md -->
## R1-cod2-21 Separate stable hydraulic identity from records provenance

**Sections** §11.4, §11.6 and §11.15

**Category** correctness · **Confidence** high

The hash currently includes the route epoch and absolute measures. Shifting every measure by a constant or minting a new presentation epoch changes the input to BLAKE3 even for the same pipe. A micro-foot to micro-metre rounding also loses exact lengths, despite the stated exact identity. Define the hydraulic payload in physical coordinates at compile, with a separate source anchor and provenance digest. This preserves D-17 and makes prepared decisions cacheable across harmless record changes while keeping current evidence and provenance in their receipts.

~~~diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -2484,1 +2484,1 @@
-| Unit change (ft ↔ m) | `Affine{scale = 0.3048 or 1/0.3048, offset = 0}`, using the exact international foot (§38) | Exact, because the micro-unit grid is re-derived with a recorded rounding rule |
+| Unit change (ft ↔ m) | Exact rational scale under §38. Keep the source coordinate and fractional remainder in the TransformReceipt. | Round the display only. Recompile from authoritative rational measures. |
@@ -2536,10 +2536,12 @@
-6. **Elevate.** Each element's elevation change is the difference of the profile at its end measures, so
-   Σ Δz = z(end) − z(start) holds exactly.
-7. **Emit.** Elements are `Pipe`, `CompressorGroup`, `PumpGroup`, `Regulator`, `ControlValve`, `BlockValve`,
-   `CheckValve`, `Meter`, `Boundary` and `StorageLink`. Each element ID is BLAKE3 over its (route, epoch, measure
-   range, canonical attribute tuple). `graph_id` is BLAKE3 over the sorted element set and the policy.
-8. **Map provenance.** A `ProvenanceMap` records element → contributing event claims. Every element must have a
-   route-measure derivation (B1 pre-mortem item 5).
-
-**Consequences** [DESIGN]. A split where no attribute changes, a re-ordering of events and an offset re-station all
-yield the same canonical form and lengths, hence the same `graph_id`: bitwise identities, stronger than D-17's 10⁻⁹.
+6. **Elevate.** Derive elevation deltas from shared endpoint values and the canonical elevation grid. Check telescoping
+   exactly on the grid and report floating-point conversion error at the solver boundary.
+7. **Emit.** Hash stable physical topology and orientation, canonical rational distances from each physical route
+   origin, relevant property values, and numerical policy. Assign deterministic segment IDs across pure record
+   re-expression. Use stable facility identities to distinguish coincident parallel pipes.
+8. **Map provenance.** Key the `ProvenanceMap` by graph identity and source snapshot. Retain epoch, source events
+   and transform receipts independently. A solve or adoption receipt pins the exact graph and provenance references,
+   along with the evidence needed for the claim.
+
+**Consequences** [DESIGN]. An equal-attribute split, event permutation and exact offset/unit re-expression preserve
+graph identity and the qualified QoIs. A provenance-only change can still change claim eligibility. KA-NET-03
+includes a nonzero origin, a non-round-trippable display unit and a same-geometry correction to an evidence source.
~~~


---

<!-- from R1-cod2.md -->
## R1-cod2-24 Distinguish composition observations, mixture assumptions and quality decisions

**Sections** §12.3, §12.5, §12.10 and §14.5

**Category** robustness · **Confidence** high

Using a static C6+ split or downstream-inferred heat factor as if it were a GC reading can turn an uncertain dew-point breach into an automatic shut-in or penalty. B7 D-14 has different heat-basis evidence for Alliance and Viking, so the single 37.80 factor across all years is already too broad. A mixed/partially observed stream can still support eligible reported energy math under D-10. Preserve that path while refusing a quality classification when none of the observed or admitted calculated inputs resolve it.

~~~diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -2881,1 +2881,1 @@
-| `C6PlusSplit` | `method{gpa_c6+_47_35_17, c6_only, extended}`, `fractions` | Chromatographs often report C6+ as one lump. The split is a card, and its choice moves heating value. |
+| `C6PlusSplit` | method and version, original lump and its measurement basis, independent C6+ component evidence where available, normalized split and uncertainty | An inferred split is an Assay Claim. Keep the measured lump and the assumptions in distinct fields. |
@@ -2953,2 +2953,3 @@
-The CER `Throughput (GJ/d)` column is not quality evidence. It is Throughput × 37.80 GJ/10³ m³, a fixed conversion
-in every year [FACT, B1 §1 #2; E102]. Assay refuses to calibrate heating value from it (G-FLU-3).
+**Public energy basis** [DESIGN, D-10, D-14, D-18]. Record the source's conversion at the actual point and vintage,
+including whether it is reported, fixed or uncertain. Preserve the reported quantity for its eligible reconciliation.
+A volume-to-energy ratio does not identify the composition or qualify a dew-point or interchangeability claim.
@@ -3113,1 +3114,1 @@
-| G-FLU-3 | The CER GJ column used as quality evidence | Refuse (ΔE-2 of B1) |
+| G-FLU-3 | Public throughput GJ or an implied heat conversion used to infer composition or certify quality | Refuse that inference. Keep eligible reporting-basis arithmetic under D-10. |
@@ -3878,3 +3879,5 @@
-**Quality.** Each analysis is checked against the tariff `QualitySpec` (§12.3): heating value, Wobbe, inerts, H₂S,
-total sulphur, water and HCDP. An excursion is a `QualityExcursion` record for Gasday (shut-in rights) and Tariff
-(penalties). Assay computes margins. The tariff decides consequences.
+**Quality** [DESIGN]. Evaluate each effective `QualitySpec` limit with the correct sample interval, phase,
+measurement or model basis and uncertainty. A missing sulfur or water channel, an unverified heavy-end split,
+or a margin interval spanning a cutoff makes only that limit indeterminate. Send Gasday and Tariff the
+evidence and the clause-specific escalation path. [TARGET] A rich slug with a passing HHV and unresolved HCDP
+must remain indeterminate for the affected dew-point decision.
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
## R1-cod2-26 Qualify material cards by the decisions their properties support

**Sections** §12.7, §12.8 and §12.14

**Category** changed-feature · **Confidence** high

A card quota can pass with dozens of constant-only reference rows and still leave pipeline heat transfer, a heavy crude restart or a seam-sensitive engineering check unsupported. Strength minima and measured samples also imply different views of uncertainty. Add a coverage workpaper and typed receipt for the first consumers without changing compilation, upstream donation or licensing posture under D-28. Start early with a lawful synthetic fixture to exercise missingness.

~~~diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -3067,4 +3067,8 @@
-**Tranche targets** [TARGET, B4 §8 D-5 and D-6]. Tranche 1 is ≥ 8 API 5L grade-minimum packs and ≥ 9 natural-gas
-component PR cards. Tranche 2 brings the total to ≥ 40 cards, including FBE and 3LPE, Mg, Zn and Al-Zn-In anodes,
-≥ 5 soil classes and ≥ 10 crude and product cards. At least one law goes upstream by M3. Under the D-12 firewall,
-authoring may start any time, but no M0–M2 gate depends on a compiled pack; GATE-FLU-CARDS-01 sits at M3.
+**Tranche targets** [TARGET, B4 §8 D-5 and D-6]. Tranche 1 retains ≥ 8 API 5L minima and ≥ 9 PR component cards.
+Tranche 2 retains ≥ 40 cards, including the coating/anode families, ≥ 5 soil classes and ≥ 10 crude/product cards.
+Acceptance also requires property coverage of named consumers. For each required consumer, publish the pack,
+cited data basis, material condition, axis domain, property use, evidence class and an allowed fallback.
+Qualify examples for the X52 grade-minimum check, a sealed coating/soil heat-transfer fixture and a crude
+viscosity and vapour-pressure decision. Include unlicensed, absent and out-of-domain cases in the denominator.
+Qualify generic upstream donations under D-28, preserve the existing first-law donation target, and keep
+pack compilation outside M0–M2 acceptance under D-12.
@@ -3175,1 +3179,1 @@
-| GATE-FLU-CARDS-01 | Tranche counts (§12.8), each card compiled at the pin, with a consumer test through `ResolvedMaterialStatePoint` (R1 §B.8 step 7) | All pass | M3 |
+| GATE-FLU-CARDS-01 | Tranche counts plus decision coverage (§12.8). Compile at the pin, then exercise each required consumer through `ResolvedMaterialStatePoint` with a traceable property-use receipt. | [TARGET] All required consumer fixtures pass. Absent or out-of-domain properties refuse with the missing axis/property named. | M3 |
@@ -3188,2 +3192,2 @@
-  D-18); GATE-FLU-CARDS-01; Keystone crude cards.
-- **M4.** Soil cards for R2T; first law donation.
+  D-18); GATE-FLU-CARDS-01; Keystone crude cards; target the first qualified law donation under D-28.
+- **M4.** Soil cards for R2T and subsequent qualified donations.
~~~


---

<!-- from R1-cod2.md -->
## R1-cod2-28 Qualify manufactured M3 without making GasLib a hidden dependency

**Sections** §11.14, §13.18–§13.21

**Category** correctness · **Confidence** high

Several clauses say the optional licence decision blocks M3, yet binding D-14 and D-19 permit the manufactured branch. GATE-PHYS-VER also reads as unconditionally requiring GasLib. This can block both topology and hydraulic verification despite having a compliant independent fixture. Preserve the owner decision for any GasLib use, and keep the same D-15 and D-19 qualification burden on the manufactured path. The result should expose manufactured and external reference coverage independently.

~~~diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -2779,4 +2779,4 @@
-scale case, authored directly as routes. GasLib instances enter only under owner-approved terms (D-14). The CC BY
-3.0 licence is recorded as evidence for the owner, and OPEN-HYD-6 blocks M3. If it is not approved by M3, SYS-HYD-1
-runs on the manufactured network alone. GTN (C000516), Northern Border (C000626), Great Lakes and Iroquois fail the
-single-boundary test. Northern Border stays a historical recontracting case for 549B position events (D-14).
+scale case, authored directly as routes. GasLib instances enter only under owner-approved terms (D-14,
+OPEN-HYD-6). The manufactured cases carry M3 when the GasLib lane is unavailable. GTN (C000516), Northern Border
+(C000626), Great Lakes and Iroquois fail the single-boundary test. Northern Border stays a historical recontracting
+case for 549B position events (D-14).
@@ -3733,1 +3733,1 @@
-| GasLib-134, -582, -2607, -4197 (published under CC BY 3.0; Schmidt et al., *Data* 2(4):40, 2017; accessed 2026-11-27) | GATE-PHYS-VER steady instances, and GasLib-40 for GATE-PHYS-THRU, only under owner-approved terms (D-14, D-19). The CC BY 3.0 licence is evidence for the owner, not approval. OPEN-HYD-6 blocks M3; if it is unapproved by M3, GasLib instances are excluded and SYS-HYD-1 runs on the manufactured network alone. GasLib's `.net`, `.scn` and `.cs` files give topology, nominations and compressor data. Test instances such as GasLib-11 are "not realistic" by GasLib's own statement. |
+| GasLib instances | Optional steady or transient reference cases under approved terms (D-14, D-19, OPEN-HYD-6). Any use as a scale fixture needs the full qualified transient workload. Record the applicable licence and comparison scope. |
@@ -3749,1 +3749,1 @@
-| GATE-PHYS-VER (B1 T3) | Manufactured solutions (observed order ≥ 0.95 of design order); GasLib-134 and -582 steady feasibility and agreement with published reference solutions where they exist [UNV]; mass ≤ 10⁻¹² relative; bitwise replay across 1, 2 and 8 threads | All pass | M3 |
+| GATE-PHYS-VER (B1 T3) | Manufactured solutions (observed order ≥ 0.95 of design order), independent pinned steady/reference checks, mass ≤ 10⁻¹² relative, bitwise replay across 1, 2 and 8 threads. Add approved GasLib cases as independent supplemental evidence when available. | All required manufactured cases pass. Report optional external results separately. | M3 |
@@ -3764,1 +3764,1 @@
-  panel, and GasLib only once the owner approves its terms (OPEN-HYD-6, blocking M3).
+  panel, and GasLib only once the owner approves its terms (OPEN-HYD-6).
@@ -3799,3 +3799,2 @@
-- **OPEN-HYD-6 (owner queue, blocks M3).** FINAL D-14's owner-approved terms bind for GasLib. The CC BY 3.0 licence
-  (gaslib.zib.de) is recorded as evidence for the owner, not as approval. If the terms are not approved by M3,
-  GasLib instances are excluded and SYS-HYD-1 runs on the manufactured network alone.
+- **OPEN-HYD-6 (owner queue, GasLib lane).** FINAL D-14's owner-approved terms govern GasLib. If the terms
+  remain unapproved, use the manufactured standard and scale cases under D-15 and D-19.
~~~


---

<!-- from R1-cod2.md -->
## R1-cod2-30 Keep one written contract for Viking promotion and the fuel null battery

**Sections** §11.14, §13.19 and §19.8.7

**Category** cut/merge · **Confidence** high

The plan repeats Viking's proviso, fallback and fuel panel across Alignment, Linepack, Prover, Hub and Ratebase. Assembled fragments can acquire conflicting gate interpretations. Give the binding D-14 slot/promotion contract one domain pointer, keep the graph and forecast consumers focused on their own evidence and retain the independent freeze and unfilled slot semantics. This replaces 25 lines in two peripheral repetitions and keeps the applicable null contract tied directly to FINAL.

~~~diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -2784,13 +2784,3 @@
-**Viking is provisional** [FACT and DESIGN, D-14]. On the posted constant 37.500 GJ/10³ m³ basis, its 80.66%
-minimum quarter (2025 Q1) clears 80% by 0.66 pp. That margin fails at an adverse heat-basis error of only 0.82%
-(37.193 GJ/10³ m³ = 37.500 × 80/80.66), so energy parity waits for an independently bounded matched heat basis
-(OPEN-VIKING-HEAT). Viking's EBB moved to Trellis from gas day 2025-12-01, and `oneok.com/vgt` returns a 301 redirect
-[FACT, P6 §46]; earlier free EBB history is probably unavailable [HYP]. The fallback (OPEN-SYS-GAS-2-FALLBACK) has
-two triggers: a heat-margin failure under OPEN-VIKING-HEAT, or 12 consecutive months without forward free EBB
-harvest under D-13's approved posture. Before any fallback result is opened, the candidate roster is frozen and
-logged in ranked order, with its tie-break and exact data and test windows. On a trigger, only the first roster
-candidate passing the full D-14 boundary, forecast-headroom and station-fuel contracts (§13.19) is promoted. With no
-frozen ranking or no passing candidate, SYS-GAS-2 is recorded as unfilled. The gap does not block the manufactured
-M3 path on SYS-HYD-1. Every pilot result is re-run on the frozen series before it qualifies a system. Network
-reconstruction procedures (Survey §48) emit events and control points into this register. They never write a
-compiled graph.
+[DESIGN] Survey emits source facts, events and control points for the selected D-14 slots. Alignment consumes
+the logged SYS-GAS-2 status, heat-basis check and frozen fallback selection under B7 FINAL D-14 and §13.19.
+An unfilled slot leaves SYS-HYD-1 independently eligible. Authors and consumers use compiled topology through §11.6.
@@ -5826,12 +5816,5 @@
-**Daily throughput series** qualify only with headroom: 1-day persistence MAPE > 3% or 30-day > 10% (D-14). Viking
-qualifies at 8.81% and 60.40%, provisionally: its EBB moved to Trellis from gas day 2025-12-01 [FACT], earlier free
-EBB history is probably unavailable [HYP, P6], and its heat margin is 0.82% (failure point 37.193 GJ/10³ m³,
-`OPEN-VIKING-HEAT`). **Fallback** (D-14, B7 F73, F78). The trigger is either a heat-margin failure under
-`OPEN-VIKING-HEAT` or 12 consecutive months without forward free EBB harvest under D-13. Before any fallback result is
-opened, the candidate roster is frozen and logged in ranked order, with its tie-break and exact data and test windows.
-The slot passes only to the first roster candidate that passes the full D-14 boundary, forecast-headroom and
-station-fuel contracts. Station fuel requires each of the five nulls to fail in at least two of the three holdout
-years (the years may differ by null), the candidate to pass in at least two, and the candidate to beat the best null
-by the preregistered paired margin on a valid full panel. With no frozen ranking or no passing candidate, SYS-GAS-2 is
-recorded unfilled after the trigger; the gap does not block the manufactured M3 path (SYS-HYD-1). The owed roster is
-`OPEN-SYS-GAS-2-FALLBACK`. Alliance (SYS-GAS-1) is excluded from forecast qualification.
+**Daily throughput series** [DESIGN]. Read the selected-slot and persistence-headroom decision from the D-14
+qualification receipt (§13.19, OPEN-SYS-GAS-2-FALLBACK). Register a named series against its own admitted
+volumetric or energy target, retaining the selected slot, match uncertainty and provisional status. Apply
+D-26 first-disclosure and target-period tests to each registration. Withhold the named lane when the slot
+remains unfilled. Manufactured verification proceeds on SYS-HYD-1.
~~~


---

<!-- from R1-cod2.md -->
## R1-cod2-32 Pin EOS state and phase identity in the numerical oracle

**Sections** §12.4 and §12.9

**Category** robustness · **Confidence** high

A T,p,x input alone can leave which density root the reference used ambiguous near coexistence. Passing parity on a metastable or out-of-domain state says little about the measurement claim. NIST describes its published comparison set as including binary mixtures, natural gases and points along dew and bubble curves, with many cases outside the ordinary range. The draft's full Cartesian description does not enumerate the actual published obligations and could drop binary/saturation cases. Select and preserve those exact comparison states and test phase routing independently. [NIST AGA8 supplementary files, Test data](https://pages.nist.gov/AGA8/).

~~~diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -3088,3 +3088,6 @@
-- **Grids and tables.** All 200 compositions over the `Test Data.xls` (T, p) grid are compared under the same rule
-  against full-precision outputs of NIST's C code, run as a dev-only oracle. Printed `Tables.xls` values must agree
-  to their last printed digit, because a printed value carries too few digits for a relative 10⁻⁸.
+- **Grids and tables.** Pin every published comparison point and its source locator, mixture, component-order
+  mapping, quantity unit, independent variables, density-root/phase convention and model. Include the binary
+  and dew/bubble reference states identified by NIST (AGA8 supplementary files, accessed 2026-11-28).
+  Compare full-precision NIST-code-derived values using the D-18 numerical rule, and printed tables at their
+  printed precision. Any additional composition × state grid is diagnostic. Record oracle iteration status and
+  make every unmappable or failed reference point visible before running the candidate.
@@ -3094,2 +3097,4 @@
-certifies neither custody transfer (`custody_transfer_certified` stays false) nor a real loss mechanism. Until it
-passes, every model-derived energy, measurement, LAUF or custody claim refuses with FPLINE-REF-122 (B1 T2).
+leaves `custody_transfer_certified` hard-false.
+[TARGET] Exercise a dew/bubble pair, a wrong component permutation, and a two-phase state requested on a
+single-phase claim. The latter must refuse even after numerical parity. Until GATE-EOS-NIST passes, each model-derived
+energy, measurement, LAUF or custody claim in scope refuses with FPLINE-REF-122 (D-18, B1 T2).
~~~


---

<!-- from R1-cod2.md -->
## R1-cod2-33 Preserve an out-of-band balance as evidence and keep settlement independent

**Sections** §14.7, §14.12 and §17.4

**Category** correctness · **Confidence** high

The current close forces a physical residual into what it calls a tariff L&U band and also describes that band as coming from a Statement of Rates. A retention percentage alone does not define the physical detector or any right to force a measurement adjustment. The draft's insistence on refusal is valuable, but the exception needs its complete signed reconciliation to survive as evidence. The separation also prevents clean fuel invoices from being misread as proof of physical loss. Keep D-08's exact point closure, period-level reconciliation and vintage clock intact.

~~~diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -3916,3 +3916,4 @@
-For system s and period m, separately in volume, energy and moles of each component:
-
-  Σ receipts − Σ deliveries − fuel − flare/vent − shrink − Δlinepack − Δstorage_owned − L&U = 0.
+[DESIGN] For system s and period m, evaluate each balance on its declared common basis and system boundary.
+For physical reconciliation, report separately the energy or volume estimate and applicable component balances.
+
+  R_physical = Σ receipts − Σ deliveries − fuel − flare/vent − shrink − Δlinepack − Δstorage.
@@ -3920,8 +3921,8 @@
-**The close** [DESIGN; B4 §8 D-9; D-08]. L&U is the residual that closes the equation. Vintage v1 closes when the
-period's tickets reach `known`, and its L&U must lie within the tariff's L&U band from the Statement of Rates (a
-LegalFact); a close outside the band is refused (FPLINE-REF-102) and a reconciliation case opens. No agent action may
-change L&U, an allocation or a ticket in order to close (FPLINE-REF-146). Each later PPA or measurement correction
-writes vintage v(k + 1) and never edits v(k) (FPLINE-REF-141), and every vintage replays bitwise. The window is the
-tariff's measurement-correction period, typically corrections within 6 months of the production month with a 3-month
-rebuttal [FACT, V-P: Shoshone tariff GT&C §11.6, B4 row 23; V-S: NAESB WGQ Standard 2.3.14]. Later changes need an
-order or a settled dispute (FPLINE-REF-142).
+**The close** [DESIGN; B4 §8 D-9; D-08]. Compute the signed physical residual from the anchored terms with
+uncertainty and keep that workpaper even when a close cannot be accepted. Identify the applicable tolerance
+source and evidence for the settlement separately from the physical balance. A tariff retention factor sets a
+charge or title transfer under its clause, with any distinct reconciliation band explicitly sourced. A failed
+required band or unsupported title settlement refuses the close and opens a case with the frozen workpaper
+(FPLINE-REF-102). No edit may force closure (FPLINE-REF-146). Append PPAs and measurements as new vintages and
+replay each vintage (FPLINE-REF-141). Apply D-08's 6 + 3-month correction clock and the cited tariff procedure
+(Shoshone GT&C §11.6, B4 row 23, WGQ 2.3.14). Later changes require an order or a settled dispute (FPLINE-REF-142).
@@ -3929,5 +3930,5 @@
-**Title and physical** [DESIGN]. The title balance nets shipper imbalances and OBA imbalance accounts against the
-physical identity. Where the tariff makes the pipeline a title holder (fuel and L&U retained in kind), title
-quantities and their vintages flow to Ledger (§25) through the FA bridge, each posting with its vintage reference
-(REF-550). LAUF, the title-versus-physical gap, is the posterior of §14.9 and *not* the booked L&U: booked L&U is a
-LegalFact quantity, while the posterior describes what the physics and meters say.
+**Title and physical** [DESIGN]. Reconcile shipper and OBA imbalances and the pipeline's in-kind position
+at period close. Preserve their effective clauses and signed vintage deltas. Ledger receives sourced money
+summaries via the D-30 bridge, while quantities and physical residuals stay in the domain subledger. Keep the
+tariff-settled or filed L&U quantity distinct from §14.9's physical loss and bias estimates.
+[TARGET] A valid retained Dth transfer and an out-of-band physical workpaper can coexist at one anchor.
@@ -4034,1 +4035,1 @@
-| INV-MEAS-02 | Identity II closes only with L&U inside the tariff band, or the close is refused and a case opened |
+| INV-MEAS-02 | Retain every signed residual by close vintage and enforce the applicable title and acceptance criteria. A refused close preserves its reason and case workpaper. |
~~~


