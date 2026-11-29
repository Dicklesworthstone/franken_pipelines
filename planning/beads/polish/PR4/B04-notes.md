# PR4 · B04 polish notes

Cross-model round (Claude, after Codex in PR3). Inputs read: the R8 `## B04` actions, L8-01 to L8-06, the PR3 B04
notes and LEAD.md, `beads_check.py` on the 39 batch beads (39/39 clean before and after), and each bead against the
plan and the §0.8 binding files. All four binding-file digests match §0.8. The plan read is the post-R8 reassembly,
SHA-256 `99683d9a0c57e69e3f66ce482631395fe2f4e90910ed96cd6a879aa5a6ad32cd`. The pre-edit bead export matched the R8
snapshot (`86e281c3…`).

Every edit was applied through `br update` with `--lock-timeout 60000` and a subprocess argument list. Each edit
replaced one exact, unique span. No correct text was rewritten, and nothing was thinned or dropped. The 31 body
files in `B04/` match the live descriptions byte for byte. Text change, measured as in `beads_diff.py`: median 0.9%
over the 39 beads, median 1.2% over the 31 changed beads, and a maximum of 8.7% (BD-420).

## 1. Beads changed

### Round-8 carry (BDF8-09, BDF8-11)

- **BD-105.** BDF8-09: the copied multiplier formula now carries the §19.8.5/E.11 sign rule. `offset` is the
  subtracted term, offset = −a, so RM26-6's a = −0.0055 gives offset = 0.0055. The bead also has the worked July 2026
  arithmetic: (262.8 − 257.7)/257.7 − 0.0055 = 0.014290. A negative e2e case and AC 2 now fail a sign-flipped offset,
  which would give 1.025290. BD-078 keeps the unit-level double-negation test.
- **BD-236.** BDF8-11: the combined "gate check/gate run … (modes GSL)" statement is split. Read-class `gate check
  --milestone M0` serves GSL. Compute-class `gate run GATE-RB-01` is lab lane only (G, S), and in Live-advisory it
  refuses 305 `WorldMismatch` (§44.3, §51.11). Added a 305 negative test and AC 8 (both fields). Fresh: the
  `all_children_pass_reported_present` expectation now lists the 9 blocking children and both report stages.
- **BD-097.** BDF8-11 check/retain. The verb rows already matched §44.3 (reads GSL; `gate run` lab lane, L→305;
  `gate register` S, L; G→305), and that text is retained. Nothing tested L→305, so I added a negative test and an
  AC 5 clause in both fields. I also named BD-310/BD-108 as owners of the one gate-noun verb this bead does not build,
  `gate decision register`.
- **BD-102, BD-240.** BDF8-11 propagation: these beads also call `gate run`. BD-102's roster row carries the split
  mode rules and has an L→305 mode check. BD-240's `gate run GATE-RB-05` carries the lab-lane rule and has a 305
  negative test.

### Fresh findings

- **BD-083.** The kill line now names BD-310 as the immediate stop recorder (it was BD-108, split at PR1). The
  B7 D-11 "Report updated denominators for future vintages" requirement was in Scope but untested. It is now AC 13
  in both fields, with the unit test `later_vintage_denominator_separate`: the frozen 508/508, 491/508 and 512/537
  comparison is never overwritten.
- **BD-084, BD-300.** The KA-MEAS-05 fallback "identity reported, not used" appears nowhere in the plan. It is
  replaced with the §52.3 text, "Unsupported identity reported and withheld; a classifier failure leaves M0 open",
  and with §14.10's "A missing oracle withholds the witness". BD-084 gains a negative test: an absent, unreviewed or
  digest-mismatched `FIX-XSCHED-FUEL` leaves the stage NOT-RUN.
- **BD-300, further.** The §48.8/WP-12 p.518-versus-p.520 diagnostic was in Design and the fixture schema only. It
  is now in the extraction scope, as Scope item 7, as an e2e step `capture.p518_diag`, and as the unit test
  `p518_quotient_exceeds_peak` (36,500,000 Dth ÷ 365 against peaks of 90,000 and 120,000 Dth/d). The stale lead
  proposal is also refreshed in the body and notes: BD-131 already cites `FIX-XSCHED-FUEL`.
