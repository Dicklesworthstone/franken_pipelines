# PR2 B02 polish notes

Reviewed all 33 assigned live beads, including the six PR1 additions. The baseline checker passed 33 of 33. The changes follow the round-6 plan and L6-01 through L6-07. D-21, D-24 and the statistics review gates retain their frozen rules. Owner-dependent work retains its default until the registered decision, and the M0–M2 additions are schema, test, producer or evidence work.

## 1. Existing beads changed

- BD-033 — BDF-028/106: aligned LegalFact composition and kept synthetic refund arithmetic distinct from order-qualified production payment.
- BD-036 — BDF-027/035/169/171/180 and L-MEANING: registry row shape, existing invalid-log exit, scoped code meanings and regression matrix.
- BD-037 — BDF-023/171: corrected sealed-seed wording and covered the distinct WorldChallenge publication boundaries.
- BD-038 — Restored binding AM-34 effective-count demotion and made the frozen early/final measurement boundaries explicit.
- BD-039 — Kept the frozen AM-43 kernels and prior fixtures while correcting the early-proof versus real-CLI run order.
- BD-040 — Kept the four proof obligations and realistic e2e path while correcting the early-proof versus shipped-CLI run order.
- BD-041 — Named the shared evaluator and kept the independent oracle/store and production link checks distinct.
- BD-042 — BDF-005/023/024/035: ratified the acceptance split, versioned the wire format and specified fail-closed evidence citation.
- BD-044 — BDF-030/031: distinguished pure admission fixtures, shipped-binary receipts and MCP fallback ownership.
- BD-045 — BDF-023/029/073/077: candidate smoke, real SLO handoff, shared production evaluator binding and typed cert lookup.
- BD-046 — BDF-023/029/077: shipped cert provider, negative read proof and candidate-only service versus runner qualification.
- BD-048 — BDF-094: assigned the five declared Q-DEC rows, with their staged recipes and custody rules.
- BD-049 — BDF-033/038: made the catalogue receipt independently consumable and catalogued Form 552 0/1 under the owner default.
- BD-050 — BDF-033/034/037: bound admitted weekly execution to the catalogue cut and verified bootstrap-client handoff evidence.
- BD-051 — BDF-005/036: tied Northwest replay to the reviewed independent vintage oracle and citation-time qualification.
- BD-052 — Preserved the §47.9 no-key eCollection timing feed and separated it from the earliest public-disclosure cutoff.
- BD-053 — BDF-041: made the filing-declared XBRL entry point canonical and kept the frozen census and version-specific fixture separate.
- BD-054 — BDF-042 corrected the nightly-zip and Northwest vintage attribution to the dated §47.7/MOR P04 C5 observation. Kept the fixture and release pin.
- BD-055 — BDF-061/062: added C2/C3 locators, vintage eligibility and the unsupported outcome; retained p.514 and p.518/p.520 input provenance.
- BD-056 — BDF-038/039: added optional Form 552 with two owner conditions and fixed Form 1 versus Form 6 routing.
- BD-232 — BDF-034: required digest-pinned, inventoried HTTPS client execution and fully audited handoff.
- BD-276 — BDF-005/023/035: bound independent early revalidation to the accepted rule-9 staging and citation contract.
- BD-281 — BDF-030: made one same-cut shipped-binary receipt authoritative for both replay consumers.
- BD-282 — BDF-029: ratified every-call sampling and separate candidate-bound CLI and doctor records.
- BD-283 — Kept the independently reviewed governor corpus and aligned its bootstrap handoff negatives with the pinned HTTPS client.
- BD-284 — BDF-036: qualified the independently reviewed Northwest pair and publication intervals before downstream replay.
- BD-285 — BDF-061: extended the independent oracle with C2/C3 source locators, taxonomy and vintage coverage.

Reviewed with no edit: BD-032 (evidence classes and transforms), BD-034 (world/role types and authorization), BD-035 (vintage selectors), BD-043 (mutation library and the existing PR1 lead additions), BD-047 (resolver and owner queue), and BD-057 (quarterly information set and prospective-cut boundary).

