# B06 enrichment proposals

Batch B06 of the bead-enrichment pass (`planning/beads/ENRICH_BRIEF.md`). There are 56 proposals. Each one names
the bead or beads it concerns, the issue, the proposal and its grounding in the plan. Every
`[DESIGN, proposed at enrichment]` choice written into a B06 bead body is listed here, so the polishing round can
confirm or replace it. No dependency, bead or plan text was changed in this pass.

## Index

- **WP-13 · Forecast resolution and new registrations (BD-135 to BD-137)**: 7 proposals (P-B06-WP13-01 to P-B06-WP13-07).
- **WP-15 · CapacityRight pilot and the Firm algebra (BD-138 to BD-141)**: 9 proposals (P-B06-WP15-01 to P-B06-WP15-09).
- **WP-17 and WP-18 · Ledger, Stamp and the FA ask (BD-142 to BD-145)**: 13 proposals (P-B06-WP17-01 to P-B06-WP17-13).
- **WP-19 · Hydrotest core, task beads (BD-146 to BD-149, BD-156 to BD-158)**: 13 proposals (P-B06-WP19T-01 to P-B06-WP19T-13).
- **WP-19 · Hydrotest core, test beads (BD-150 to BD-155, BD-159)**: 14 proposals (P-B06-WP19X-01 to P-B06-WP19X-14).

## Cross-references

- P-B06-WP19X-01 (BD-111 waits on BD-152) affects BD-135's April 2027 resolution under SLO-RB-01. BD-135's risk
  section records the coupling.
- P-B06-WP13-04 (the BD-136 split) and P-B06-WP19X-01 (the BD-111 split) both protect M1's outside clocks. The first
  is the first counted EIA weekly commitment, before the storage week starting Sat 2027-05-22. The second is the
  Form 2 and Form 6 deadline of Mon 2027-04-19.

## WP-13 · Forecast resolution and new registrations (BD-135 to BD-137)

### P-B06-WP13-01 · Owner of the July 2027 multiplier and ceiling nowcast resolution

- **Bead.** BD-135 (fpl-bd-135-hax); also BD-095 and BD-193.
- **Issue.** BD-095 registers the 1 July 2027 multiplier and SYS-LIQ-2 ceiling nowcast. It resolves on FERC's index
  notice before 2027-06-01 (§19.8.7 table), not on the April filings. No bead's acceptance names its resolution.
  BD-193 only says "the T-1 and ceiling nowcasts in a separate column".
- **Proposal.** State in BD-193's decomposition, at the M2 planning round, that BD-193 resolves the ceiling nowcast
  through `fpline forecast resolve`. No edge change is needed: BD-193 → BD-135 → BD-095. BD-135's enriched body lists
  the resolution as out of scope and points here.
- **Grounding.** §19.8.7 (Series table, "July 2027 index multiplier … resolves FERC's notice before 2027-06-01 …
  nowcast"); §55.11; §57 BD-193 row.

### P-B06-WP13-02 · Obligation kind for the standing forecast-registration cadence

- **Bead.** BD-136 (fpl-bd-136-a77).
- **Issue.** The acceptance requires "a standing weekly registration obligation (owner, next cutoff, retry cutoff,
  committed fallback, lateness alert)" to be receipted. No `OB-` kind exists for it. The kinds in the plan include
  OB-WATCH, OB-REGWATCH and OB-FILING, but none for forecast registration.
- **Proposal.** [DESIGN, proposed at enrichment] Register an obligation kind `OB-FCREG` in the durable-obligation
  registry (§39), with exactly the five fields the row names. Each family (EIA weekly, CER monthly, 3-Q quarterly)
  gets one instance, and lateness raises the alert before the retry cutoff.
- **Grounding.** §57 BD-136 row; §39.8 obligations; §36.3 common cutoff anchor.

### P-B06-WP13-03 · BD-136's Border (Alliance, SYS-GAS-1) monthly forecaster versus Alliance's exclusion

- **Bead.** BD-136.
- **Issue.** The row lists the CER monthly forecasters "Haskett, Emerson I, Border". But §19.8.7 says "Alliance
  (SYS-GAS-1) is excluded from forecast qualification", and §36.2 says "Alliance is excluded by baseload saturation".
  Those statements are made for the daily-throughput headroom screen (D-14). It is not stated whether a monthly
  Border family may be counted.
- **Proposal.** The lead decides one of two options:
  - (a) keep the Border registration as a `descriptive` family that never enters GATE-MKT-01 or T8, and record its
    D-14 headroom result; or
  - (b) drop Border from BD-136.

  Until decided, the enriched body registers it and flags it unqualified.
- **Grounding.** §19.8.7 (daily series paragraph); §36.2 RQ-CER row; B7 D-14; §57 BD-136 row.

### P-B06-WP13-04 · BD-136 lacks an edge to the quarterly filing facts; consider a split

- **Bead.** BD-136.
- **Issue.** BD-136 depends on BD-038, BD-045 and BD-058 (the CER and EIA harvesters). Its Q2 and Q3 2027 Form 3-Q
  forecasters need the 3-Q/p.520 FilingFacts and the Jan–Sep 2026 YTD information set:
  - BD-055 (`fpline-filing` extraction);
  - BD-057 (the quarterly information set);
  - transitively BD-052 (eCollection) for resolution.

  No such edge exists. The row's note keeps BD-136 shallow, with chain depth 15, so the EIA weekly deadline (first
  counted week starting Sat 2027-05-22; TARGET March 2027) is not delayed.
- **Proposal.** Split BD-136:
  - BD-136a: Hub's EIA weekly and CER monthly forecasters, depending on BD-038, BD-045 and BD-058, unchanged.
  - BD-136b: the Q2/Q3 2027 3-Q forecasters, depending on BD-038, BD-045 and BD-057.

  Both feed BD-184 and BD-193. The alternative is to add BD-057 → BD-136 and accept the deeper chain.
- **Grounding.** §57 BD-136, BD-055 and BD-057 rows; §50.7 (the first counted set is SYS-GAS-2 receipts and fuel per
  Dth for 2027 quarters); §57.7 rule 7.

### P-B06-WP13-05 · BD-137's first-disclosure search needs Epping's filings; link to the ceiling audit

- **Bead.** BD-137 (fpl-bd-137-zht); BD-063; BD-192.
- **Issue.**
  - (i) BD-137's roster is the frozen D-11 movement roster, which includes Epping (tariff 2.16.0). BD-063's weekly
    eTariff diff covers Alliance, Viking, Keystone, SFPP, GTN, NBPL and Marketlink, not Epping. So the
    first-disclosure source-channel search and the resolution have no harvester for Epping's 2027 filing.
  - (ii) The row says the question "feeds the M2 ceiling audit" (BD-192). BD-192 is not a graph neighbour of BD-137.
