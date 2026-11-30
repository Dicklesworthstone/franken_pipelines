# PR7 B01 bead polish

Reviewed all 35 assigned work orders against the post-R10 assembled plan, the §0.8 binding fragments, the R6–R10 rulings, the B01 action table and the carry-forward from PR6. All four binding-file SHA-256 digests match §0.8. The checker found zero baseline failures.

## 1. Beads changed

Thirty-three bodies had the same FMT-TESTLOG-1 synopsis. Each now uses a distinct `decision`, `observed` and `verdict`, the BD-042 input and nullable outcome fields, and a single tagged `seed` with the published commitment as its sealed-run value. The change preserves the original log steps, fixtures, outcome evidence, refusal and fault details, CAS references and early-log validation.

- **BD-001** — Corrected the workspace and licence-roster evidence shape. Retained the owner decision on question (b), roster-scope controls and FD-RUST-00.
- **BD-002** — Corrected the budget and contract test logs. All 75 crate rows match §42.3, including the isolated, unqualified M1 EOS attempt and the M3 claim gate (BDF10-44).
- **BD-003** — Corrected the profile and scope test logs. Retained the 80%, 100% and 115% boundary cases and resolved-closure denials.
- **BD-004** — Corrected the dependency and licence control logs. Retained isolated builds and the separate runtime-identity controls.
- **BD-005** — Corrected the foundation pin and Cx evidence shape. Retained the checksum, exact revision and fallback rules.
- **BD-006** — Corrected name and lift evidence and named BD-102's `GATE-VERBS-01/M0/cli` witness.
- **BD-007** — Corrected the hard-false and claims logs. Retained the ten flags, 30 seeded cases and static witness.
- **BD-008** — Corrected the CI and ADR evidence shape. Retained the four platform/profile tuples and all eight lead ADRs.
- **BD-009** — Corrected the lint evidence and recorded the authored OPEN handoff, scoped CLI and transport references, and the deferred generated hazard 221 comparison. Pinned the post-R10 plan and bootstrap together. Kept the post-R9 and earlier pins and the five-finding historical negative.
- **BD-010** — Corrected the seeded scope evidence shape, retaining the 23/23 detection requirement and candidate-bound `GATE-SCOPE-01/M0/profiles` pack.
- **BD-011** — Corrected the security scaffold evidence shape. The bootstrap-client inventory row remains planned until BD-232 publishes the capture and BD-103 verifies the candidate.
- **BD-012** — Corrected the exact/hash/det evidence shape. Retained rider-free S0, WorldId ownership and the determinism constraints.
- **BD-013** — Corrected the codec evidence shape. The existing log golden exercises tagged `commitment` and the legacy-shaped mutation is rejected at the wire boundary. BD-042 owns semantic verification and scorer custody stays in `fpline-scored`.
- **BD-014** — Corrected the unit evidence shape, added the missing `CalendarDay` and oil-month cases, and named the full M1 TimeBasis handoff. Checked associativity over representable i128 intermediates and added the overflowing grouping counterexample. Preserved 180, 103 and 186 on their respective operations.
- **BD-015** — Corrected the Money evidence and the blanket 182 expectation. The e2e script tests 182 for currency, FX and price-denominator failures, and checks overflow, wire-admission and compile failure under their own contracts.
- **BD-016** — Corrected clock evidence. Distinguished the exact 23-hour EPSQ reference from its whole-Dth display. The clock API owns elapsed hours and the gas-day span. BD-160 owns the EPSQ calculation and applicable rounding.
- **BD-017** — Corrected the registry-loader evidence shape. Retained the seven fixtures and six distinct tolerance rows.
- **BD-018** — Corrected registry compilation evidence. Recorded all eight ratified key/producer/class tuples and exact parity mutations, including the M2 public `record` class. Verified authored registry views, moved the OPEN replay to the live BD-421 → BD-047 handoff, and specified hazard 221 with 601 confined to sealed-data authorization. Pinned the post-R10 bootstrap comparison and preserved two historical comparison pairs.
- **BD-019** — Corrected the wording evidence shape. Retained the independent 300-pair oracle and the context-specific 307/618 controls.
- **BD-020** — Corrected the envelope test logs. Retained the golden witness as one of three candidate-bound hard-false receipts.
- **BD-021** — Corrected integrated units evidence and restored the §38.11 registered-exemption rule to the gate assertion. Kept the combined TimeBasis fixture roster at M1 under BD-139.
- **BD-022** — Corrected the runtime and admission evidence shape. Retained isolated INT-AS-001 and the durable publication witness.
- **BD-023** — Corrected ledger and recovery evidence. Retained candidate-only persistence, distinct F2 outcomes and reviewed repair.
- **BD-024** — Corrected CAS evidence. Retained root-last and flush ordering, old-anchor reachability and the OB-SEAL journal ownership.
- **BD-025** — Corrected projection evidence. Retained separate GATE-STORE-01 K and F receipts by profile and rebuild from log and CAS.
- **BD-026** — Corrected anchor replay evidence and aligned the scope and body acceptance with the existing three CELL-DEC cuts and the short acceptance field. BD-310 handles stop/resume and BD-108 handles final continue.
- **BD-027** — Corrected diff evidence. Retained scoped anchor handling, the suffix algebra, pinned continuations and the first-page latency scope.
- **BD-028** — Corrected obligation evidence. Retained the exclusive 11:30 CCT cutoff, update calendar and per-cycle OAC clocks.
- **BD-029** — Corrected deterministic lab evidence. Retained the two independently checked alternate interleavings, all 1,000 seeds and fail-closed oracle checks.
- **BD-030** — Corrected the 30-day as-of replay evidence. Retained the early-posting, issuer-revision and persistence-null controls and separate 1-day lead and 58-day target age.
- **BD-031** — Corrected fault evidence. Retained the registered M0 candidate rehearsal, its exact backend subject and the independent M1 support path.
- **BD-264** — Corrected corpus validation evidence and matched the §52.3 quoted failure response, “Renders blocked”.
- **BD-265** — Corrected clock-oracle evidence and matched “Per-tariff clock rows only” to §52.3. Retained independent tariff, Order 809 and pinned offline IANA custody.
- **BD-385** — Split the renderer consumer references between BD-018's authored views and BD-421's complete OPEN replay. Kept fixtures for all four families and made renderer diagnostic versus product refusal encoding explicit.

