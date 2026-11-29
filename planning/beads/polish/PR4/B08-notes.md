# PR4 B08 bead polish (cross-model round, Claude)

Batch B08 has 48 beads: BD-185 to BD-204, BD-234, BD-235 and BD-237, BD-348 to BD-359 (PR1), BD-468 to BD-479 (PR2) and
BD-588 (PR3). The last pass was by a Gemini worker. 25 beads changed and 23 were reviewed and left as they are: BD-203,
BD-235, BD-348, BD-349, BD-351 to BD-355, BD-357 to BD-359, BD-468 to BD-470 and BD-472 to BD-479.

How the edits were made:
- Every `br` call used `--lock-timeout 60000`. Long text went through a Python subprocess argument list.
- Each change is an exact, single-occurrence replacement on the live text, applied with `--if-unchanged <updated_at>`.
- Each saved body in `PR4/B08/` equals the live tracker description (parity checked after every update).
- No title, status, priority or label changed, no edge was removed, and no bead got shorter.

Each changed bead's notes field gained a `PR4 B08:` line. Stale risk text was corrected in place where it was wrong.

## 1. Beads changed

### R8 actions

- **BD-192 (BDF8-09).** Two changes for the BDF8-09 sign rule:
  - Added the §19.8.5 / App. E.11 sign rule to §2 and to the multiplier equations: `offset = −a`; RM26-6 has
    `a = −0.0055`, so `offset = 0.0055`, and (262.8 − 257.7)/257.7 − 0.0055 gives I_2026 = 1.014290. Each `oic_` and
    audit row carries the notice's signed adjustment, which is BD-061's `NoticeBasis.signed_adjustment` (B03's PR4
    name), and the derived `offset_y` as separate fields.
  - Added the unit test `multiplier_offset_sign` (the 1.025290 mutant fails) and a sign round-trip property.

  Correctness fixes:
  - The acceptance-class row now reads `record`, stage `KA-RB-02/M2/ceiling-audit` (§19.8.10, §52.3, §55.5, E.11). This
    supersedes P-B08-192-02.
  - "seven-system" became BD-063's eight named systems, in both the body and the notes.
- **BD-471 (BDF8-09).**
  - The same sign rule is in the design.
  - Added a unit test and a negative test (the 1.025290 mutant), plus replay-control items comparing the signed
    adjustment with the derived offset.
  - AC 1 names the sign rule, in both the body and the AC field.
- **BD-189 (BDF8-15, L8-01).** Item 7's unconditional zero-drift bullet is replaced by the scoped check-3 contract for
  `GATE-TRF-06/M2/regco`:
  - checks 1 and 2 are the stage pass rule over the declared RegCo 7xx scope;
  - check 3 runs only on generated glossary and App. J rows that already exist for that scope;
  - otherwise the stage records `check3 = pre_render{scope, registry_version, absent_render_kinds}` and claims no
    render parity;
  - M4 zero drift stays with BD-258 and BD-373.

  The spelling matches B07's BD-165. Also added:
  - a round-8 implementation paragraph: a receipt with neither result fails `gate check`; the L6-04 additive
    constraints are restated;
  - `e2e/trf06_m2_regco` regression cases: pre-render, seeded matching row, drifted row, negatives and a
    metamorphic check;
  - an extension to AC item 3.

### Producer and dependency drift (the plan or br now names a producer that the bead still called unassigned)

- **BD-185.**
  - "Plan gaps" became "Producer homes": BD-348 produces the §22 classification and assessment-plan runs, the §23
    obligation calendar and GATE-GYM-AUDIT-01, so P-F1-02 is closed. The GATE-DEBRIEF RegCo stage stays at M2
    decomposition (P-F1-11), with BD-158 as owner and BD-190 proposing to carry it.
  - The 305 row is now named `WorldMismatch` (registry §1.3).
  - AC 9, in the body and the AC field, names BD-348, BD-475 and the remaining P-F1-01 children.
  - Downstream adds BD-188 and the eight consuming children: BD-350, 354, 355, 357, 358, 468, 474 and 476.
