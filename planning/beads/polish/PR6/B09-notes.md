# PR6 B09 bead polish

Reviewed all 32 assigned beads (BD-205–BD-231, BD-242 and BD-360–BD-363), both B09 enrichment proposal files, the prior polish notes and the B09 PR5 apply rows. The review used §0.8's scoped binding precedence, the §52.3 register, §55.6–§55.10, §57.6 and the standing R6–R9 decisions.

## 1. Beads changed

- **BD-205** corrects the LU order/digest property. A changed compiled graph digest invalidates the old subject even if the symbolic order remains valid. Names BD-362's live handoff from PR5 group I.
- **BD-206** refreshes the §55.6 EOS refusal quotation and names the current, separately scoped KA-FLU and KA-BLOW producers.
- **BD-207** makes the card PR authorization and unopened, no-clock default explicit in the purpose.
- **BD-212** corrects the wave-speed refinement bound using the actual rounded cell count. The existing 9,374 m fixture demonstrates that the bound goes from 1/38 to 1/74, while the signed error goes from −1.33% to +1.34%.
- **BD-215** completes the candidate-bound M3 GATE-COUP-03 case manifest, Gasday synthetic handoff, real-binary evidence fields and replay assertions.
- **BD-216** applies the GATE-CAP-03 engine fallback only when more than one of the three sections needs bespoke code. The existing one-of-three pass control remains valid.
- **BD-217** narrows the EOS admission mutation to the applicable natural-gas claim and adds controls for rich-gas law, reported energy and qualified PR hydraulics.
- **BD-218** names the existing BD-220 consumer of Dealroom acquisition receipts.
- **BD-219** names the existing plan-level bounded Assay deliverable in the child sketch and identifies the conditional R2T consumer by both IDs.
- **BD-222** pins independent answers for KA-STOR-02's terminal, commitment and shared-field branches. KA-STOR-03 uses the P-24 fixture's unrounded S1 bound for the feasibility certificate.
- **BD-223** corrects the GATE-CAP-03 fallback summary, restores exact §55.7 pass quotations and names the existing BD-363 handoff. The M4 acceptance child explicitly consumes C1b's scoped GATE-COUP-03 PASS and exercises the complete evidence manifest.
- **BD-224** restores the entire exact GATE-REG-01 row and exercises whitespace, missing-span and pinned-edition behavior.
- **BD-226** wires the M5 evaluator to C1b's GATE-COUP-03 receipt and specifies the manifest, real-binary replay and isolated acceptance-protocol check.
- **BD-229** makes ADR-LEAD-08's served-anchor projection part of API/CLI parity. The read witness depends on the eligible API-route witness and projection controls.
- **BD-230** restores the canonical KA-SUB-11 alias spelling in the quoted GATE-PHYS-VER row.
- **BD-231** wires the M6 evaluator to C1b's GATE-COUP-03 receipt and completes the real-binary, branch, certificate and crash-pack contract.
- **BD-242** aligns acceptance and the child sketch on the two soil-card uses. BD-207's admitted thermal inputs and the separately qualified BD-219 Assay overlay each retain their own scope.
- **BD-360** names BD-215's existing direct prerequisite for the exact per-build witness, alongside the BD-209 integration path.
- **BD-362** replaces a stale quoted EOS kill-rule fragment with the current verbatim §55.6 clause.

## 2. Beads created

Zero. BD-960 through BD-971 are unused. The creation manifest is empty. L6-06 and L7-03 leave the newly explicit child wiring at the relevant milestone decomposition.

## 3. Edges added

Zero. Existing tracker paths already carry the currently schedulable prerequisites. Planned C1b, API-route and scoped Assay links are stated in the owning child sketches, ready for concrete producer IDs at decomposition.

## 4. Proposals for the lead and decomposition

