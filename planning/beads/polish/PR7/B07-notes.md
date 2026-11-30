# PR7 B07 polish

Reviewed 34 assigned work orders, including the eight previously created B07 beads. The PR6 creation manifest was empty. Checked the live work orders against the R10 B07 action table, the R6–R10 rulings, the assembled plan, the §0.8 binding files and prior B07 handoffs. The four binding-file digests match §0.8.

## 1. Beads changed

| Plan id | Change and reason |
|---|---|
| BD-160 | Scoped the 103 DST negative to an actual-hours rule so the pinned fixed-24 tariff still passes its own basis. Aligned exact equality logging with BD-042 and corrected a D-08 quotation. |
| BD-161 | Defined the `eq` and `tol` log cases explicitly so exact liquid settlements and registered money tolerances use the appropriate BD-042 fields. |
| BD-163 | Aligned the example, short acceptance and notes with BDF10-39. The sealed root uses `seed.kind = commitment`, and the moment and golden runs retain their reproducible lab seed. |
| BD-171 | Aligned the custody control and notes with BDF10-39. Actor output retains only the published commitment for seed material. The tagged test-log field carries it as `seed.value`. Preserved the PR6 lead’s independent Q-FA-01/03/04 replay. |
| BD-172 | Replaced an unregistered wire gate tag in the synthetic COS runner and specified the tagged sealed seed. The $1 test, pinned independent oracle, adverse controls and required M1 receipt remain. Section 6 records the missing selector. |
| BD-174 | Made AM-43’s two-sided certified-error comparison explicit and matched the FINAL D-22 quote. Retained the complete M1 class-`record` T1 result and all later rank consequences. |
| BD-175 | Scoped standalone token measurement logs and identified the missing M1 selector without assigning the publication-stage selector to the budget receipt. Preserved both exact break-evens, retry-inclusive spend and the M2 ranking minimum. |
| BD-178 | Named the M1 transport receipt being served and retained workbench/adapter boundaries. Bound the generated hazard metadata and entitled/denied replay to the existing 221 rule, with the keyless and keyed Hub routes kept separate. |
| BD-180 | Clarified the single tagged `seed` field for sealed and fixture runs. Fixture identity remains a separate input digest. |
| BD-183 | Required the exact class-`pass` M1 transport receipt on the M1 cut, including the full shipped roster, BD-113/114 evidence or exercised registered fallback, and KA-SUB-18. Distinguished the M0 CLI baseline, pinned per-case manifest fields and checks using BD-105’s schema, and added the generated hazard 221 replay. Retained separate domain and question-coverage receipts. |
| BD-184 | Required BD-183’s exact transport receipt with KA-SUB-18 at the M1 cut and tested wrong-stage, wrong-cut, failed and incomplete substitutions. Restored complete evidence, closed title and no failed required `ClosePolicy` component in the close row. Preserved both NGPL years, the 12-case scope and both KA-RB-GAS denominators. Added AM-43 to the M1 toy scorer receipt summary. |
| BD-817 | Pinned the AM-43 error-overlap negative to numerical inputs and an independently calculable lower gap. The toy stage remains class `record`. BD-176 owns the exploit battery and BD-193 retains the separate M2 scope. |

### R10 and PR6 checks

- L10-07/BDF10-18 matches §§44.7, 52.3 and 55.4. BD-102’s class-`pass` M0 CLI baseline and BD-183’s class-`pass` M1 transport receipt have distinct selectors and candidate cuts. BD-178 supplies its existing workbench and adapter witnesses.
- L10-09/BDF10-51 matches §44.3 and REGISTRIES §2.2. The hazard metadata and its eligible/denied examples cover 221. The existing sealed-law authorization test stays with its authorization boundary.
- BDF10-21/25/26 match §§19.8.6, 52.3, 52.5 C-33 and 55.4. A covered KA-RB-GAS mismatch fails. An unsupported comparison alone is `undecidable`. BD-432 is the independent diff witness with BD-152 serving the crossing fixture. BD-135 follows BD-111’s watch core and already reaches BD-312, while its filing path excludes BD-152 and BD-432. T-2’s ≥1-of-4 “would cite” is reported outside M1 acceptance. GATE-DEC-01 retains its independent ≥1-of-2 decision-changing threshold and two reader classes.
- BDF10-29 matches §§36.2, 46.3, 47.9, 52.5 C-27, 53.1 and 54.2–54.3. BD-163/164/178/183/184 preserve the keyless posted §284.13(c) index and each route’s terms. Dataset 34 retains refusal 342 under the key default. The archive remains a separate owner-gated input.
- BDF10-31 matches §§39.6, 52.3 and 55.4. Physical discrepancy opens a case, and physical and tracker discrepancies each block only under their cited required-component rule. The title and evidence requirements apply to every close.
- BDF10-34/35/36 match §§10, 37.5, 51.10, 52.3, 53.1, 55.4–55.5 and E.12. The exact pre-retry comparisons remain 500,000,000/41,472 and 500,000,000/27,648, with approximate token displays and charged retries included once in total spend. M1 T1 records pass, kill or unqualified in full and grants no rank. The M1 toy score receipt applies AM-43 without changing the M2 scorer or D-21/D-24.
- BDF10-44 matches §§12.15, 41, 42.3 and 55.6. BD-169 already specifies the isolated std-only, explicitly unqualified M1 EOS attempt. M3 owns the GATE-EOS-NIST claim qualification. BD-170’s spike stays outside M0–M2 delivery and feeds BD-205’s M3 scope.
- BDF10-39 matches §§39 and 57.2 and the BD-042 v1 schema. Reviewed each work order’s body and short fields. Retained the existing descriptions that already identify the scorer commitment as the value of the tagged `seed` field, and retained scorer custody and commitment fields on the other record types.

