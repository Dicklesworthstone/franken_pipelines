# Round 8 plan defects from PR3 bead polishing

**Part A receipt.** This register merges section 6 of B01–B10 in `planning/beads/polish/PR3/`: 21 reported items in
18 entries. **5 M fixed, 1 R open, 12 N.** B01 reported five items under "Plan and review defects". B02 reported four,
B03 two, B04 three, B05 two, B07 two and B09 three. B06, B08 and B10 reported none. `GRAPH-REVIEW.md` names no plan
defect. Its RC-12 corroborates BDF8-10. GR3-04 concerns BD-110's body, and the §57.4 BD-110 import row stays
conversion record under L6-06.

Every item was checked against the current drafts (rounds 6 and 7 applied) and against
[the R6 register](R6-from-beads.md), [R6 lead decisions](R6_LEAD_DECISIONS.md), [the R7 register](R7-from-beads.md)
and [R7 lead decisions](R7_LEAD_DECISIONS.md). An item that an earlier round already ruled on is class N and carries
that id. The evidence column quotes the pre-fix wording and the controlling text.

`plan_lint` on `planning/draft/P*.md` reports 0 errors and the 22-warning baseline after the fixes. It still loads
266 canonical codes. BDF8-01 records why.

## Register

| ID | Part and section | Reported defect | Evidence from the draft and binding text | Batches | Class | Disposition |
|---|---|---|---|---|:---:|---|
| BDF8-01 | P2 §7.6, P8 §57.3, REGISTRIES §1.3 (lead-owned) | The formal bootstrap refusal table still loads 266 codes against the 268-code target. | `plan_lint` reports `"canonical_codes": 266`. The `registry:refusals` table has no FPLINE-REF-625 or FPLINE-REF-711 row. §57.3 says "The canonical acceptance count is the 268 codes in §7.6, including the round-6 allocations 625 and 711." §7.6 says "all 268 codes". REGISTRIES' round-6 provenance lists "625 `AdvisoryTrialProtocolUnregistered` (§36.8), exit 7" and "711 `DecidableUndueDiscrimination` (§19.9)". The R6 sync report says "Mirror P2 codes 625 and 711 into REGISTRIES.md under L6-05. Its current table has 266 entries." | B01, B02 | N | Already ruled: BDF7-02 (class M, plan target fixed), L6-05 ("The lead mirrors it into REGISTRIES") and L7-05 group 6. No plan text is defective. L7-05 calls the mirror complete, but only the provenance section has it. **Lead action:** add the two formal rows with §7.6's names, exits and owners: 625, exit 7, §36.8; 711, exit 3, §19.9. `plan_lint` should then load 268. The same table still names 704 `BasisLinkedNegotiated`, which the R5 provenance renamed `NegotiatedFormulaUnauthorized`. |
| BDF8-02 | P8 §§55.3, 56.1, 56.3, 57.3 | The BD-001, BD-020 and BD-030 import rows still describe root-scaffold closure on both CI lanes, two hard-false halves and an acyclic package slice graph. | BD-001 says "The empty workspace checks clean on both CI lanes". BD-020 says "This is the first half of GATE-CORE-02; BD-101 is the second." BD-030 says "homed in WP-30 so the derived package slice graph stays acyclic". The controlling text: WP-00 has "scaffold checks (BD-001) and later CI proof on both named lanes (BD-008, BD-107)". §55.3 has "three keyed `pass` stages, each with its own receipt". §56.1 says "The cyclic strongly connected components are coordination groups." | B01 | N | Already ruled: BDF7-01 (BDF-010), BDF7-04 (BDF-078) and BDF7-06 (L7-02). §57.1 says "The tables preserve that import record (§57.6)", and L6-06 keeps bead detail out of §57's tables. Homing BD-030 in WP-30 still keeps the lab out of the projection. Only the "acyclic" reason is historical. |
| BDF8-03 | P7 §51.5, P8 §57.7 rule 9 | Rule 9's universal harness-first wording overlaps its own early-log exception. | Rule 9 says "Every test bead … depends on BD-042", then "BD-276 independently qualifies the six test beads numbered below it (BD-010, BD-021, BD-030, BD-031, BD-039, BD-040)". §51.5 says "BD-097 validates every cited test log before admission, including BD-232, BD-049 through BD-051 and other early writers outside the sweep when cited." | B01, B02 | N | Already ruled: BDF7-03 (BDF-005, L6-07 group 1). The named exception governs the general rule. No reverse edge is added. |
| BDF8-04 | P5 §42.4, P8 §57.7 rule 4 | Rule 4 reads as if an approved amendment lifts the 1.15× block, and it calls the amendment a bead. | Pre-fix rule 4: "At 1.15×, it blocks until a BUDGET-AMEND bead is approved (BD-003)." §42.4 says "at 100%, a BUDGET-AMEND ADR raises the budget with a reason or splits the crate; at the 1.15× ceiling, CI blocks." P0 §0.3 registers `BUDGET-AMEND-` as a "LOC budget amendment" record. | B01 | M | Rule 4 now restates §42.4: the ADR step at 100%, and the CI block at 1.15× of the governing budget. An approved amendment changes the budget the ceiling is measured against and never waives the ceiling. BDF-015's equality ruling is unchanged. See the quoter audit. |
| BDF8-05 | P8 §§56.1, 57.6; R7 register | The R7 register's BDF7-06 evidence names the M1 handoff as WP-17/WP-20. | The R7 register says "BD-312 → BD-149 and BD-152 → BD-312 witness the WP-17/WP-20 handoff in both directions." §57.6 says "The M1 WP-02/WP-19 handoffs are visible at BD-312 → BD-149 and BD-152 → BD-312." Live labels: BD-312 is `wp-02`; BD-149 and BD-152 are `wp-19`. | B01 | N | Not a plan defect. The plan is correct. The R7 register's prose is wrong and stays as a dated receipt, and the M1 group's membership is unaffected. |
| BDF8-06 | P5 §39.12, P8 §§55.3, 57.3 | The historical BD-045/046 cells put SLO bounds on the producers. | BD-045 says "Cold start to first byte ≤ 50 ms (SLO-SUB-06)". BD-046 says "Doctor without replay ≤ 5 s (SLO-SUB-08)". §55.3 says BD-282 is "Measured under P5 §39.12's M0 sampling rule on the shipped BD-045 and BD-046 binaries and BD-097's reference-runner manifest, after all three close". | B02 | N | Already ruled: BDF7-08 (BDF-029). The producers keep smoke tests and candidate-bound receipts. BD-282 qualifies the reference host. |
| BDF8-07 | P3d §28.6, P8 §§56.4, 57.3 | Confirms that the §56.4 taxonomy fix holds. | §56.4 now says "Read XBRL against each filing vintage's declared taxonomy entry point and pin the package digests (P3d §28.6)." §28.6 says "the 2026 filing year uses 2026-04-01". The BD-053 import keeps "KA-RB-04 pins the 2025-04-01 p.520 calculation linkbase". | B02 | N | Already ruled: BDF7-07. No residual defect. |
| BDF8-08 | P6 §47.9, P8 §§55.3, 57.3 | The historical BD-063 import row still stages PHMSA annual reports at M0. | BD-063 says "`phmsa.files` annual reports staged". §47.9 says "M0 pinned offline public inputs (BD-288): OPID list and NPMS county mileage" and "M1 named owner: annual reports". §55.3 says "eTariff for the eight pipelines in P6 §47.9". | B03 | N | Already ruled: BDF7-12 (BDF-045) for the split. BDF7-11 fixed the host count, which B03 confirms. |
| BDF8-09 | P3b §§19.6, 19.8.5, P9 App. E.11 | The multiplier formula subtracts an `offset` whose sign is never defined. The order and the workpapers quote signed adjustments. | Pre-fix §19.8.5 read "I = PPI-FG_{y−1} / PPI-FG_{y−2} − offset … and operative offset (KA-RB-02)". E.11 said "Use the applicable notice's basis and offset." §19.6 says "RM26-6 set **PPI-FG − 0.55%** … in place of the NOPR's −1.42%" and "I_y = PPI-FG_{y−1} / PPI-FG_{y−2} − 0.0055". KA-RB-01 quotes the signed "Exh1!D12 = −0.547985307557 pp". | B03 | M | §19.8.5 and E.11 now state the sign rule from §19.6's own arithmetic. The offset is the subtracted term, so a signed adjustment a enters as offset = −a: RM26-6 gives a = −0.0055 and offset = 0.0055. No number, formula or stage changed. See the quoter audit. |
| BDF8-10 | P8 §§55.2, 55.4, 55.10, P9 App. F.1, binding D-12 and D-28 | Four summaries put the GATE-FSIM-LEAF-01 spike in no acceptance closure at all. The plan's own tables put BD-170 in the M3–M6 closures through BD-205. | Pre-fix §55.2: "a bounded M0–M1 track due at the end of M1 (D-28), in no acceptance closure". §55.4: "is in no acceptance closure (D-28)". §55.10: "GATE-FSIM-LEAF-01 spike outside every closure". F.1 UA-FSIM-02: "the spike BD-170 is in no acceptance closure". Against those: §57.5 BD-205 depends on "BD-204, BD-170" and says "D-28: the M1 spike (BD-170) informs the M3 design freeze". The §57.6 firewall excludes BD-170 only from BD-107, BD-184 and BD-204. §55.10's check says "No M3+ bead or spike in any M0–M2 closure". D-12 says "M0–M2 acceptance has no dependency on frankensim integration". D-28 says the spike is "due at end of M1, before M3 design freeze". L6-04 lists BD-170 only for BD-107, BD-184 and BD-204. BD-170 closes on "GATE-FSIM-LEAF-01's checks recorded for the leaf, pass or fail". | B04, B07 (GRAPH-REVIEW RC-12) | M | The four summaries are now scoped to "no M0–M2 acceptance closure", matching D-12, §57.6 and L6-04. §55.2 and §55.4 add that the spike's recorded result, pass or fail, informs BD-205 and the M3 design freeze. The edge, the closures, the firewall and the D-28 fallback are unchanged. §57.4's BD-170 row keeps its import title under §57.1. See the quoter audit. |
| BDF8-11 | P1 §3 Q-AGENT-06, P5 §44.3, P7 §51.11 | §44.3 serves `gate run` in all three modes. §51.11 refuses it in Live-advisory. | The pre-fix §44.3 row combined "`gate check --milestone M`; then `gate run <GATE-id>` \| read; compute \| none \| GSL", and Q-AGENT-06's recipe ended in "`gate run {GATE-id}` \| GSL". §51.11 says "`fpline gate run <GATE-id>` (compute): lab lane only, and refused in Live-advisory mode". §44.3's mode rule says "a verb or mode option unserved in the active world uses 305 WorldMismatch". | B04 | M | `gate run` now has its own §44.3 row: compute, "G, S; L→305", lab lane only (P7 §51.11). The three reads keep GSL. Q-AGENT-06's modes read "GSL; L→305 on `gate run`", in Q-AGENT-05's notation. This reuses 305 and the existing verb words (L6-05). BD-097's replay option keeps the lab-only scope, as B04 asks. See the quoter audit. |
| BDF8-12 | P8 §§56.1, 57.6 | The live projection's M1 coordination group now also includes WP-15. | §56.1's "R7 coordination groups [FACT; BDF7-06]" lists M1 as "WP-02, WP-04, WP-12, WP-14, WP-16, WP-17, WP-19, WP-20". §57.6 dates its snapshot "[FACT; 2026-11-29; BDF7-06]", at "355 beads, 1,404 resolved blocking edges". The PR3 cut has 357 beads and 1,423 edges, and WP-15 joins M1 through BD-564 → BD-124 and BD-233 → BD-138. | B04 (GRAPH-REVIEW §3) | N | Already ruled: L7-02. The bead DAG is the authority, and the projection is recomputed at each cut. The R7 figures are a dated snapshot. A later review round may add a dated PR3 snapshot. |
| BDF8-13 | P3a §14.16, P7 §52.3, P8 §57.4 | The §57.4 BD-131 import summary still lists only two outcomes. | BD-131 says "classified as a cleaning hazard or an issuer discrepancy". §14.16 says "classify every feasible exception … Where the census shows comparison is infeasible, record the exact typed unsupported" disposition. §52.3 says "require exact typed unsupported dispositions and causes". | B05 | N | Already ruled: BDF7-18 (class M, fixed §14.16). BD-131 was in that round's quoter audit. The §57.4 row is import record (§57.1, L6-06). B05 aligned BD-131. |
| BDF8-14 | P3d §26.5, P9 App. A, App. D | The Appendix A glossary gives the VOI sign values to `NumericalStatus`. | Pre-fix glossary: "**NumericalStatus:** Positive, Negative or Indeterminate at 2·SE of a Monte Carlo estimate". §26.5 says "`NumericalStatus`. This is `Exact` for finite-state enumeration or a closed form … Otherwise it is `MonteCarlo{se, gap}`" and "`VoiStatus ∈ {Positive, Negative, Indeterminate{se}}` is the numerical sign". App. D says "`NumericalStatus` records the computation method and its error." | B05 | M | The glossary row now follows §26.5. `NumericalStatus` is `Exact` or `MonteCarlo{se, gap}`. `VoiStatus` is the sign, and it is Indeterminate only within 2·SE plus the stated rounding and optimization error. The other three statuses are unchanged. See the quoter audit. |
| BDF8-15 | P3b §§19.6.1, 19.9, P7 §52.3, P8 §55.12 | GATE-TRF-06 asks for three checks at every milestone, but the generated renders that check 3 compares arrive at M4. | §19.9 says "Three checks per milestone: … the generated glossary and J rows match the registry with zero drift." §52.3 repeats this. §19.6.1 says "M4: … BD-258 produces full lineage and the generated glossary, J and gate renders for that subject." The M1 milestone line says "This adds rows only and changes no M0–M2 gate". The §52.3 stage table gives `GATE-TRF-06/M1/synthetic` as "Frozen synthetic-company refusal registry version and eligible rows". BD-165 carries a proposed default: "record it as not applicable before renders exist". | B07 | R | Decide what check 3 covers at M1 and M2. See the options below. |
| BDF8-16 | P6 §§46.3, 47.9, P7 §§52.3, 53.1, 54 | The generic "549B needs no key" shorthand can be read as covering dataset 34. | GATE-MKT-02 says "M4 (549B needs no key: OPEN-DLV-6)". RISK-09 and OPEN-008 say "549B and the Index of Customers need no key (OPEN-DLV-6)". §46.3 says "Each pipeline's posted 284.13(c) index (no key); dataset 34 (key)". | B09 | N | Already ruled: BDF7-23 (BDF-063). The exact source rows govern. |
| BDF8-17 | P2 §7.6, P3a §§13.15, 13.19 | The REF-490 name is narrower than its two command triggers. | §7.6 names "490 \| §13: SurgeAllowanceExceeded". §13.15 says "screened surge exceeds the 195.406(b) allowance, or whose discharge would leave the attested `OperatingEnvelope` (MAOP or MOP floor). It refuses commands only". | B09 | N | Already ruled: BDF7-30 (BDF-146). The code, the no-credit rule and the separate excursion record are kept. |
| BDF8-18 | P4 §31.4, P7 §§52.3, 53.1, P8 §55.7 | Confirms the R7 fixes to the GEN-02 kill, RISK-51 and the §55.7 floor key. | §52.3 and RISK-51 read "largest compatible τ < 0.2". §55.7 names the "independent `GATE-STOR-01/M4/192.12-floor` stage (class `pass`)". | B09 | N | Already ruled: BDF7-29 and BDF7-31. No residual defect. |

