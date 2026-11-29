# R1 dispositions: P7 (§51 verification doctrine, §52 gate register, §53 risks, §54 open questions)

Part file: `planning/draft/P7_verification_gates_risks_opens.md`. Line numbers are those of the Part file after
integration. The D-21/D-24 statistics items are on their own track: no gym-statistics gate row's substance was edited.
GATE-GYM-STATREV-01 and RISK-61 were added as procedural rows only, because the lead routed them (see cc1-05).

| Item | Verdict | What changed (§, lines) | Reason |
|---|---|---|---|
| R1-cc1-01 | somewhat (lead) | §51.10 L286–299 defines four acceptance classes (`pass`, `record`, `kill`, `cond:<OPEN-id>`) and says how the register states each one. §51.2 rule 2 now lets a milestone require only a record; rule 3 makes KA-RB-04 kind K for its exact frozen tallies (L29 ff., L500; C-03 L714). §52.1 L348 ff. and the GATE-DLV row L680 cite the classes. | Applied the four classes P8 §55.1 relies on. Left out the reviewer's open-ended `record` trigger ("expected result on current evidence is a fail or unranked"), because any failing gate could have been re-filed as `record`. `record` now covers kind D, "reported" rows and rows that binding text says are reported (D-12's screen-only CosShadow, D-21's expected-unranked pilot). A class is fixed before the row first runs, and changing it is a pass-rule change (§54.5 rule 6). These scopes match P8 §55.1's list. |
| R1-cc1-02 | agree (lead) | RISK-01 L781 (the full block L12–62 and the L46–49 termination; a `cmp` FACT; covered M0–M2 dependencies recorded under D-12 before build, §43.4). OPEN-001 L959: (b) widened to frankensim-, asupersync- and fsqlite-derived code; the default records the BD-001 roster; Blocks adds any bead run by a Restricted-Party-family agent from BD-001 on; Needed by is "(b) before BD-001; (a), (c) by 2027-02-26". | Procedural only: the text says what the owner decides and what it blocks, never what the rider permits (NONGOAL-012). I verified the `cmp` claim on local checkouts on 2026-11-28. |
| R1-cc1-04 | somewhat | GATE-MKT-01 L476: ≥ 26 counted weekly resolutions. With fewer at M2 the row is class `record` and no Hub skill wording is used; it is evaluated at the 26th resolution, before M3 acceptance. A count shortfall never fires the kill. The Milestone cell is "M2; M3 at the latest". | Added the M3 bound so a shortfall cannot hold `record` indefinitely. The forecaster bead is P8's side. |
| R1-cc1-07 | somewhat | Retags: KA-STOR-01, KA-STOR-02 and KA-CRYO-01 to M4 (BD-222) L513 ff.; GATE-CRYO-01 to M4 L517; KA-SUB-13 to M1 (BD-160) L616. KA-DATA-10 L663 is outside every acceptance closure (BD-068 is WP-06 work), and its live probe is class `cond:OPEN-EBB-HARVEST`. GATE-GATE-01 L622 gains the two-way tag and closure check against §57. New OPEN-DLV-12 L993. | Tags and closures now agree. KA-DATA-10 is reworded so that no M0–M2 closure reaches the EBB archive (D-12 firewall). The new OPEN row stops the problem from recurring before assembly. |
| R1-cc1-08 | somewhat (lead) | Owner-dependent rows are now class `cond:` + OPEN id: GATE-SCHED-03 L490 (OPEN-EBB-HARVEST); KA-MEAS-04 L468 (AGA 7 half OPEN-MEAS-2, liquids half OPEN-FLU-3); GATE-GIRTH-KAT-01 L533 (OPEN-SAFE-2). By the same rule: KA-FLU-05 L448 (OPEN-FLU-3), KA-FA-06 L554 (OPEN-DATA-7) and GATE-UPSTREAM-01 L634 (OPEN-SUB-6). §51.4 class 5 and §51.11 mark OPEN-017 as non-blocking. | The reviewer made KA-MEAS-04's AGA 7 half `pass`. That is wrong: OPEN-MEAS-2 covers the AGA 3/5/7/9/11 licences and says that KA-MEAS-04 waits. The three extra rows follow the item's own rule (D-12: no M0–M5 acceptance waits on the owner). |
| R1-cc1-09 | agree (lead) | GATE-FA-02 L556 and GATE-FA-03 L557 become ✖ (class `kill`). FA-02: the bump is refused, the shadow executor stays the books, and no certified-episode claim is made (D-30). FA-03: period summaries only. | Under their defaults these could never pass, so they must be kill gates. P8's M3–M6 closures rely on this. |
| R1-cc1-10 | agree | GATE-STORE-01 L618 runs "within SLO-SUB-03 on the pinned reference host (OPEN-SUB-4 default)". OPEN-SUB-4 L1051's default is the CI reference runner, fixed by a hardware manifest that BD-097 pins in `gates.toml`. It is "Open (default applies; non-blocking)". | Without a default no F half could certify at M0. The default covers every F half, because the same host question governs them all. |
| R1-cc1-11 | somewhat | KILL-TRF-ORDER L512: the oracle is a reconstructable public case book (BD-233) of 10 gas and 5 crude pipelines. Each ratio's numerator, denominator, scope and cohort is frozen and receipted before any ratio is computed (D-38; B7 F58). The row is "M1, class `kill`". | Left out "record until frozen": it would let M1 close without the kill gate on the first bet. BD-233 freezes the case book first, so the gate stays passable at M1. |
| R1-cc1-14 | somewhat | GATE-DATA-08 L672 becomes ✖. On a larger difference, both values and the classified cause are recorded; the lead records the discrepancy against FINAL D-14's values under §54.5's rule for a B7-superseded entry and applies D-14's rule to the reproduced values; the slot follows the result and is never frozen indefinitely. | Replaced "as `RE-OPEN D-14` evidence": a gate result must not reopen a FINAL decision by itself. That is the lead's call under §54.5 (brief rule 2). |
| R1-cc1-15 | agree | OPEN-016 L980 is "attempted in BD-123 after the fallback roster is receipted". Its deadline is "M1 attempt (BD-123; B.7 'plan, M1'); M3 decision". | It is the lead's item, not the owner's, so M1 no longer waits on the owner. |
| R1-cc1-16 | agree | OPEN-006 L967 blocks GATE-DLV-05's partner lane (after GATE-OT-01), class `cond:OPEN-OPERATOR-SHADOW`. The GATE-DLV row L680 makes DLV-05's operator lane follow GATE-OT-01. | The operator lane is M5, not M4. |
| R1-cc2-01 | agree (lead) | New GATE-WF-01 L649 (K) and GATE-ROBOT-02 L650 (R, BET-08), after GATE-CBR-03. GATE-WF-01 also checks "no card has an `admin` step" and "no LLM tokens spent". | These are the lead's `workflow run` semantics (it never runs `admin`; scripted controllers). Inline [TARGET] was dropped because the §52.3 Pass rule column is labelled [TARGET] as a whole. |
| R1-cc2-02 | agree (lead) | The precedence paragraph L9 now points to §0.8 (it keeps the v4/v6 Fnn clause). The §52.5 intro L701 cites ASSEMBLY_NOTES rulings via §0.8. "lead decision 1" becomes ADR-LEAD-01 (GATE-CORE-02 L420), and "lead decision 7" becomes ADR-LEAD-07 (§54.5 L1117). | Binding sources are stated once. |
| R1-cc2-04 (lead routing) | agree (lead) | New GATE-TRF-05 L511 (K, D-39 item 7; M4), after GATE-TRF-04. | Lead-accepted. The fixture of ≥ 10 hand-computed spend lines makes it passable at M4. |
| R1-cc2-05 | somewhat (lead) | New GATE-AGENDA-01 L647 (`company agenda show`, the lead's rename), after GATE-CBR-02. | Two tightenings. "Due later" was dropped from the floor rule, so that 0 floor or statutory items rank below any discretionary item: D-03's floor comes first whatever the date. A D-37 check was added: value cells say "value at stake", never VOI. |
| R1-cc2-06 | agree (lead) | GATE-GYM-PARITY-01 L586 uses P4's canonical wording (tolerance declared per series; fuel parity counts only if the member also beats N0–N3b, §34.8; a claim about the world). C-32 L743: section gate tables are generated views of `registries/gates.toml`. | One canonical copy. |
| R1-cc2-07 (lead routing) | agree (lead) | New GATE-WORK-01 L576 (R, BET-13; M2 for the first two classes, then M4), after GATE-FILE-01. | Lead-accepted. Inline [TARGET] dropped, as for cc2-01. |
| R1-cc2-08 | somewhat (lead) | §54.1 L925: closed rows stay in `open.toml`, and §54.4 renders only open rows. §54.4 cuts 26 resolved rows and 27 alias rows (53 rows). A "Closed items" tombstone list L1079 points to where each resolution binds. Counts L1096 are recounted. OPEN-SAFE-6's default merged into OPEN-009 L962, OPEN-SAFE-12's into OPEN-013 L977. | Kept a compact tombstone list instead of dropping the closed IDs from the plan. S3 says retired IDs are tombstoned and never renumbered, §54.5 rule 6 never deletes a closed row, and the planning tree has no git history. The 27 aliases survive in the queue rows' brackets. Other Parts turn their OPEN subsections into pointers. |
| R1-cc2-09 | agree (lead) | OPEN-019 L984 is resolved: the register was written 2026-11-27 (29 KB, FACT verified). OPEN-THESIS-2 and -3 leave §54.3 and are tombstoned. The DLV row L988 keeps DLV-1, -2, -3, -8 and -10; DLV-3's one residue is GATE-SCHED-03's GTN replay. DLV-4, -5 and -9 are tombstoned. | These were stale harmonization notes. They are tombstoned rather than erased, as for cc2-08. |
| R1-cod1-01 | somewhat (lead) | OPEN-001 L959 adds the lead's conditional alternative. If the ruling on (b) bars covered use by the implementing families, M0's hash and `det` providers switch to independently sourced, pinned implementations with a recorded rights disposition (§39.4, §43.4; KA-SUB-12 replay vectors). Asupersync and fsqlite carry the same rider. RISK-01 points to the §43.4 closure inspection. | Per the lead's decision: the lift rows and the hash and det plans are unchanged. |
| R1-cc1-05 (lead routing) | agree (lead) | New GATE-GYM-STATREV-01 L590 (R, ✖ so class `kill`; M2, recorded before BD-202 freezes the release rule) and RISK-61 L841 (M/H, so the top five are unchanged). | PLAN_SPINE L279–283 binds an out-of-family review of D-21 and D-24 before M2, recorded as a gate record. A `kill` row needs a run, so M2 cannot close without the review. The pass rule (fix, or carry as a named OPEN) keeps it passable. It carries B7's "frozen, not converged" label. D-21 and D-24 substance is unchanged. |
| R1-cc1-13 (lead routing) | agree (lead) | New GATE-CEO-E2E-01 L602 (K, ✖; M6, BD-227), after GATE-GYM-REPLAY-01. | It is the one M6 gate that checks the deliverable. It is reported, never ranked, so it adds no D-21 burden. |
| Lead correction, EOS/D-18 | agree (lead) | GATE-EOS-NIST L445: the pass rule is relative ≤ 1×10⁻⁸ at every published nonzero comparison point, with exact zeros checked explicitly under a convention recorded before the run. There is no absolute pass criterion; NIST's absolute 1.0×10⁻⁸ test is a non-passing diagnostic. C-10 L721 is resolved: "FINAL D-18 governs; the lead's earlier absolute-near-zero ruling was withdrawn in R1 (§0.8 rule 5)". Oracle class 4 L97 marks NIST's absolute tolerance as diagnostic only (it stated no pass rule). The OPEN-FLU-1 tombstone moves to "by D_B7 FINAL (D-18; C-10)". | FINAL D-18 requires relative ≤ 1×10⁻⁸ at every published comparison point and an explicit zero check. An absolute criterion relaxed it, and §0.8 rule 5 says FINAL governs. |
| R1-cod1-19 | agree (no P7 side) | None. | The P7 match was a coincidental phrase in C-05 ("persistence on the same information"). The hunks are P0 NS-03, §39.7 and §39.8. |
| R1-cod2-07 | agree (no P7 side) | None. | The hunks are §14.6 and §17.3.4 only, so there is no P7 text to change. |

## Registry requests

- **Gates (§52):**
  - GATE-WF-01 (cc2-01)
  - GATE-ROBOT-02 (cc2-01)
  - GATE-AGENDA-01 (cc2-05)
  - GATE-TRF-05 (cc2-04)
  - GATE-WORK-01 (cc2-07)
  - GATE-GYM-STATREV-01 (cc1-05)
  - GATE-CEO-E2E-01 (cc1-13)
- **OPEN:** OPEN-DLV-12 (cc1-07; owner Lead and the owning sections; Assembly).
- **Risk:** RISK-61 (cc1-05).
- **Bead (P8):** BD-233, the KILL-TRF-ORDER case book (cc1-11).
- **Vocabulary:** the acceptance-class field in `gates.toml`, with values `pass`, `record`, `kill` and `cond:<OPEN-id>` (§51.10). It needs a column in the gates registry schema (BD-097).
- **Verb:** `company agenda show` (`company.agenda.show`, read) is used by GATE-AGENDA-01. Its §44.3 row is P5's.

## Cross-Part notes

- **P8 (the lead's dependency request).** I agree with every point; none is disputed.
  - §51.10 defines the four classes P8 §55.1 uses, and P8's `record` list is inside §51.10's scope.
  - GATE-FA-02 and -03 are ✖ (`kill`).
  - GATE-CEO-E2E-01 and GATE-GYM-STATREV-01 have §52.3 rows.
  - KA-MEAS-04 is class `cond:` with OPEN-MEAS-2 for its AGA 7 half and OPEN-FLU-3 for its liquids half, not `pass`. P8 does not tag its class.
  - Further P8 items:
    - BD-233: new;
    - BD-001: the roster;
    - BD-097: hardware manifest and class column;
    - BD-123: the Viking attempt;
    - BD-222 and BD-160: retag homes;
    - §57.6 and §57.8: the GATE-GATE-01 two-way check;
    - BD-107, BD-136, BD-184, BD-204, BD-214, BD-226: closure membership after the retags.
- **P3a (lead sync note).** Synced in substance with P3a §12.9, §12.14 and §13.19:
  - **GATE-EOS-NIST L445 (also the lead's EOS/D-18 correction):**
    - every published comparison point is pinned with locator, mapping, unit, variables and root convention, against full-precision NIST C output;
    - unmappable points are listed first, and molar mass is added;
    - an extra grid is diagnostic only;
    - the dew/bubble, permutation and two-phase probes refuse under FPLINE-REF-124.
  - **GATE-FLU-CARDS-01 L449:**
    - first-consumer coverage, with the three named consumers;
    - a property-use receipt;
    - counts alone do not pass, and the denominator rule applies;
    - a missing property refuses, naming the axis.
  - **KA-HYD-01 and -02 L450–451:**
    - full-precision inputs;
    - m = 3,125,855.63 kg;
    - analytic versus discrete box oracle;
    - mesh convergence kept separate.
  - **GATE-PHYS-VER L455:** the steady reference checks on SYS-HYD-1 and the D-19 scale fixture are required. GasLib is supplemental only: it is reported separately and never required.
  - **GATE-LIQ L459:** the amount is exact on each declared basis (§13.10).
  - **GasLib (OPEN-HYD-6 / OPEN-017):** P7 now says everywhere that GasLib is non-blocking. GATE-SYS-01 L675 reads "GasLib cases only under OPEN-017 terms", and RISK-36's early warning L816 no longer presumes GasLib.
  - **P3a residue:** P3a §12.14's KA-FLU-01 row (P3a L813) still reads "absolute 10⁻⁸ below the zero threshold". That conflicts with the corrected §12.9 and FINAL D-18, and P3a or the lead's sync pass should fix it.
  - **Other P3a items:** §13.21 OPEN-HYD-3 (now tombstoned in P7), and §13.19 GATE-HYD-T6.
- **P0, P1, P5 (cc2-01, cc2-02, cc2-05):**
  - WorkflowCards definition (P1);
  - the §44.3 `workflow` and `company agenda show` rows (P5);
  - §0.8 binding sources and ADR-LEAD-01…07 (P0);
  - the §43.4 closure inspection, the §39 SLO header pointing to the OPEN-SUB-4 default, and KA-SUB-13's M1 home in §43 (P5).
- **P9:**
  - A.6 (cc1-02);
  - B.7's convergence label and the OPEN-GYM-STAT-1 row (cc1-05).
- **P3b (lead sync note):**
  - §15.9, §17.8 and GATE-SCHED-03's GTN replay residue (the lead rules on an archival fixture or a rebind to SYS-GAS-1).
  - KA-LIQ-01 [GATE-LIQ-01] L491 is synced in substance with P3b §18:
    - the oracle is 12 consecutive frozen months of one CER-regulated system with matched nominations, accepted volumes, binding capacity and effective tariff, reproduced from the filed rule;
    - the first candidate is the CER Enbridge Canadian Mainline profile; key point, class of oil, direction and calendar are matched first;
    - Keystone is excluded (MOR C081), and its volume reconciliation is KA-RB-03;
    - the tolerance is ±1 pp per comparable month for the aggregate claim, with withheld months counted;
    - a shipper-level claim needs a shipper-level oracle.
    I cite P3b for the Mainline candidate rather than restating its FACT, which I have not checked.
  - The ceiling-filing deadline 2027-06-01 → 2027-05-01: P7 states no dated deadline for it. GATE-RB-03 L506 and C-05 L716 carry only D-26's rule (commit before the target period and before the earliest verifiable public disclosure), which P3b's 2027-05-01 satisfies, and RISK-16 names the 1 July filings undated. No P7 change was needed.
- **P2, P3a, P3c, P3d, P4, P6:** each section's OPEN subsection becomes a one-line pointer to `fpline open show` (cc2-08). The 31 closed IDs keep their tombstones in §54.4.
- **Lead gate-sync pass:** I synced no rows from other Parts beyond P3a's and the four lead-routed rows, as instructed.

## Lines before → after

1173 → 1156 (−17, −1.4%).
- Cutting the 53 §54.4 rows saved about 53 lines, and the tombstone list and recounts added about 20.
- The 7 new gate rows, RISK-61, OPEN-DLV-12 and the class doctrine added the rest.
- `plan_lint.py` reports 0 errors and 545 warnings, all NUM-UNLABELLED or XREF-NOT-IN-SET. The one FPIPE warning I introduced (a session path) is fixed.
