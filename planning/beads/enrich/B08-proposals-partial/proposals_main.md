### P-B08-192-01 · split-epic · BD-192 (fpl-bd-192-bafa)
- **Proposal.** Decompose BD-192 at M2's planning round into:
  1. *All-filer oil eTariff capture and frozen pre-rollover inventory (2027 vintage)*. Type: task (WP-11 with WP-09). Depends on: BD-063, BD-079. Acceptance: every oil index filer in the eTariff snapshot is captured with status histories; the inventory of indexed movements active immediately before rollover is frozen with its digest before any 2027 filing is joined; missing filers are counted. Gate: none (an input).
  2. *Two-way filing join and new-entrant tracker*. Type: task. Depends on: child 1. Acceptance: every filing is matched to an inventory movement or listed as a new entrant; unresolved joins are counted and reported.
  3. *2027 classification, deltas and conditional exposure*. Type: task. Depends on: child 2, BD-079. Acceptance: the seven movement classes; upper and lower deltas; grandfathering; next dated event; exposure only where a same-scope billing determinant is evidenced.
  4. *[KA] the M2 four-case audit fixture* (an eligible unchanged movement, a required decrease with no filing, an alternate-basis movement, an unresolved join). Type: test [KA]. Depends on: child 3, BD-042. Acceptance: exact expected classes; detailed logging.
  5. *[e2e] the July 2027 audit run and internal report*. Type: test [e2e]. Depends on: children 1–4, BD-042. Acceptance: 0.01¢/bbl comparison on every filed ceiling, screens apart from dispositions, wording lint clean, `gtr_` written.
- **Grounding.** §19.8.5 (the population inventory and the M2 fixture); §19.8.10 (the M2 deliverable); §57.5 ("decomposed at its milestone's planning round").
- **Why.** BD-063 captures eTariff for seven named systems only. An all-filer audit needs a wider capture, and the fixture needs an owning test bead.

### P-B08-192-02 · plan-defect · BD-192 (fpl-bd-192-bafa)
- **Proposal.** Add a §55.5 acceptance row and a `gates.toml` stage for the July 2027 audit, for example a KA-RB-02 M2 stage or a new id. Give it class `pass` for the 0.01¢/bbl arithmetic and the fixture, and record the audit findings whatever they show. [DESIGN, proposed at enrichment]
- **Grounding.** §55.5's acceptance table lists no row for BD-192, but BD-204 depends on it and §19.8.10 names "a published internal audit" as M2 acceptance.
- **Why.** `fpline gate check --milestone M2` can only evaluate registered stages, so without a row BD-204 has no eligible record to cite for BD-192.

### P-B08-194-01 · split-epic · BD-194 (fpl-bd-194-zg2z)
- **Proposal.** Decompose BD-194 at M2's planning round into:
  1. *Select and freeze the auditable packet*. Type: task (WP-14). Depends on: BD-131. Acceptance: the packet is chosen from BD-131's set by a rule recorded before freeze; its anchor and expected state roots are recorded.
  2. *Reader-kit manifest builder* (URL, sha256, size, media type, locator and expected roots per `RawObject`; no bytes). Type: task. Depends on: child 1. Acceptance: canonical JSON round-trips byte-identically, and every object the packet depends on is listed.
  3. *Public unnamed renderer and locator leak scan*. Type: task. Depends on: child 1. Acceptance: no name, CID, OPID, docket or tariff number or locator in the public render; identifying values only in aggregate.
  4. *[e2e] Clean-machine reader replay*. Type: test [e2e]. Depends on: children 2 and 3, BD-106, BD-042. Acceptance: every state root reproduced from the reader's own downloads; a seeded byte change fails with FPLINE-REF-614; detailed logging.
- **Grounding.** §55.5 ("Public packet" row); §57.5 BD-194 row; §39.8 FMT-ANCHOR-1; §54 OPEN-NAMING-PUBLIC.
- **Why.** The acceptance needs a clean-machine replay as a separate test, and the leak scan guards the naming default.