B08's checks also confirm that the §57.4 BD-173 note now cites BD-195 (an R7 correction). B10 confirms that §52.3 and
§44.3 carry the BDF7-33 to BDF7-36 rules.

## Class-M quoter audit

The audit read the exported titles, descriptions, acceptance criteria, notes and design fields in
`.beads/issues.jsonl` (357 issues, SHA-256 `86e281c369b2418283910d25afbc4e101bf56182f37cff604e3a41481eaa7be7`).
Another integrator is editing beads during this round, so this register changed no bead. The next polishing round
refreshes the beads listed here. A bead that already carries the controlling wording is named separately.

| Fix | Beads carrying the old text or a copied old requirement |
|---|---|
| BDF8-04 | These beads carry the old rule 4. BD-244 (`fpl-bd-244-xu8x`) says "blocks at 1.15× until a BUDGET-AMEND bead is approved (§57.7 rule 4; BD-003)". BD-245 (`fpl-bd-245-0b8p`) says "block at 1.15× until a BUDGET-AMEND bead is approved (§57.7 rule 4)". BD-251 (`fpl-bd-251-lei8`) says "block at 1.15× without a BUDGET-AMEND bead". BD-257 (`fpl-bd-257-c8b1`) says "a block at 1.15× until a BUDGET-AMEND (§57.7 rule 4)". BD-003 (`fpl-bd-003-sws`) already implements §42.4: "at or above the 1.15× ceiling, block CI against the applicable declared budget". BD-001, BD-002, BD-007 and BD-008 quote BD-003's title "block at 1.15×", which stays correct. |
| BDF8-09 | No bead quotes changed text, because the formula is retained. BD-105 (`fpl-bd-105-8xw`), BD-192 (`fpl-bd-192-bafa`) and BD-471 (`fpl-bd-471-q73n`) copy "I = PPI-FG_{y−1} / PPI-FG_{y−2} − offset" without the sign rule. Add it when they are next refreshed. BD-078 (`fpl-bd-078-6j2`) already states "`offset = −adjustment_y`" and tests double negation. Its field name collides with the plan's term: "`adjustment_y` is the signed `NoticeBasis.offset`". BD-061 (`fpl-bd-061-5qs`) owns `NoticeBasis`, and its record stores the signed value under the name `offset`. Its body should label that field as the signed adjustment, so that `offset` keeps the plan's sign. |
| BDF8-10 | BD-170 (`fpl-bd-170-gbt`) has the title "bounded, and outside every acceptance closure". Its body says "it sits in no acceptance closure" and "The §57.6 check must show BD-170 outside every acceptance closure". BD-205 (`fpl-bd-205-auk8`) says "which sits outside every acceptance closure", "already outside every closure" and "(BD-170 ran the M1 spike stage, outside every closure)". BD-004 (`fpl-bd-004-1sv`) and BD-005 (`fpl-bd-005-hpc`) copy BD-170's title into their downstream lists. Refresh the wording to "no M0–M2 acceptance closure" and keep the BD-205 → BD-170 edge. |
| BDF8-11 | BD-236 (`fpl-bd-236-e76h`) says "compute-class `fpline gate run GATE-RB-01 --cut <anc_> --commit <sha>` (§44.3; modes GSL)". BD-097 (`fpl-bd-097-en2`) already says "refused in Live-advisory with 305 WorldMismatch". BD-041 (`fpl-bd-041-4ep`) and BD-042 (`fpl-bd-042-c2s`) already say "lab lane only; refused in Live-advisory mode". BD-039, BD-040, BD-043 and BD-210 say "lab lane" and stay correct. No bead quotes Q-AGENT-06. |
| BDF8-14 | None located. BD-133 (`fpl-bd-133-zcd`), BD-263 (`fpl-bd-263-sgx6`) and BD-317 (`fpl-bd-317-wsuc`) already use §26.5's split. |