## 2. Beads created

None. BD-105 owns the shared scenario manifest schema, and the remaining implementation and test work has owners. BD-1056 through BD-1067 are unused. The creation manifest is empty.

## 3. Edges added

| Child | Prerequisite | Evidence |
|---|---|---|
| BD-183 (fpl-bd-183-66z8) | BD-105 (fpl-bd-105-8xw) | §52.3 GATE-COUP-03 and BDF-082 require the same versioned `registries/gate_scenarios.toml` schema. BD-105 establishes it and BD-183 applies it to its own M1 cases. The producer was unreachable from BD-183. |

The edge adds only BD-105 to BD-183’s transitive prerequisites. The seven delivery closure sets and independent Ratebase release closure are identical with and without the edge.

## 4. Proposals for the lead

- Resolve the two M1 registry-selector gaps in section 6 before candidate registration. The BD-172 synthetic COS and BD-175 token-budget tests remain in scope. Their standalone logs use the existing BD-042 form for steps without a registered gate.
- Retain the PR6 lead’s BD-141 disposition. The redundant direct BD-184 edge is already gone. BD-184 → BD-183 → BD-564 → BD-141 still reaches the shipped ladder handler. The optional GATE-CAP-01 pilot and NBPL fixture retain their scope, BD-140’s GATE-CAP-02 remains separate and the keyless public CapacityRight deliverable stays in M1.
- Retain the L8-04 no-split ruling for BD-171 and §42.3’s independent-kernel decision on BD-162 → BD-160. Keep the declined BD-165 → BD-126 and BD-564 → BD-165 edges. Defer BD-193 → BD-817 to M2 decomposition if BD-193 consumes the M1 toy oracle digest.
- P-B07-183 is satisfied in plan space. All 64 named planned producer and schema/adapter references are reachable. BD-113, BD-114 and BD-564 remain explicit witnesses, and BD-152 remains on BD-184’s independent wall path. The installed roster and example join stays a candidate-time test. P-B07-241 is already satisfied in the work order by the two pinned `m1-restore-licensed-price-tape.v1.json` manifests, with the absent execution attachment only in the stripped variant.

## 5. Design proposals

None. The exact AM-43 fixture comes from the binding audit. The existing synthetic licensed-artifact fixture remains as recorded.

## 6. Plan defects

1. **§55.4 BD-172 synthetic COS known answer.** The M1 table requires the $1 comparison, but §52.3 provides no gate ID or required stage selector for this standalone known answer. The old `synthetic-cos-ka` log tag is outside BD-042’s registered gate namespace. §51.10 requires an explicit selector and acceptance class for candidate admission. Assign and mirror those in the plan and registry. D-11’s real-data COS gates have separate subjects.
2. **§55.4 BD-175 token envelope versus §52.3 KILL-RLPIPE.** §55.4 names the M1 OPEN-018 measurement under the publication gate’s name. In §52.3 the KILL-RLPIPE row is a first-ranking publication gate with BD-228 as producer and has no M1 measurement selector. The M1 budget record needs a distinct registered selector in the milestone view. OPEN-018, the class-`record` budget disposition and both exact boundaries remain.
3. **§44.7 GATE-CLOSE-01 summary.** The summary still only describes the required-component discrepancy block. §39.6 and the R10-corrected §52.3/§55.4 rows always require complete evidence and closed title as well. Align the local summary with the controlling rows and preserve the tracker rule.
4. **Historical import text.** §57.4 preserves the older BD-169/170 wording under BDF10-37/38 and L6-06. Current source and live bead rules govern the unqualified EOS attempt and the exclusion of the leaf spike from M0–M2. The assembled import row’s BD-184 → BD-141 edge is historical after the PR6 lead resolution. The prior PR6 token arithmetic, T1 class, scorer scope and seed wire defects are corrected in the current plan.

## 7. Verdict

**material**. Changed 12 existing beads, created zero and added one prerequisite. The scoped checker passed 34/34 with zero failures before and after. Live description checks matched all 12 saved bodies, and all 337 direct B07 prerequisite/downstream references resolve in both namespaces. All five requested BV robot views ran. The full tracker snapshot had 363 rows and 1,557 blocking edges with zero cycles. All seven delivery firewalls and the independent Ratebase release fence passed.

Recomputed EPSQ and DST, allocation closure, quality-bank sulfur and settlement, linefill volumes, WLS, B31G/DNV, Barlow and PIR, the closed-form alarm thresholds and detectable sizes, EOS Z consistency, Kendall W, the retry/cap comparisons, the finite proper-score and AM-43 fixtures and the Gaussian E-WIDE CRPS. The pinned C-15 and A-01 planning scripts also reproduced their right-spell and close-policy examples. Independent source-byte fixtures and shipped candidate runs remain implementation obligations. This was a planning and tracker check.