## 2. Beads created

- BD-396 (fpl-bd-396-25l9) — BDF-094's bounded M0 Manifold common-header schema, split from the shared-header part of BD-132. BD-048 owns Q-DEC declarations, and BD-131 is the M1 consumer. Existing retrospective writers, scenario valuation, recipe verbs and packet criteria stay in their registered stages.
- BD-397 (fpl-bd-397-nxz6) — BDF-073's shared pure production evaluator in `fpline-registry`. It ships upstream of BD-045 so the production CLI links it without waiting on BD-097, which already depends on BD-045. BD-097 keeps authority writes and evidence admission, and Coupon keeps its independent test-runner role.

## 3. Edges added

| Dependent | Prerequisite | Artifact |
|---|---|---|
| BD-396 (fpl-bd-396-25l9) | BD-032 (fpl-bd-032-fqv) | Typed claim and evidence state for the shared header |
| BD-396 (fpl-bd-396-25l9) | BD-042 (fpl-bd-042-c2s) | Versioned end-to-end evidence format and harness |
| BD-397 (fpl-bd-397-nxz6) | BD-018 (fpl-bd-018-5jv) | Authored registry and existing BD-017 loader |
| BD-045 (fpl-bd-045-q8j) | BD-397 (fpl-bd-397-nxz6) | Production evaluator link |

The existing BD-396 → BD-042 → BD-020 → BD-017 → BD-013 path covers its substrate format kit. BD-097 reaches BD-397 through BD-045. Existing paths also cover BD-107 → BD-102 → BD-281, direct BD-107 → BD-276/282, and BD-082/086 → BD-055 through BD-077/085. The live graph at verification already has BD-102 → BD-308, BD-239 → BD-308 and BD-241 → BD-239 → BD-308. The B02 edit did not add those edges.

## 4. Proposals and cross-batch handoff

- **BDF-094.** Add BD-131 → BD-048 and BD-131 → BD-396, and BD-132 → BD-396. Name both artifacts in BD-131. In BD-132 reference BD-396 (fpl-bd-396-25l9) as the shared header producer and retain its later implementation and verification. These cross-batch edits need the owning workers or lead. The two M0 producers remain independently runnable.
- **BDF-073.** BD-097 should explicitly consume BD-397's pure evaluator via BD-045 and retain its candidate binding, eligible-evidence assembly, registration, role/visibility and writer obligations. BD-102/107 should compare the same pinned catalogue and eligible stage subjects, with the production link-boundary checks. The graph already supplies the dependency.
- **BDF-033.** Bind both typed stage receipts in BD-102/240 at one catalogue digest. BD-102 reaches BD-050 through BD-066 → BD-063 and then reaches BD-049; BD-240 directly reaches BD-049 and reaches BD-050 through BD-076 → BD-060. These real prerequisites are already reachable. If direct artifact edges are required on the consumers, add BD-102 → BD-049, BD-102 → BD-050 and BD-240 → BD-050 with the corresponding body entries. Use the exact stage keys `GATE-DATA-01/M0/catalogue` and `GATE-DATA-01/M0/linkcheck.weekly`.
- **BDF-029/030/035/077.** Align BD-097/102/107/239/241/304/308 with the assigned acceptance roles. BD-107 consumes both separate BD-282 records and the shared BD-281 cut via BD-102. BD-097 rejects invalid test evidence, BD-304 proves the stage remains missing, BD-308 supplies shipped replay classes/handlers, and BD-102 checks eligible and denied `cert show` on the candidate. Existing transitive restore/witness edges cover the named scopes. Stage-B real-binary examples for BD-032 through BD-037 belong in the existing BD-102 work when their registered handlers exist.
- **BDF-061/062/106.** BD-082/086 must withhold any attribution depending on unavailable C2/C3 concepts. BD-084/300 already own the p.518/p.520 diagnostic. Keep unsupported construction and capacity claims typed. BD-142 and BD-189 need the two independent negative cases for missing governing order or missing independently qualified day count/due trigger/calendar, retaining exposure until a qualified cut. BD-033 supplies the synthetic/base-domain fixtures. The existing BD-285 independent oracle and its new C2/C3 coverage serve BDF-061 without a second oracle producer.
- **BDF-169/171/180.** BD-189/256/258 exercise decidable pre-valuation 711 separately from contextual post-episode conduct. BD-254 uses the 602/346 recipient-versus-naming checks. BD-250 uses the 602/611/411/305/625 matrix with verified-protocol or new prospective recovery and the synthetic default. Any new M3+ program implementation/test subdivision remains at its milestone planning round under L6-06.
- **Prior-round work.** BD-045 → BD-019 and BD-055 → BD-051 already landed. Retain BD-051 → BD-284 and the existing BD-052 → BD-042. Early capture runs independently of the gate writer, with log eligibility checked at acceptance or citation. BD-011's existing SBOM responsibility includes the pinned external HTTPS client. Maintain BD-103's production-profile negative for the BD-283 test CA.
- **Tracker titles.** BD-036's title still quotes `{code, what, fix}`; BD-053's title still quotes a universal 2025-01-01 entry point; BD-056's title enumerates the original datasets without its owner-gated extension. Their descriptions and short fields reflect the operative requirements. Route retitles to the lead under the round rules.

