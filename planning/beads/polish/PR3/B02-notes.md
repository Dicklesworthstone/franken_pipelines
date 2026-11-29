# PR3 B02 polish notes

## 1. Existing beads changed

- BD-032 — Made the completeness check require all six TransformContract fields in §7.4, including input roles and uncertainty dependence.
- BD-038 — Put the production ledger fixture before its downstream CLI wrappers. Preserved the same clock, commitment, disclosure, fallback and estimand cases, with the live resolution example at its registered M1 stage.
- BD-041 — Closed the early work on the compiled verifier, KA runner and production closure check. Retained the positive and edited-oracle cases on the shipped CLI at its downstream stage.
- BD-042 — Made the validator accept the schema's registered `missed` outcome and typed exact-quantity scale. Bound each binary digest to its own manifest role and made the trace equality claim apply to exact replay. Kept the 24-key format, existing V-ids, raw receipt digests and evidence admission rules.
- BD-043 — Assigned the existing service and keyed-recovery fault/control pairs to the controlled library under L7-05. Fixed its BD-099 handoff and staged the toy runner before the shipped gate command. Retained all 12 Ratebase classes, the qualifying controls and the distinct Survey and Prover extensions.
- BD-044 — Used the canonical §6.4 opaque Sim alias in the valid key fixture. Retained the old spelling as a malformed-key case.
- BD-046 — Bound doctor and repair injections to BD-043's preregistered library, trial and control fields and the candidate's durability subject.
- BD-048 — Assigned the existing FIX-PUB-1 binding to the recipe executor. Keep the Ratebase data slice and receipt with BD-096 and the M1/M2 Q-DEC stages with their declared owners.
- BD-053 — Bound exact Keystone DBF and XBRL acceptance to BD-285's existing independent fixtures. The live title already implements BDF7-07. The body retains per-vintage declared entry points, the 2025-01-01 regression, the separately pinned 2025-04-01 Page 520 linkbase and the legacy VFP DBF route.
- BD-281 — Made the foreign-world Sim key syntactically valid, retained malformed parsing separately, and recorded a potentially committed write as indeterminate with a preregistered fault trial. Corrected the downstream handoff to the live BD-102/107 delivery path.
- BD-282 — Made the two SLO logs keep every required probe's disposition and timing breakdown as well as the summaries. Corrected the BD-107 edge description and retained the separate 1,000 and 100 probe receipts.
- BD-284 — Made the Northwest pin close on the compiled BD-041 verifier. Retained acquisition through the real harvester, the byte-edit negative and the later shipped wrapper evidence.
- BD-285 — Made independently reviewed oracle capture runnable before the shipped wrapper and explicitly published the Keystone subset for the decoder and extractor at the same digests.

Reviewed without edit: BD-033–035, BD-036–037, BD-039–040, BD-045, BD-047, BD-049–052, BD-054–057, BD-232, BD-276, BD-283, BD-396 and BD-397.

BDF7-02 and the class-M audit are satisfied on the BD-036 work order. Its short and long acceptance require 268 live codes, exact parity with §7.6, goldens for 625 and 711, and the existing exit mapping. The lead-owned bootstrap table discrepancy is recorded below. BD-053's live title already specifies the per-vintage policy.

## 2. Beads created

Zero. The existing fixture, verifier and integration owners cover the work. `B02-created.jsonl` is empty.

## 3. Edges added

| Dependent | Prerequisite | Required artifact |
|---|---|---|
| BD-046 (fpl-bd-046-k82) | BD-043 (fpl-bd-043-odk) | Preregistered repair fault/control IDs and library contract for the doctor and repair script. BD-281 reaches the same library through BD-046. |
| BD-053 (fpl-bd-053-tyr) | BD-285 (fpl-bd-285-3cpm) | Independently pinned Keystone 2020 DBF and 2021–2025 XBRL goldens. The decoder can use the compiled oracle verifier evidence before the later CLI wrapper is linked. |

## 4. Lead handoff

- Reconcile the formal refusal table under the existing R6 mirror assignment. L7-05's round-6 additions are present in REGISTRIES prose and the §7.6 plan index. The table that the bootstrap linter parses still returns 266, with neither 625 nor 711. Preserve BD-009's dated bootstrap receipt and the 268-code acceptance in BD-018/036.
- L7-05 group 6. BD-043 carries the fault IDs and BD-048 the FIX-PUB-1 executor binding. BD-096 already carries its Ratebase slice and treats proposed Q-RATES-05–07 as pending registry admission. BD-097 carries `gate run --from-record`. Keep BD-232's capture sidecar private pending an owning format and reader contract. Other group 6 registry items belong to the beads that own those surfaces.
- PR2 handoff. BD-131 directly reaches BD-048 and BD-396. BD-132 reaches the common header. BD-097 reaches BD-397 via BD-045. BD-102 and BD-240 bind both GATE-DATA-01 receipts at the shared catalogue digest. The early capture and revalidation paths through BD-232, BD-042 and BD-276 remain live, as do the candidate-only BD-281 and BD-282 acceptance paths. Checks and domain cases for contextual 711, advisory 625, 602/346, C2/C3 attribution and order-qualified refunds remain with the owners identified in PR2 LEAD.
- L7-05 groups 7–8. BD-038 keeps AM-34's descriptive demotion and BD-039 keeps the AM-43 score types and numerical bounds. D-21, D-24 and GATE-GYM-STATREV-01 remain frozen. Form 552 stays dormant under its dataset-scoped key and terms approvals. The keyed adapter remains outside delivery and Ratebase acceptance. Later scoped work follows the named milestone decompositions.

## 5. Design proposals

No new product behavior proposed. The staged tests reuse the plan's §51.5 and §57.7 protocol, the existing registered verbs and the existing fixture and gate writers.

## 6. Plan defects

- §0.8 and §57.3 require working bootstrap parity with §7.6. The current marked refusal table in `planning/draft/REGISTRIES.md` gives 266 rows via `plan_lint.Registry`, even though the round-6 prose names both additions and L7-05 reports the mirror complete. Resolve that one remaining lead-owned table surface.
- §57.3's historical BD-045/046 import cells still place SLO bounds on the producers. §39.12 and §55.3 assign actual reference-host qualification to BD-282. Read the import cells as historical and retain producer smoke plus two candidate-bound measurement receipts.
- §57.7 rule 9's general harness prerequisite remains ambiguous next to its explicit early-log exception in the same paragraph. §51.5 defines the operational split. BD-042 closes on shape and sample, BD-276 validates the six early logs and its sweep, and BD-097 validates all cited logs.
- BDF7-07 resolved the §56.4 taxonomy summary. The plan's current §28.6/§57.3 text preserves the per-vintage entry point and distinct Page 520 pin.

## 7. Verification and verdict

- Scoped checker passed 35/35, with zero failures. All 13 description files match the live export. Both new edges resolve and `br dep cycles` detected zero cycles.
- The full graph checker passed all seven delivery closure checks and the separate Ratebase firewall. Comparing the live graph with the two B02 edges omitted gives the same prerequisite sets for those closures and the independent BD-232 capture. The package-slice projection retained its existing coordination groups. BV was used only in robot modes.
- **material** — 13 existing beads changed, 0 created, 2 prerequisite edges added.