- Assign the exact M3 Gasday synthetic producer and the M3–M6 GATE-COUP-03 suite children before freezing their case rosters. Bind each suite to the earlier or same-scope eligible inputs in its case manifest and use an isolated log when testing the acceptance protocol itself.
- At M4 decomposition, wire BD-242's scoped soil/CP input to BD-219's bounded Assay child only on the selected, rights-cleared overlay. Retain the independently admitted T1 thermal path and typed unavailable overlay outcome. This refines A-08 at its existing scope.
- At M6 decomposition, wire BD-229's C4 to its C5 route receipt and C6 projection witnesses. BD-026's served-anchor renderer is already transitively reachable. The partner lane, publication and program evidence keep their existing delivery-exclusion rules.
- Retain the PR5 B09 dispositions for the gas Assay slice, the liquids MixingCard, Alliance CAL, frozen tier targets, three response authorities, KA-STOR-03 class and refusal, and non-gating watch stages. The actions from A-01 through A-13 and B09R-01 through B09R-08 are already represented in the live work orders or decomposition handoffs. No edge removals or reprioritizations proposed.

## 5. Proposed design items

None. The revisions exercise existing plan predicates and use the existing milestone owners, refusal codes and verb words. The statistics and owner-gated defaults remain governed by the binding decisions.

## 6. Plan defects

1. **GATE-CAP-03 fallback threshold.** §55.7 Kill and continue says “A GT&C needs bespoke code”, which triggers after one. §16.9 says “if > 1 of 3 needs bespoke code”, and §52.3 passes with at least two of three needing no change. Update the §55.7 summary to follow the register.
2. **M1 EOS status.** §55.6 calls `fpline-eos` “shipped at M1”. §12.15 and §42.3 describe the M1 isolated, unqualified clean-room attempt and M3 qualification. Specify the M1 attempt in the milestone summary so it cannot confer shipped model-claim authority.
3. **Owner-gated contribution.** The historical §57.5 BD-206 row says the `fs-gerg` PR “is opened”. OPEN-SUB-6 and §41.6 condition opening on authority and keep local incubation with no clock by default. §57.5 should state the condition wherever the historical row is presented as current.
4. **Keyless shorthand.** §52.3's generic GATE-MKT-02 row still says “549B needs no key”. §47.9 and the explicit M4/nbpl and M4/posted-index scopes distinguish the keyless posted index from keyed dataset 34. Qualify the generic row by route.
5. **KA-STOR-03 bound precision.** §20.5 and §52.3 give 0.244 Bcf/d in an exact fixture. The cited P-24 replay gives 0.2444 Bcf/d at four decimals at 8 Bcf. Label the register number as display precision and require the exact oracle value in the certificate comparison. Both representations still reject the 0.50 Bcf/d aggregate with 131.

## 7. Verification and verdict

- `beads_check.py` passed 32/32 on the assigned IDs before and after. All 19 saved bodies matched the live export. The scoped comparison verified every direct neighbor by plan and br ID, the accepted short fields, the preserved metadata and the plan digest.
- `br dep cycles` and `bv --robot-insights` found zero cycles. The final graph check observed 362 beads and 1,554 edges. All seven delivery firewalls passed, with closure sizes 124, 236, 285, 302, 312, 314 and 319. BD-361 remains outside M3 acceptance and in M4 through BD-218. BD-363 remains post-M4 and enters M6 through BD-230. The M5 and M6 closures exclude BD-225, and the M6 closure excludes BD-228.
- Recomputed blowdown and Paris cases, the linepack and looping oracles, Barlow, study throughput, boundary coverage, wave-speed bounds, Joukowsky and NPW, capitalization and ethane cases, Clopper–Pearson bounds, Spearman enumeration and donation dates. Replayed the checked-in datum, storage and D.5 appendix oracles. External-data-dependent figures remain pinned-source cases for their owning work orders.
- One read-only Git status ran before I had read the brief. All tracker edits used guarded Beads CLI updates with the required lock timeout.

**Verdict `material`.** The tariff fallback, numerical invariants and scoped witness prerequisites affect implementation and acceptance.