**Retained after review.** BD-384 already specifies typed decisions, missing or inapplicable calendars, versioned sources, before/after anchors and separate D + 3 and month-end controls. Its independently pinned fixture handoff still reaches BD-160 and BD-456.

## 2. Beads created

Zero. Existing owners and test beads cover the actions. The creation manifest is empty.

## 3. Edges added

Zero. The prescribed BD-421 (`fpl-bd-421-bp7e`) → BD-047 (`fpl-bd-047-rdx`) edge was applied by B02 and verified live before the B01 handoff moved. BD-421 also reaches BD-018 and BD-385. All 249 direct blocking endpoint references incident to B01 are present by plan and br id across the 35 descriptions, counting both endpoints for intra-batch edges.

## 4. Proposals for the lead

- Retain the B01 enrichment dispositions. BD-276 replays and registers the four early test witnesses under §57.7 rule 9. BD-264 freezes the 300 banned and 300 allowed denominator. BD-139 owns the later TimeBasis stage. BD-310 and BD-108 split M0 CELL-DEC and BD-123 owns the M1 fallback freeze. BD-028 already depends on BD-016. OPEN-SUB-13 keeps M0 candidate-only until matched independent qualification and a support ADR exist.
- Retain the PR6 BD-011 bootstrap disposition and the package-projection approach. The live graph contains one additional root, a closed policy canary without a plan id. It stays outside the product and acceptance closures.
- Check the generated stage, OPEN and hazard mirrors when their producers land under L10-11. The Markdown hazard row mirrors 221 today. The generated hazard metadata check has a declared owner and fixture plan. This pass checked the declaration and mirror text.