- **BD-186.** AC 1, in the body and the AC field, now matches the round-8 GATE-GYM-ENS-01 row (§31.3, L13277/L19336):
  - active, blocked/nested, fixed and aliased roles across the structural and §49.9 axes, in the reviewed design matrix
    (BD-468);
  - claimed contrasts verified estimable, and unsupported or aliased contrast claims refused;
  - contested branches are class `record` pending OPEN-GYM-STAT-6.

  Also:
  - "No child beads exist" is replaced: BD-468 is a child, and AC 7 names it.
  - Code 344 is named `GrantConditionsExceeded`.
  - The 253 perturbation test now compares at registered precision. The old claim "x_member ≠ 1,000 for all sealed
    z" was not a checkable statement.
  - Downstream adds BD-349.
- **BD-187.**
  - The T3 producer is BD-349, in the out-of-scope bullet, §9, AC 9 (body and field) and the notes.
  - The acceptance-class row and AC 1 state the two §52.3 stages: `M2/pilot-status` is `record` (BD-203), and
    `release/rank-admission` is `pass`, rank only (L19478–19479).
  - The stale "section 57 note contradicts D-21" text is removed from the notes and AC 7, because the §57.5 row
    (L21700) now states the D-21 rule.
  - Edge added: BD-187 → BD-189 (section 3).
- **BD-188.**
  - KA-SCHED-03 is produced by BD-350, in the field table, the scope and the AC 4 heading.
  - The AC field adds the equal-priority ID3 countercase that the body already had.
  - Added the zero-price KA-SCHED-05 case ($0.00) and the unit test `ruby_short_zero_price`. The §52.3 row (L19206)
    requires "positive, zero and negative prices".
  - Downstream adds BD-356 and BD-358.
- **BD-190.**
  - The "≤ 2.5% of revenue" screen is now labelled [HYP; D-38; §1.4], for in-kind systems only, and the ~19% not in
    kind now carry OPEN-THESIS-1 (L614–618). It had been stated as a bare fact.
  - "Demonstration 2" became the named demonstration "paired position-matched policies in RegCo".
  - Downstream now has BD-237 as a direct dependent, plus BD-351, BD-477 and BD-356. BD-237 had been listed as
    transitive only.
- **BD-191.**
  - The P-B08-191 shorthand defect is closed: §33.4's continuation row (L13574) now separates assessment completion
    from the recorded determination.
  - AC 3 adds "never for the current holdout" and the dollar floor when ΔV is near zero (L13584–13589).
  - The e2e script is now named, with its two successors `N-SCRIPT` and `N-LP` (L13580).
- **BD-193.**
  - `interval_score_true_best` now pins the exact expectations 4.12543, 4.96405 and 6.01529, within 10⁻⁴, from the
    closed form. The plan's 4.127, 4.971 and 6.016 are kept as the pinned Monte Carlo replay values (section 6).
  - The nowcast boundary is "at or after the registered Q2 start (2027-04-01)". The strictly-earlier eligible case was
    added (L19441: commitments must precede the target period).
- **BD-194.**
  - "item 2 (BD-194 exists)", "demonstration 4" and "reads BD-194's existence" are replaced. The text now names the
    "auditable packet" demonstration and BD-235's PASS-branch eligible-evidence check (L19441).
- **BD-195.**
  - The stale §57.4 BD-173 warning is retired in both body places and the notes, because L21664 now names BD-195.
  - The digest is now a content digest of the canonical brief, which is a pure function of (anchor, subject,
    principal, registry_epoch) (`cbr_`, §30.8). New test `brief_digest_covers_cells`.
  - The verb gains `--as-of <anc_>` (§44.3, Q-CAPX-03).