## Open rulings

### BDF8-15 · What GATE-TRF-06's check 3 covers at M1 and M2

**Options.**

1. **Scoped check 3.** At M1 and M2, checks 1 and 2 are the stage pass rule over the declared scope. Check 3 runs
   only on renders that already exist for that scope. Otherwise the stage records a typed pre-render disposition
   and makes no claim of render parity. M4 keeps the full zero-drift check, BD-373's verification and the
   withholding on failure.
2. **Early renders.** BD-165 and BD-189 generate the glossary and Appendix J rows for their own scope rows and check
   them for zero drift. This moves part of BD-258's M4 render deliverable into M1 and M2 and adds producer work
   there.
3. **Hand-row comparison.** At M1 and M2, check 3 compares the hand-maintained Appendix A and J rows for in-scope
   refusals with the frozen registry version, as the OPEN-TRF-4 hand-table fallback would. Generation waits for M4.

**Recommendation: option 1.**

- It matches §19.6.1's placement of generated renders at M4, and the M1 line's "adds rows only and changes no M0–M2
  gate".
- It matches the M1 and M2 stage evidence already registered in §52.3: the registry version, the eligible rows and
  the version lineage, with no renders.
- It adds only a disposition at M1 and M2, which L6-04 permits. No M0–M2 pass rule is relaxed, because the plan never
  gave those stages a render to compare.