- **BD-085.** The e2e credited `xtask screen run ror-interval` to BD-041, which defines no such command. It is now
  this bead's thin lab wrapper, marked `[DESIGN, proposed at polish PR4]`.
- **BD-086, BD-092.** Graph-truth fix. Both bodies said BD-092 wraps or consumes BD-086's KA-RB-GAS entry, but
  BD-092 does not reach BD-086. The §57.3 BD-092 row lists only the KA-RB-01..04 producers, and §19.8.8 names no
  KA-RB-GAS CLI example.
  - Both bodies now say that at M0 KA-RB-GAS (and KA-RB-01R) has no `known-answer run` handler, which is a usage
    error. A later handler row must first add its producer edge, because BD-102's import rejects a missing producer.
  - Agents read the status with `gate show KA-RB-GAS` (Q-RATES-06), and the lab runs it with `gate run`.
  - BD-420 joins the record-class receipt and reports the KA-RB-GAS CLI path as non-shipped.
  - Updated BD-092's `ka_id_registry` test, the stale coordinator risk and the notes line, and BD-086's
    downstream list (BD-420 in, BD-092 out).
- **BD-088.** Its e2e calls `fpline explain pev_…`, which is BD-047's, but BD-088 did not reach BD-047. The edge is
  added (section 3), and the header, upstream list and read-surface owners are updated. The `legal show` step now
  follows BD-098's rule, running through the CLI only where `verbs.toml` registers it for M0 (section 6).
- **BD-089, BD-095.** The H1 headings are aligned with the lead-corrected titles. BD-089 does not own the
  `RateBasis` enum (BD-409 does; BDF-071). BD-095 holds the three GTN XPress items out of registration (BDF-070).
- **BD-091.** The GATE-WORD-01 corpus is 300 banned/allowed pairs (600 sentences), not "300 sentences" (§6.5,
  §52.3).
- **BD-094.** The persistence × index arm contradicted the bead's own golden test (119.4, not 123.9). On a
  `ytd_conditioned` card only the prior-year remainder is indexed; the frozen YTD never is.
- **BD-099, BD-100.** The downstream lists now name BD-236 as the consumer of the `spine.provenance` and
  `spine.replay` (stage `k`) handoffs. They also state the deliberate absence of a build edge, which is PR3's
  ruling: missing evidence leaves GATE-RB-01 incomplete.
- **BD-102.** The replay row said "use BD-239's … fixture contract", but BD-239 is outside BD-102's closure, which
  the bead's own import check forbids. Now BD-308 is the bound producer, and BD-239 stays the independent qualifier
  (BDF-077).
- **BD-103.** The risk text called the extended mandatory fuzz roster a revertible polish proposal. §52.3 GATE-SEC-01
  and the §55.3 BD-103 row now require it.
- **BD-104.** The stale "parent gate row is a lead decision" is now GATE-COUP-04 (§52.3, M0 `pass`). The
  negative-test log fields `injected_class` and `caught_by`, which are not BD-042 keys, become
  `fault{class,library,trial,control|missed}` with the BD-043 library digest. The `bead` and `gate` values are now
  stated.
- **BD-105, further.**
  - The Kahn statistics are fixed: the median is over the full eligible cohort, the mean and the base-year
    barrel-mile-weighted mean are taken inside the 10th–90th trim, and each is annualised as (1 + s)^(1/5) − 1.
  - KA-RB-03, a blocking GATE-RB-01 domain criterion that GATE-COUP-03 requires the script to exercise, was missing.
    It now has a live step, a matrix row, a golden fixture (BD-080) and an AC 2 value.
  - The stale "BD-108 path" now reads as the isolated-log stop, with live dispatch owned by BD-310.
- **BD-106.** The stale "parent row is a lead decision" now names GATE-COUP-02's registered
  `GATE-COUP-02/M0/live-dependency` stage. The conditional "once handler edges land" now names the live path
  BD-105 → BD-092.
- **BD-107 (epic).** Its stage roster (both fields) was missing parts of the §55.3 M0 acceptance:
  - it now lists all nine GATE-RB-01 stages, with KA-RB-02's multiplier and movement;
  - the GATE-CORE-01/-02 row now names BD-020 and BD-007 and the three keyed GATE-CORE-02 stages;
  - the BD-282 SLO-SUB-06/08 row (§55.3, §39.12) was missing and is added;
  - AC 2 now classifies GATE-RB-05 as class `record`.

  Otherwise its children cover every §55.3 row.