- **BD-196.** Added an exact 2.0 s p99 as the no-trigger case for KILL-FA-SCALE ("p99 ≤ 2 s").
- **BD-197.**
  - AC 3, in the body and the AC field: pairs are frozen "before any draft is seen" (GATE-WORK-01, L19325).
  - Added unit known answers from the §55 calendar (L20200–20211): Form 2 for 2026 due Mon 2027-04-19; Q1 major 3-Q
    Tue 2027-06-01; Q2 Mon 2027-08-30; Q3 major Mon 2027-11-29; nonmajor Thu 2027-12-09.
  - A missing jurisdiction calendar is typed unavailable.
- **BD-198.**
  - The field table and notes said KA-MEAS-06/M2 had "no named producer". §14 (L5458) and §52.3 (L19482) say BD-198
    produces `KA-MEAS-06/M2/e2-close`.
  - New AC item 7 covers that stage, in the body and the AC field; logging moves to item 8.
  - KA-MEAS-01 regression tolerances (1 Dth; χ² within 10⁻³) were added.
  - The OPEN-MEAS-4 risk was added.
- **BD-199.**
  - GATE-GIRTH-REPRO-01 is produced by BD-353, in the field table, AC 9 and the AC field.
  - The golden `phmsa.files` source is BD-408, not BD-063 (BDF-045).
  - Downstream: BD-195 now depends on BD-199 in br, and BD-193 is added.
- **BD-200.**
  - Added the filed-rule condition for leftover new-pool capacity (L7051).
  - Added that φ = 0.10 and κ = 0.025 or 0.01 are dated inputs, not defaults (L7052).
  - New unit test `leftover_new_pool_filed_rule`.
  - The notes' "class not stated" is now `record`.
- **BD-201.**
  - The GATE-WF-01 case list adds the remediable rejected effect with its authorized successor (L19408, L1404).
  - The agenda rule now reads "blocked rows expose only entitled reasons and actions" (L19406).
- **BD-202.** The AM-38 m_h = 0 rule now reads "a proved exact zero-variance tie with h_a = h_b in every paired window".
  It had read "structural tie" (R5_EXT AM-38; §29.5 L12740). The golden set gains the refusing one-window countercase.
- **BD-204.**
  - The GATE-WORK-01 filing-stage rule is spelled out: ≥ 10 pairs per class frozen before drafts, the zero hand
    median, NOT-RUN, and BD-354 as producer (L20612).
  - Downstream adds BD-214 and BD-362, which depend on BD-204 in br.
- **BD-234.**
  - OPEN-GYM-STAT-2 and -3 are carried with their §54 defaults (L19911–19912).
  - New unit test `statrev_reauditor_not_further_family`, for pass-predicate item 2.
  - Downstream adds BD-203, BD-469, BD-470, BD-479 and BD-588.
- **BD-237.**
  - AC 3, in the body and the AC field, binds the GATE-COUP-03 manifest digest and the expected and visited case counts
    (L19447).
  - Added a negative test: visited < expected fails and names the skipped case id.
  - The e2e script is now named.
- **BD-350.** Inlined the Ruby GT&C §10.3 tier rule and the known answers, so the independent oracle is self-contained:
  - $210 at $2.00;
  - −$210 at −$2.00, with `ordering_inversion`;
  - ∓$400 on the 250 Dth long;
  - the I = −2 pair −1.60 and −2.40.
- **BD-356.** Added the remediable-rejected-effect successor case (GATE-WF-01, L19408).
- **BD-588.**
  - Labelled three choices as [DESIGN, proposed at polish PR3]: exact-rational debits (§35.8's exact rationals cover
    only the LP re-solve), the hash chain, and the post-attempt schedule modification mapped to 613 (L14124 gives 613
    only below α_min or with no funded slot).
  - The NOT-RUN/606 negative is concrete: the ledger head, balance and slot counter stay byte-identical, and no seed is
    drawn.
  - α₁ = 0.025 is cross-checked against App. K.6 (L24326).