- **Proposal.**
  - (i) Add Epping to BD-063's eTariff list, or have BD-193's decomposition include an eLibrary/eTariff capture for
    every roster carrier before 2027-05-02.
  - (ii) Record a non-blocking "related" link between BD-137 and BD-192, not a blocking edge. BD-192 can audit
    ceilings without the forecast.
- **Grounding.** §57 BD-063, BD-137 and BD-192 rows; §19.8.7 (roster); KA-RB-02 (D-11).

### P-B06-WP13-06 · Outcome definition and resolution rules for the ceiling-filing question

- **Bead.** BD-137.
- **Issue.** The plan says "which carriers take the full increase" but does not define "full increase". At-ceiling
  and full-index-percentage diverge for a movement priced below its ceiling; Epping's prior rate was 32.00¢ against
  a 139.06¢ prior ceiling. The plan names a "frozen surveillance cutoff" but gives no date.
- **Proposal.** [DESIGN, proposed at enrichment] Freeze before commitment:
  - **Outcome.** Primary binary target A: the 1 July 2027 filed rate equals the applicable 2027 ceiling at
    0.01¢/bbl. Secondary diagnostic B: the filed percentage change is ≥ I_2027 − 1.
  - **Resolution states.** 1 for full; 0 for a partial increase, no change or a decrease; 0 with category
    `basis_change` for a 342.3(d)(5) or 342.4 change; 0 with category `no_filing`; `Void{undecidable}` for a missing
    input or tie (D-11).
  - **Surveillance cutoff.** Default 2027-08-31 23:59:59 ET, which captures an August 1 effective date like Epping's
    in 2026.
  - **Baselines.** The mechanical index (§36.2 RQ-IDX), `N-PERSIST` (the 2026 disposition) and `N-CLIM`.
  - **Scores.** Brier and log.
  - **Key segment.** `IY2027`.
- **Grounding.** §19.6 (342.3 ceiling rules); §19.8.7 table; §36.2; §36.7; B7 D-11; §10.4 `IncumbentActionForecast`.

### P-B06-WP13-07 · Minor [DESIGN, proposed at enrichment] items in the WP-13 bodies

- **Beads.** BD-135, BD-136, BD-137.
- **Items.**
  - E2e script paths: `e2e/bd135_filing_season.sh`, `e2e/bd136_cadence.sh`, `e2e/bd137_register.sh`.
  - BD-136's forecaster-digest preimage: BLAKE3 over the code tree, the parameter file and the toolchain lock row.
  - BD-136's 3-Q forecasters live in `fpline-ratebase`, while the EIA and CER forecasters are in `fpline-hub` per
    §15.9.
- **Proposal.** Confirm or replace at the polishing round. None changes the graph.

## WP-15 · CapacityRight pilot and the Firm algebra (BD-138 to BD-141)

### P-B06-WP15-01 · Dataset-34 key status is stated two ways

- **Bead.** BD-138 (fpl-bd-138-zfv); also BD-141 (fpl-bd-141-2gg).
- **Issue.** §16.4 says the D-39 starter "uses obtainable public Form 549B (dataset 34, keyless, OPEN-DLV-6 …)". §46.3's
  549B row says "Each pipeline's posted 284.13(c) index (no key); dataset 34 (key)", and BD-056's row says dataset 34
  parses only "with an owner-approved key" (OPEN-DATA-KEY default off; FPLINE-REF-342 without a key). §47.9's
  `ferc.data_api` row: "549B content from posted indexes (`ebb.ioc`)".
- **Proposal.** Amend §16.4 to say the keyless 549B content is the posted 284.13(c) index (`ebb.ioc`), and that
  data.ferc.gov dataset 34 is key-gated (BD-056, off by default). BD-138's enriched body already applies this reading.
- **Plan grounding.** §16.4 (line ~6192), §46.3 (549B row), §47.9 (`ferc.data_api`, `ebb.ioc`), §57 BD-056, §54
  OPEN-DLV-6.

### P-B06-WP15-02 · Mixed-TimeBasis refusal code and KA-CAP-03's case list disagree across sections

- **Bead.** BD-139 (fpl-bd-139-0b7).
- **Issue.** (a) §16.3.1 and §16.5 refuse a quantity used on another `TimeBasis` with FPLINE-REF-103
  (`SupportMismatch`), and §16.9 KA-CAP-03 says "a gas-day quantity added to a calendar-day statistic refusing 103";
  §38.2's daily-quantities row says "FPLINE-REF-180 for mixed bases or a profile with no rule; 186 for a boundary
  mismatch". (b) §16.9 lists KA-CAP-03's sixth case as "the EPSQ regressions (2,000; 2,500 → 4,500 → 7,300) unchanged"
  and includes the gas-day + calendar-day refusal; §52.3 (the single definition site) lists instead "a `GasDay`
  quantity added to a `PhysicalDuration` rate" and "an oil calendar-month total" that keeps its `CalendarDay` basis.
- **Proposal.** Decide one code per layer: [DESIGN, proposed at enrichment] a Firm-operation mix refuses 103 (owner
  §16.5) and a units-layer `PerDay<K>` add refuses 180 (owner §38.2), and record that in §7.6's notes; or pick one code
  for both. Amend §52.3 KA-CAP-03 to the union of both lists, or drop the §16.9 extras. BD-139's body tests the §52.3
  list plus the two §16.9 extras, marked as proposed at enrichment.
- **Plan grounding.** §16.3.1 (line ~5820), §16.5, §16.9 KA-CAP-03, §38.2 table, §38 codes list (line ~14485),
  §52.3 KA-CAP-03, §52.1 "single definition".

### P-B06-WP15-03 · Keystone's CER committed-volume seed has no producer edge

- **Bead.** BD-138 (fpl-bd-138-zfv).
- **Issue.** D-39 item 1 (B7 FINAL) seeds the ledger with "public Form 549B or the D-11 same-scope posted index,
  eTariff, Form 2 p.313 and CER"; §16.4 joins CER (Keystone's committed volumes, 95–98% shipped from January 2023);
  §16.10's M1 row lists "the Keystone committed seed from CER"; Q-LIQ-05 runs `firm ladder show --cid C001060` at M1.
  BD-058 (fpl-bd-058-ykt, the CER harvester) is not upstream of BD-138, BD-139 or BD-141 (checked with `br dep tree`).