## 5. Design proposals

- [DESIGN, proposed at polish PR2] BD-396 uses a neutral shared schema module over the existing substrate types and codec conventions, with a qualified M1 packet consumer. The plan specifies the header and stage and leaves module placement open.
- [DESIGN, proposed at polish PR2] BD-397 evaluates immutable, typed snapshots and keeps admission and writes with BD-097. This implements the shared evaluator while preserving the week-one capture path and avoiding an evaluator/CLI cycle.
- Stage the inherited BD-039 and BD-040 proof suites as early production-kernel runs with their real CLI reruns under BD-276, after its existing BD-097 prerequisite. Preserve the separate kernel and shipped-binary identities, fixtures and denominators.

## 6. Plan defects and open ownership

- §56.4 still describes WP-07 as reading XBRL with “the 2025 taxonomy,” while §57.3 BD-053 requires each vintage's declared entry point and §28.6 records 2026-04-01 for the 2026 filing year. Align the summary with the per-vintage contract. Keep the KA-RB-04 frozen 2025-04-01 Page 520 linkbase and the older regression fixture separate.
- §57.3's import snapshot still lists the SLO timing bounds in the BD-045/046 acceptance column even though §39.12 and §55.3 assign reference-host qualification to BD-282. The live bodies follow the active stage rules. If the import column is retained as historical evidence, mark that distinction where the acceptance column is read.
- §57.7 rule 9 first says every test bead depends on BD-042 and then assigns an early-log exception through BD-276. Explicitly scope the opening sentence to the eligible downstream tests. Its current specific exception and §51.5/§51.10 govern the batch.
- BD-232's existing `fpline.capturelog/1` sidecar is an internal takeover artifact under a PR1 implementation proposal. If it becomes a product durable format, it needs an owning §39 entry and readers under L6-05. The emitted test evidence uses registered FMT-TESTLOG-1.
- The §26.13/§55.3 schema child and recipe split now have B02 producers. The M1 consumer and original BD-132 body need the cross-batch work listed above. Form 2 pp.111–113 expansion and any unsupported construction promotion require source and qualification evidence at the owning bead.

## 7. Verification and verdict

- Scoped checker: **35/35 clean**, including both new beads and all six PR1 additions. No checker failures.
- All 29 written bodies match the live `br` export byte-for-byte and have acceptance and notes fields. Graph check and `br dep cycles` found no cycles. All seven delivery closures and the separate Ratebase closure passed the firewall checks.
- **material** — 27 existing beads changed, 2 created, 4 prerequisite edges added.