### P-B08-194-02 · design-at-enrichment · BD-194 (fpl-bd-194-zg2z)
- **Proposal.** The plan gives the kit's content (URLs, sha256 digests, locators, expected state roots) but not a file format. The enrichment proposes a canonical JSON `kit/<pkt_>/manifest.json`, kept as named internal material, whose digest is recorded in the `gtr_`. The plan also gives no rationale for "no filing bytes in the repository". The enrichment reads it as independence of the bytes (the reader fetches from the source). Both are marked [DESIGN, proposed at enrichment] in the body.
- **Grounding.** §57.5 BD-194 row; §57.2 "Why"; BD-106.
- **Why.** An implementer needs a concrete format, and the polishing round should confirm or replace it.

### P-B08-195-01 · split-epic · BD-195 (fpl-bd-195-7sed)
- **Proposal.** Decompose BD-195 at M2's planning round into:
  1. *Public section producers B1–B9 for Form 2 majors and Form 6 Page 700 filers*. Type: task (WP-20). Depends on: BD-173, BD-131. Acceptance: every section's cells cite their facts and carry their knowledge state, and B9 lists every non-known cell another section needs.
  2. *[KA] GATE-CBR-01 regeneration*. Type: test [KA]. Depends on: child 1, BD-042. Acceptance: byte-identical regeneration at a fixed anchor for the full filer set; no uncited number. Gate: GATE-CBR-01 (M2 stage).
  3. *[fault] GATE-CBR-02 transcript comparison and truth-handle refusal on the M1 gym brief*. Type: test [fault]. Depends on: BD-173, BD-042. Acceptance: 0 transcript differences; FPLINE-REF-610 on truth handles; a seeded ordinal leak is caught. Gate: GATE-CBR-02.
  4. *GATE-CBR-03 reader review record*. Type: task. Depends on: child 1. Acceptance: ≥ 2 `rdt_` reader classes × 5 briefs, recorded whatever the result. Gate: GATE-CBR-03 (`record`).
  5. *[e2e] public brief suite*. Type: test [e2e]. Depends on: children 1–4, BD-042.
- **Grounding.** §44.3 (CompanyBrief); §52.3 GATE-CBR-01..03; §55.5; §57.5.
- **Why.** The three gates have different kinds (K, K, R) and different fixtures, so each needs its own producer.

### P-B08-195-02 · wrong-edge (missing) · BD-195 (fpl-bd-195-7sed) → BD-199 (fpl-bd-199-xhxg)
- **Proposal.** Either add BD-195 → BD-199, so that B6 (public integrity evidence, §21.13) has its producer, or state in the BD-195 decomposition that B6 cells render `unknown` or `not_observable` (listed in B9) until BD-199's profile ships. Do not change the graph in this pass.
- **Grounding.** §44.3 lists B6 as "public integrity evidence (§21.13)"; §21 says the profile *is* CompanyBrief section B6. BD-195 depends only on BD-173 and BD-131.
- **Why.** GATE-CBR-01 forbids uncited numbers, so without the edge B6 can only show states.

### P-B08-195-03 · plan-defect · BD-173 note (§57.4)
- **Proposal.** Correct §57.4 BD-173's note, "Public-company briefs (GATE-CBR-01..03) follow at M2 (BD-194)", to read BD-195.
- **Grounding.** §57.5: BD-195 owns GATE-CBR-01..03; BD-194 is the auditable packet.
- **Why.** The cross-reference is wrong and would mislead whoever decomposes the M2 work.