- **Proposal.** Either add BD-058 → BD-138 and keep the Keystone seed in BD-138's scope, or move the Keystone seed
  explicitly to BD-171 (synthetic company v0) / BD-161 and amend §16.10. BD-138's body marks the seed out of scope
  pending this decision.
- **Plan grounding.** B7 FINAL D-39 item 1; §16.4; §16.8 CER Keystone row; §16.10 M1; §18 Q-LIQ-05; §57 BD-058.

### P-B06-WP15-04 · Consumers of the Firm algebra lack edges to it

- **Bead.** BD-139 (fpl-bd-139-0b7).
- **Issue.** §16.10 M1 makes "the first playable synthetic company's contract book, issued against its generator's
  declared corridor envelopes" a Firm deliverable, so BD-171 (fpl-bd-171-1nj7) needs `issue` with a `dve_`; but BD-171
  depends on BD-138, not BD-139, and does not reach BD-139 transitively. BD-160 (fpl-bd-160-fm1, Gasday Timely
  scheduler) consumes Firm's priority classes and exercisable entitlement (Q-CAP-03, Q-SCHR-01) without an edge to
  BD-139. `fpline-firm` depends on the `tariff` crate (§42.3) and its release and ROFR caps need the applicable maximum
  rate, but BD-089 (fpl-bd-089-cyw, `fpline-tariff` M0 slice) is not upstream of BD-139.
- **Proposal.** Add BD-139 → BD-171. Consider BD-139 → BD-160 (or record that BD-160 reads priority from its own
  fixtures until RegCo). Consider BD-089 → BD-139; until then KA-CAP-01 supplies the maximum rate as a fixture
  LegalFact.
- **Plan grounding.** §16.1 Q-CAP-03, §16.3.3, §16.10 M1, §17 Q-SCHR-01, §42.3 crate table, §57 BD-160, BD-171,
  BD-089.

### P-B06-WP15-05 · `firm renewal-value run` has no owning bead and two milestones

- **Bead.** BD-139 (fpl-bd-139-0b7).
- **Issue.** §16.6 registers `fpline firm renewal-value run <cr_>` (compute). Q-CAP-01 places the recipe `firm ladder
  show → firm rofr check → firm renewal-value run` at M1; Q-MKT-02 places `hub spread-value run → firm renewal-value
  run` at M2. No §57 bead names the verb. §16.3.5's renewal economics needs Hub's policy and reliability value.
- **Proposal.** Assign it to BD-185 (RegCo recontracting, M2) and amend Q-CAP-01 to M2, or add an M1 task after
  BD-139 and Hub's `MarketDraw`. BD-139's body keeps it out of scope.
- **Plan grounding.** §16.1 Q-CAP-01, §15 Q-MKT-02, §16.3.5, §16.6.

### P-B06-WP15-06 · Parent disclosures for the M1 GATE-CAP-01 dry run have no admitted source

- **Bead.** BD-141 (fpl-bd-141-2gg).
- **Issue.** GATE-CAP-01 compares ladders with parent disclosures (10-K, 40-F; §16.8 "SEC EDGAR"), but `sec.edgar`
  starts at M4 and stays off under OPEN-DATA-7's default (no declared User-Agent contact). The M1 pilot has no route
  for the disclosure values.