- **BD-108, BD-310.** BD-108 must record the lead's B5 T-0 diagnosis while M0 is open, but it depends on BD-107. The
  diagnosis and remediation route therefore go on BD-310's existing `dec_` fields (stop and resume), and BD-108
  checks them and cites them at continue (section 5; plan defect in section 6). Also:
  - BD-310's `FIX-M0-STOP` no longer combines an eligible FAIL with a missing child in one "adverse" record; the
    missing child is a separate NOT-RUN case;
  - its §44.3 owner cell now reads §39.2, carrying the row's binding clause.
- **BD-238.** The "plan inconsistency" note on `smol` was stale: §40.3 (c) and §52.4 now both list it.
- **BD-239.** The restore and compare steps and AC 3 (both fields) now name both shipped projection profiles,
  `m0` and `m0-kill-fsql`, matching its own design paragraph.
- **BD-303.** The required HalfEven tie row now has a named test, `ka_fa_02_halfeven_tie_row`: $1,234.565 must
  export as $1,234.56, and half-away-from-zero ($1,234.57) fails.
- **BD-304.** The round-6 membership fixtures that the Design and Tests already require now have case ids in the
  Cases list, so `coverage_complete` can check them. These cover the GATE-CORE-02 children, GATE-COUP-04 mr-1..4,
  GATE-COUP-02, the spine roots, the SYS slot receipt, the duplicate producer, cross-profile reuse, the conditional
  default, future membership and the Coupon link boundary. AC 1 is updated in both fields.
- **BD-420.** BDF-059 and "record-only staff result" are now defined inline. The bead now gives:
  - br ids for every dependency;
  - names for codes 270 and 271;
  - the name of BD-085's fixture;
  - concrete e2e log values (`gate`/`stage` per case, `seed`, `expected.src`, `cmp`, decision words).
- **BD-421.** The gas-energy conservation owner is §13.4, and §43.2 and E.1 are its consumers (App. G.1). The old
  text would have frozen a wrong owner link.

**Unchanged (8):** BD-087, BD-090, BD-093, BD-096, BD-098, BD-101, BD-243 and BD-308 were reviewed and need no
change.

L8-02: no B04 bead cites 266 codes or the old 704 name (BD-243 already uses `NegotiatedFormulaUnauthorized`).
L8-01 and L8-05 name no B04 bead; BD-107's "no BD-170" is the M0-closure exclusion and stays correct. L8-04 and L8-06
are outside B04.

## 2. Beads created

None. BD-660 to BD-671 are unused, and `B04-created.jsonl` is empty.

## 3. Edges added

