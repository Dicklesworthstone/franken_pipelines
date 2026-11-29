# PR1 · B01 polish notes (BD-001..BD-031)

Worker: Claude (Anthropic family), polishing beads authored by a Codex (GPT-family) worker. Every body in
`planning/beads/polish/PR1/B01/<plan-id>.md` was applied with `br update` (description, acceptance criteria and
notes). No bead was closed, reopened, deleted or re-prioritized, no status changed, and no edge was removed.

**Verdict: material.**

## 1. Beads changed (31 batch beads, all rewritten)

Common to all 31: ten-section body; §57.2 log fields named; the §57.7 rule-9 handoff made explicit with one of
three templates (A: an ancestor of BD-042 validates its own log fields; B: a non-ancestor whose §57.3 acceptance does
not call for detailed logging gets no edge; C: a test bead numbered below BD-042 hands its logs to BD-042's validator
through BD-276, and BD-107 counts them only after BD-276 passes); a `tests/e2e/bd-0nn-*.sh` script per bead.

- **BD-001.** Roster schema plus `xtask check-roster`; Restricted Parties named (Claude and Codex families); empty
  `registries/build_profiles.toml` shell; the check runs on both targets before CI exists; D-32 names;
  OPEN-010 written as OPEN-EBB-HARVEST.
- **BD-002.** The 75-row table verified; budgets row schema; the §42.4 totals.
- **BD-003.** The §42.2 table and L-1..L-7 inlined; the five variance classes.
- **BD-004.** L-4 and INT-AS-001 (a)–(c) exact, smol included; 501 is exit 8.
- **BD-005.** FMT-LOCK-1 fields, INT-TOOLCHAIN-01, and the `build_profiles.toml` schema check.
- **BD-006.** 21 synonyms; BD-102 named as GATE-NAME-01's M0 record producer; empty lift set.
- **BD-007.** Retired aliases `hca_designation_of_record` and `leak_absence_claim` added (REGISTRIES §5, plan
  line 8725); REGISTRIES.md flag bootstrap; §6.5 enforcement items 1–5.
- **BD-008.** Four lanes; ADR-RNG-01 in full; ADR-LEAD citations.
- **BD-009.** Checker R failure fixed: truncated `GATE-S` is GATE-SPEC-01 (BD-244); GATE-SPEC-02/BD-243 relation
  stated; six new `plan_lint` checks specified.
- **BD-010.** Template C; a 20-row seeded matrix; BD-276 named.
- **BD-011.** Citation corrected from INV-OT-03 (control-system credentials, code 482) to INV-SUB-30 (text as data).
- **BD-012.** Hash modes and `det` edge cases.
- **BD-013.** CRC32C check value 0xE3069283; i128 edge cases; FMT-QTY-1 defined over core-level parts (layering).
- **BD-014.** Rationals verified with Python `fractions`; 14 unit cases; the 182 test moved to BD-015 (its owner).
- **BD-015.** Worked numeric cases; 270 noted. KA-SUB-08 fixture now pins expected `to_parts` output; the
  byte-level FMT-QTY-1 comparison sits in BD-021, which reaches BD-013 (money cannot depend on formats, §42.3).
- **BD-016.** BD-265 is the oracle source; TzSnapshot identified by digest; TimeEvidence, cycles and business days
  exported as contracts; DST, EPSQ and 2027-08-13 tests; Memorial Day rollover to 2027-06-01.
- **BD-017.** Seven goldens; KA-SUB-01/02 tolerance seed rows; BD-021 listed as downstream.
- **BD-018.** 266 codes and 13 tombstones; bootstrap flag check; the registry digests BD-264 pins.
- **BD-019.** Full phrase map and `wording.toml` row schema; BD-264 as corpus source (X failure fixed).
- **BD-020.** Envelope contract; BD-042 added as a downstream consumer.
- **BD-021.** Template C plus BD-276; KA-SUB-14 conflict kept and flagged; BD-017 now a direct upstream.
- **BD-022.** Durable-publish helper; SearchRegion capabilities `<0,0,0,1,0>`; §39.9 tables.
- **BD-023.** BD-016 as upstream (X failure fixed); OPEN-SUB-13 candidate mode; allocation refusal is 101
  AllocationIncomplete (exit 3).
- **BD-024.** Uses BD-022's helper; OB-SEAL; RawObject SHA-256 rule (§47.6).
- **BD-025.** BD-026 as upstream; key bytes `80 00…` for 0 and `7F FF…` for −1.
- **BD-026.** BD-024 as upstream (X failure fixed); CELL-DEC writers and the evidence each cites; the
  BD-110/CELL-AUD claim removed (BD-110 does not own CELL-AUD).