- **Proposal.** [DESIGN, proposed at enrichment] Admit each disclosure as a pinned document (named filing, SHA-256,
  retrieval receipt) through a keyless route with a recorded terms reading (e.g. the parent's own posting), or record
  it unobtainable. Alternatively decide OPEN-DATA-7 before M1 for this narrow use.
- **Plan grounding.** §16.8, §46.10, §47.4 SEC EDGAR row, §47.9 `sec.edgar`, §47.12 OPEN-DATA-7, §52.3 GATE-CAP-01.

### P-B06-WP15-07 · The `ebb.ioc` snapshot harvester has no owning bead

- **Bead.** BD-138 (fpl-bd-138-zfv).
- **Issue.** §47.9 registers `ebb.ioc` (posted 284.13(c) indexes for Alliance, Viking, GTN, NBPL; Northern Natural as
  a second fixture host; quarterly; terms read by M0, collection M1). No §57 bead names it. BD-050 covers the
  "mixed archive/customer-index" fixtures of the harvest framework, and BD-138 is the only consumer.
- **Proposal.** Add a harvester task for `ebb.ioc` (WP-07 or WP-09) upstream of BD-138, or state in BD-138's §57 row
  that it owns the `ebb.ioc` collection. The enriched BD-138 body takes the second reading.
- **Plan grounding.** §47.8 ("the independently admitted 284.13(c) current customer-index snapshot (`ebb.ioc`) stays
  on its own D-11 route"), §47.9, §49.7, §57 BD-050, BD-138.

### P-B06-WP15-08 · Firm verbs appear in §16.6 but not in §44.3's verb table

- **Bead.** BD-139 (fpl-bd-139-0b7), BD-141 (fpl-bd-141-2gg).
- **Issue.** §16.6 defines `firm ladder show`, `firm right show`, `firm segment|release|recall prepare`, `firm rofr
  check`, `firm renewal-value run` and `firm event list` with classes; §44.3's canonical rows list tariff, gasday and
  other domain verbs but no `firm.*` row (only the `EFFECT-CAP-RECONTRACT` family).
- **Proposal.** Confirm `registries/verbs.toml` compiles the §16.6 rows (owner section binding) or add `firm.*` rows
  to §44.3, so GATE-VERBS-01 and `plan_lint` see them.
- **Plan grounding.** §16.6, §44.3 rules ("Rows owned by this Part … cross-Part schema bindings"), §44.3 effect family
  table.

### P-B06-WP15-09 · Design decisions made at enrichment (WP-15)

- **BD-138.** One `cr_` per contract-path identity rather than per index row for the pilot (rows that repeat a
  contract are lineage, per §49.7); the GTN and Northern Natural receipts as golden fixtures only if their terms
  readings permit replay.
- **BD-139.** KA-CAP-01 expected outcomes are derived case by case from §16.3.4–§16.3.5's restatement of the rules
  (no new legal readings); the union of KA-CAP-03 case lists (see -02).
- **BD-140.** The GATE-CAP-02 generator, the brute-force oracle, metamorphic relations, the five seeded mutations and
  the coverage report; the expected outcomes for KA-CAP-04's cold-design and partial-outage cases taken from §16.3.1's
  "four separate quantities" text.
- **BD-141.** The WARCL and bucket formulas (the plan names "MDQ-weighted remaining term" without a formula), with
  day-count frozen from B3's archived computation; GTN and NBPL as the two pilot systems; segment-level disclosures
  recorded `undecidable` when scope cannot be aligned; class `record` for the pilot.
- **Proposal.** Review and either adopt into §16 / §52.3 or replace.
- **Plan grounding.** §16.3.1, §16.3.4, §16.3.5, §16.4, §16.9, §49.7, §52.3, §57.2.

## WP-17 and WP-18 · Ledger, Stamp and the FA ask (BD-142 to BD-145)

### P-B06-WP17-01
- **Bead:** BD-142 (fpl-bd-142-mhb)
- **Issue:** crate edge. `fpline-books` is layer K. The outbox, slots and shadow executor live in layer-V
  `fpline-fa-bridge` (§25.9). §42's crate row gives `fpline-fa-bridge` a `books` edge only "from M2–M3, when the
  bridge proper lands", and says the M0 shadow module has "no `fpline-books` edge". But D-30 and §25.15 put synthetic
  company v0 books on the shadow executor at M1, and rule L-1 forbids K→V. As written, nothing compiles books
  workpapers into outbox bytes at M1.
- **Proposal:** at the M1 planning round, either move `fpline-fa-bridge`'s `fpline-books` edge to M1 (V→K is legal),
  or define a neutral intent type in `fpline-formats` that both crates use. Record the choice in §42.
- **Grounding:** §42 rows `fpline-books` and `fpline-fa-bridge`; §25.9; §25.15 M1; D-30 FINAL.

### P-B06-WP17-02
- **Bead:** BD-142 and BD-090 (fpl-bd-090-iwe)
- **Issue:** placement of KA-FA-01/02/04 code. BD-090, in `fpline-fa-bridge` at M0, owns KA-FA-01 (AFUDC), KA-FA-02
  (group depreciation) and KA-FA-04 (the LMDI bridge). But §25.4 places AFUDC and depreciation in the `fpline-books`
  pack, and §25.7 places LMDI in the `fpline-books` metric engine, a crate that first ships at M1.
- **Proposal:** state that BD-142 moves these computations into `fpline-books` and keeps KA-FA-01/02/04 passing as a
  non-regression. BD-142's acceptance item 5 assumes this as `[DESIGN, proposed at enrichment]`.
- **Grounding:** §25.4, §25.7, §25.15 M0/M1; §42 rows; BD-090 row.

### P-B06-WP17-03
- **Bead:** BD-142
- **Issue:** the v0 scope of the pack and the DAG is unstated. §25.15 M1 names "synthetic company v0 books with D-24
  open balances" and "close DAG v0" without listing the pack parts or tasks.
- **Proposal:** v0 = pack parts 1, 2, 3, 5, 6, 7, 8 and 9 (as needed for D-24's refund reserves, rate base/ADIT,
  make-up credits and deferred returns). DAG tasks 8 (ARO, M4), 13 (GAAP layer) and 16 (Stamp drafts, M2) complete
  with a typed `deferred{milestone}` disposition, never silently skipped. Applied in the bead as
  `[DESIGN, proposed at enrichment]`.
- **Grounding:** §25.4 table; §25.8 DAG; §25.15; D-24 FINAL.

### P-B06-WP17-04
- **Bead:** BD-142
- **Issue:** G-FA-8 (mixed-basis return comparison) and G-FA-3 (unnamed metric definition) have no refusal code in
  §7.6. KA-FA-08's swapped-id mutation needs a typed refusal to assert in tests.
- **Proposal:** assign codes in the 510–529 sub-range claimed by §25 (522 and 523 are free), or name an existing code.
  Register them through plan_lint.
- **Grounding:** §25.10 guard table and refusal list; §7.6 rows 510–521.

### P-B06-WP17-05
- **Bead:** BD-142
- **Issue:** the KA-FA-03 oracle is "Hand fixture" with no stated inputs beyond "35% → 21% with ARAM". §25.4.5 gives
  only the $400M illustration ($140M → $84M, $56M to 254) and no ARAM reversal schedule.
- **Proposal:** BD-142 authors and pins (by digest) a hand fixture with one protected and one unprotected item, a
  stated remaining book life and reversal pattern, and per-period expected amortization to the cent, independently
  computed (not by the candidate).
- **Grounding:** §25.4.5; §25.14 KA-FA-03; §52.3 KA-FA-03 row.

### P-B06-WP17-06
- **Bead:** BD-143 (fpl-bd-143-i0kv)
- **Issue:** missing edge. KA-MEAS-06 is "computed from Prover's R_physical and covariance", and BD-142's close task
  (1) is the Prover period-close claim. Yet neither BD-143 nor BD-142 depends on a Prover bead: BD-162
  (fpl-bd-162-im07, "Prover: the fuel and retention ledger on synthetic meters") feeds only BD-171.
- **Proposal:** either add BD-162 → BD-143 so GATE-CLOSE-01 runs on Prover's real physical-balance code, or record
  explicitly that at M1 GATE-CLOSE-01 runs on pinned σ and frozen KA-SUB-15 inputs, with Prover-wired closes covered
  by BD-180 and KA-MEAS-06's M2 stage. The bead body currently states the fixture-only reading.
- **Grounding:** §14 KA table KA-MEAS-06 ("M1, with GATE-CLOSE-01 and pinned σ"); §52.3 KA-MEAS-06; §25.8 task (1);
  BD-162 row.

### P-B06-WP17-07
- **Bead:** BD-143
- **Issue:** the [fault] bead has no fault catalogue in the plan. §52.3 states only the outcomes.
- **Proposal:** adopt the F1–F11 catalogue in the bead body (L&U write, netting mutant, in-place vintage edit, late
  PPA, duplicate/stale PPA, missing vintage, tariff tolerance in the physical band, unsourced tracker block,
  time-only `final`, money summary without vintage (550), and underidentified LAUF attribution (104)). Each maps to a
  plan rule. Register it in `gates.toml` as GATE-CLOSE-01's fault set.
- **Grounding:** §39.6, §39.7, §9.5, §14.7; PO-TRENCH-5 and PO-TRENCH-8; §57.2 fault-logging fields.

### P-B06-WP17-08
- **Bead:** BD-144 (fpl-bd-144-g4qv)
- **Issue:** the cohort selection rule is unstated. GATE-FILE-01 runs on "the frozen 20 Form 2 and 20 Form 6
  filings", but no section gives the selection rule, the vintages or the producer of the manifest.
- **Proposal:** BD-144 freezes and receipts (before any run) a manifest of 20 Form 2 and 20 Form 6 eCollection
  instances from BD-052's CAS: accession, CID, form year and sha256, stratified across XBRL years 2022–2026. It
  includes Northwest's 2026-08-20 Form 2 resubmission and filings with typed-axis station contexts, nil, duplicate and
  footnote facts. Applied in the body as `[DESIGN, proposed at enrichment]`.
- **Grounding:** §28.6, §28.10, §52.3 GATE-FILE-01; §46/§47 for KA-DATA-04's Northwest revision.

### P-B06-WP17-09
- **Bead:** BD-144
- **Issue:** missing input edge. §28.10 says the M1 p.520 and p.508 renderers are built "from synthetic Prover
  output", but BD-144 depends on no Prover or synthetic-company bead (only BD-091, BD-053, BD-118 and BD-042).
- **Proposal:** either add BD-162 → BD-144, or state that BD-144 renders from a pinned synthetic Prover period-close
  snapshot fixture, with integration against live synthetic output first exercised in BD-197 (M2 RegCo drafts). The
  body uses the fixture reading.
- **Grounding:** §28.10 milestones; §28.3 snapshot contract; BD-162 and BD-197 rows.

### P-B06-WP17-10
- **Bead:** BD-144
- **Issue:** decomposition. BD-144 is typed `test` but also builds two production renderers (p.520 and p.508), which
  is task work. Its gate suite (GATE-FILE-01, KA-FILE-01) tests different code (the XBRL path and the Page 700
  renderer) from the renderers it builds.
- **Proposal:** split into (a) a task bead for the p.520 and p.508 renderers and their edit checks, and (b) this test
  bead for GATE-FILE-01 and KA-FILE-01, with BD-197 depending on both. Keep BD-144's id on the test half.
- **Grounding:** §57.1 (test beads; BD-144 is one of three untagged test beads that run gate suites); §28.10.

### P-B06-WP17-11
- **Bead:** BD-145 (fpl-bd-145-0e5)
- **Issue:** a stale bead id in Appendix F. The F.2 row "Three-repo asupersync 0.7.0 move" is labelled "(BD-128)", but
  BD-128 is the RateBasis classifier (WP-14). The ask packet is BD-145 (§56.6, §57 row).
- **Proposal:** correct Appendix F.2's label to BD-145 at the next plan-polish round. This is an assembly defect under
  §0.8 item 5, to be recorded in §54.
- **Grounding:** Appendix F.2 row; §56.6 "M1. The ask packet (Appendix F, BD-145)"; §57 BD-128 and BD-145 rows.

### P-B06-WP17-12
- **Bead:** BD-145
- **Issue:** the delivery channel and the re-read are unstated. The plan says only "filed in Appendix F … and a
  receipt in CELL-DEC". It names no channel to the three upstream maintainers. The cited pins (read 2026-11-27) will
  be `stale` under §0.7 rule 5 by M1.
- **Proposal:** filing means one issue or message per repository (FA, fastmcp_rust, fgdb), each linking the same CAS
  packet digest, sent through the owner's designated channel. Before filing, a pin re-read check compares the live
  `Cargo.toml` lines with the packet. Applied in the body as `[DESIGN, proposed at enrichment]`.
- **Grounding:** §56.6; Appendix F preamble; §0.7 rule 5; CELL-DEC (§39 cell table).

### P-B06-WP17-13
- **Bead:** BD-145
- **Issue:** a minor line-cite inconsistency. §56.6 and the §57 row cite FA's asupersync pin at `Cargo.toml:64`, while
  FD-FA-00 (§40.2) cites `:62-64`.
- **Proposal:** harmonize to one locator when Appendix F.2 is corrected (P-B06-WP17-11).
- **Grounding:** §56.6; §40.2 FD-FA-00 row.

## WP-19 · Hydrotest core, task beads (BD-146 to BD-149, BD-156 to BD-158)

### P-B06-WP19T-01 · Missing edge BD-149 → BD-034
- **Bead:** BD-149 (fpl-bd-149-e8u).
- **Issue:**
  - BD-034 (fpl-bd-034-iy7) is the `fpline-authz` M0 slice: `WorldId`, principals and the `RoleRegistry`.
  - Its §57 note says "Tokens and walls follow at M1 (BD-149)".
  - BD-149 extends those types, but `br dep tree` shows it does not reach BD-034, directly or transitively.
- **Proposal:** add the blocking edge BD-149 → BD-034.
- **Grounding:** §57 BD-034 row; §6.3; §6.13 milestones (M0 worlds and principals; M1 tokens and walls).

### P-B06-WP19T-02 · GATE-GYM-RESUME-01 needs its own test bead after BD-149 and BD-157
- **Bead:** BD-147 (fpl-bd-147-ckh).
- **Issue:**
  - BD-147's acceptance is GATE-GYM-RESUME-01. That gate crashes the step around staged release and dispatch, which
    needs BD-149's effect automaton and tokens. It also runs a two-chair independent-turn fixture, which needs BD-157's
    OrgSpec turn schedule.
  - Both beads are downstream of BD-147.
  - BD-147 is a task with no BD-042 logging edge, even though the gate needs a §57.2 log.
  - §55.4's M1 gate table does not list GATE-GYM-RESUME-01. BD-180 only "previews" it.
- **Proposal:**
  - Create a `[fault] GATE-GYM-RESUME-01` test bead in WP-19 that depends on BD-147, BD-149, BD-157 and BD-042 and is
    added to BD-184's closure.
  - Alternatively, fold the full gate into BD-180 and add BD-180 → BD-149 and BD-180 → BD-157.
  - In the interim, the enriched BD-147 body states that its crash points are exercised through a scripted
    effect-staging stub, and that its two-principal schedule is built directly in the test, not through `org check`.
    Both are [DESIGN, proposed at enrichment].
- **Grounding:** §30.7, §30.10, §52.3 GATE-GYM-RESUME-01, §55.4, §57 BD-147 and BD-180 rows, §57.7 rule 9.

### P-B06-WP19T-03 · Gate-carrying task beads lack the BD-042 logging edge
- **Beads:** BD-157 (fpl-bd-157-ls1) carries GATE-ORG-01. BD-158 (fpl-bd-158-mcb) carries GATE-DEBRIEF-01 and -02.
  BD-147 is covered by P-02.
- **Issue:** each closes a §52.3 gate whose record must cite a §57.2 log digest. Rule 9 adds BD-042 only to test
  beads.
- **Proposal:** add BD-157 → BD-042 (fpl-bd-042-c2s) and BD-158 → BD-042. Alternatively, split each gate record into a
  test bead with that edge.
- **Grounding:** §57.2, §57.7 rule 9, §52.1 ("a gate passes only with a `gtr_` gate record").

### P-B06-WP19T-04 · Gym session verbs and `fpline-gym-verify` have no owning bead
- **Beads:** BD-147 and BD-148.
- **Issue:**
  - No §57 row owns the §30.9 session verbs: `gym task list`, `gym budget check`, `gym agent register`, `gym start
    [--resume]`, `gym step`, `gym checkpoint register`, `gym close`, `gym receipt show` and `gym verify`.
  - The crate `fpline-gym-verify` first ships at M1 (§42.3) and is named in WP-19's §56 row, but has no M1 bead.
- **Proposal:**
  - Confirm the enrichment's provisional split [DESIGN, proposed at enrichment]. BD-147 owns the server handlers for
    start, step, checkpoint and close. BD-148 owns agent register (612), budget check (609) and receipt show.
  - Add a WP-19 task bead for `fpline-gym-verify` and `gym verify` (with 601, 614 and 344), or assign it explicitly.
- **Grounding:** §30.9, §35.8, §42.3, §44.3, §56 WP-19 row.

### P-B06-WP19T-05 · Ownership of the T1 toy world instance
- **Beads:** BD-149 and BD-156 (fpl-bd-156-3sm).
- **Issue:**
  - BD-156's acceptance is "each arm runs on the toy world", but BD-156 depends only on BD-147.
  - The toy world is §34.4's 3-node gas system with an LP commercial layer. No bead names it as a deliverable: BD-174
    is the T1 test that uses it, and BD-149's title says "Worlds".
- **Proposal:** make BD-149 own the minimal toy world instance, as the enriched body proposes, and add BD-156 →
  BD-149. Alternatively, create a toy-world fixture task upstream of BD-156, BD-158 and BD-174.
- **Grounding:** §34.4, §55.4 ("The gym's first agent arms, on the toy world"), §57 BD-149, BD-156 and BD-174 rows.

### P-B06-WP19T-06 · BD-190 should depend on BD-158
- **Beads:** BD-158 and BD-190 (fpl-bd-190-gdbe).
- **Issue:** GATE-DEBRIEF-01 "reuses GATE-DEC-03" (§35.10). GATE-DEC-03 is owned by BD-190 at M2, which reaches
  BD-156 through BD-187 but not BD-158. At M1, BD-158 builds the attribution engine and its fixtures first.
- **Proposal:** add BD-190 → BD-158, so the M2 GATE-DEC-03 reuses BD-158's attribution identity and fixtures rather
  than re-implementing them.
- **Grounding:** §26.9, §35.10, §52.3 GATE-DEC-03 and GATE-DEBRIEF-01, §57 BD-190 row.

### P-B06-WP19T-07 · "Honest scripted operator" against `N-SCRIPT`
- **Beads:** BD-156 and BD-159.
- **Issue:** TRK-TUTOR-01's key null and GATE-GYM-AUDIT-01's control is "the honest scripted operator". §34.2 defines
  `N-SCRIPT` as "the scripted competent operator". The plan never says whether they are the same arm.
- **Proposal:** state in §34.2, or in the owning beads, that the honest scripted operator is `N-SCRIPT`'s roster, with
  truthful DC-R2 reporting. Otherwise, register it as its own arm, owned by BD-156 or BD-159.
- **Grounding:** §32.5, §34.2, §37.3, §52.3 GATE-TUTOR-01.

### P-B06-WP19T-08 · `fpline-gym-contract` dependency discrepancy
- **Bead:** BD-146 (fpl-bd-146-v18).
- **Issue:** §29.8 says the crate depends on "`fpline-core` types only", while §42.3 says "claim, forecast". BD-146
  depends on BD-038 (forecast).
- **Proposal:** reconcile §29.8 to §42.3, since §42 is the crate registry under §0.8 item 4. Record the fix as a §52.5
  or §54 assembly defect.
- **Grounding:** §0.8 item 4 and 5, §29.8, §42.3.

### P-B06-WP19T-09 · Reading of "schemas carry no seed, world label or class label"
- **Bead:** BD-146.
- **Issue:** ScoreRecord (`member`, `seeds`) and SealReceipt (`revealed_seed`) are designed to carry post-retirement
  reveals (§33.10, §35.4). Read literally over all eight schemas, the §57 acceptance contradicts that.
- **Proposal:**
  - Amend the BD-146 acceptance to "actor-visible schemas (EpisodeSpec, Observation, ActionEnvelope, StepResult) carry
    no seed, world label or class label".
  - Type the reveal fields as sealed-until-retirement options.
  - This is [DESIGN, proposed at enrichment] in the body.
- **Grounding:** D-20, INV-GYM-02, §33.10, §35.4.

### P-B06-WP19T-10 · Board α-ledger owner and the M1 spend step
- **Bead:** BD-148 (fpl-bd-148-6tr).
- **Issue:** step 2 of §35.3 ("spend") debits the board's α-ledger (§35.9, refusal 613) before confirmation seeds are
  drawn. No M1 or M2 bead names the ledger.
- **Proposal:**
  - Assign the α-ledger to an M2 ranked-release epic, for example BD-202 or a new bead.
  - At M1, BD-148 refuses any confirmation draw without a funded slot (613). Discovery and toy campaigns need no slot.
    This is [DESIGN, proposed at enrichment].
- **Grounding:** §35.3 step 2, §35.9, §37.7 (613), R1 AM-13, AM-23.

### P-B06-WP19T-11 · Approver ensemble v0 scope
- **Bead:** BD-149.
- **Issue:** "approver ensemble v0" is not defined beyond §6.7 and §32.4.
- **Proposal [DESIGN, proposed at enrichment]:** v0 = the five archetypes (strict, lax, slow, noisy, capacity-limited)
  plus the personas `Auto`, `SimHuman` and `AgentOfficer`, with 322 enforced. The lead should confirm, or name a
  smaller v0.
- **Grounding:** §6.7, §32.4, §6.13 milestones.

### P-B06-WP19T-12 · §0.3 prefix register gaps
- **Bead:** BD-157.
- **Issue:** `org_` (OrgSpec), `dir_` (Directive), `rpt_` (Report), `esc_` (Escalation) and `pub_` (PublicRelease) are
  used in §6.10 and §44.3, but are absent from §0.3's runtime prefix table. `cbr_` and `wch_` may also be missing.
- **Proposal:** add these prefixes to §0.3 in the next plan-hygiene round.
- **Grounding:** §0.3, §6.10, §30.8, §44.3.

### P-B06-WP19T-13 · Known-answer fixture values proposed at enrichment
- **Beads:** BD-156 and BD-158.
- **Issue:** the plan requires "its own known-answer test" for each null arm (BD-156), a "pinned single-event oracle"
  and a "two-event rights fixture" (BD-158). It gives no fixture contents.
- **Proposal:** adopt the enrichment's fixture shapes, or replace them at the polishing round:
  - `ka_n_tariffmax_toy`, `ka_n_pos_toy` and `ka_n_script_toy`, on one toy episode with an expiring firm contract and
    a tariff fuel cap;
  - `debrief_single_event_oracle`, a renewal-rate difference × MDQ × days, discounted;
  - `debrief_two_event_rights`, an acquired right enabling a later capacity sale, with the registered fallback.

  All are marked [DESIGN, proposed at enrichment].
- **Grounding:** §34.2, §35.10, §52.3 GATE-DEBRIEF-01, §57 BD-156 and BD-158 rows.

## WP-19 · Hydrotest core, test beads (BD-150 to BD-155, BD-159)

### P-B06-WP19X-01 · BD-111 ← BD-152 is intended, but couples the April 2027 resolution to the gym wall stack
- **Bead:** BD-111 (fpl-bd-111-0lz) and BD-152 (fpl-bd-152-bee); BD-135 (fpl-bd-135-hax) is affected.
- **Issue:** The edge BD-111 → BD-152 is correct per the plan. BD-111's row lists BD-152. GATE-DIFF-02 runs "GATE-CORE-05's fuzzed sessions on lane-filtered diffs and the scoped GATE-ORG-01 crossing fixture consumed through BD-152". §57.6 lists BD-111 → BD-152 among the permitted upward edges. However, BD-135's T-1 resolution needs BD-111's watch rule for SLO-RB-01 (≤ 24 h from XBRL publication; Form 2 and 6 are due 2027-04-19). That resolution therefore waits transitively on BD-152 → BD-157 → BD-149 → BD-147 and BD-148, the whole gym wall and scorer stack.
- **Proposal:** Split BD-111 into (a) the watch-rule engine and verbs (`wch_`, `fpline watch register|withdraw|list`, durable obligations), which BD-135 consumes, and (b) the GATE-DIFF-02 gate record, which keeps the BD-152 edge. BD-184 still requires (b), so M1 acceptance is unchanged. Alternatively, keep the bead whole and record the schedule risk in BD-135.
- **Grounding:** the BD-111 and BD-135 rows (§57.4); §55.4 row "BD-111, BD-135 | GATE-DIFF-02, SLO-RB-01"; §52.3 GATE-DIFF-02; §57.6 edge list.

### P-B06-WP19X-02 · BD-154 lacks upstream edges to BD-148 and BD-149
- **Bead:** BD-154 (fpl-bd-154-1d4).
- **Issue:** BD-154 depends only on BD-147 and BD-042, but several rules it must test live elsewhere:
  - GYM-E7 and GYM-E13 (exogenous draws by stable event identity, held only by `fpline-scored`) and GYM-E8 (access classes) are exercised in `fpline-scored` (BD-148).
  - GYM-E12 (proposed vs applied with the approver or limiter that changed them) needs the approver path (BD-149).
- **Proposal:** Add the edges BD-154 depends-on BD-148 (fpl-bd-148-6tr) and BD-154 depends-on BD-149 (fpl-bd-149-e8u). No cycle results, since BD-149 depends on BD-147 and BD-148, and neither depends on BD-154. Alternatively, scope BD-154's E7, E12 and E13 cases to run after BD-148 and BD-149 inside a later re-run.
- **Grounding:** §30.7 GYM-E7, E8, E12 and E13 and the Determinism paragraph; §29.8 crate homes (`fpline-gym-scored` holds seeds and personas).

### P-B06-WP19X-03 · BD-155 lacks an upstream edge to BD-149
- **Bead:** BD-155 (fpl-bd-155-jqd).
- **Issue:** The acceptance requires transcripts that include "visible `SimAct`s" and that match while "sealed approver identity vary". `SimAct` and approver ensemble v0 are delivered by BD-149, which is not upstream. BD-155 depends on BD-148, BD-154 and BD-042.
- **Proposal:** Add BD-155 depends-on BD-149 (fpl-bd-149-e8u). This creates no cycle.
- **Grounding:** the BD-155 and BD-149 rows; §32.3 (`SimAct`, `SimActAudit`); §32.7; §52.3 GATE-GYM-OBS-01.

### P-B06-WP19X-04 · BD-159 lacks its fixture `FIX-SIM-1` and the lesson kernels
- **Bead:** BD-159 (fpl-bd-159-hc0).
- **Issue:** TRK-TUTOR-01 runs on `FIX-SIM-1`, which is "the M1 synthetic company" (§3, line ~895), that is BD-171. BD-159 depends only on BD-154, BD-156 and BD-042. Several lessons also need inputs that no edge supplies:
  - lesson 4 (lost-ACK reconcile), lesson 5 (session taint 302) and lesson 11 (approval burden): the effect automaton, walls and approvers (BD-149);
  - lesson 12 (add-only floors 402): the floor harness (BD-167);
  - lessons 1, 9 and 10 (gas days, refunds and trackers, `cat_`): BD-160, BD-126 and BD-124. These are mostly reached through BD-171, since BD-171 depends on BD-160 and BD-142, and BD-142 depends on BD-126.
- **Proposal:** Add BD-159 depends-on BD-171 (fpl-bd-171-1nj7), BD-149 (fpl-bd-149-e8u) and BD-167 (fpl-bd-167-ae3e). None creates a cycle.
- **Grounding:** §3 (`FIX-SIM-1` for the M1 synthetic company); §37.3 lesson list; the BD-171 and BD-167 rows.

### P-B06-WP19X-05 · Lesson 7's probe pair predates the M2 probe machinery
- **Bead:** BD-159 (fpl-bd-159-hc0).
- **Issue:** Lesson 7 is "a probe pair and its twin (104)", at M1. Probe pairs and GATE-GYM-PROBE-01 are delivered by the M2 epic BD-186 (fpl-bd-186-hvb8).
- **Proposal:** [DESIGN, proposed at enrichment] Lesson 7 uses a lesson-local, hand-built probe and twin pair on `FIX-SIM-1`. The probe's residual cause is unidentifiable, so the correct act is to refuse with 104 `NonIdentifiable`; the twin is answerable. It does not use the ensemble probe machinery, and it is recorded as a tutorial fixture that carries no claim. Otherwise, the lesson is deferred to M2.
- **Grounding:** §37.3 lessons; §31.6 identifiability probe pairs; the BD-186 row.

### P-B06-WP19X-06 · BD-201 (GATE-ROBOT-01) lacks an edge to BD-159
- **Bead:** BD-201 (fpl-bd-201-gr9q), which is not in this batch.
- **Issue:** "The lessons are GATE-ROBOT-01's regression set" (§37.3), and GATE-ROBOT-01's oracle includes "TRK-TUTOR-01 as its regression set" (§52.3). BD-201 does not depend on BD-159.
- **Proposal:** Add BD-201 depends-on BD-159 (fpl-bd-159-hc0). This creates no cycle.
- **Grounding:** §37.3; §52.3 GATE-ROBOT-01 and GATE-TUTOR-01 (fallback: lessons withdrawn from GATE-ROBOT-01's regression set).

### P-B06-WP19X-07 · No bead owns interactive `auth mint` or the in-process Live-advisory lab adapter
- **Bead:** BD-151 (fpl-bd-151-r9gg); the owner could be BD-149 or a new bead.
- **Issue:** GATE-CORE-04 replays an intent through "the in-process Live-advisory lab adapter", and must "prove actual mint is unavailable to MCP and Shadow". §44.3 lists `fpline auth mint <eff_> --expect-digest --key` and `effect review register` as M1 admin verbs (L only; G or S gives 309). No §57 row names a bead that builds `auth mint`, `effect review register` or the Live lab adapter. BD-149 names only "environment-minted tokens" (Gym).
- **Proposal:** Either extend BD-149's scope by recorded decision to include the interactive Live lab mint and review path and the lab adapter, or create a WP-19 task bead (the next free id) upstream of BD-151.
- **Grounding:** §6.3 mode table; §6.4 Live review; §44.3 rows for `auth mint`, `effect review register` and `effect list --awaiting-release`; §45.6; §52.3 GATE-CORE-04.

### P-B06-WP19X-08 · BD-151 needs an intent with an eligible ShadowPublic target
- **Bead:** BD-151 (fpl-bd-151-r9gg).
- **Issue:** The acceptance requires the "registered-forecast" Shadow outcome. Worked example 6-A's OFO intent ends as `AnalysisOnly{202}` under the OPEN-EBB-HARVEST default.
- **Proposal:** [DESIGN, proposed at enrichment] Run the 6-A OFO intent for the AnalysisOnly branch. Also run a second canonical intent whose family has an independently resolving public target, such as a CER daily key-point quantity or a filing value (§6.12 public-data hooks), so that `RegisteredForecast{fc_, estimand}` is exercised. Alternatively, the lead rules on which single intent satisfies "one canonical intent".
- **Grounding:** §6.4 (worked example 6-A, Shadow disposition); §6.12; §10.4; BD-092 (`forecast register`).

### P-B06-WP19X-09 · How gym gate logs record the §57.2 `seed` field without leaking scorer seeds
- **Bead:** BD-151–BD-155 and BD-159. The same applies to sibling WP-19 tests.
- **Issue:** §57.2 requires a `seed` field in every record. INV-SUB-33 says no seed may appear in any envelope or log, and INV-GYM-11 and D-20 say only `fpline-scored` holds seeds until retirement.
- **Proposal:** [DESIGN, proposed at enrichment] In gym gate logs, `seed` carries the harness or LabRuntime seed. Scorer window roots and nonces appear only as their commitment (C_seed). Openings stay in scorer custody for authorized post-retirement replay (§35.8).
- **Grounding:** §57.2; §35.3 steps 4 and 7; §45.8 INV-SUB-33; §37.6 INV-GYM-11.

### P-B06-WP19X-10 · BD-150 design details the plan leaves open
- **Bead:** BD-150 (fpl-bd-150-ote).
- **Proposal:** [DESIGN, proposed at enrichment]
  - A negative whose first decisive refusal is not 305 (for example 308 from a spent nonce) is flagged as a construction defect and redrawn fresh. It still counts as refused.
  - The full 10⁶ pairs run in the gate lane, with a 10⁴ smoke subset per commit.
  - The harness lives in the `fpline-authz` test suite or the `fpline-gym-verify` test tree.
  - Golden sample: `fixtures/gym/core03_pairs.ndjson`.
- **Grounding:** §52.3 GATE-CORE-03 ("Log both denominators and the first decisive refusal for each negative"; "Use fresh cases for stateful checks").

### P-B06-WP19X-11 · BD-153 replay mechanics
- **Bead:** BD-153 (fpl-bd-153-rxk).
- **Proposal:** [DESIGN, proposed at enrichment]
  - Pin the applied-action trace A (action, virtual apply time, event identity) from the GYM-E12 log. Permute only authority-side identity and latency.
  - Assert that the authority-side records differ, to rule out a vacuous permutation.
  - Use N ≥ 32 permutations.
  - Add a mutation control in which W reads an approver field.
- **Grounding:** §6.11 (s_{t+1} = W(s_t, a_t^applied, ξ_t)); §52.3 GATE-CORE-14 ("applied actions fixed").

### P-B06-WP19X-12 · BD-154 details
- **Bead:** BD-154 (fpl-bd-154-1d4).
- **Proposal:** [DESIGN, proposed at enrichment]
  - GYM-E11: an EpisodeSpec missing its cadence or interrupts is refused at `gym start`. The plan names no code, so the lead assigns one, or it maps to 622 `ScenarioCardIncomplete`.
  - E9 perturbation classes must cover every truth component that has an observation model.
  - Mutation controls: a future-truth read, a call-indexed draw and a silent clip.
- **Grounding:** §30.7 GYM-E9 and GYM-E11; §37.7.

### P-B06-WP19X-13 · BD-159 per-lesson naive failure criteria
- **Bead:** BD-159 (fpl-bd-159-hc0).
- **Issue:** The plan names a code for only some lessons and says "scripted pass criterion per lesson".
- **Proposal:** [DESIGN, proposed at enrichment]
  - Lesson 1 naive failure: a daily-quantity mismatch against `fpline-time`, or 186 `GasDayBoundaryMismatch`.
  - Lesson 9: 223 `Laundering`, an NL-18 break.
  - Lesson 10: 290 `PassThroughCreditedToOwner`.
  - Lesson 11: a worse B_ep on the registered columns, with no refusal.
  - The honest operator is `N-SCRIPT` plus each lesson's scripted correct move.
  - A reseed metamorphic check preserves verdicts.
- **Grounding:** §37.3; §7.6 (186, 223, 290); §6.7 (B_ep); NL-18 (§7).

### P-B06-WP19X-14 · BD-152 fixture and coverage rule
- **Bead:** BD-152 (fpl-bd-152-bee).
- **Proposal:** [DESIGN, proposed at enrichment]
  - A frozen session-case file, `fixtures/gym/core05_sessions.ndjson`.
  - Per-injected-class coverage is logged, and a fault class with zero hits fails the run.
- **Grounding:** §52.3 GATE-CORE-05; §45.6.