## 2. Beads created

None. `B08-created.jsonl` is empty.

## 3. Edges added

- `br dep add fpl-bd-187-n2oa fpl-bd-189-y1xq`: BD-187 depends on BD-189.
  - Why: BD-187 registers the fitted historical filing policy of §19.7.2/§19.7.4 as an eligible null (plan L7702,
    L7819), and BD-189 builds that policy.
  - BD-187 already named BD-189 in its item 8.
  - No cycle: `beads_check` reports 0 nodes in cycles.

## 4. Proposals for the lead

- **BD-237 edges (optional, at M2 decomposition).** GATE-COUP-03 runs "each domain criterion" with real binaries.
  BD-237 depends on BD-185, 190, 191, 193, 194, 197 and 201. It does not depend on the other M2 domain beads: BD-186,
  188, 192, 195, 198, 199 and 200. Decide at M2 decomposition whether the suite needs them, or records them as typed
  unavailable. None is added here, because the suite may legitimately report an absent domain.
- **B03 cross-check.** BD-192 and BD-471 now cite BD-061's `NoticeBasis.signed_adjustment` (B03 PR4). If B03's lead
  pass renames the field, BD-192's §4 bullet needs the same rename.
- **Stray files at the project root.** There are 15 files of 260 bytes: `009`, `165`, `185`, `206`, `209`, `212`,
  `213`, `216`, `218`, `219`, `222`, `242`, `243`, `249` and `258`. All are dated 2026-11-28 22:41, and their content
  looks like `244>042 True`. They look like bare `>` redirects from an earlier round. This worker did not create them
  and has not deleted them; the lead decides.

## 5. [DESIGN, proposed at polish] items

PR4 items:
- BD-189: the field spelling `check3 = pre_render{scope, registry_version, absent_render_kinds}`, aligned with B07's
  BD-165.
- BD-191: `tests/e2e/bd191_dated_event_flip.sh`.
- BD-237: `tests/e2e/bd237_m2_acceptance.sh`.
- BD-188: the zero-price KA-SCHED-05 value. The 100 Dth short at $0.00 gives $0.00, with both tier quantities still
  recorded. The plan names the zero-price branch but gives no number.
- BD-186: the 253 test compares x_member with the filed value at the attribute's registered precision, so a draw that
  rounds to the filed value also refuses 253.

Labels added to PR3 choices:
- BD-588: exact-rational debits, the hash-chained ledger, and the post-attempt schedule modification mapped to 613.

## 6. Plan defects

- **§33.7 interval-score row (L13683).**
  - The defect: the row labels 4.127, 4.971 and 6.016 "[FACT about the computation]". These are the Monte Carlo means
    of `planning/review/R5-sims/P4/e12_crps_types.py` (seed 20261128, 400,000 draws, output 4.12663, 4.97050 and
    6.01626).
  - The exact values: the expected interval scores under N(0, 1), α = 0.10, are 4.12543, 4.96405 and 6.01529, from
    E[IS] = (u − l) + (2/α)(lΦ(l) + φ(l)) + (2/α)(φ(u) − u(1 − Φ(u))). They were computed here.
  - The ordering claim is still right. The row should either say "pinned Monte Carlo estimates" or give the exact
    values.
- **GATE-PROG-01 demonstration order.** The five D-12 M2 demonstrations appear in two different orders:
  - §52.3's GATE-PROG-01 row (L19441): RegCo paired policies, forecast record, auditable packet, dated-event flip,
    public workbench;
  - §55.5 item 2 (L20634–20636) and the §57.5 BD-235 row (L21719): the flip third and the packet fourth.

  Any ordinal ("demonstration 4") is therefore ambiguous. The B08 beads now use the names.

  §55.5 item 2 also says each demonstration "exists". §52.3 checks "eligible evidence for all five on its PASS
  branch". The stricter §52.3 wording should govern.

## 7. Verdict

`material`