- **BD-027.** Tests made concrete.
- **BD-028.** BD-016 as upstream; §39.7/§17.4 rows.
- **BD-029.** Tests; `vt_ns` and trace-digest outputs.
- **BD-030.** BD-042 removed from its upstream *list text* (it was never an edge and cannot be one); template C
  handoff; planted null-mutation control.
- **BD-031.** Per-mode rows; anchors via BD-025 → BD-026; template C handoff.

## 2. Beads created (2)

| Plan id | br id | Serves | Why |
|---|---|---|---|
| BD-264 | fpl-bd-264-qcwp | BD-019 | GATE-WORD-01 golden corpus as an independent oracle (§51.3, INV-COUP-02): 300 pairs (300 banned + 300 allowed sentences), FN = 0, FP ≤ 6; coverage minimums per flag, INV-RB-02, G-GYM-WORD, typed-quote, adversarial; tags the GATE-FILE-05 Stamp subset for BD-091; three-runner independence; `xtask corpus-check wording`. |
| BD-265 | fpl-bd-265-a1zx | BD-016 | GATE-CORE-09 (KA-CORE-01/02) and KA-SUB-04 oracles had no producer: Order No. 809 Tables 7–8, three eTariff cycle sections, pinned tzdata/tzcode with `zic`/`zdump` in a dev-only profile; 20-row `cycles_oracle.toml`; 23/25-hour gas days 2026–2030; KA-SCHED-01 (BD-160) reuses the KA-CORE-01 digest. |

Both are P0 WP-01 fixture tasks labelled `lane-base,m0,wp-01,polish-pr1`. Neither is a test bead, so §57.7 rule 9
does not apply; BD-265 is an ancestor of BD-042 (via BD-016 → BD-023 → BD-033 → BD-037).

## 3. Edges added (9)

| From (depends on) | To | Reason |
|---|---|---|
| BD-264 | BD-018 | corpus pins registry digests |
| BD-019 | BD-264 | GATE-WORD-01 reads the corpus |
| BD-265 | BD-001 | capture follows the roster and independence rules |
| BD-016 | BD-265 | time oracles |
| BD-023 | BD-016 | ledger stamps use the gas day and quad-temporal stamp |
| BD-028 | BD-016 | direct contract use (now also reached through BD-023; kept deliberately) |
| BD-026 | BD-024 | CELL-DEC writers cite CAS objects |
| BD-025 | BD-026 | anchors |
| BD-021 | BD-017 | tolerance rows and FMT-QTY-1 (via BD-013) for GATE-UNITS-01 |

Firewall check after edges: BD-107's closure has 107 beads, BD-240's has 73; no cycles. BD-042's batch ancestors
are BD-001–009, 011–018, 020, 022–024, 029 and BD-265, so none of them can take a rule-9 edge.

## 4. Proposals for the lead

1. Rule 9 (enrich proposal 1 misread the rule): BD-276 (B02) covers the re-runs of BD-010, BD-021, BD-030, BD-031,
   BD-039, BD-040; confirm BD-107 counts those six logs only after BD-276 passes.
2. `gates.toml`: GATE-WORD-01's input is BD-264's digest; GATE-CORE-09's input is BD-265's digest; KA-SCHED-01
   (BD-160) cites the KA-CORE-01 digest.
3. Optionally fold BD-265's documents into BD-232's capture allow-list.
4. Doctor (BD-046) should render the OPEN-SUB-13 candidate state; amend OPEN-SUB-13's default to "candidate until
   BD-109".
5. Confirm ownership of `registries/build_profiles.toml` (proposed here: shell in BD-001, schema check in BD-005).
6. Correct OPEN-DLV-2 (GATE-NAME-01 is BD-006; BD-102 produces the M0 record).
7. Name BD-018 as owner of `plan_render.py`, or drop it.
8. Record the six L-MEANING dispositions GATE-PLAN-LINT-01 needs (REGISTRIES §10 item 8).
9. Decide on `xtask check-roster` (proposed in BD-001).
10. BD-024 → BD-028, or keep OB-SEAL inside the CAS journal (current text keeps it in the journal).
11. Assign an owner for CELL-AUD (M1).
12. BD-028 → BD-016 is now redundant through BD-023; kept for direct contract use. Keep or ignore.