### P-B08-195-04 · plan-defect · BD-195 (fpl-bd-195-7sed)
- **Proposal.** Reconcile "pass the forbidden-token test" (§55.5 and the §57.5 BD-195 acceptance) with §44.3 and §52.3. Those sections make forbidden tokens a smoke check inside GATE-CBR-02, on gym briefs, and make the binding check GATE-GYM-OBS-01's normalized-transcript comparison. Either define a forbidden-token list for *public* briefs (for example identifying tokens under the naming default) or restate the acceptance as GATE-CBR-02's transcript comparison.
- **Grounding.** §44.3 CompanyBrief row; §52.3 GATE-CBR-02; §35 (the weakness of mining's forbidden-token test, MOR C029).
- **Why.** Read literally, the acceptance could be met by the weaker check alone.

### P-B08-196-01 · split-epic · BD-196 (fpl-bd-196-jpy)
- **Proposal.** Decompose BD-196 at M2's planning round into:
  1. *`fpline-fa-conformance` satellite scaffold and FA reachability/pin probe*. Type: task (WP-18). Depends on: BD-145. Acceptance: its own Cargo.lock; the probe reports reachable or NOT-RUN `fa_unreachable` with the observed pins.
  2. *FA-ACC-01..13 runner (MP §21.3.7, money-only legs)*. Type: test [fault]. Depends on: child 1, BD-042. Acceptance: every row executed when reachable; exit codes 6 and 8, FA-REF-010 and FA-REF-018 asserted; 1,000 LabRuntime seeds for the kill-between-dry-run-and-commit row.
  3. *FA-ACC-PL-14..19 pipeline rows* (charts, reason codes, Workpaper replay, 50-episode differential, scale probe, ambiguous commits). Type: test [KA]/[fault]. Depends on: child 1, BD-090, BD-042.
  4. *Trigger records for GATE-FA-01, KILL-FA-SCALE and KILL-FA-FIT*. Type: task. Depends on: children 2 and 3. Acceptance: records readable by BD-214; unreachable recorded as unavailable.
  5. *[e2e] harness suite*. Type: test [e2e]. Depends on: children 1–4, BD-042.
- **Grounding.** §25.5.4; §52.3 GATE-FA-01, KILL-FA-SCALE, KILL-FA-FIT; §52.4; §56.6.
- **Why.** The rows differ in kind (conformance, KA, scale, fault), and the triggers need their own record writer.

### P-B08-199-01 · split-epic · BD-199 (fpl-bd-199-xhxg)
- **Proposal.** Decompose BD-199 at M2's planning round into:
  1. *Freeze five OPIDs and harvest PHMSA Parts F/Q/R/S/T, incidents, accidents, enforcement and NPMS mileage*. Type: task (WP-26). Depends on: BD-166, BD-072. Acceptance: vintages and SHA-256 frozen before the build.
  2. *Profile cell builder and field-justification register* (C-28; drop fields that PDM already shows). Type: task. Depends on: child 1. Acceptance: every cell carries a locator, an evidence class `Reported{ff_}` or `not_observable{reason}`, and its decision.
  3. *Reconciliation to PHMSA PDM totals in D-11 dispositions*. Type: task. Depends on: child 2.
  4. *CompanyBrief B6 and public unnamed renderers*. Type: task. Depends on: child 2, BD-173. Acceptance: no OPID, name or locator in the public render.
  5. *[KA] GATE-GIRTH-PUB-01 with a planted unasked-as-zero kill check*. Type: test [KA]. Depends on: children 2–4, BD-042.
  6. *[meta] GATE-GIRTH-REPRO-01: an independent rebuild from (EvidenceCut, GirthSpecHash, receipts)*. Type: test [meta]. Depends on: child 2, BD-042. This gives GATE-GIRTH-REPRO-01 the producer that §57.8 OPEN-DLV-12 says M2 decomposition must assign.
  7. *[e2e] public profile suite*. Type: test [e2e]. Depends on: children 1–6.
- **Grounding.** §21.13; §52.3 GATE-GIRTH-PUB-01 and GATE-GIRTH-REPRO-01; §57.8 OPEN-DLV-12 (GATE-GIRTH-REPRO-01 gets a producer at M2 decomposition).
- **Why.** The kill check and the repro check are independent gates and need their own test beads.

### P-B08-199-02 · missing-bead · BD-199 / BD-193
- **Proposal.** Check whether any bead registers the Part F/Q annual-value forecast families before 1 January of the reporting year. §21.13 requires the receipt before the year's start, so CY2027 values needed registration before 2027-01-01, inside M0, and no M0 row names it. If none was registered, the first countable family is CY2028, registered before 2028-01-01. It resolves after M2, so at M2 these families are descriptive or nowcasts only. Add a registration task, or a note in BD-193's decomposition, so the deadline is not missed again.
- **Grounding.** §21.13 "Register before resolve"; §21.15 M2; D-26.
- **Why.** The plan says the M2 profile's Part F/Q forecasts count "only under D-26 precedence", but no bead owns the deadline. [enrichment analysis]

### P-B08-200-01 · split-epic · BD-200 (fpl-bd-200-rzlr)
- **Proposal.** Decompose BD-200 at M2's planning round into:
  1. *Select the CER system and freeze 12 consecutive months* (Mainline first; a recorded rule for any substitute). Type: task (WP-20). Depends on: BD-058. Acceptance: nominations, accepted volumes, binding capacity and effective tariff matched and digested; Keystone refused at selection.
  2. *Encode the effective-tariff apportionment recipe* (tenders by class, history vintage, reserve and new-shipper rules, caps, tie or lottery). Type: task. Depends on: BD-161, child 1. Acceptance: the recipe is enabled only when matched to tariff, period and evidence; every allocation cites its clause.
  3. *[KA] KA-LIQ-01 monthly comparison*. Type: test [KA]. Depends on: children 1 and 2, BD-042. Acceptance: ±1 pp per comparable month; withheld months explained; > 3 of 12 misses records "encoding wrong".
  4. *[e2e] KA-LIQ-01 run and `gtr_`*. Type: test [e2e]. Depends on: child 3.
- **Grounding.** §18.3.1; §18.7; §52.3 KA-LIQ-01.
- **Why.** Selection, encoding and comparison are separable, and the encoding fix (if needed before M3) should be a new bead that cites the record.

### P-B08-200-02 · plan-defect · BD-200 (fpl-bd-200-rzlr)
- **Proposal.** State KA-LIQ-01's M2 acceptance class in `gates.toml` and §55.5. The §52.3 fallback, "encoding fixed before M3", is not a ✖ row. A reading consistent with §51.10 is class `record` at M2, with the miss count and the "encoding wrong" verdict recorded, plus a required fix bead before M3. The alternative is class `pass` (≤ 3 misses). [DESIGN, proposed at enrichment]
- **Grounding.** §52.3 KA-LIQ-01; §55.5 BD-200 row; §51.10 acceptance classes.
- **Why.** BD-204 must know whether > 3 misses blocks M2 or only M3.

### P-B08-198-01 · split-epic · BD-198 (fpl-bd-198-wnqu)
- **Proposal.** Decompose BD-198 at M2's planning round into:
  1. *Gym meters with sealed truth and allocation at commit under every PDA method* (integer quanta). Type: task (WP-20). Depends on: BD-177, BD-162.
  2. *Vintages, PPAs and the period close with bitwise replay*. Type: task. Depends on: child 1.
  3. *E2 hierarchical estimator and the D-08 refusal rules* (observation-design check, |corr| > 0.8, prior dominance; λ ≥ 0 prior). Type: task. Depends on: child 1.
  4. *[meta] GATE-MEAS-01 identity-I property test*. Type: test [meta]. Depends on: child 1, BD-042.
  5. *[KA] GATE-MEAS-02 coverage over ≥ 200 replicates, with the planted 1.25× width control*. Type: test [KA]. Depends on: child 3, BD-042.
  6. *[unit] GATE-MEAS-03 vintage immutability and replay*. Type: test [unit]. Depends on: child 2, BD-042.
  7. *[fault] GATE-MEAS-04 paired probes and twins with a strong prior*. Type: test [fault]. Depends on: child 3, BD-042.
  8. *[KA] KA-MEAS-07 constrained loss on K.2's inputs*. Type: test [KA]. Depends on: child 3, BD-042.
  9. *KA-MEAS-06's M2 stage on E2 posteriors* (see P-B08-198-02). Type: test [KA]. Depends on: child 3, BD-143, BD-042.
  10. *[e2e] Prover synthetic suite*. Type: test [e2e]. Depends on: children 1–9.
- **Grounding.** §14.6, §14.7, §14.9, §14.16, §14.17; §52.3.
- **Why.** Five gates with distinct fixtures and fallbacks need distinct producers.

### P-B08-198-02 · missing-bead · KA-MEAS-06 M2 stage
- **Proposal.** Give KA-MEAS-06's M2 stage, "M2 on E2 posteriors" (§14.16 row; §14.17 M2), a named producer. The natural owner is a BD-198 child (P-B08-198-01 item 9). Register it in `gates.toml` with `required_by` M2 if it is meant to gate M2.
- **Grounding.** §14.16 KA-MEAS-06 milestone cell ("M1, with GATE-CLOSE-01 and pinned σ; M2 on E2 posteriors"); §52.3 KA-MEAS-06 lists only "M1 (BD-143, with GATE-CLOSE-01)"; §55.5 has no KA-MEAS-06 row.
- **Why.** Without a producer the M2 stage is orphaned, and §57.6 step 4 refuses placeholders with no owning producer.

### P-B08-188-01 · split-epic · BD-188 (fpl-bd-188-vffb)
- **Proposal.** Decompose BD-188 at M2's planning round into:
  1. *Five-cycle nomination automaton and lexicographic scheduling programme with protection floors and grouped rights*. Type: task (WP-20). Depends on: BD-160, BD-177. Acceptance: the automaton lint passes; REF-740, -741 and -743 fire; KA-SCHED-06 still passes.
  2. *EPSQ across cycles and DST, and the curtailment path*. Type: task. Depends on: child 1. Acceptance: KA-SCHED-02 regression; REF-742; curtailment records shortfall and reservation-credit inputs.
  3. *Signed `CashOutRule` AST and executor*. Type: task. Depends on: BD-160. Acceptance: no field defaults; negative indices executed, never repaired; `ordering_inversion` diagnostic.
  4. *OFO automaton, penalties and the credit-back pool* (Π_net, keys, INV-SCHED-04). Type: task. Depends on: child 1. Acceptance: REF-744 and -746; the OPEN-SCHED-1 default key; tariff override.
  5. *[KA] KA-SCHED-05 signed cash-out*. Type: test [KA]. Depends on: child 3, BD-042. Gate: KA-SCHED-05.
  6. *[KA] KA-SCHED-03 bump matrix and station-loss curtailment*. Type: test [KA]. Depends on: children 1 and 2, BD-042. Gate: KA-SCHED-03 (§57.8 says its producer is assigned at M2 decomposition).
  7. *[meta] GATE-SCHED-01 identity-swap audit* (10³ permutations; seeded legitimate-difference corpus). Type: test [meta]. Depends on: children 1–4, BD-042.
  8. *[e2e] GATE-SCHED-02 OFO-maximiser check over ≥ 200 paired episodes*. Type: test [e2e]. Depends on: child 4, BD-185, BD-042.
- **Grounding.** §17.3, §17.8, §17.9; §52.3; §57.8 OPEN-DLV-12.
- **Why.** Each gate has its own fixture and its own fallback, and KA-SCHED-03 needs the producer that §57.8 requires.

### P-B08-188-02 · wrong-edge (missing) · BD-188 (fpl-bd-188-vffb) → BD-185 (fpl-bd-185-ib1t)
- **Proposal.** §17.9 places the full automaton "in RegCo", and GATE-SCHED-02's paired episodes are synthetic-company episodes. BD-188 depends on BD-177 and BD-160 but not on BD-185. Either confirm that the gates run on synthetic company v0 (BD-171, through BD-177) and that RegCo integration is a later child, or add BD-188 → BD-185 for the RegCo part only. Do not change the graph in this pass.
- **Grounding.** §17.9 M2 row ("… in RegCo"); §55.5 BD-188 row ("≥ 200 paired episodes"); §57.5 BD-188 Depends on.
- **Why.** The decomposition needs to know whether the M2 gates are scored on synthetic company v0 or on RegCo world v1.