- **BD-088 (`fpl-bd-088-5fg`) → BD-047 (`fpl-bd-047-rdx`).** BD-088's e2e and calendar reads use `fpline explain
  pev_…`, which BD-047 ships. This follows the same pattern as PR1's BD-087 → BD-047.
  - Neither bead reached the other, and `br dep cycles` reports none.
  - The BD-107, BD-184, BD-204, BD-215, BD-223, BD-226, BD-231 and BD-240 closures are unchanged (124, 232, 280, 297,
    307, 309, 314 and 92), because BD-107 already depends on BD-047.
  - The firewalls still pass.
  - The package projection gains one M0 WP-15 → WP-04 slice edge, and the coordination groups are unchanged.

## 4. Proposals for the lead

- **BD-105 → BD-310 (conditional, not added).** BD-105's matrix records the KA-RB-01 stop "in the isolated log's
  CELL-DEC at once". Its dependency text says BD-310's live dispatch is outside the harness's seeded authority, so
  no edge was added. If the isolated-log stop is written through the shipped `gate decision register` handler,
  add the edge. It would be acyclic, because BD-310 does not reach BD-105.
- **BD-102 → BD-239: not recommended.** The section-1 rewording keeps BD-239 a separate failure domain (BDF-077),
  and the edge would pull BD-099/BD-100 into BD-101's closure.
- **BD-097 and BD-087.** §55.3 says that BD-059, BD-087, BD-097 and BD-107 bind the same slot version and receipt.
  BD-097 does not reach BD-087. It validates the binding with BD-304's seeded `sys_slot_receipt_match`/`_mismatch`
  cases, and BD-107 reaches both, so no edge is proposed. An edge would pull WP-12 into every BD-097 consumer.
- **BDF8-11 sweep outside B04.** 28 non-B04 beads mention `gate run` without restating the lab-lane rule. None of
  them gives it GSL modes (checked by script), so no refresh is needed unless one later claims a Live-advisory run.
- **BD-396 and BD-107.** The M0 decision-header schema child (BD-396) is outside BD-107's closure, although §55.3's
  Objects list names the header. No §55.3 acceptance row requires it, so GATE-DLV-00 is unaffected. This is noted
  only so the object list and the closure can be reconciled if wanted.
- `bv --robot-suggest` gives no suggestion that touches a B04 bead. `bv --robot-alerts` matches PR3's (BD-001 only).

## 5. `[DESIGN, proposed at polish PR4]` items

1. BD-108/BD-310: the lead's B5 T-0 diagnosis and remediation route go in the fix-cycle `stop` `dec_` (`diagnosis`,
   `remediation_route`) and the `resume` `--reason`. BD-108's review step 3 checks them, and its `continue` cites
   their digests. The unit test is `review_lists_fix_cycle_diagnosis`. No new decision value, verb, refusal or format
   is added.
2. BD-105: the KA-RB-03 live step and scenario-matrix row (success; withheld → Keystone volume claims refuse).
3. BD-304: case ids for the plan-required membership fixtures.
4. BD-420: the parity-log decision words `joined`, `withheld`, `non_shipped` and `refused`.
5. BD-085: the `xtask screen run ror-interval` lab wrapper over its library entry.
6. BD-088: the `legal show` e2e step runs through the CLI only where `verbs.toml` registers it for M0, and otherwise
   reads BD-033's typed result. This is BD-098's existing rule.
7. BD-303: the `ka_fa_02_halfeven_tie_row` example values.
8. BD-086/BD-092: the M0 KA-RB-GAS CLI scope wording ("scope clarified at polish PR4").

## 6. Plan defects

- **BD-108's diagnosis timing.** §52.3's GATE-RB-01 failure column (L19227) and §55.3's "If GATE-RB-01 fails"
  (L20366–20367) say that BD-108 "then records the lead's later B5 T-0 diagnosis and remediation decision", and the
  spine is fixed before an eligible new PASS lets BD-107 close. But §57.3 makes BD-108 depend on BD-107, so it is
  blocked until M0 is accepted. §44.3's `gate decision register` also registers only `stop|resume|continue`. The plan
  should say where the diagnosis is written while M0 is open (the beads now use BD-310's `dec_` fields; section 5,
  item 1), or name the record's verb and owner. Class R candidate.
- **Milestone of the §8.8 read verbs.** §8.8 (L2609–2611) lists `legal show`, `legal exposure show`, `claim show` and
  `claim explain` without a milestone. §44.3 delegates their rows to Part II (L16630), and §55.3's M0 verb list names
  `filing get` but not `legal show`. Yet the M0 beads BD-088, BD-098 and BD-112 read through `legal show`, and BD-098
  and now BD-088 hedge on "where `verbs.toml` registers it for M0". The milestone should be stated in §8.8 or §44.3.
  Class N/R candidate.
- **Verified with no defect.** The §19.8.5/E.11 sign rule, the §44.3 `gate run` row split and §51.11 are consistent.
  GATE-COUP-04 and the GATE-COUP-02 stage register are present, and §40.3 (c) lists `smol`.

## 7. Verdict

**material.** Sorted by origin, as PR3's LEAD asked:

- **Round-8 carry.** It covers BD-105's sign rule, BD-236's mode split, BD-097's retained rows with their new test,
  and the BD-102/BD-240 propagation.
- **Fresh correctness fixes.**
  - BD-105's Kahn median and missing KA-RB-03 step.
  - BD-094's arm contradiction.
  - BD-107's missing §55.3 rows.
  - BD-084/BD-300's stale fallback.
  - BD-086/BD-092's unreachable handoff.
  - BD-102's closure contradiction.
  - BD-310's conflated fixture.
  - BD-421's owner link.
  - BD-091's corpus size.
  - BD-104's off-contract log keys.
- **Missing edge.** BD-088 → BD-047.

The rest is self-containment and test naming. There are no new beads, and the text change is small (median 0.9%).