- The integrator who applies it adds one sentence to §19.9 and one to §52.3's GATE-TRF-06 row: "At M1 and M2, check 3
  applies to generated rows that exist for the stage's declared scope; otherwise the stage records the typed
  pre-render disposition, and full render zero-drift is M4's (BD-258, BD-373)."

**Bead consequences.**

- BD-165 (`fpl-bd-165-21kj`) promotes its "[DESIGN, proposed at enrichment] … record it as not applicable before
  renders exist" to the ruled disposition.
- BD-189 (`fpl-bd-189-y1xq`) gets the same disposition for the M2 RegCo scope. It currently lists "the glossary and
  Appendix J rows match the registry with zero drift" without one.
- BD-258 (`fpl-bd-258-yujq`) and BD-373 (`fpl-bd-373-dwi6`) are unchanged.

**What stays fixed.**

- No new refusal code, verb word or format.
- No statistics rule (L6-02).
- No owner decision.
- The §57.6 firewalls hold. BD-258 stays in the program lane, outside every GATE-DLV closure.

## Verification

- **Edited Parts.** The fixes are confined to P1 §3 (Q-AGENT-06), P3b §19.8.5, P5 §44.3, P8 §§55.2, 55.4, 55.10 and
  57.7, and P9 Appendices A, E.11 and F.1.
- **Untouched.** Appendix H, `PLAN_SPINE*.md`, REGISTRIES.md and every bead are unchanged.
- **Drafts lint.** `python3 planning/tools/plan_lint.py planning/draft/P*.md --quiet` reports `{"warning": 22}`:
  FPIPE 9 plus the 13 per-file NUM-UNLABELLED summaries. That is 0 errors, and `canonical_codes` is 266. The raw
  NUM-UNLABELLED tally inside those summaries rose from 5,410 to 5,414 because of the numerals the fixes added.
- **Assembled check.** A scratch assembly outside the repository lints at 0 errors and 10 warnings, as B01 read the
  assembled plan.
- **Reassembly needed.** `COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md` keeps SHA-256
  `3a60f632772399ad81ec03fcf510a20ebd36c2ea25ea70c0e2f66f9719d6d04a`, so it predates these fixes. The lead
  reassembles it.