## 5. New design, all `[DESIGN, proposed at polish PR1]`

BD-264 and BD-265 in full; the three rule-9 templates and the `tests/e2e/bd-0nn-*.sh` scripts; roster schema and
`check-roster`; the `build_profiles.toml` shell (BD-001) and its schema check (BD-005); REGISTRIES.md flag
bootstrap; `budgets.toml` row schema and the BUDGET-AMEND template; lane ids L1–L4; six new `plan_lint` checks;
the reading of the 1.15× limit as "≤ 1.15× passes with an ADR, > 1.15× blocks"; a gate-record file used before BD-097
exists; `fuzz_targets.toml`; a business-day calendar registry that refuses with 184; FMT-QTY-1 `to_parts`/`from_parts`
over core-level parts; KA-SUB-01/02 tolerance rows seeded in BD-017; registry digests recorded per anchor;
`OutputClass` exported from core; the durable-publish helper in fpline-runtime; OPEN-SUB-13 "candidate" mode with
per-mode rows; CELL-DEC producers; 561 when `repair run` finds the heads changed; the BD-276 handoff; the phrases for
`execution_authorized` and `return_to_service` in BD-264.

## 6. Enrich proposals (B01-proposals.md), disposition

1. Add BD-042 edges to early test beads: rejected as written (cycle or rule misread); handoff explicit, BD-276 exists.
2. GATE-WORD-01 corpus producer: accepted as BD-264.
3. KA-SUB-14 stage: conflict kept visible in BD-021; plan defect 2.
4. CELL-DEC writers: accepted in BD-026 with cited evidence.
5. BD-028 → BD-016: accepted (edge added).
6. OPEN-SUB-13 at M0: candidate mode in BD-023/BD-031; plan defect 4.

## 7. Plan defects (plan not edited)

1. **GATE-WORD-01 size.** §52.3 and §19.8.4 say "300-sentence golden corpus of banned and allowed pairs"; §55.3 and
   §57.3 say "300 sentence pairs". BD-264 freezes 300 pairs and records both denominators.
2. **KA-SUB-14 staging.** §38.11 puts it in GATE-UNITS-01 at M0; §52.3 and §55.3 put it at M1 (KA-CAP-03, BD-139).
3. **CELL-DEC.** The §39.2 row says "Frozen fallback roster … at M0 (BD-026)"; §57.3 has BD-123 freeze it at M1.
4. **OPEN-SUB-13.** Its default leaves the M0 supported-filesystem list empty, because GATE-TRENCH-LAB-01 is M1
   (BD-109) and downstream of BD-023; doctor would fail every M0 host.
5. **Rule 9.** BD-042's acceptance re-runs logs of beads it does not depend on (BD-030 needs BD-038, 051, 058, 063).
   B02's BD-276 now addresses this.
6. **§57.6 counts.** The check step says "260 issues, 745 dependency edges"; the facts above it say 263 beads and
   754 edges.
7. **GATE-CORE-09 and KA-SUB-04 oracles** have no capture path; BD-232's allow-list names none of them.
8. **`registries/build_profiles.toml`** (§40.2) has no owning bead.
9. **Phrase map.** §6.5 item 6 gives no phrase for `execution_authorized` or `return_to_service`.
10. **BD-001's acceptance** cites CI lanes before BD-008 builds them.
11. **OPEN-DLV-2** says "GATE-NAME-01 (BD-007)"; the check belongs to BD-006, and BD-102 produces the M0 record.
12. **GATE-PLAN-LINT-01** needs decisions for six L-MEANING pairs that are not recorded (REGISTRIES §10 item 8).
13. **`plan_render.py`** does not exist, has no owner, and the plan has no generated tables.
14. **BD-010's gate record** precedes the CELL-GATE store (BD-097).
15. **§42.4** is ambiguous about whether exactly 1.15× passes or blocks.
16. **FMT-QTY-1** has no legal crate home under L-1: formats → core only, while units and money are separate crates
    with no formats dependency (§42.3).
17. **§7.6's exit summary** omits 542 and 543 from exit 4.
18. **Holidays** are undefined for 385.2007(a)(2) and the ten-business-day window.
19. **§57 BD-044 title** lacks its closing ")".
20. **CELL-AUD** (M1) has no owning bead.
21. **§39.7** omits OB-OAC and OB-NONOTICE, which appear only in §17.4.
22. **RISK-12 (minor)** cites INV-OT-03 for prompt injection; the text-as-data rule is INV-SUB-30.