## 5. Design proposed at polish PR7

No new product design, stage identity, refusal code, verb or qualification policy. The extra test operands and mutations exercise the ratified contract.

## 6. Plan defects found

- **§52.3 GATE-CORE-12 summary versus stage table.** The aggregate row still says “class pending lead ruling” for the M2 public witness. The stage row and L10-11 specify `record`. BD-018 authors the ratified class. Synchronize the aggregate row.
- **§§16.3.1, 16.9 and 52.3 KA-CAP-03 numerical precision.** §16.9 calls every result exact, while the cited C-03 script rounds rate/profile display values to three decimals. For example, the 23-hour total is 2,875/3 Dth and the 24-hour profile is 1,250/3 Dth/h. Identify the canonical encoded scale or rounding stage and label the rounded displays, so the gate can compare an independently computed exact quantity with an explicitly staged representation.
- **§57.3 historical import wording.** BD-018's row still says 266 refusals, BD-023's refers to a supported list for M0, and BD-026's describes only stop/continue under BD-108. The live contracts are 272, candidate-only persistence and the separate stop/resume/continue cuts. BD-020's earlier wording also predates the three `pass` stages. Preserve the import history and point implementers to the current owning rows.

PR6's authored OPEN ownership defect is resolved by §0.7 rule 7, §0.9, L10-02 and the live cross-batch handoff.

## 7. Verdict and verification

**material.** Corrected wire conformance, stage and refusal metadata, pre-freeze ownership, and exact fixture expectations.

- **Checker and artifacts.** Before and after, `beads_check.py` returned 35/35 clean. All 34 saved bodies match the export and live tracker. Four beads have corresponding short-field edits. Titles, statuses, types, priorities, labels and dependencies for B01 match intake.
- **Graph.** The export has 363 issues, 1,557 blocking edges and zero cycles. The seven delivery closures contain 124, 236, 285, 302, 312, 314 and 319 prerequisites. BD-240 contains 93. All eight firewalls pass. BD-090, BD-384 and BD-816 remain outside M0 and Ratebase and inside M1. M3–M6 each have exactly BD-145, BD-196 and BD-214 from WP-18. All five BV robot views returned successfully.
- **Package coordination.** The projection has 61 slices and 249 distinct cross-package edges with WP-30 excluded. Its cyclic groups are M0 WP-05/07, M0 WP-09/11/12/15, M1 WP-02/03/04/12/14/15/16/17/19/20, M2 WP-20/21 and M3 WP-22/24. The live scheduling graph remains acyclic.
- **Registry and arithmetic.** The 75 budget rows match §42.3 byte for byte. Their total is 653 kLOC, the 31 M0 first-ship rows sum to 290 kLOC, and the 1.15× ceiling is 750,950 LOC. Compared all 272 canonical refusal code/name pairs and found zero mismatches. The plan linter reports zero errors and ten warning records. Recomputed the pressure rebase, exact psi and barrel constants, Dth and temperature values, TimeBasis proration and recall, oil calendar totals, CRC32C `0xE3069283`, i128 key ordering and the 6/300 wording false-positive ceiling. Checked USD/CAD amounts, rounding and allocation against the pinned vectors.
- **Calendar and replay arithmetic.** Recomputed all ten 2026–2030 DST exceptions and UTC endpoints, the 109,938-day civil range, filing dates and weekdays, spring/fall D + 3 cutoffs (16:30Z and 17:30Z), the 2027-05-17 tenth business day, the 31-day pin-expiry fixture and the 1- and 58-day forecast endpoints. Host tzdata served the arithmetic cross-check. BD-265 supplies the pinned implementation oracle.
- **Execution scope.** This was a planning review. One read-only `git status --short` ran during initial intake before the command restriction was read. The subsequent work used the brief's tooling and scope.
