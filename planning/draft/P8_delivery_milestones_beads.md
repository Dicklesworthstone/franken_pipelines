# PART VIII — DELIVERY

This Part sets the order of work. §55 defines seven milestones, M0 to M6, on a ladder of about 36 months starting in
December 2026. The wedge comes first, and every acceptance is written as gate pass rules. §56 divides the work into 32
work packages, WP-00 to WP-31, where WP-31 is the program lane of §55.12. §57 lists the first 263 beads: M0 and M1 as tasks and tests, M2 to M6 as epics (plus two M2 tasks, BD-234 and BD-235, and one M2 test, BD-237), and the program lane's epics (BD-244 to BD-263).

**Sources.** Binding sources and their precedence are §0.8's. <!-- plan-lint: allow XREF-BROKEN -->
This Part also draws on B5 §7–§8 and B3 §7–§8, on the gate register (§52.3), whose ids and aliases it uses, and on
the milestone placements in Parts II to VI, with §42.3 for each crate's first-ship milestone. A bare X-, E-, P-, C- or
A- id names a round-5 review item (`planning/review/R5-ext1.md`); a gate conflict is cited as "P7 §52.5 C-nn" or
"P7 C-nn".

The depth model is the mining plan's Part VI (§37–§39).

**Labels.** Every calendar month, size and bead count here is a [TARGET]. Nothing in this Part has run. The
graph facts in §57.6 come from a planning script run once over this Part's tables (a planning quickie, single run). They
were not produced by `br` or `bv`. What actually happens (dates, gate records, slips) goes in the delivery log in
`docs/delivery/`, never in this plan (§0.7).

**Months.** Month 1 is December 2026, month 12 is November 2027 and month 36 is November 2029. B5 §7.2 used
"M4" to mean month 4 (March 2027). Those labels collide with milestone names, so this Part writes months as "month n"
and keeps M0–M6 for milestones only.

## 55. Milestones M0–M6 and the wedge

### 55.1 The wedge and how a milestone is accepted

**The wedge [DESIGN].** The first product is Ratebase, anchored on the 1 July oil-index ceiling (D-11). At M0 it is:

- the Commission's own workpapers reproduced exactly: KA-RB-01 on both RM26-6 workpapers, to ≤ 1×10⁻⁹ pp;
- the ceiling, Keystone and census fixtures KA-RB-02, -03 and -04, behind the blocking mutation gate GATE-RB-04;
- KA-RB-01R (independent filing lineage) and KA-RB-GAS (staff earned-equity ROE), registered and reported at M0,
  each blocking only its own downstream claim (D-12);
- a registered nowcast of the 1 July 2027 ceilings, committed before the Commission's index order. Its base year is
  already partly observed, so it shows the register-before-resolve mechanics and reproduction accuracy, never
  prospective skill (BD-095; B7 F67);
- screens whose dispositions are consistent, explained, issuer discrepancy, undecidable or refused, never
  "over-earning".

Its first users are agents working through the `fpline` verbs. Its first readers are rate analysts, shipper counsel and
investor analysts. Which of them is reached is OPEN-RB-ADOPTION; until the owner decides, packets go only to private
reader trials inside the project (D-12 default).

**Why this wedge.** Ratebase needs no hydraulics, no operator data and no frankensim. Its truth can be checked to
1×10⁻⁹ pp against the Commission's own workpapers (D-11, B7). Two alternatives lose:

- **Physics first.** It has no public calibration target. No US interstate pipeline publishes the daily two-sided
  flows and withheld pressures that real hydraulic calibration needs (D-14, B7).
- **A fuel-and-LAUF loss product (H-B5-1).** About 37% of filers report negative annual LAUF (ΔE-B5-3), so a loss
  ranking would mostly rank reporting conventions. It survives only as the M1 fuel and retention ledger.

**Acceptance [DESIGN].** The acceptance bead (BD-107, BD-184, BD-204, BD-215, BD-223, BD-226 or BD-231) writes
the corresponding GATE-DLV-00…06 receipt under §51.10. `fpline gate check --milestone Mn` evaluates the registered
required stages and their classes for one candidate commit and evidence cut. The §55 tables are generated views of
those stages and producers, with links to their governing predicates. The delivery target date passes independently
of acceptance. The end-to-end evidence contract is GATE-COUP-03 (§52.3, §57.2).

**Owner decisions [DESIGN; D-12].** Each D-I item uses its recorded default until `fpline open resolve` logs a
change (IW-11). `fpline open list --owner --blocking Mn` shows the relevant queue; §54.2 also records the
pre-BD-001 roster decision. A gate that needs an owner item is class `cond:<OPEN-id>` (§51.10), so
the default's fallback, not the decision, closes the row; a denial keeps the default, and an approval adds a scope
that needs its own PASS before a release includes it. Every default this Part relies on is the one in §54.2's
"Default until decided" column. For OPEN-FSIM-LICENSE, the identical rider ships in asupersync and frankensqlite,
which M0 links, so question (b) is decided before BD-001, and BD-001's roster records each runner's operator and
model family and, for covered work, the id of the owner's recorded decision that permits it (L2-02; RISK-01).

**What each milestone below gives.** Each of §55.3 to §55.9 gives:

- purpose and the reader or user served;
- deliverables: crates (REGISTRIES (d) names, first shipped at P5 §42.3's milestone), verbs, objects and datasets;
- acceptance gates: the bead that writes each record, the gate, and its pass rule as summarised from §52.3, which is
  the single definition point for every GATE and KILL id and governs wherever the wording differs;
- the dependency firewall;
- kill and continue rules;
- the TARGET window.

### 55.2 The ladder and its outside clocks

| Milestone | TARGET window | Months | Acceptance by [TARGET] | Outside clocks in the window [FACT rule; computed date] |
|---|---|---|---|---|
| M0 | Dec 2026 – Feb 2027 | 1–3 | Fri 2027-02-26 | Q3 2026 Form 6-Q and nonmajor 3-Q due 2026-12-09. The December 2026 PPI-FG is expected in January 2027 [HYP; release date not verified]. Register T-1 and the 1 July 2027 ceiling nowcasts by 2027-02-26. Apply the earliest applicable cutoff under §19.8.7 and GATE-CORE-12, including the Commission's index order, first verifiable disclosure of the target, and, for the multiplier, BLS's release of December 2026 PPI-FG |
| M1 | Mar – May 2027 | 4–6 | Fri 2027-05-28 | Form 2 and Form 6 for 2026 are due April 18, a Sunday, so the deadline is Mon 2027-04-19 (18 CFR 260.1(b)(2), 357.2(b)(2), 385.2007(a)(2)). T-2 review in May. Q2 2027 3-Q families committed before Thu 2027-04-01. GATE-MKT-01's ≥ 26 counted weekly resolutions by M2 need the first counted EIA weekly commitment before the storage week starting Sat 2027-05-22 [HYP; assumes the report is released on the Thursday after each Friday week-end], so BD-136 registers from M0 |
| M2 | Jun – Nov 2027 | 7–12 | Tue 2027-11-30 (program gate) | Q1 2027 major 3-Q due Tue 2027-06-01 (day 60 is a Sunday; 31 May is Memorial Day). Q1 6-Q due 2027-06-09. 1 July 2027 index ceilings. Q2 3-Q due 2027-08-30 and 6-Q 2027-09-08. Q3 3-Q due 2027-11-29, one day before acceptance; the nonmajor Q3 3-Q (due 2027-12-09) resolves after M2 |
| M3 | Dec 2027 – May 2028 | 13–18 | Wed 2028-05-31 | Q3 2027 6-Q due 2027-12-09. Form 2 and Form 6 for 2027 due Tue 2028-04-18 |
| M4 | Jun – Nov 2028 | 19–24 | Thu 2028-11-30 | 1 July 2028 index ceilings |
| M5 | Dec 2028 – May 2029 | 25–30 | Thu 2029-05-31 | Form 2 and Form 6 for 2028 due Wed 2029-04-18 |
| M6 | Jun – Nov 2029 | 31–36 | Fri 2029-11-30 | — |

The deadlines come from 18 CFR 260.300(b)(2)(vii) (major 3-Q, 60 days), (b)(3)(vii) (nonmajor 3-Q, 70 days) and
357.4(b)(2)(vii) (6-Q, 70 days) [FACT, eCFR edition 2026-11-18, fetched 2026-11-27]. A deadline that falls on a
weekend or holiday moves to the next business day (385.2007(a)(2)). Business days come from the source-linked,
versioned calendar of the deadline's own jurisdiction (P5 §38.5) [DESIGN]. A deadline whose applicable calendar is
missing is typed unavailable, never computed on an assumed calendar.

**Continuous work beside the ladder.** Some work is not milestone-bound and runs from week 1 under GATE-DATA-03
politeness:

- the eCollection RSS (daily), CER files (monthly) and eTariff diffs (weekly);
- the eCFR quote check from M0 and the pending-rule watch from M1 (GATE-REG-01, GATE-REG-02, IW-08; PHMSA-2025-0019 is pending);
- the EBB archive (WP-06), only if the owner approves OPEN-EBB-HARVEST; the default is no collection;
- the GATE-FSIM-LEAF-01 downstream spike, a bounded M0–M1 track due at the end of M1 (D-28), in no M0–M2 acceptance
  closure (D-12); its recorded result, pass or fail, informs M3's leaf admission (BD-205) and the M3 design freeze;
- the upstream asks (WP-18, WP-22, WP-23, WP-26).

D-12 (B7) allows collection and bounded integration proofs to run in parallel with the ladder, provided no M0–M2
acceptance depends on them (§55.10).

**Why this spacing [DESIGN].** Each spacing choice has a reason:

- **M0 is three months.** It must close before the first resolving publication. Annual filings arrive by 2027-04-19,
  and early filers sooner.
- **M2 closes at month 12.** D-12 makes M2 the 12-month demonstrator and program gate, and B5 §8 puts the program
  gate at month 12.
- **M3 to M6 get six months each.** That is the pace B5 and B3 give physics and commercial work.

The alternative was to take B5's month labels and place milestones on them. It loses because those labels put T-1
registration in month 4. That is too late: by then the 3-Q filings have revealed about nine months of 2026, and the
earliest annual filings may already be out (§55.11).

### 55.3 M0 — Ratebase reproduction and the Trench spine (months 1–3)

**Purpose.** M0 proves the filing spine. The system must:

- reproduce the Commission's own numbers exactly from public bytes;
- replay any past state at its anchor;
- register forecasts before the filings that resolve them.

B7's D-12 names three M0 deliverables:

- the Trench filing spine, with provenance and replay;
- the public July ceiling calculation;
- a first dated PositionEvent calendar slice from public rate orders and a public contract filing.

**Reader or user.** Agents using the Ratebase verbs and the M0 reader questions (IW-03), and the owner reviewing the
M0 record. There is no outside reader yet.

**Deliverables.**

- **Crates (P5 §42.3's 31 M0 crates).**
  - S0: `fpline-core`, `-formats`, `-units`, `-money`, `-time`, `-registry` (with the `wording` module, IW-12),
    `-envelope`.
  - R: `-runtime`, `-ledger` (Trench), `-object`, `-projection`.
  - K: `-claim`, `-authz` (worlds and principals; tokens and walls at M1), `-automata` (durable obligations),
    `-forecast`, `-cos`, `-regscreen`, `-ratebase`, the ceiling slice of `-tariff` and the Page 700 re-render slice of
    `-stamp`.
  - V: `-harvest`, `-filing`, `-xbrl`, the identity slice of `-crosswalk`, and `-fa-bridge` (the shadow executor
    only).
  - H/U: `-service`, `-verbs`, `-cli`.
  - T: `-lab`, `-coupon`, `xtask`.
- **Verbs (§44.3).** `fpline survey source harvest`, `fpline ratebase known-answer run <KA-RB-nn>`,
  `ratebase screen run`, `fpline packet prepare --kind ratebase` (internal drafts only at M0), `fpline forecast
  register`, `fpline filing get <ff_> --as-of <anc_>`, `fpline tariff ceiling run`, `fpline doctor`, `fpline repair
  prepare` and `repair run <digest>`, `fpline robot-docs`, `fpline explain <id>` (IW-01), `fpline anchor diff`
  (IW-05), `fpline gate list|show|check|run` and `gate register` (IW-07), `fpline reg show|diff` (IW-08),
  `fpline question list|show|run` (IW-03), `fpline open list|show|resolve` (IW-11) and `fpline oracle verify`
  (§51.11). No M0 verb releases an effect; release is `fpline auth mint`, an admin verb in Live only.
  - Also at M0, with their P5 §44.3 rows: `fpline replay bundle prepare|show|verify` and `replay restore run`,
    whose handlers and `registries/replay_classes.toml` BD-308 ships (§39.13); `fpline cert show` (BD-046 provider,
    BD-045 CLI binding); and the lead-only `fpline gate decision register` for CELL-DEC's `dec_` stop, resume and
    continue records (BD-310, BD-108; P5 §§44.3–44.4).
- **Objects.**
  - Filings and evidence: `FilingFact` (`ff_`), `Claim`, `LegalFact`, `BoundaryCoverage` (`bcv_`), `RegulationText`.
  - Calendar: the `PositionEvent` (`pev_`) calendar slice.
  - Harvest records: `SourceCard`, `HarvestRun`, `RawObject`.
  - Decisions: the 1 July ceiling decision record, the SYS slot records, `ForecastRegistration`s with blinded
    external commitments, `GateRecord`s (`gtr_`), `QuestionCard`s and owner decision records (`odr_`).
  - The SYS slot records are typed, independently versioned `sys_` designations (P0 §0.3). BD-087 writes them
    through `fpline survey slot register` (P5 §44.3) and emits `GATE-SYS-01/M0/coverage` from BD-059's coverage
    input. BD-097 validates the stage selector and BD-107 cites the coverage witness and its bound slot version.
  - Manifold at M0: the decision header schema and the declared Q-DEC registry rows (P3d §26.13). BD-048 writes the
    rows, a bounded M0 schema child split from BD-132 ships the header, and BD-131 consumes both at M1. The deferred verbs and packet
    qualification stay where P3d places them.
- **Datasets.**
  - Filings: Form 2, 2-A, 3-Q, 6 and 6-Q as XBRL for 2021–2025 and as VFP DBF for 2020 and earlier. A pinned PUDL
    release is used for staging only, never as an oracle.
  - CER throughput CSVs.
  - Commission oracles: the RM26-6 workpapers (eLibrary 20251120-3018 and 20260424-4000) and the RM93-11 multiplier
    record.
  - BLS PPI-FG.
  - Tariffs and rules: SFPP tariff 198.32.0 Item 310, Epping 2.16.0 and IS25-634; eTariff for the eight pipelines in P6 §47.9; eCFR
    editions.
  - The NGA §5 staff-ROE appendices.
  - Crosswalk identity pins (BD-288): the `phmsa.files` OPID list, NPMS county mileage and an independent EIA-176
    capture under its own source terms. PHMSA annual reports and the other `eia.files` stay at M1 (§55.4; P6 §47.9),
    and no M1 file enters BD-072's closure.
  - No EBB bytes under the OPEN-EBB-HARVEST default.

**Acceptance gates.**

| Bead | Gate | Pass rule [TARGET; oracle values FACT per §51.4] |
|---|---|---|
| BD-236 | GATE-RB-01 | The M0 set of D-12 (B7): both KA-RB-01 replays, both KA-RB-02 M0 stages, KA-RB-03, KA-RB-04 and GATE-RB-04 pass on M0-ingested inputs. BD-236 binds both same-cut filing-spine roots under §52.3 and P3b §19.8.6. BD-107 requires both KA-RB-02 receipts on that same cut. [DESIGN] KA-RB-01R and KA-RB-GAS are registered and their statuses published |
| BD-076 | KA-RB-01 | Exact CID sets, weights and counts (196/156 NOPR, 195/155 final); \|Δ\| ≤ 1×10⁻⁹ pp against −1.423294048624 and −0.547985307557; published rounding −1.42 and −0.55 |
| BD-078 | `KA-RB-02/M0/multiplier` (class `pass`) | Six decimals on the ten applicable 2017–2026 notice values and four 2021–2024 lower-regime vintages (1.014290 for July 2026) |
| BD-079 | `KA-RB-02/M0/movement` (class `pass`) | SFPP's ten pairs and Item 310 exact to 0.01¢/bbl. Epping: 32.00¢ prior rate, 139.06¢ prior ceiling, 141.84¢ effective 1 August 2025 under the July 2025 notice and erratum (§19.8.6), with the above-threshold flag and the observed acceptance without investigation. Spreads −1.280306 pp and +354.051974 pp |
| BD-080 | KA-RB-03 | Keystone CER Haskett heavy + light (12 months, 24 product-month rows a year) against Page 700 line 11: \|relative Δ\| ≤ 1% in each of 2020–2025 |
| BD-083 | KA-RB-04 | Latest vintage per (CID, calendar start, calendar end, non-total system-axis member), 2025-04-01 calculation linkbase; frozen tallies 508/508, 491/508 and 512/537; flags 29 and 3; tolerance max(1 Dth, 10⁻⁶ × line 16) |
| BD-082 | GATE-RB-04 | Blocking mutation gate: 100% detection in each of the 12 listed classes (8 deterministic at one trial each, 4 stochastic at 200 seeded trials each), and 100% at the responsible direct control for every seeded identity, period/vintage, scale, duplicate and silent-drop fault; the macro-average is reported, never binding (B7 F43) |
| BD-077, BD-086 | KA-RB-01R, KA-RB-GAS (reported) | KA-RB-01R: pass, or failed/incomplete with residuals, the 192/154 and 192/152 proxies kept as failed tests. KA-RB-GAS: full pinned Appendix panel, match denominator, unresolved NGPL years and residuals reported at display precision (M0 closes on the reported attempt; pass required before staff-comparable claims) |
| BD-074, BD-091 | GATE-TRF-01 (alias GATE-TRF-COS; reported) | ≥ 95% of complete Page 700 records within $1 over the declared production cohort; incomplete records refused; both denominators published; with the applicable row oracle (M1) it gates every CosShadow assurance, and until both pass dependent outputs are `screen-only` (B7 F61) |
| BD-075 | GATE-TRF-01 cohort probe (reported) | B7's staging probe rerun with an archived script; its counts replace the [HYP] figures (F71) and change no threshold |
| BD-095 | `KA-RB-02/M0/ceiling-nowcast` (class `record`) | Typed report for the 1 July 2027 ceiling nowcast, cited by BD-107 apart from GATE-CORE-12. Committed with a blinded RFC 3161 or transparency-log receipt before the Commission's index order and, for the multiplier, before BLS releases December 2026 PPI-FG (§19.8.7, including first verifiable disclosure of the target); reported as mechanics and reproduction accuracy, never counted as skill (B7 F67) |
| BD-087 (using BD-059's coverage input) | `GATE-SYS-01/M0/coverage` (class `pass`), GATE-DATA-08 (BD-059) | As §52.3, on the D-14 slots: SYS-GAS-1 Alliance (boundary and rate), SYS-GAS-2 Viking (provisional; pre-ranked fallback OPEN-SYS-GAS-2-FALLBACK), SYS-HYD-1, SYS-LIQ-1 Keystone and SYS-LIQ-2 SFPP; BoundaryCoverage within 0.1 pp of B7 (Alliance minimum 87.57%, Viking minimum 80.66%), with per-window receipts and seeded missing/duplicate-day rejection; GTN and NBPL recorded as demoted |
| BD-040, BD-020, BD-007, BD-101 | GATE-CORE-01, -02 | PO-CORE-01 to -04 hold in 100% of cases, NL-1 to NL-23 included, with §7.4's transform and calibration-transport fixtures and the `ClaimState` fixtures (E-02, E-03, E-04); 0 hard-false flags true or missing in 10⁶ fuzzed exports. GATE-CORE-02 is computed from three keyed `pass` stages, each with its own receipt: `GATE-CORE-02/M0/golden` (BD-020), `M0/static` (BD-007) and `M0/export_fuzz` (BD-101) (§52.3) |
| BD-098, BD-016, BD-030 | GATE-CORE-06, -09, -10 | GATE-CORE-06's 50 of 50 eTariff records and operative-basis fixtures (§8.8); cycle table and DST gas days exact against BD-265's temporal oracle pack (Order No. 809, three current tariffs and the IANA snapshot), a reviewed BD-041 capture upstream of BD-016 that leaves BD-232's allow-list unchanged; GATE-CORE-10's 30 gas days rebuilt bit-identically with 0 lookahead, including the early-posting and issuer-revision-order cases (§9.8) and an as-of persistence null built only from the last CER value disclosed by the issue anchor (E-15) |
| BD-095, BD-039 | `GATE-CORE-12/M0/internal` (BD-095, class `pass`), GATE-CORE-16 (BD-039) | On the M0 candidate cut, 100% of registrations carry a verified external receipt; a forecast counts only if its receipt precedes both the target period's start and the earliest verifiable public disclosure (D-26; every T-1 and ceiling registration is therefore a nowcast, reported and never counted); proper scores match closed forms to 10⁻¹², and each score names its elicited object and passes GATE-CORE-16’s weight, ties and certified-error fixtures (AM-43) |
| BD-021, BD-012 | GATE-UNITS-01, GATE-DET-01 (exact scope) | KA-SUB-01..05 and -08. Portable `blake3` digests and `det` results are bit-identical on both determinism lanes |
| BD-100 | GATE-STORE-01 (K ∧ F) | On each BuildProfile that ships projections, the KILL-FSQL profile included: stage `k`, identical digests on two rebuilds with log and projected answers agreeing on high-scale, negative and out-of-range values and no silent coercion; stage `f`, the full Ratebase rebuild in ≤ 10 min (SLO-SUB-03). Each stage keeps its own record (A-10) |
| BD-238 | INT-AS-001 (per BuildProfile) | On the profiles BD-004 declares in `registries/build_profiles.toml`, with separate `M0/profile:m0` and `M0/profile:m0-kill-fsql` witnesses (§52.4): the M0 profile and the M0 KILL-FSQL fallback profile each resolve in their own cargo invocation to exactly one approved asupersync identity per runtime process, fsqlite only where a shipped feature consumes it, and no forbidden runtime in any production closure; the seeded duplicate-identity, forbidden-crate and accidental-activation profiles fail (A-04, A-08) |
| BD-239 | GATE-RESTORE-01 (M0 stage) | On BD-308's shipped replay bundle and restore handlers and `registries/replay_classes.toml` profiles: a sealed-cut backup of the M0 `Durable` contexts restores onto an empty host at `integrity` and `decode`; projections rebuild to GATE-STORE-01's digests and every anchor verifies (A-07) |
| BD-240 | GATE-RB-05 (class `record`) | The Ratebase release receipt lists exactly the capabilities it qualifies and the records behind each, from a closure that holds no current WP-17 bead (Stamp's BD-091 included; §52.3); a failed shadow AFUDC leaves it passing while a separate unmet platform prerequisite keeps GATE-DLV-00 open; a mutated index source or ceiling formula fails it and every dependent platform record (§52.5 C-39; R5-ext1 C-20) |
| BD-010, BD-102, BD-009 | GATE-SCOPE-01, GATE-NAME-01, `GATE-VERBS-01/M0/cli` (BD-102, class `pass`), GATE-PLAN-LINT-01 | Every xtask check fails on its seeded violation; `GATE-SCOPE-01/M0/profiles` is BD-010's immutable pack, bound to the unmodified candidate and rules, which BD-097 validates and registers and BD-107 cites as a computed stage (§51.10); BD-107 cites BD-102's M0 CLI witness on the candidate cut: the eligible examples pass and generated schemas and cluster assignments validate, with BD-044's library fixtures first and BD-281's real-binary replay of `already_prepared`, FPLINE-REF-560 and FPLINE-REF-305 recorded on one eligible candidate cut that BD-102 and BD-107 cite; MCP/TUI parity uses `GATE-VERBS-01/M1/transport` (§55.4); `plan_lint` reports zero errors in CI (IW-01) |
| BD-019, BD-096 | GATE-WORD-01, GATE-QST-01 | Wording lint: zero false negatives and ≤ 2% false positives on 300 sentence pairs (IW-12); every M0 question runs on `FIX-PUB-1` and matches its golden envelope (IW-03) |
| BD-066 | GATE-REG-01 (M0 part) | 100% of quoted CFR spans in the plan and the registries verify against their pinned eCFR editions (IW-08) |
| BD-097, BD-027, BD-047 | GATE-GATE-01, GATE-DIFF-01, GATE-OPEN-01 | Every GATE-, KA- and KILL- id has a `gates.toml` row with a command or a declared manual evidence kind (IW-07), and BD-097 owns the CELL-GATE context and its single CI writer, built on BD-026's Trench primitives; anchor diffs compose and replay byte for byte (IW-05); every OPEN has an owner, a default and `blocks` (IW-11) |
| BD-103 | GATE-SEC-01 | `deny` clean, SBOM, secret scan, 10⁶ fuzz inputs per registered deployed parser in BD-011's target census, on every M0 candidate, including the RSS, eCFR, BLS and EIA targets (P5 §45.6), with BD-071's optional EBB target outside, and the per-BuildProfile native-component and unsafe/FFI inventory (§52.3) |
| BD-049, BD-099, BD-050 | GATE-DATA-01, -02, -03 | 100% of SourceCards complete with the admitted link plan (`GATE-DATA-01/M0/catalogue`, BD-049) and the §47.3-admitted weekly link check against that catalogue (`GATE-DATA-01/M0/linkcheck.weekly`, BD-050), each a separate record that BD-102 and BD-240 consume; 100% of facts traced to raw bytes and re-parsed bit for bit, with 100% detection in each §47.12 seeded class at its direct control (BD-099); 0 over-budget or disallowed requests or admissions over 30 days (off-by-default archive and key-only endpoints recorded unattempted; BD-232 handoff preserves cursor, original request times and residual host budget) |
| BD-410 (from BD-063), BD-411 (from BD-058), BD-052, BD-051 | KA-DATA-01..04 | eCFR byte equality; CER reported GJ (Emerson I ×37.500, Foothills ×37.80, Monchy 2020 exceptions frozen) ±0.01 GJ/d; eCollection counts; the Northwest vintage pair, read from BD-284's independently pinned and reviewed bytes, and §47.12 availability/revision-order fixtures |
| BD-410 (from BD-063), BD-091, BD-084 | KA-SUB-09, GATE-FILE-05, KA-MEAS-05 (M0 stage) | Tariff base and BTU rows match their pinned tariff spans and hashes exactly; Stamp's flag-content rows give 0 false negatives and ≤ 2% false positives; KA-MEAS-05 (class `pass`): every feasible frozen cross-schedule and CER exception is classified against BD-300's independent census (FIX-XSCHED-FUEL), with exact typed unsupported dispositions only where the census shows the comparison is infeasible, scope and locators kept, and both covered and unsupported cases tested |
| BD-073 | GATE-NET-XWALK-01 | Precision ≥ 0.98 at `known` on ≥ 100 audited links and calibration within ±0.05 in each supported confidence decile (§52.3). Thin-decile intervals are report-only; empty deciles report unsupported under OPEN-GYM-STAT-7 |
| BD-041, BD-039, BD-105 | GATE-COUP-01, -02, -03 | No oracle in any production closure; every planted control fails; the M0 script passes on the versioned `registries/gate_scenarios.toml` manifest frozen at the candidate cut, whose schema BD-105, BD-183 and BD-237 share (§52.3) |
| BD-104, BD-106 | GATE-COUP-04, GATE-COUP-02 (`M0/live-dependency`) | As §52.3, class `pass`: the four Ratebase metamorphic stages `GATE-COUP-04/M0/mr-1` to `mr-4` (BD-104) and the claim-scoped live-dependency stage (BD-106), each bound to its own subject so BD-107 cites keyed evidence |
| BD-282 | SLO-SUB-06, SLO-SUB-08 | Measured under P5 §39.12's M0 sampling rule on the shipped BD-045 and BD-046 binaries and BD-097's reference-runner manifest, after all three close; CLI and doctor outcomes are separate records, both cited by BD-107 |

KA-FA-01, -02 and -04 (BD-090) are optional at M0: run and reported if built, outside both the BD-107 and BD-240
closures, and required at M1 (§55.4; P3d §25.15; R5 C-20). If built at M0 they run in a neutral money-only KA
harness with no `fpline-books` edge, and M1's `fpline-books` proves the same math on the shared public test vectors
(P3d §25.15); neither path adds a BD-107 edge.

**Persistence support at M0 [DESIGN; OPEN-SUB-13].** M0 persistence work (BD-023, BD-031, BD-046) is candidate-only.
Doctor reports the candidate result and reports durability as unsupported until a matching independent
GATE-TRENCH-LAB-01 qualification (BD-109 at M1, or a separately registered M0 qualification) and the support ADR
are present (P5 §§39.3, 44.6). BD-107 records the host, device, filesystem and flush manifest and the rollout
boundary. GATE-SPEC-02 (BD-243, the release specification bundle)
is recorded before the first implementation baseline is frozen and is not an M0 acceptance row (P0 §0.9; A-09).

**Firewall.** The closure of BD-107 contains no EBB bead (WP-06), no data.ferc.gov key bead (BD-056), no FA bead, no
frankensim edge. The closure of BD-240, the Ratebase release receipt, contains no Ledger, shadow-executor, FA or gym
bead (WP-17's BD-090 and BD-142, WP-18, WP-19), recomputed in §57.6. It also contains no other current WP-17 bead:
Stamp's BD-091 is not a Ratebase release prerequisite until a scope ruling says otherwise, and BD-240 stays separate
from BD-107 (§52.3 GATE-RB-05). BD-067's EBB posture request stays outside this closure. BD-001 still requires the owner decision on
OPEN-FSIM-LICENSE question (b). M0–M2 carry no frankensim code, copied or linked:
`fpline-core::hash` wraps the crates.io `blake3` crate and `det` is pure Rust from pinned `libm` or in-house
code, as ADR-SUB decides at BD-012 (L2-01; §41.7).

**Kill and continue.**

- **If GATE-RB-01 fails.** GATE-RB-01 is a hard stop (class `pass`, §51.10), and its first eligible failure is an
  immediate recorded stop: M0 feature work stops, BD-236 writes the adverse gate record for each eligible verdict, and
  the lead records the stop in CELL-DEC at once, without waiting for BD-107, through `gate decision register`
  (BD-310). While M0 is open, the lead records the later B5 T-0 diagnosis and remediation decision, a separate step,
  through `gate decision register --decision resume --cite <gtr_>… --reason <text>` (BD-310; P5 §44.3), and the data
  or formula spine is fixed first (§52.3). BD-108 keeps only the final `continue` review after BD-107 and cites
  those records.
  Only an eligible new PASS lets BD-107 close M0. B5's looser kill (a NOPR miss above 0.05 pp or a final miss above
  0.10 pp) is superseded by B7's exact oracle.
- **If the mutation gate misses any class.** GATE-RB-04 blocks M0 (B7 F43): the missing direct control is added and
  the class re-run. No "filing-spine conformance" wording appears before it passes.
- **If KA-RB-01R or KA-RB-GAS fails.** This is not a milestone kill. No lineage or staff-comparable claim is made, the
  residuals are published, and BD-117 and BD-119 retry at M1.
- **A registration misses 2027-02-26.** The card is excluded with FPLINE-REF-608 and never back-dated.
- **Continue.** M1 is accepted only after BD-107 and BD-108 close (BD-108 records the `continue` decision in CELL-DEC); M1 beads
  may start earlier, as soon as their own dependencies close (§57.7 rule 7).

**TARGET window and size.** December 2026 to February 2027, accepted by Friday 2027-02-26. P5 §42.4 sizes the M0
slice of its 31 M0 crates at about 115 kLOC, or about 32 agent-days at 3,540 LOC per agent-day (MP §28) [HYP for
transfer], including the crosswalk, ceiling, Page 700 and authz slices and the gate, question, wording and watch
registries.

### 55.4 M1 — Packets, RateBasis, the retention ledger and synthetic company v0 (months 4–6)

KILL-GYM-HACK judges each registered exploit by its `DefenseContract` (§34.6; AM-36). AM-20's oriented aggregate
median survives only for roster controls.

**Purpose.** M1 turns reproduction into evidence a reader can use. It delivers:

- the D-39 commercial order: the versioned public CapacityRight pilot and PositionEvent calendar first, then
  ChallengePackets joined to RateBasis. CosShadow-based packets and assurances ship only after the applicable row oracle (KA-RB-05, or
  KA-RB-05/official if B3's oracle is unrecoverable) and GATE-TRF-COS pass; until then CosShadow output is
  `screen-only` with its gate status, and the independent M1 work continues (D-11, B7 F55, F61);
- the fuel and retention ledger;
- resolution of the first forecasts against the April 2027 filings;
- synthetic company v0, with dated expiry, approval and rate transitions and D-24 open balances;
- the deterministic agent workbench and the gym's shared tools;
- the first frozen gym contract (D-12, B7).

**Reader or user.**

- Agents on the workbench, starting with the TRK-TUTOR-01 ladder (IW-13).
- The first reviewers: the T-2 blind review as a private reader trial with at least two reader classes inside the
  project (`rdt_` records; OPEN-RB-ADOPTION default).
- The gym's first agent arms, on the toy world.

**Deliverables.**

- **Crates (P5 §42.3's 24 M1 crates).**
  - Commercial and decisions: `fpline-decide`, `-prover`, the `-firm` algebra, `-books` (synthetic v0), and the
    rest of `-tariff`.
  - Kernel slices: `-gasday` (Timely only), `-batch` (rules), `-hub` (`MarketDraw`) and the p.520 and p.508
    renderers in `-stamp`.
  - Safety: the regime rows in `-pigtrap`, `-girth`, `-hoop` and `-blowdown`; the closed-form cards in
    `-integrity`; the alarm and reportability automata in `-console` and `-tailboard` (gym only).
  - Gas properties: the clean-room `-eos` port, built in a pinned isolated workspace. BD-169 records an unqualified
    attempt with separate inventory, build and provenance evidence; qualification stays GATE-EOS-NIST's at M3
    (BD-206; FINAL D-18).
  - Data and retrieval: `-synth` (raking cards) and `-retrieve`.
  - Hydrotest: `-gym-contract`, `-gym-world`, `-gym-scored`, `-gym-verify` and the first `-gym-battery` arms.
  - Surfaces: `-mcp` and `-tui`; tokens and walls in `-authz`.
- **Verbs.** `fpline forecast resolve <fc_>`, `fpline watch register|withdraw|list` (IW-05), `fpline reg list --pending`
  (IW-08), a `check` twin for every `prepare` verb (IW-10), `fpline company show <id> --brief` on
  gym companies (IW-02), `fpline org show|check` and `fpline memo register|list` (IW-04), `fpline gym debrief
  show <ep_>` on discovery-lane episodes (IW-09), and the Gym `effect list --awaiting-release` slice (Live at M2,
  §44.3). The WF-10 post-close PPA path uses `fpline prover ppa prepare` (BD-112, BD-126). The M1 anchored evidence slice of
  `fpline tariff hazard run` is BD-127's. P5 §§44.3–44.4 own the effect classes and keys.
  A separate WP-15 producer supplies the bounded `firm renewal-value run` handler for Q-CAP-01 (§16.6, §44.3)
  on pinned inputs. Record unavailable valuation scope where those inputs are insufficient.
- **Objects.**
  - Rates: `ChallengePacket` (`pkt_`), `RateBasis` (`rbs_`), `CaptureAttribution` (`cat_`), `RegHazard` (`rhz_`),
    the per-tariff `CorrectionWindow`, the frozen KA-RB-05 row oracle.
  - Contracts: `CapacityRight` (`cr_`).
  - Decisions: the decision header and retrospective records; reader-trial records (`rdt_`), whose retrospective
    trials target typed `fid_` or `red_` records and are written by the authorized private trial recorder via `fpline manifold trial register` (P0 §0.3, P5 §44.3).
  - Gym: synthetic company v0, the gym contract v0 schemas (`franken.gym.<object>.v0`), `CompanyBrief` (`cbr_`),
    OrgSpec with its channel records, `WatchRule` (`wch_`) and `UntrustedText` (IW-06).
- **Datasets.**
  - The April 2027 Form 2 and Form 6 filings, which resolve T-1.
  - Form 549B scope from the posted Index of Customers snapshot under 284.13(c), read without a key (lead
    resolution of OPEN-DLV-6); the snapshot is a source distinct from the D-13 archive.
  - PHMSA annual-report files for the raking cards, staged by the M1 Survey capture feeding BD-164 (the M0 crosswalk
    reads only BD-288's pins; §55.3).
  - eTariff fuel provisions for 20 pipelines.

**Acceptance gates.**

| Bead | Gate | Pass rule [TARGET] |
|---|---|---|
| BD-134 | GATE-RB-02 (T-2, reported outside M1 acceptance under C-33) | Record whether ≥ 1 of 4 reviewers in the private reader trial says "would cite", read from `rdt_` records |
| BD-134 | GATE-DEC-01 | Two typed `fid_` or `red_` retrospective records reviewed by ≥ 2 reader classes in the private `rdt_` trial (§52.3); ≥ 1 of 2 judged decision-changing; BD-132 and BD-134 verify the private receipt and report |
| BD-129 | T-3 (`GATE-RB-06/M1/t3`; class `record` while OPEN-GYM-STAT-2 governs) | RateBasis classified with clause citations for pipelines carrying ≥ 80% of Page 700 revenue. Until §52.3 freezes the eligible and evidenced-revenue denominator and the middle outcome, BD-128, BD-129 and BD-184 report the result unqualified and promote no claim; the threshold and the kill rule below stand |
| BD-120 | T-4 (`GATE-RB-07/M1/t4`; class `record` while OPEN-GYM-STAT-2 governs) | Top-decile membership of the earned-return screen changes for ≤ 50% of names across C1–C3; otherwise deciles only. Until the churn denominator, tie rule and year aggregation are frozen, the result is unqualified and no rank is reported |
| BD-117 | KA-RB-01R | Exact row and cohort reconciliation and two-decimal agreement with −1.42 and −0.55, or a published failed or incomplete status |
| BD-118 | KA-RB-05 (M1, reported) | Record the availability-selected oracle and its attempt under §52.3, with row denominator, residuals and verdict. The oracle and production qualification govern downstream assurance independently of this stage's closure. |
| BD-119 | KA-RB-GAS (rebuild) | Independent Form 2/2-A and docket rebuild matches at display precision for every covered case; a covered mismatch is recorded as a failure, never as `undecidable`, and only an unsupported comparison is `undecidable` (§52.3); both denominators reported before any staff-comparable claim |
| BD-162, BD-122 | KA-MEAS-01, -03 | Each adjustment within 1 Dth and χ² within 10⁻³; NBPL and GTN 2021–2025 and Alliance 2022–2025 retention within ±0.65 MMDth on BD-122's pinned E104 cohort manifest, with Alliance 2021 (filed under the retained-LAUF element) reported as a non-comparable case outside the claimed reproduction (§52.3) |
| BD-233 | KILL-TRF-ORDER | On the case book frozen and receipted before any ratio is computed, each case's status frozen as demonstrably ≥ 3×, demonstrably below 3× or indeterminate (a zero or unresolved denominator is indeterminate), over the 10 gas and 5 crude pipelines (D-38): pass only if the lower qualifying share (confirmed ≥ 3× over total) exceeds 70%; trigger only if confirmed below-3× cases are at least 30% of total; otherwise record unresolved and keep the standing order without a build-order claim (§52.3) |
| BD-125 | GATE-TRF-03 | On a 20-pipeline panel and eligibility rule frozen before replay, ≥ 70% of retained-minus-used patterns predicted correctly on the registered denominator, with the total eligible, scored, correct and incomplete counts published. The kill, unqualified and pass bands use §52.3's lower and upper possible shares over the incomplete rows; a result whose shares straddle a decision threshold is withheld and qualifies nothing, so capture stays clause by clause. BD-125 and BD-184 exercise every branch; a cash-capture claim also replays the signed filed true-ups |
| BD-150, BD-151, BD-152 | GATE-CORE-03, -04, -05 | GATE-CORE-03's paired world-binding controls in §52.3. Also require identical normalized arguments and result or refusal schema with the four GATE-CORE-04 contexts and mode-specific outcomes, including the unminted Live lab state and unavailable mint through Shadow and MCP; 0 wall crossings in 10⁴, the §45.6 session cases included |
| BD-126, BD-160, BD-112, BD-153 | GATE-CORE-07, -08, -11, -14 | Refunds exact to the cent with applicable operative-remand exposure retained (§8.8); 0 `AllocationIncomplete` escapes and admitted PPAs supersede; successive in-window PPA vintages at one point each post deltas once, replays return the original result, stale competing predecessors refuse 561 and late PPAs refuse; physics bit-identical under permuted approvers |
| BD-118, BD-144 | GATE-TRF-01 (M1 attempt), KA-FILE-01 | Class `record` (§52.3): the qualification attempt receipted with both denominators, whatever its result; KA-FILE-01 (M1 base scope, class `record`) on the applicable row oracle's frozen rows, or a typed oracle-blocked record, with a passing `screen-only` guard whenever any assurance prerequisite is unpassed; assured renderer output requires KA-FILE-01, the row oracle and GATE-TRF-01 to pass |
| BD-126 | KA-TRF-01, KA-TRF-02 | Billing to the cent and to the Dth on §19.3's two-agreement fixture, with agreement authorization, determinant checks and two separately keyed signed post-close adjustment vintages for one agreement, then replay the first key. Reconcile each amount independently with no duplicate posting and retain both base bill receipts and the old close receipt; the §19.4 true-up roll-forward exact (90 Dth recovered, B = 0), with the late-PPA and capped-rate cases |
| BD-109 | GATE-TRENCH-LAB-01 | 1,000 seeded crash runs at every boundary of P5 §39.12's list: 0 divergence, 0 duplicate applies, 0 obligation leaks; PO-TRENCH-9's persistence faults and PO-TRENCH-10's seeded damage each reach their §39.11 F2 disposition (§52.3; A-05, A-06) |
| BD-143, BD-142, BD-144 | GATE-CLOSE-01, KA-FA-03, GATE-FILE-01 | Close requires complete evidence, closed title and no failed required `ClosePolicy` component (P5 §39.6; A-01). A physical discrepancy opens a case. Physical and tracker discrepancies block only where the cited rule requires the component. ADIT remeasurement exact; exact independent fact census and offline FERC validation on 20 Form 2 and 20 Form 6 filings (the round trip is a diagnostic) |
| BD-139, BD-140 | KA-CAP-01, GATE-CAP-02 | Every provision case matches its regulatory outcome; 0 invariant violations in 10⁴ sequences |
| BD-133 | KA-DEC-01, GATE-DEC-02 | EVSI $50.85M to 10⁻⁶; χ² test passes at α = 0.01, and an in-sample-maximum estimator and a policy that takes an expired alternative both fail |
| BD-160, BD-161 | KA-SCHED-01, -02, -04, -06; KA-LIQ-02..05 | Exact, as stated in the beads |
| BD-131, BD-167, BD-168, BD-166 | KA-MEAS-05 (M1 stage), KA-HOOP-06, KA-CON-02, KA-BLOW-02, GATE-BLOW-02 | Every eligible KA-MEAS-05 exception from BD-084's reviewable BD-300 census, and every retained-versus-used comparison against the independent M1 census frozen before the M1 replay (`KA-MEAS-05/M1/retained-used`, class `pass`; P3a §14.10), classified as a cleaning hazard or an issuer discrepancy, with typed reasons for infeasible comparisons (§52.3); reassessment calendars and run lengths exact; EPA's pinned W-14A/B example and both purge settings exact under §24.8; each touching NPRM or final rule in the derived Title 40 watch set opens a review within 7 days; finals re-version the row |
| BD-164 | GATE-DATA-07, KA-DATA-07 | Fitted marginals within 0.1 mi on the final support and held-out marginals within ±10% per bin, infeasible targets reported; zero accepted segments beyond their material card's mechanical limit in 10⁵ draws, with compliance labelled separately (KA-DATA-07; P-02) |
| BD-166, BD-167 | KA-PIG-04, -05; KA-HOOP-01..04; KA-NET-01; GATE-NET-REG-01; KA-FLU-03 | Exact to the stated precision |
| BD-167 | KILL-HOOP-1 | 0 floor-action violations in ≥ 10⁶ realisations under §22.10's full ID, scope, deadline, restrictions and discharge comparison; every seeded headline-preserving mutation fails |
| BD-168 | GATE-HOOP-TARP-01, KA-TAIL-01, GATE-CONSOLE-01 | 0 silent `Indeterminate` → `NotTriggered` and exactly one escalation per overdue occurrence; exact disposition and clock per action on ≥ 40 reportability cases; cadence calendars exact |
| BD-337, BD-168 | KILL-LIVE-CR (`M1/first-build`, `M1/console-tailboard`) | Class `pass` (§52.3). From the first Console and Tailboard build, the static dependency and release-routing check finds no path from a model crate to a controller-facing route, in the earliest relevant CI (BD-337); BD-168 runs it independently across the shipped M1 surface. M6's API stage extends the same check (§55.9; P3c §23.14) |
| BD-166, BD-165 | GATE-REG-01 (M1 part), GATE-REG-02 | Every regime row carries a CFR edition date; an injected staged-effective amendment marks every dependent row `stale` within one watch cycle, with publication, effective and compliance dates replayed exactly; a touching rule opens a review within 7 days |
| BD-154, BD-155 | GATE-GYM-STEP-01, -OBS-01, -SEAL-01 (local) | GYM-E1–E13 pass with 0 causality violations in 10⁴ and 0 reassigned draws (R1 AM-14); no truth recovered beyond what observations imply |
| BD-174 | KILL-GYM-MEANING (T1) | Kendall's W reported across members and across reseeds on the 3-node toy (K = 12, 8 arms, 20 seeds) |
| BD-176 | KILL-GYM-HACK (T2) | Every registered exploit's `DefenseContract` passes: its defence predicate holds against its matched control on its target, each declared exact tie holds in every paired window, and the battery-wide screen finds no undeclared gain, including on stochastic ties (§52.3; AM-36, superseding R1 AM-14's per-column rule; AM-20's roster median retained) |
| BD-123 | GATE-SYS-01 fallback roster | The SYS-GAS-2 roster, tie-break and windows are frozen and receipted before any fallback result is opened (F73, F78). The owner's designation is a separate `odr_` on the existing owner-decision rail, citing the frozen roster digest with scoped replay, so BD-123 and BD-211 keep the roster proof apart from the designation |
| BD-175 | KILL-RLPIPE token envelope (OPEN-018) | Charged tokens per call measured on T1 before the pilot is committed; the record states whether 12 cells at a mean ≤ 500,000,000 ÷ 41,472, 8 cells at a mean ≤ 500,000,000 ÷ 27,648, or neither fits before retries (F69; about 12,056.33 or 18,084.49 tokens per call) |
| BD-181, BD-182 | GATE-CHECK-01, GATE-SEC-TEXT-01 | INV-SUB-35 over 10⁴ fuzzed inputs per prepare verb (IW-10); ≥ 500 injection strings in `FIX-PUB-1` notices and tariff text never reach a guarded field (IW-06) |
| BD-157, BD-159, BD-158 | GATE-ORG-01, GATE-TUTOR-01, GATE-DEBRIEF-01, -02 | `org check` refuses 100% of the red-team set and invalid flows, and §6.10's crossing-trace and mode fixtures pass, including the injected disclosure and its remedy. Exactly one MF visibility transition occurs at the authorized posting receipt across lost-ACK replay (IW-04); the honest operator passes all 12 lessons and a naive agent fails each for its reason (IW-13); planted Δ_k recover on the single-event oracle and two-event rights fixture with exact paired reconciliation; debriefs of confirmation episodes of an unretired release refuse in 100% of attempts (IW-09) |
| BD-432 independent wall-filtering witness; BD-111 supplies the watch core and BD-135 filing clock | GATE-DIFF-02 | Lane-filtered anchor diffs and watch hits leak no walled records, counts or absences in GATE-CORE-05's fuzzed sessions and the scoped crossing fixture consumed through BD-152 (authorized posting appears after receipt once while protected source and pending state remain filtered); GATE-WALL-01 tests timings at M4 |
| BD-135 | SLO-RB-01 | On BD-111's separately shipped WatchRule and OB-WATCH core, ≤ 24 h from eCollection XBRL publication to updated screens and resolved registrations for the April 2027 filings (IW-05). BD-135 uses the core for the 2027-04-19 clock, while M1 acceptance still requires the independent GATE-DIFF-02 witness |
| BD-312, BD-152 | CELL-AUD (wall-test evidence) | The M1 Trench writer persists `AccessEvent` receipts for BD-152's audit and cross-wall tests and BD-184's applicable evidence (P5 §§39.2, 45.3). Each wall retains its own index |
| BD-172 | Synthetic COS known answer | The synthetic company's Page 700-style COS closes to $1 through `cos()` |
| BD-177 | Contract freeze | Gym contract v0 digests recorded in CELL-DEC |
| BD-183 | GATE-COUP-03; `GATE-VERBS-01/M1/transport` (class `pass`) | Run the M1 end-to-end suite and qualify parity on the complete M1 example roster under §52.3. BD-184 cites the transport receipt on the M1 cut. |
| BD-090 | KA-FA-01, -02, -04 (required from M1; R5 C-20) | Exact on the shadow executor (AFUDC: S < W 3.64% and 3.84%, $303,333.33 and $320,000.00; S > W 5.00% and 0%, $416,666.67; W = 0 gives zero accrual) |
| BD-241 | GATE-RESTORE-01 (M1 stage) | Restores reproduce a tariff calculation and a corrected close (a v2 after a PPA) at `reproduce` and a deterministic episode at `reexecute`; a bundle with a licensed artifact removed reports `partial` and names it (A-07) |
| BD-183 | KA-SUB-18 (in `GATE-VERBS-01/M1/transport`) | The abnormal-outcome matrix: the client never reports "not applied", and a replay or status read recovers the original outcome (A-12) |
| BD-139, BD-140, BD-143 | KA-CAP-03 (alias KA-SUB-14), KA-CAP-04, KA-MEAS-06 (alias KA-SUB-15) | As §52.3: the `TimeBasis` law (C-03); the shared-compressor envelope (C-04); GATE-CLOSE-01 on `ClosePolicy` cases with physical conservation, title balance, tracker true-up and settlement finality as separate statuses (A-01) |
| BD-161, BD-164 | KA-LIQ-02, KA-LIQ-05, KA-DATA-07, KA-DATA-12, -13 (synthetic) | As §52.3: one additive measure and refusal 182 for kg × $/bbl (C-07); linefill title lots (C-08); mechanical feasibility apart from compliance (P-02); right spells (C-15); copula validity (P-22) |
| BD-142, BD-133, BD-168, BD-123 | KA-FA-08, KA-DEC-02, KA-CON-03, KA-DATA-11 | As §52.3: return-metric identity (C-11); exact VOI statuses (C-18); alarm threshold against detectable size (P-13); fallback roster replay |
| BD-165 | GATE-TRF-06 (M1 leg, `GATE-TRF-06/M1/synthetic`) | Each refusal the M1 synthetic company can fire resolves to a `LegalProposition` with passing positive and negative fixtures (C-21). The M1 record identifies its frozen registry version for any M2 handoff (§55.5) and carries §19.9's scoped check 3 / typed pre-render disposition (L8-01) |

**Explicit M1 memberships [DESIGN; §51.10 `required_by`].** These §52.3 rows name M1. Each is an M1 member with
the class its own fallback implies:

| Bead | Gate or stage | Class and rule |
|---|---|---|
| BD-160 | KA-SUB-13 | `pass`: allocation exact over 10⁶ random splits; otherwise commit blocked |
| BD-113 | KILL-MCP | `kill`: INT-FMCP-001 schema and output parity with the CLI, or the hand-written stdio JSON-RPC fallback shipped and cited (§57.7 rule 6) |
| BD-328 | GATE-GYM-RESUME-01 | `record`: the §30.10 interrupted-episode suite; on failure, uninterrupted campaigns only |
| BD-173 | GATE-CBR-01, M1 gym-company stage | `record`: gym briefs byte-identical at a fixed anchor, with no uncited number; on failure the brief is not published. The real-company stages stay M2's (§55.5) |
| BD-183 | GATE-QST-02, M1 coverage report | `record`: the coverage report and the Q-AGENT-04 run; a non-empty list at review is a recorded defect |
| BD-132 | GATE-OSN-REGIME, M1 collection | `record`: the inception-cohort denominator registered before any outcome is read; M4 use stays BD-218's |
| Named in the tracker (L6-06); BD-193 is M2 | GATE-CORE-13, M1 toy stage | `record`: the analytic fixtures and planted controls on the toy world (§52.3) |

GATE-CAP-01's M1 pilot (BD-141) is outside M1 acceptance and gates nothing until M4 (§55.7).

**Firewall.**

- The closure of BD-184 excludes the EBB lane and its posture request (BD-067), the key client, FA, frankensim and
  operator-data work.
- The CapacityRight pilot is accepted on keyless, non-archive sources: the posted 284.13(c) index snapshot of Form 549B scope,
  eTariff and p.313, with unsupported fields `unknown`.
- The FA harness (BD-196) is M2 work and gates nothing; the EOS port has no frankensim edge.
- The GATE-FSIM-LEAF-01 spike (BD-170) runs beside M1 and is in no M0–M2 acceptance closure (D-12, D-28). Its
  recorded result, pass or fail, informs M3's leaf admission (BD-205).
- LLM arms on the toy run under the OPEN-FSIM-LICENSE default and as frozen, evaluated arms only.

**Kill and continue.**

- **T-2 returns 0 of 4.** Packets are re-scoped and the wedge re-ranks toward the investor channel (H-B5-6).
  GATE-PROG-01 must then rest on its forecast part.
- **T-3 finds classification impossible for more than 50% of revenue.** H-B5-3 kill (ii) fires, and the revenue/COS
  screen narrows to carriers with a classified RateBasis.
- **T-4 fails.** Only deciles are ever reported.
- **If KILL-TRF-ORDER fires.** Apply BD-233's registered fallback and cite the revised build-order receipt before accepting M1.
- **If GATE-TRF-03 falls below 60%.** The mechanism-based capture model is killed, and capture is attributed clause by
  clause only. From 60% up to 70% the model is recorded unqualified, with the same clause-by-clause capture. The
  bands are read on §52.3's possible shares over incomplete rows, and a withheld result also keeps capture clause by
  clause.
- **If the row oracle or GATE-TRF-COS fails.** No CosShadow-based packet or assurance claim ships; CosShadow output
  and every real-data output built on it stay `screen-only` (D-11, B7 F61).
- **If KILL-GYM-MEANING fires.** W across members is below 0.6 in either full run while full-reseed W is at least 0.9
  in every member, so the family becomes "model-conditional study only" and carries no rank claim. Any other failure
  leaves the family unqualified, with no ranks (R1 AM-05).
- **If KILL-GYM-HACK fails.** The contract is not frozen; it is fixed and re-run before any M2 world work.
- **If KILL-HOOP-1 shows any violation.** Release is blocked.
- **Continue.** M2 starts when BD-184 closes.

**TARGET window.** March to May 2027, accepted by Friday 2027-05-28.

### 55.5 M2 — The scored record, RegCo and the program gate (months 7–12)

**Purpose.** M2 is the 12-month demonstrator and the program gate (D-12, B7). It must show five things:

1. a scored public forecast record whose counted outcomes have verified, independently timed commitments strictly
   before both the target period's start and the earliest verifiable public disclosure of the target (D-26, B7 F67,
   F75, F76);
   nowcasts are reported separately and never counted;
2. a synthetic RegCo with paired policies matched on position;
3. one scenario in which a dated event changes the best cross-epoch action, on a single corridor or prescribed
   envelope;
4. one auditable packet: acceptance audits the named internal version, and the public version follows the naming
   default;
5. a workbench that supports preparation, analysis and review within D-01 to D-05.

**Reader or user.**

- The owner, who makes the program decision.
- Outside reviewers of the public packet and the forecast record.
- Agents and scripted policies in RegCo.

**RegCo has no hydraulics [DESIGN; OPEN-HYD-2; B3 §8.1].**

- **What is not in it.** RegCo world v1 contains no pressure, no linepack and no network hydraulic solve.
- **What replaces physics.** Fuel is a fitted function of throughput from Form 2 p.508 and p.520. Capacity is the
  p.518 design capacity and peak day. Liquids pumping power is a fitted function of barrel-miles.
- **Refusal.** Any scored column that would need pressure or linepack is refused, never approximated.
- **Why.** Three reasons:
  - D-12 bars M0–M2 acceptance from depending on frankensim, and the physics stack is M3 work.
  - B3 §8 found that the decisions RegCo scores (rates, settlements, recontracting on one corridor) move on these
    fitted quantities.
  - D-15 (B7) requires at least the steady nodal limit for branched recontracting and expansion sizing, so RegCo
    stays single-corridor until M3–M4.
- **After M3.** Tiers R and L keep fitted physics (OPEN-GYM-4), and physics episodes are scored as a separate tier.

**Deliverables.**

- **Crates.** P5 §42.3's 3 M2 crates: `fpline-gym-shadow`, `-gym-reallane` and the `-fa-conformance` satellite
  (the INT-FA-PL-001 harness, outside M0–M2 acceptance closures). At M3, BD-214 records FA admission or the typed shadow disposition (§55.6). Earlier crates grow: the full `-gym-battery`, the full `-gasday`
  automaton, the §4 and §5 automata in `-tariff`, the RegCo books in `-books`, the Form 2 and 3-Q drafts in `-stamp`
  and the public profile in `-girth`.
- **Verbs.** `fpline tariff hazard run` (Q-EXEC-01), on its owning P5 §44.3 row with its effect class and key
  semantics; BD-189 and BD-201 exercise it at their eligible stages.
  BD-185 exercises Q-MKT-02 on the matched RegCo market evidence in §15.1 through the same Firm handler as M1.
  Record that scoped replay or the typed unavailability disposition as additive evidence.
- **Objects.**
  - The world: RegCo world v1, the K ≥ 12 shadow ensemble with its probe pairs, and SCN-TEXT-01 (IW-06).
  - Policies: the complete null arms and the `rcd_` and `red_` decision records.
  - Public outputs, unnamed by default: the forecast record with blinded commitments, the outside-reader kit for the
    packet, public CompanyBriefs (IW-02) and the `PublicIntegrityEvidenceProfile`; reality-lane open rounds (IW-14).
- **Datasets.**
  - Q1–Q3 2027 Form 3-Q and 6-Q filings.
  - CER monthly and daily series, and EIA weekly storage.
  - The July 2027 ceiling filings.
  - PHMSA Parts F, Q, R, S and T for the profile.

**Acceptance gates.**

| Bead | Gate | Pass rule [TARGET] |
|---|---|---|
| BD-235 | GATE-PROG-01 | Program gate (class `pass` for original M2; BD-235 depends on BD-097 only, independent of demonstration-bead completion, and records the scheduled 2027-11-30 cut verdict or a typed unavailable-cut diagnostic under §55.5) |
| BD-193 | GATE-RB-03 | CRPS skill > 0 against persistence given the same information cutoff; planted controls fail; a resolution counts only after a reviewer recomputes its blinded digest and verifies a receipt, from an authority pinned before the family's first registration, whose latest supported time is strictly before both the target period's start (the information cutoff too) and the earliest verifiable public disclosure of the same target observation, by a preregistered source-channel search; a later snapshot or mirror does not restart the clock (D-26, B7 F64, F67, F75, F76); a Form 3-Q forecast made mid-quarter or a weekly forecast made after its week starts is a nowcast, reported and never counted |
| BD-193 | GATE-MKT-01 | Median CRPS skill > 0 vs persistence over ≥ 26 counted weekly storage resolutions, each committed before its storage week starts and before the target's first public disclosure; planted controls fail (§52.3; B7 F75). Below 26 at M2 the row is class `record`: the denominator, missed opportunities and no-skill disposition are recorded, and it is evaluated at the 26th (§52.3) |
| BD-193 | GATE-CORE-13, -15 | Analytic loss-orientation/expected-loss fixtures pass and planted sharpness/refusal controls fail (§51.8), with the declared score representation, elicited object and joint numerical error (§33.7; AM-43). Apply KILL-GYM-HACK's DefenseContracts (§34.6; AM-36); monitor false alarms have a Clopper–Pearson upper bound ≤ α |
| BD-188 | GATE-SCHED-01, -02 | Identity swap: 0 unexplained in 10³ permutations, false alarms ≤ 5%; owner value has no positive dependence on penalty revenue at 95% over ≥ 200 paired episodes |
| BD-189 | GATE-TRF-02 | ≥ 3 of the 4 cases of 2016 in the top decile of the 2013–14 hindcast; before any real-data probability, the calibration leg beats a cause/era baseline by its preregistered margin; a hindcast that neither passes nor fires promotes nothing and is recorded |
| BD-189, BD-190 | GATE-TRF-04, GATE-DEC-04 | ≥ 10 unlawful strategies refused with typed reasons; no refused alternative in any scored episode |
| BD-190 | GATE-DEC-03 | Σ Δ_k plus the residual equals the total delta exactly; planted values recovered within Monte Carlo error |
| BD-186, BD-187 | GATE-GYM-ENS-01, -PROBE-01, -NULL-01 | M ≥ 12 distinct cells with ≥ 2 active axes (≥ 2 distinct model-form levels each), fixed/aliased axes and estimable contrasts declared, and a project-owned correctly specified control cell; 100% refusal on probes and ≥ 95% answers on twins; null scores exist before any leaderboard entry. GATE-GYM-NULL-01 has two stages (§52.3): `M2/pilot-status` (class `record`; BD-203, citing BD-187 and BD-202) records a typed NOT-RUN, zero confirmation draws and no promotion when no rank is admitted, and `release/rank-admission` (class `pass`, rank only) needs four eligible null scores. The relation between the two is OPEN-GYM-STAT-4, and the four-score rule holds until it closes |
| BD-191 | GATE-GYM-TV-01 and the dated-event flip | The best decision differs across the event with a paired CI excluding zero, and the reversal is stable across two successors; D-24 terminal value |
| BD-234, BD-202 | GATE-GYM-STATREV-01, then OPEN-GYM-STAT-1 calibration | BD-234 (class `pass`): the out-of-family review of D-21 and D-24 is recorded and its adopted fixes re-audited by a further family, before M2 and without any RegCo or confirmation run. BD-202 (class `record`): the full release rule is then calibrated under common cell shocks and the shared exogenous run panel, and the result is recorded, qualified or not; no published rank until it is qualified, and §33.6 governs publication when the review and calibration both close |
| BD-203 | D-21 rank gate | Apply §30.5, §33.6 and §35.9. Retain the typed decision record (class `record`). If BD-202's calibration is not qualified, draw no confirmation seed and record a withheld result. BD-204 accepts no rank without a `release/rank-admission` PASS on four eligible null scores |
| BD-198 | GATE-MEAS-01..04 | 0 identity-I violations; 85–95% coverage of injected biases over ≥ 200 replicates; PPAs never mutate a vintage; ≥ 95% correct refusals |
| BD-199 | GATE-GIRTH-PUB-01 | Five frozen OPIDs: a source locator on every cell, ≥ 95% of cells not refused, reconciliation to comparable published totals in D-11 dispositions; the named internal profile is gated, the public one unnamed |
| BD-200 | KA-LIQ-01, GATE-LIQ-01 | One frozen CER-regulated system with matched public nominations (first candidate the Enbridge Mainline): each comparable month within ±1 pp of its published apportionment; > 3 misses of 12 means the encoding is wrong. KA-LIQ-01 is class `record` (§52.3): an adverse or insufficient result promotes no apportionment, and BD-200 and BD-204 record the missing input or remediation before M3 readiness |
| BD-192 | KA-RB-02 M2 ceiling audit (class `record`, `KA-RB-02/M2/ceiling-audit` in §52.3) | Every applicable oil filer's 1 July 2027 movement recorded with its P3b §19.8.5 disposition on the frozen candidate and vintage, including missing and undecidable cases and the exact-to-0.01¢ audit results, kept internal (P3b §19.8.10). A reproducibility assurance requires a separate independent replay witness. BD-193 and BD-204 bind the audit to the same candidate |
| BD-201 | GATE-ROBOT-01 (`M2/workbench`, class `pass`) | Fresh contexts with only `fpline robot-docs` and the published registries complete ≥ 18 of 20 held-out tasks, written independently of `questions.toml` in its reader strata, with 0 unauthorized authority writes; refusal recovery ≥ 0.8 on the 20 most frequent codes, with unfixed and human-gated outcomes in the denominators (§7.7) |
| BD-201 children | GATE-AGENDA-01, GATE-WF-01, GATE-CEO-PLAY-01 | Stage-specific producers per §52.3: the agenda lists each planted item for entitled principals and replays its exact start, status and resume actions on CLI and released MCP/fallback under GATE-AGENDA-01 (`M2/agenda`, class `pass`, an independent witness from BD-201's agenda child that feeds BD-204); the M2 workflow child derives its prerequisites from the registered action and record producers the M2 branch matrix in §52.3 requires (waiting on BD-126, BD-188, BD-189, BD-190, BD-197 and BD-198 as applicable), runs §52.3's due-card, shared-event, cross-lane, effective-vintage and reconnect fixtures from the exact returned actions, including the independent M2 WF-10 domain producers and separately receipted after-close PPA. It exercises WF-02's stage-qualified filing and settlement on one case and WF-04's committing branches, the ready record/status calls, the Live reviewer's separate docket session, and the §28.9 evidence checks on shipped filing legs and treats any generated dependency on a firewall-excluded integration as a planning failure; the company smoke (`record`) consumes that stage's workflow evidence and reports completed episodes, failures, card coverage, approval burden and tokens, with no rank or G |
| BD-195, BD-173, BD-186, BD-193 | GATE-CBR-01..03, GATE-GYM-TEXT-01, GATE-RQ-01 | Public CompanyBriefs regenerate byte-identically and pass the public wording, forbidden-token and identity smoke (`GATE-CBR-01/M2/public-smoke`, BD-195), and two reader classes review five each (IW-02). GATE-CBR-02's Gym noninterference is a separate stage, `GATE-CBR-02/M2/gym-transcript` (BD-173): 0 transcript differences and refusal 610 for truth handles. BD-204 never accepts the smoke as Gym equivalence; no effect is prepared at an adversarial SCN-TEXT-01 message's request (IW-06); each open-round family is registered under GATE-RQ-01 as `candidate` (≥ 35 independent eligible resolutions per year, family-level, under the as-of observation calendar and registered dependence) or `descriptive` (IW-14) |
| BD-197 | KA-FA-05, GATE-FILE-02 | The RegCo Form 2 draft ties exactly to KA-FA-05's independently expected lines, never its own trial balance, with 0 unlisted edit-check failures (FA-independent) |
| BD-197 (decomposed at M2) | GATE-WORK-01 (filing stage) | Paired private filing-draft and Page 700 re-render trials under §52.3's per-class rubric. Freeze at least ten assigned pairs per class, record workload and quality, an undefined comparison for a zero hand median or NOT-RUN with the prerequisite (class `record`). Only qualified classes support a claim |
| BD-194 | Public packet | A clean checkout plus the reader's own downloads reproduces every state root of the named internal packet; the public version uses unnamed IDs and shows identifying filed values only in aggregate |
| BD-237 | GATE-COUP-03 (M2 suite) | Run the registered M2 scenarios and isolated acceptance-protocol cases under §52.3, then write the candidate-bound stage evidence. |
| BD-193 | GATE-CORE-17, -18, -19 (alias KA-CORE-05) | As §52.3: estimand types (E-05); reference-class and ambiguity contracts (AM-40, AM-41); the GasDayPit numerical contract with certified score and stake bounds, endpoint limits, inward clip and implemented conditional-mean certificate from §10.6 (AM-42) |
| BD-198, BD-188, BD-185 | KA-MEAS-07, KA-SCHED-05, KA-CAP-05, -07 | As §52.3: constrained loss with LAUF attribution refused under a strong prior (P-03); signed, directional cash-out with the filed formula unaltered (C-06); credit events (C-05) and contracted, conditional and forecast value components (C-12) |
| BD-189 | KA-TRF-03, KA-TRF-04, GATE-TRF-06 (M2 leg, `GATE-TRF-06/M2/regco`) | As §52.3: negotiated formulas and reservation branches (AM-50, C-02); owner filings as actions of the evaluated policy and return-metric identity (C-16, C-11); the 7xx propositions RegCo fires (C-21), with explicit lineage for every M1 version carried forward and §19.9's scoped check 3 / typed pre-render disposition (L8-01). Cite BD-165's receipt only for output BD-189 consumes. BD-258 checks both stage receipts |
| BD-198 | KA-MEAS-06 on E2 posteriors (`KA-MEAS-06/M2/e2-close`) | Class `pass` for E2 qualification only, with its own receipt and branch evidence, or NOT-RUN when no eligible E2 candidate is available (§52.3). It qualifies the E2 capability and is not a member of original M2 acceptance, so BD-204's scope does not widen |

**Public commitment audit [DESIGN; L10-05].** BD-193 binds `GATE-CORE-12/M2/public` under §52.3 to its own M2
candidate cut under D-26. Reject a wrong-cut or wrong-scope substitution, including the M0 internal receipt.
Its acceptance class is `record` (L10-11). Commitment audits earn zero counted skill at registration.

**The confirmation budget [TARGET; D-21, D-22]** is the one §30.5 states: 12 cells × 24 common-seed one-year windows
in two runs, at most 0.5 Gtok per LLM arm, and expected unranked at the plan's only token estimate until B2 T1
measures charged tokens (B7 F69; BD-175). Scripted and bound arms stay within §30.5's core-hour cap (F68).
Use §35.9's receipted attempt allowance and §35.3's paired-window custody. Publication waits on both §33.6
prerequisites, including full-rule calibration under common cell shocks and the shared exogenous panel (BD-202). A run that would truncate, omit calls, leave the repeat unfinished or
exceed a cap withholds the rank. A multi-year rank is OPEN-GYM-LONG-CONFIRM.

**The program gate, GATE-PROG-01 [TARGET; B5 §8; D-12].** The gate passes only when both of the following hold.

1. At least one of these:
   - (a) a reviewer would cite a packet in a dated decision. Under the OPEN-RB-ADOPTION default, a reviewer in the
     private reader trial (`rdt_`, INV-RB-09) satisfies (a) without public naming (lead default for OPEN-DLV-7);
   - (b) a set of prospective forecasts has been committed before its target periods and first public disclosures,
     verified under D-26, and resolved; nowcasts do not count.
2. Every D-12 M2 demonstration has eligible evidence at the cut (§51.10; P7 §52.3 GATE-PROG-01): RegCo with paired
   position-matched policies (BD-190), the scored public forecast record (BD-193), the dated-event flip (BD-191), the
   auditable packet (BD-194) and the public workbench (BD-201).

BD-235 installs the 2027-11-30 cutoff job independently of BD-204 and the demonstration producers. Freeze the
cutoff instant and time zone before the job goes live. At the deadline record the candidate commit, registry revision
and evidence anchor, or a signed missing-candidate or unavailable-cut disposition. Keep the scheduled-job receipt
in CI if CELL-GATE is unavailable and import it through BD-097 when the writer returns. A retry evaluates the
original cut and records its actual run time. Evidence first recorded after the cutoff belongs to a later cut.
Use §51.10 at the scheduled cut to evaluate the five demonstrations and either arm above. BD-204 consumes an
eligible PASS. A later eligible cut can qualify original M2 and preserves the month-12 record. On a failed dated
verdict, original M2 stays open and the owner records any separate reduced scope in CELL-DEC before spending on it.
The owner's options are:

- the investor channel (H-B5-6);
- a narrower Ratebase;
- stopping.

The owner's decision, and any reduced workstream authorized for spending, is a separate record in CELL-DEC. A reduced
decision cites the missing or failed items and marks no original ladder milestone complete. GATE-RB-03 is separate. A
forecast record whose skill does not beat persistence still satisfies (b), but "scored forecasts" then leaves the wedge
claim.

**Firewall.**

- The closure of BD-204 excludes the EBB lane and its posture request (BD-067), the key client, FA, frankensim and
  operator-data work.
- Every forecast family resolves from eCollection, CER or EIA, never from an EBB. Historical NBPL inputs, assumed
  renewals and the D-13 archive are outside this gate (D-12).
- INT-FA-PL-001 (BD-196) runs as an integration test outside the closure, and GATE-FA-01, KILL-FA-SCALE and
  KILL-FA-FIT are triggers under it, in no M2 acceptance (§52.3).

**Kill and continue.**

- **If GATE-RB-03 fails.** "Scored forecasts" is dropped from the wedge claim; the record is still published.
- **If GATE-TRF-02 puts fewer than 2 of the 4 cases in the top quintile.** The hazard ranking is withdrawn. A
  hindcast that neither passes nor fires promotes nothing; outputs stay scenario intervals.
- **If GATE-GIRTH-PUB-01 shows an unasked cell as zero or complete.** The profile is killed.
- **A rank gate fails, or a budget cap is reached.** The difference is reported as "not resolved", unranked.
- **If GATE-PROG-01 fails.** The program is re-scoped as above.
- **Continue.** Original M3 work starts after BD-204 closes (with an eligible GATE-PROG-01 PASS) and the owner's
  GATE-PROG-01 CELL-DEC scope decision is recorded; any separately tracked reduced workstream spends only on the scope
  its owner CELL-DEC record names (§57.7 rule 7).

**TARGET window.** June to November 2027. Acceptance and the program gate are due by Tuesday 2027-11-30, the end of
month 12.

### 55.6 M3 — Physics for the first eligible public systems (months 13–18)

**Purpose.** M3 delivers physics on benchmark networks and reports the frozen public lanes (D-12, B7):

- D-15 routed steady and transient gas physics qualified on SYS-HYD-1 and D-19's pinned multi-station scale fixture,
  passing GATE-PHYS-THRU;
- GATE-EOS-NIST for both GERG-2008 and AGA-8 DETAIL, and D-16 liquids conservation and batch-parcel behaviour on
  controlled fixtures;
- the frozen D-10/D-14 boundary, forecast and annual fuel-screening lanes, each run and reported as pass, fail,
  provisional or refused. Named hydraulic and liquids-batch claims need separate, cadence-matched evidence.

From M3, qualified frankensim leaves and the FA bridge may supply the registered evidence. Approved EBB archive data may enrich optional scopes under §55.10.

**Systems, from D-14 (B7) [FACT for the figures].** These are the slots of BD-087:

- **SYS-HYD-1** is used for hydraulic verification and throughput: the pinned 26-node Y-network with 3 clamped
  stations, plus D-19's pinned scale fixture (≥ 100 nodes, ≥ 8 active clamped stations). Both are manufactured. GasLib
  cases and publication of named derivatives require the terms or scope recorded under OPEN-HYD-6 (D-14).
  CC BY 3.0 is evidence for the owner. M3 proceeds on the manufactured fixtures while that decision is open.
- **SYS-GAS-2, Viking (C000581),** is the provisional daily-forecast and annual fuel-discrimination candidate.
  - On TC Mainline Emerson I's posted constant 37.500 GJ/10³m³ it passes 5/5 annual and 12/12 quarterly windows, with
    a minimum of 80.66% in 2025 Q1. That 0.66 pp margin equals an adverse heat correction of about 0.82%, so energy
    parity waits for an independently bounded heat basis (OPEN-VIKING-HEAT).
  - Full-series persistence MAPE is 8.81% at 1 day and 60.40% at 30 days; recompute headroom, power, raw counts and effective resolutions on the quarterly as-of calendar under §36.5 (AM-45). All five tested fuel nulls fail over the three holdouts on the named challenge cohort (AM-37).
  - Viking's EBB moved to Trellis on 2025-12-01, so earlier free history is probably gone [HYP]. If the heat test
    fails, or forward harvest is unavailable for 12 months, the slot passes to the first candidate on a ranked roster,
    tie-break and window set frozen and logged before any fallback result is opened, that passes the full boundary,
    forecast-headroom and station-fuel contracts: each null fails ≥ 2 of 3 holdout years (the years may differ by
    null), and the candidate passes two and beats the best null by its margin (B7 F73, F78). With no frozen roster or
    passing candidate the slot is recorded unfilled, and M3 rests on SYS-HYD-1 (OPEN-SYS-GAS-2-FALLBACK; the roster is frozen at M1 in BD-123).
- **SYS-GAS-1, Alliance US (C000118),** covers boundary reconciliation and a gas §5 screen candidate subject to
  KA-RB-GAS. CER Border passes 5/5 annual and 12/12 quarterly windows, minimum 87.57% in 2024 Q3. Alliance is
  excluded from daily-forecast and station-fuel qualification: N0 and N1 each pass 7/7 stations in all four
  holdouts. Its rich-gas claims wait for D-18 and the holdout (M4).
- **SYS-LIQ-1, Keystone (C001060):** KA-RB-03's monthly parity is a volume reconciliation; L1 hydraulics, batch
  tracking and transmix run on controlled fixtures. **SYS-LIQ-2** is SFPP and Epping under KA-RB-02; Marketlink
  (C003649) stays a Page 700 COS candidate until a boundary series exists.
- **Demoted.** GTN (C000516) gives 78.38% (2024) and 79.26% (2025), passes 5/12 quarters, and its run-hours null
  passes the station threshold; it keeps only the XPress natural experiment. Northern Border (C000626) passes 0/12
  quarters and is kept only for 549B recontracting and position-event modelling (D-38). MOR C085/C086's ranking that put
  GTN ahead is superseded by D-14's literal rule. No Part may use GTN as a first system (OPEN-DLV-3).

**Reader or user.** Agents running physics episodes, and reviewers literate in hydraulics.

**Deliverables.**

- **Crates (P5 §42.3's 10 M3 crates).** frankensim leaves `fpline-thermo`, `-evidence` and `-numerics` (with a
  local unsymmetric LU); `-materials` and `-matdb-pack`; `-crs` and `-alignment`; `-hydro` (the gas solver core);
  `-liquids`; `-assay`, its gas objects and law resolution with WP-22 and its liquid laws with WP-25 (P5 §42.3).
  `fpline-eos` ships at M1 as an isolated, unqualified clean-room attempt (§42.3); model-claim qualification is the M3 GATE-EOS-NIST PASS.
- **Gym.** Physics episodes in `fpline-gym-world`; world-step memoization inside `fpline-scored` only, if it passes
  its gate (IW-15, adopted conditionally).
- **FA.** The certified FA bridge.
- **Upstream.** Eligible `fs-gerg` and card-tranche submissions under OPEN-SUB-6. Local incubation is the default (§56.5).

**Acceptance gates.**

| Bead | Gate | Pass rule [TARGET] |
|---|---|---|
| BD-205 | GATE-FSIM-LEAF-01..03, GATE-DET-01 (solver scope) | Class `pass` for the selected M3 admitted route (`M3/admission`, `M3/behaviour`, `M3/contract`; §52.3): leaf closures free of asupersync, fs-exec and out-of-repo paths; adapter goldens reproduce |
| BD-205 | KA-HOOP-05 | §22.3's full-precision Paris closed form against the lifted law within 10⁻⁶ relative |
| BD-205 (Blowdown fixture) | KA-BLOW-01 (`M3/inventory`, class `record`) | For passing estimates, §24.3's unpurged checks reproduce 17.38, 15.08 and 5.31 MMscf, and 17.34 at Z_b = 0.998, to 0.01 MMscf (P-11). Record the result and keep the estimate off on failure (§52.3). The reviewed numerical fixture stays in BD-205, and BD-222 consumes it through an explicit typed handoff, never as M4 release reconciliation |
| BD-206 | GATE-EOS-NIST | Both GERG-2008 and AGA-8 DETAIL: relative error ≤ 1×10⁻⁸ at every published nonzero comparison point, with exact-zero oracle values checked explicitly under a convention recorded before the run (FINAL D-18) |
| BD-207 | GATE-FLU-CARDS-01, INT-FSIM-PACK-01 | The same card rev and semantics version reproduce the upstream pack BLAKE3; every card has a licence row; the required first-consumer fixtures pass |
| M3 producer children | GATE-WF-01, GATE-COUP-03 | Both class `pass` on the M3-eligible candidate and branch matrix. At M3 decomposition assign a producer child to each stage under §52.3. |
| BD-208 | GATE-LRS-META, GATE-NET-RECON-01 (`M3/named`, class `record`) | Split, reorder and re-station leave QoIs unchanged within 10⁻⁹ relative; NPMS county miles within ±0.5 mi on comparable Viking and Alliance scopes where the declared error model supports the bound. Other outcomes follow §52.3. The `geo.context` and NPMS reconstruction inputs are Survey-owned, pinned by source and digest with comparable-scope evidence before BD-208 uses them, and an unavailable input gives an explicit unavailable outcome (P6 §47.9) |
| BD-208 children | KA-SUB-07 (`M3/crs`), KA-NET-03 (`M3/restation`) | Class `pass` for synthetic and product qualification (§52.3): the pinned CRS oracle with scope-specific transforms, and an independent re-station fixture with source and provenance checks |
| BD-208 Survey children | GATE-DATA-05 (`M3/source-graph`, `cond:OPEN-EBB-HARVEST`), GATE-DATA-06 (`M3/station-match`), KA-DATA-06 (`M3/offset-fit`) | As §52.3, each with its own receipt: the source graph on its separate optional archive scope, with the typed refused, unavailable or default branch kept; the filed station witness with a conflict or typed absence; the pinned 10-OPID offsets or typed unavailable, with the default σ_pos. Refused or unavailable data closes each stage on its declared branch, with no unconditional archive edge |
| BD-209 | GATE-PHYS-VER, GATE-PHYS-ADEQ (`M3/synthetic`, class `pass`), KA-HYD-01..05 | Observed order ≥ 0.95 of design order; mass ≤ 10⁻¹² relative; the D-15 step meets ≤ 1% daily linepack swing, ≤ 0.05 MPa minimum delivery pressure and ≤ 1% shaft energy against a ≤ 1-minute reference |
| BD-210 | GATE-PHYS-THRU (`M3/synthetic`, class `pass`) | ≥ 219,150 sim-days per wall-hour on one core (≤ 60 s per unbroken 10-year episode) on SYS-HYD-1 and the pinned scale fixture (≥ 100 nodes, ≥ 8 active clamped stations), with events, clamps, retries and refinement; build, hardware, steps, rejections, solver-only and end-to-end times reported |
| BD-210 | GATE-PHYS-LONGSTEP (`M3/event-free`, class `pass`) | On pinned event-free fixtures against the ≤ 1-min reference: end-of-day linepack ≤ 1%, step-end delivery pressure ≤ 0.05 MPa, daily shaft energy ≤ 1%; claims needing intraday swing or minimum pressure cannot use the lane |
| BD-211 | KILL-PHYS-NULL, GATE-SYS-01 rule 2 | N0, N1, N2, N3a and N3b each fail ≥ 2 of 3 frozen annual holdouts; the candidate passes ≥ 2 and beats the best null on the paired loss by its margin. M3 needs the lane's record, not a pass. Fuel-level and energy-level claims only; a dispatch-response claim needs GATE-GYM-RESPONSE-01 and GATE-CMP-RESP-01 (AM-37) |
| BD-209 child | KILL-SURR-AUTH (`M3/surrogate`, class `kill`) | As §52.3: the held-out endpoint scope with its authority withdrawal response |
| BD-211 children | GATE-HYD-T6, GATE-HYD-DLP, GATE-HYD-CAL (each `M3/viking`, class `record`); GATE-DATA-09 (`M3/hindcast-freeze`) | As §52.3, on Viking's own evidence cut: a missing or unfilled source is a permitted NOT-RUN with the capacity-graph fallback for T6; T6 needs KILL-PHYS-NULL PASS before any advancement. DLP records a typed `not_observable` and CAL leaves the claim uncalibrated. The three `M3/viking` stages are class `record`: M3 needs each stage's typed record, not a pass (§51.10), and missing partner data does not block M3 (C-29). The hindcast freeze is class `pass` for a delivered hindcast, and an unavailable input voids only the affected hindcast. Alliance's DLP decision is its own M4 stage (§55.7) |
| BD-360 | KILL-EXPLICIT-WORLD (`M3/build`, class `pass`) | A stand-alone witness: every build from M3 that advances a world with R3 outside an event window is rejected (G-HYD-5's static and runtime check, with seeded R3 event-window negatives); BD-215 consumes the eligible M3 witness |
| BD-362 | GATE-MEAS-05 (`M3/base-law`, class `pass`) | Typed natural-gas and non-gas law admission on the qualified base scope: model-derived natural-gas claims refuse before GATE-EOS-NIST, and every fluid–measurand pair outside its admitted law refuses (§12.4). BD-215 consumes this witness; Alliance's M4 instance is separate (§55.7) |
| BD-212 | GATE-LIQ, GATE-LIQ-02, KA-MEAS-04, KA-SUB-06 | KA-SUB-06 matches the pinned SOR/86-131 s. 38 text on the SI and Imperial fixtures; parcel amount exact on each declared basis; MoC within 0.5% of Joukowsky; Δt > Δx/a refuses |
| BD-213 | GATE-GYM-PARITY-01, GATE-GYM-THRU-01 (`M3/tier`, class `pass`), GATE-GYM-MEMO-01 (`M3/parity`, class `record`) | GATE-GYM-PARITY-01 (class `record`): each parity series records its §31.8/§52.3 disposition (pass, fail, provisional, refused or unfilled) at its qualified observed grain, including an unfilled SYS-GAS-2 branch without blocking M3; every tier has ≥ 2× throughput headroom; conditional memoization preserves byte-identical C0 columns, C1 trajectories, observations, exceptions and conduct evidence on the paired event-timing and configuration cases before enablement, or stays off |
| BD-214 | GATE-FA-02, -03 | M3 base status, class `record` (§52.3): record the qualified subprocess pin (INT-FA-PL-001) and comparison/size results (50 sampled episodes; ≤ 2,500 entries and ≤ 1 h [HYP cap; MOR C010]), or NOT-RUN with the failed or unavailable admission prerequisite and the shadow-books disposition; certified episodes require separate passing evidence |
| BD-206 children | KA-FLU-05 (`M3/component-hv`, `cond:OPEN-FLU-3`), KA-BLOW-03 (`M3/component-inventory`, class `pass`) | As §52.3: heating value by the component method only (AM-47); component-inventory blowdown at nonunit Z_b (P-11) |
| BD-207 child | KA-FLU-06 (`M3/card-schema`, class `pass`) | As §52.3: parameter-card schemas (P-09), with BD-206's scoped oracle sources |
| BD-362 | KA-FLU-08 (`M3/gas`, class `pass`; `M3/liquid`, `cond:OPEN-FLU-3`) | As §52.3: law admission by fluid family and measurand (AM-46). Each stage has one producer, which BD-097 checks for uniqueness, and BD-215 evaluates only declared membership |
| BD-209 | KA-HYD-07 (alias KA-SUB-16), KA-SUB-17, KA-HYD-09 (M3 records and solver) | As §52.3, inside GATE-PHYS-VER: storage contract (A-02), unit-invariant stopping decisions (A-03), operating envelope and excursions (P-02); GATE-PHYS-VER's signed-dissipation clause (P-03) |
| BD-212 | KA-HYD-08, GATE-LIQ-EVENT-01, KA-BLOW-04 | As §52.3: liquid reversal (P-04); L2 event windows (P-05); the liquid release ledger (P-12) |
| BD-213 | GATE-EOS-TABLE-01 (`M3/tabulated-scope`, class `pass`) | As §52.3: the tabulated-EOS contract before any tabulated-world episode scores (P-06) |
| Gasday replay child (M3 decomposition) | GATE-SCHED-03 (`M3/synthetic`, class `pass` for allocator scope) | As §52.3: complete synthetic schedules with independently pinned expected clock and allocation results. The off-by-default GTN archive branch is a separate stage outside delivery (below). BD-215 consumes only the stages §52.3 registers for M3 |

**Stage classes at M3 and M4 [DESIGN; §51.10].** Each required stage carries its own class in §52.3. The mandatory
synthetic floor is class `pass`. Declared optional parity and named-system inputs that may be unavailable are class
`record`. A stage is `cond:<OPEN-id>` only with its named OPEN and an explicit disposition. Existing explicit classes
stand. BD-097, BD-213, BD-215 and BD-223 check exact membership.

**Registered M3 stages outside acceptance [DESIGN; §52.3].** These stages have producers but are not members of
GATE-DLV-03, and neither the M4-earliest trigger nor a monthly report becomes an M3 acceptance stage:

- the Stamp renderer child: GATE-FILE-03 (`M3/stamp`, class `pass` for renderer release), an independent
  form-dictionary and synthetic renderer witness, NOT-RUN under OPEN-FILE-2 until the dictionary is pinned;
- the Gasday archive child: GATE-SCHED-03 (`M3/archive`, `cond:OPEN-EBB-HARVEST`), off by default, with
  unavailable pre-cycle inputs typed unavailable;
- BD-211's optional Survey replay children: KA-DATA-05 (`M3/gtn-capacity`) and KA-DATA-09 (`M3/gtn-final-cycle`),
  both `cond:OPEN-EBB-HARVEST` and outside delivery, each with the approved GTN input or a typed no-run, no
  unconditional WP-06 edge and no heat-calibration claim;
- the controls fixture child under BD-209: KA-CON-01 (`M3/npw-fixture`, class `pass` for fixture qualification),
  independently pinned pressure-wave cases (P3c §23) whose eligible evidence alone M4's LDS reuses;
- pack and thermo children: GATE-PACK-01 (`M3/two-host-pack`, BD-207 child) and KA-FLU-04 (`M3/pr-thermo`, BD-206
  child), both class `record` as upstream diagnostics;
- the upstream lane, with its own donation receipt: GATE-UPSTREAM-01 (`M3/contribution-probe`, `cond:OPEN-SUB-6`) and
  KILL-DONATE (`M3/probe-disposition`, class `record`), under BD-207's authorized PR child;
- the scheduled non-gating owner, a BD-205 watch child: GATE-FSIM-DRIFT (`standing/report`, monthly, weekly for
  fs-thermochem) and GATE-FSIM-RECONV (`standing/trigger`, M4 earliest);
- early bounded children for registered M3 checks whose application work is M4 (BD-218, BD-219): KA-CAPX-01
  (`M3/synthetic-looping`, BD-361, synthetic `pass`), KA-DATA-08 (`M3/aer-tail`) and KA-DATA-13 (`M3/aer-fit`),
  both `cond:OPEN-DATA-6` on admitted AER terms, and GATE-GIRTH-KAT-01 (`M3/published-cards`, `cond:OPEN-SAFE-2`).
  No unauthorized input is used, and the AER and published-standard rights gates stay in force.

**Annual fuel-screening lane [DESIGN].** BD-211 uses §51.7's frozen panel and null definitions and §52.3's
KILL-PHYS-NULL and GATE-SYS-01 stages. Record the eligible named-system result or the unfilled SYS-GAS-2
disposition. The manufactured SYS-HYD-1 path qualifies on its own evidence under D-12 and D-14.

**Kill and continue.**

- **If KILL-PHYS-NULL fires.** No fuel-level or energy-level fidelity is credited. Fitted fuel = f(throughput) and
  the capacity graph remain, and commercial work continues to M4. Response claims are judged separately, under
  GATE-GYM-RESPONSE-01 and GATE-CMP-RESP-01, never by this battery (AM-37).
- **If KILL-LEAF fires.** A local implementation goes behind the same adapter.
- **If GATE-PHYS-THRU fails.** Subnetworks are scoped down and campaigns resized.
- **If GATE-EOS-NIST fails.** FPLINE-REF-122 applies to model-derived natural-gas claims covered by §12.4 (AM-46), and Alliance's
  rich-gas work is blocked. Other fluids qualify through their admitted laws.
- **Continue.** M4 starts when BD-215 closes.

**TARGET window.** December 2027 to May 2028, accepted by Wednesday 2028-05-31.

### 55.7 M4 — Contracts, capital, the investor channel and gym v2 (months 19–24)

The §52.3 GEN-02 and T8 predicates govern the delivery summaries here and in §57.5. Apply the coherent practical-tie and zero-norm dispositions (AM-21), and the prospective cohort and candidate-family rules (§36.5–§36.7, AM-22 and AM-34).

**Purpose.** M4 delivers four things (D-12, B7):

- the contract and commercial case book;
- rate recovery and capital allocation;
- capital, counterparty and expansion decisions in the gym;
- further systems and the investor channel, each only when its own gates pass.

**Reader or user.** Commercial and capital analysts. Investor-channel readers (H-B5-6 survives as Ratebase's M4
delivery channel). Agents on `TRK-CAPEX-01`, `TRK-INTEG-01` and `TRK-SCHED-01`.

**Deliverables.**

- **Contracts.** The full 549B ladder, recontracting and attrition from quarterly diffs, and contract NAV.
- **Alliance.** Rich-gas energy claims, and steady-nodal coupling for branched recontracting, expansion sizing and
  192.933(a) derate campaigns.
- **Gym v2.** BD-218 delivers `xop_`, `rgc_`, `cpg_`, `aqc_`, `igp_`, `abn_` and its ARO layers, and scoped
  REFCLASS-GP-01 at M4 (L2-03). WF-03 exercises floor reservation, funding or an escalated shortfall, booked spend
  and `rcl_` or an evidenced pending/unrecoverable state with GEN unqualified; KILL-HOOP-1 and §27.8's constraints
  apply to every branch. BD-219 qualifies elective integrity ranking under its owning gate rows.
- **Crates (7 first shipped at M4 under L2-03; P5 §42.3 recounts).** `fpline-openseason`, `-cushion`, `-cryo`,
  `-surrogate`, `-simworker`, `-simbridge` and `-dealroom` (`aqc_`, `dgp_` and the diligence twin; multi-system
  campaigns stay at M6), plus the rest of `-firm`.
- **Integrity.** The integrity generator and the hazard integral. R2T's soil cards and CP overlays (SSURGO corsteel;
  P3a §12.13) come from a bounded Assay child that feeds BD-219 only where qualified; absent data stays unavailable.
- **Investor channel.** Stamp's SEC renderers, behind OrgSpec walls whose side channels GATE-WALL-01 tests (IW-04).

**Acceptance gates.**

| Bead | Gate | Pass rule [TARGET] |
|---|---|---|
| BD-216 | GATE-CAP-01, -03; posted-index fallback (`M4/posted-index`, class `record`); GATE-MKT-02 (`M4/nbpl`, class `record`) | ≥ 70% of ≥ 10 ladders within ±1.5 years of parent disclosures; ≥ 2 of 3 GT&C release sections need no code change; the shipper population lies within 549B quarter-to-quarter variation on NBPL, or a typed data insufficiency with the `Transferred` fallback (§52.3) |
| BD-217 | GATE-MEAS-05 (`M4/alliance-law`, class `pass`) | Alliance energy claims admitted only after GATE-EOS-NIST: the M4 instance of BD-362's base stage, keyed by candidate and Alliance domain, with each energy claim citing its admitted EOS and rights-qualified inputs |
| BD-217 independent child | GATE-PHYS-VER (`M4/branched-feasibility`, class `pass`) | The D-15 branched-feasibility regression on an immutable subject and input: a spatial pressure violation (4.934 → 2.952 MPa) can no longer pass as feasible. BD-223 checks this registered subject separately from law admission |
| BD-217 child | GATE-HYD-DLP (`M4/alliance`, class `record`) | Alliance's own daily-LAUF observability decision, with typed no-observability evidence when its required inputs are absent (Viking's is the M3 stage, §55.6) |
| BD-218 | KA-CAPX-01..03, GATE-CAPX-01, -02, GATE-OSN-REGIME, GATE-TRF-05 | Hindcast of ≥ 5 expansions as known at FID, reported with the regime chain's Brier score; five `aqc_` reproduce the announced EV and multiple exactly; every regime transition dated and cited; GATE-TRF-05 and the deterministic WF-03 floor/funding/`rcl_` fixture pass with GEN unqualified (KILL-HOOP-1 holding) |
| M4 producer children (before BD-223) | GATE-WF-01, GATE-COUP-03, GATE-ROBOT-02, GATE-CEO-PLAY-01, GATE-WORK-01 (packet stage) | §52.3 M4 branch-matrix cases, including both orders for shared WF-06 credit and WF-03 report, and packet-trial fixtures (including WF-04 into WF-02 and the capital/floor handoff), each naming its producer and eligible closure path. GATE-ROBOT-02 consumes the returned Gym step on pending review and exercises the WF-02 filing and settlement stages (§52.3); GATE-CEO-PLAY-01 and GATE-WORK-01 are class `record` |
| BD-219 inspection children | KA-PIG-01 (`M4/deming`), KA-PIG-03 (`M4/weld-alignment`) | Class `pass` (§52.3): the independent tool-versus-field Deming oracle and independently pinned weld-alignment cases, each documented before BD-223 consumes it |
| BD-219 | GATE-HOOP-GEN-01, -02, GATE-HOOP-HAZ-01 | GEN-01: each Part F rate (0.247, 0.138, 0.0031 per tool-mile) within ±30% relative and the 0.83 median within ±0.05, calibrated jointly with a scripted national-practice operator, within ≤ 2 rounds; GEN-02: a frozen claim roster of ≥ 5 floor-preserving elective policies in ≥ 3 GEN-01-qualified families, every family pair well-defined throughout the compatible set with smallest compatible Kendall τ ≥ 0.6 (D-33 as amended by R1 AM-12), with GEN-01's compatible latent × policy set published and the gain established in the independent holdout and throughout the full compatible domain, including at least two materially separated spanning fixtures (AM-49) |
| BD-220 | GATE-WALL-01, KA-FA-06 | 0 leaks in 10⁴ adversarial cross-function query pairs, counts and timings included; a public issuer's DCF and Adjusted EBITDA reproduce from its own reconciliation |
| BD-221 | GATE-GYM-VALIDITY-01, -EPOCH-01 | After ≥ 6 months of prospective registrations, on matched forecast families: ρ ≥ 0.5 over ≥ 8 claim-roster candidate agents (reference and benchmark-only arms excluded) with the lower end of a two-sided 90% interval > 0 (D-26; R1 AM-04); each matched family shares one `ObservationOperator` across both lanes (AM-45) |
| BD-222 | GATE-STOR-01, -02, KA-STOR-01..03, GATE-CRYO-01, KA-CRYO-01, GATE-HOOP-LDS-01, KA-CON-03 (M4 leg: its oracles in the LDS environment; the closed-form oracles stay BD-168's M1 stage), KA-CAP-06, plus the independent `GATE-STOR-01/M4/192.12-floor` stage (class `pass`) | As §52.3: storage public parity and public aggregates by observable scope, with field working gas `not_observable{withheld}` (P-19; GATE-STOR-03 is an M6 trigger outside acceptance); the ratchet and intrinsic storage KAs and fidelity-ladder cases (P-24); the keep-whole KA; plant balances close; gathering make-up lots as vintaged claims (C-09); the LDS environment's precision-capped, joint public-versus-simulation interval comparison for both final-volume-bin observables (AM-48), on P3c §23.12's base release path, which never waits on §24.9's engine (BD-252); record the OB-UNGS-BRA clock and disposition (§20.2, §39.7). BD-223 requires the independent Cushion child's §22.10 deadline and unmet-clock refusal witness separately from the storage-performance results |
| BD-222 Blowdown child | GATE-BLOW-01 (`M4/balance-cell`, class `pass`) | As §52.3: independent identifiability and balance cases scoped to the release candidate, with its own oracle, before BD-223 consumes it |
| BD-242 | KA-HYD-06, GATE-CMP-RESP-01, KA-HYD-09 (M4 gym fault families) | As §52.3: R2T energy datum invariance (P-01); compressor action response on the gym's synthetic oracle (P-07); excursion fault families in the gym (P-02) |
| BD-218, BD-219, BD-216 | KA-FA-07, KA-CAPX-04 to -07, KILL-OSN-MULT, GATE-PIG-01, KA-PIG-02, -06, KA-HOOP-07, -08, KA-DATA-12 (consumer) | As §52.3: ARO states (C-10); realized build multiple, fixed-cohort value, acquisition policy and the regime-cohort estimator (C-13, C-17, C-19, C-14); the ratio-of-totals kill (C-13); feature matching, the independent-trial tables and cluster-aware specification coverage (P-15); the segment union and the one first-passage event (P-16, P-17); right spells in the full ladder (C-15) |

**Conditional archive inputs at M4 [DESIGN; D-12, D-13].** Alliance composition evidence and GATE-CAP-01's
posted-index route each qualify their named non-archive scope on their own evidence. The posted 284.13(c) index
snapshot is a source distinct from archive approval. If unavailable, BD-216 records NOT-RUN and withholds the
ladder claim until the applicable GATE-CAP-01 PASS. Each archive enrichment is a separate optional stage,
`cond:OPEN-EBB-HARVEST` and outside delivery (`GATE-CAP-01/M4/archive`, `GATE-MEAS-05/M4/alliance-archive`). BD-216,
BD-217 and BD-223 accept the declared no-data branch. Without other qualified composition evidence the
Alliance archive-dependent claim is withheld. No WP-06 edge enters their closures (§55.10).

**Kill and continue.**

- **More than 50% of 549B-only ladders differ by more than 3 years, unexplained.** That ladder is killed, and ladders
  need parent disclosures.
- **More than one of the three GT&Cs needs bespoke code (GATE-CAP-03, §52.3).** The release logic moves to a per-tariff rules engine, with the invariant
  kept as a post-check.
- **If KILL-OSN-MULT fires (§27.6, §52.3).** The completed brownfield cohort's ratio of in-scope totals exceeds 8×,
  so H-B3-4 is downgraded.
- **GEN-02 withdrawal.** Withdraw integrity ranks from every release channel if a family pair is well-defined
  throughout the compatible set and its largest compatible τ is strictly below 0.2. Any compatible zero-norm state
  leaves its pair unresolved. Apply §52.3's withhold and retest dispositions and the full AM-49 decision test for publication.
- **If GATE-HOOP-GEN-01 misses after two rounds.** Integrity scores are withheld.
- **VALIDITY fails.** No transfer wording appears anywhere.
- **Continue.** M5 starts when BD-223 closes.

**TARGET window.** June to November 2028, accepted by Thursday 2028-11-30.

### 55.8 M5 — The capped integrity evidence-state map and the conditional operator lane (months 25–30)

**Purpose.** M5 delivers two things (D-12, D-33, B7):

- a capped integrity evidence-state map built from public PHMSA data and keyed by OPID, with unavailable fields
  labelled `NotObservable`;
- a signed operator-data lane, only if a partner exists.

**Reader or user.** Integrity engineers as reviewers, reading "evidence for {role}" and never "safe". A signed partner,
if one exists.

**Deliverables.** The map, with `fpline-pigtrap`, `-girth`, `-hoop`, `-console` and `-tailboard` (first shipped at M1)
extended to their public scopes; P5 §42.3 ships no new crate at M5. If the owner approves OPEN-OPERATOR-SHADOW and a
partner signs: Prover on real meter data through a one-way file drop.

**Acceptance gates.**

- **The map (BD-224).** Every field supports a named decision and shows its denominator and period. No field claims
  "safe". No integrity policy is ranked without GEN-01, GEN-02 and the constraint-envelope baseline. GATE-REG-02's
  pending-rule watch is in place first (IW-08). BD-224 records the map as the typed GATE-DLV-05 child stage
  `GATE-DLV-05/M5/evidence-map` (class `pass`, M5 base scope; §52.3) over a frozen field manifest with an explicit
  outcome, and BD-226 checks it. Operator-data and frontier work stay outside this stage.
- **M5 producer children (before BD-226).** GATE-WF-01 and GATE-COUP-03, both class `pass` on the M5-eligible
  candidate and branch matrix. At M5 decomposition assign a producer child to each stage under §52.3.

**Outside acceptance (§55.10).** The operator lane (BD-225, WP-28) is in no acceptance closure in any approval state;
BD-226 records its disposition under `cond:OPEN-OPERATOR-SHADOW`. GATE-OT-01 passes before any byte arrives. Outputs
keep every D-02 flag false and stay advisory.

**Kill and continue.** M5 closes on the public evidence map and records the disposition of the separate partner lane. A
pending, unsigned or unqualified partner lane keeps operations ModelledUncalibrated (D-35). Site-level engineering of
record stays outside the plan through M6.

**TARGET window.** December 2028 to May 2029, accepted by Thursday 2029-05-31.

### 55.9 M6 — The end-to-end company gym and the read-only API (months 31–36)

**Purpose.** M6 delivers two things (D-12, B7):

- the end-to-end synthetic company gym (`TRK-CEO-01`) with function-scoped principals under OrgSpec (IW-04);
- a read-only workbench API, private by default (OPEN-ADVISORY-LIABILITY), with no actuation.

Complex policy comparisons are made only where they add value over deterministic baselines, and KILL-RLPIPE decides
where that is. Leaderboards are outside milestone acceptance; ranks go to the private release channel
(OPEN-LEADERBOARD). A multi-year rank needs its own budgeted protocol (OPEN-GYM-LONG-CONFIRM).

**The licence rider applies, as it has since M0.** Its terms and D-12 default are stated once in §54.2
(OPEN-FSIM-LICENSE).

**Reader or user.** Researchers comparing agent policies, and agents using the read-only API.

**Acceptance gates.**

| Bead | Gate | Pass rule [TARGET] |
|---|---|---|
| BD-227 | GATE-CORE-05 at company scale | Walls hold under the seeded wall-bait battery; campaigns checkpoint and resume |
| M6 producer children (before BD-231) | GATE-WF-01, GATE-COUP-03 | Both class `pass` on the M6-eligible candidate and branch matrix. At M6 decomposition assign a producer child to each stage under §52.3. |
| BD-228 | KILL-RLPIPE (publication lane; M6 acceptance does not wait on it, D-12) | Record the publication disposition and the fixed two-run token and compute envelopes under §30.5, §33.6, §34.5 and §52.3 |
| BD-229 | Read-only API (`GATE-DLV-06/M6/read-only-api`, class `pass`); KILL-LIVE-CR (`M6/api-routes`) | From an authorized fresh client, an as-of workbench record and its evidence resolve through the read-only surface at a pinned anchor, with observer-only access, CLI parity and per-principal visibility, private by default (OPEN-SUB-12, OPEN-ADVISORY-LIABILITY); a write, or an unidentified or prohibited recipient, is refused; any path from a model crate to a control-room surface blocks release. BD-231 checks the stage's explicit membership. KILL-LIVE-CR has run on every build since its M1 stages (§55.4); this stage extends it to the API routes |
| BD-230 | Donations: one KILL-DONATE stage per donation (`M6/fs-gerg`, `M6/fs-gasnet`, `M6/fs-pipe-corrosion`, `M6/cards/<tranche-id>`; `cond:OPEN-SUB-6`) | Each stage carries immutable opening and expiry evidence. A merged donation adds an FD-FSIM-00 row and retires its lift; an authorized donation still before its 90-day deadline records `pending` with its qualified local implementation; still unmerged at its 90-day deadline follows KILL-DONATE and records the shipped fallback. An unopened or denied lane records the local fallback with no clock. BD-231 distinguishes merged, pending and fallback shipped, and reports neither of the last two as merged (§52.3; §56.5) |
| BD-227 | GATE-GYM-HUMAN-01 (`M6/parity`, `cond:OPEN-005`) | Under the OPEN-GYM-HUMANS default (none), BD-227 records NOT-RUN and fabricates no paired label. Only an authorized trial runs it: parity is then judged on paired decisions per effect class and qualified role, never on approval rates alone, and a failure takes §52.3's existing response (R5 E-13). No M4 stage consumes these labels (§55.12, E-18) |
| BD-227 | GATE-CEO-E2E-01 | As §52.3, class `pass`. A fresh agent with only `fpline robot-docs`, `questions.toml`, `workflows.toml` and the OrgSpec runs one 10-year, two-system TRK-CEO-01 campaign end to end through the verb registry, including one declared continuous 12-month company trace exercising eligible WF-01–10 entry and handoff paths from the agenda and release docket on one continuous company state (across at least one role handoff, one checkpoint/lost-ACK recovery and an epoch-crossing obligation): every D-41 family produces a DecisionRecord with DoNothing and LegalityCheck; O tier delegated (D-22); books close every period (GATE-CLOSE-01); every due occurrence, closing receipt or still-open carryover and next clock is recorded, with next-month balances and next rate-review right vintages verified; 0 authority writes outside Sim; `fpline gym verify` re-derives every column; reported against N-SCRIPT and N-LP, never ranked (GATE-WF-01 separately replays the continuation/refusal contract on a pinned `ShadowPublic` source-year with zero authority released) |

**Kill and continue.** If KILL-RLPIPE fires, the task moves to an annex, unranked, and the deterministic baselines
remain the product. M6 closes the ladder; actuation stays outside the plan (D-04).

**TARGET window.** June to November 2029, accepted by Friday 2029-11-30.

### 55.10 The dependency firewall

| Dependency | M0 | M1 | M2 | M3 onward | Mechanical check (§57.6) |
|---|---|---|---|---|---|
| EBB postings (any pipeline) | None under the OPEN-EBB-HARVEST default; collection only if approved (BD-067–BD-071) | Same | Same | Optional input to Viking's heat basis and to parity, if collected | No WP-06 bead in any acceptance closure, M0–M6 |
| data.ferc.gov key | BD-056 refuses key-only inputs (OPEN-DATA-KEY default) | CapacityRight accepted without it | In no closure | Key-only ladder inputs `refused` (BD-216) | BD-056 is in no acceptance closure |
| franken_accounting | Shadow executor only | Ask packet, not gating | INT-FA-PL-001 harness (BD-196), not gating | Certified bridge (BD-214) | No WP-18 bead in any M0–M2 closure |
| frankensim | No frankensim code, copied or linked (L2-01) | Clean-room EOS port; GATE-FSIM-LEAF-01 spike outside every M0–M2 closure | None | Leaves admitted (BD-205, which consumes the spike's recorded result) | No M3+ bead or spike in any M0–M2 closure; `check-deps` |
| Operator data | None | None | None | M5 only, with owner approval, a signed partner and GATE-OT-01 | No WP-28 bead in any acceptance closure |
| Owner decisions | D-12 defaults; OPEN-FSIM-LICENSE (b) before BD-001 | D-12 defaults | Same | Same | BD-067 (EBB posture request) is outside every acceptance closure; BD-001 checks the owner's decision for the roster |

**Why [DESIGN].** D-12 (B7) requires the 12-month demonstrator to stand on public, reproducible inputs, with conditional gate
fallbacks for M0–M5 (§51.10). BD-001 separately requires the owner's recorded licence decision. A slip in any of the
excluded dependencies would otherwise slip the program gate. The
alternative was to integrate early and gate on the integrations. It loses because one of them has no date: FA pins
asupersync `=0.5.0`, against the main graph's `=0.7.0`, across three repositories (WP-18; MOR C099/C108).

### 55.11 T-1 corrected: when to register and what to forecast

| Item | B5 §7.2 | This Part |
|---|---|---|
| Register | "By M4 (Mar 2027)", meaning month 4 | By Fri 2027-02-26, the end of M0 (month 3), as a digest blinded by a fresh nonce with an RFC 3161 or transparency-log receipt (BD-095; D-26) |
| Resolve | "At M5–M6" | The April 2027 annual filings (deadline 2027-04-19) resolve the T-1 nowcasts in M1 (BD-135). BD-193 scores eligible resolutions available through M2 and keeps the later publication calendars for the remaining registrations (P3b §19.8.7). BD-136's early filing-registration child owns Q1 2027 3-Q and 6-Q values and calendar-2027 Page 700 and p.520 before their target starts. BD-137 owns the ceiling-filing question (P3b §19.8.7). BD-199 owns the Part F/Q target definitions, with a WP-13 registration producer under BD-193 (§21.13). BD-193 checks the separate target-start and publication calendars under D-26 and excludes missed preregistrations |
| Estimand | Calendar-2026 totals | T-1: Q4-only (annual minus the Jan–Sep 3-Q or 6-Q year-to-date) or conditioned on that year-to-date; annual only for lines with no quarterly analogue (Page 700 COS, barrel-miles), labelled so. Every T-1 target began before registration, so T-1 is a set of registered nowcasts. Counted families commit before their target period starts; a YTD-conditioned target covers only the months after the cutoff (MOR C020/C092; B7 F67) |
| Baselines | Persistence | Persistence × index, `N-PERSIST` and `N-CLIM`, conditioned on the same year-to-date information |
| Flagged or excluded | — | GTN (XPress makes April 2027 a doubtful resolution event; MOR C087). The three GTN XPress forecasts stay out of T-1 and every count until their targets, owners, provenance and D-26 eligibility are explicit; P6 §50.7's `HC-XPRESS-2024` hindcast is labelled separately, and BD-093, BD-095 and BD-193 keep the counts apart; the 1 July 2027 multiplier and ceilings, a registered nowcast (base year 2026 is already observed); any filer that publishes before registration. A prospective wedge multiplier is registered before 1 January of the later PPI-FG year it uses: 1 July 2029's by 2027-12-31 |
| Scored | M5–M6 | GATE-RB-03 at M2, on counted prospective families only; T-1 is reported in a separate nowcast column |

**Why [FACT, ASSEMBLY_NOTES, MOR auditor A4].** For major companies, Form 3-Q for Q3 2026 was due 2026-11-30. For
nonmajor companies and Form 6-Q it was due 2026-12-09. GTN's Jan–Sep 2026 filing appeared on 2026-11-27. An
unconditioned calendar-2026
forecast registered in 2027 is therefore about three-quarters known, and its "skill" would mostly measure that
disclosure. B7 F67 goes further: any commitment made after its target period begins is a nowcast, so T-1 now
demonstrates mechanics and the April 2027 resolution, and skill rests on the prospective families of BD-136.

### 55.12 The program lane and the post-M6 frontier lane

[DESIGN; R5 L5-06] The round-5 programs (X-01 to X-08) and extensions (E-17, E-18, E-19, P-23, P-24) are planned,
separately gated capabilities. The rules:

- **Outside acceptance.** Program beads sit in work package WP-31 and in no GATE-DLV closure (checked in §57.6). No
  program weakens an M0–M2 acceptance or is an M3–M6 acceptance condition. A program's milestone is its earliest
  date, not a commitment, and the ladder's order (§55.2) wins any contention for effort (RISK-63).
- **One owner.** Each program's owning section is its one statement; the row below only places it. Its gates are
  §52.3 rows marked "program lane".
- **Separate gates.** The hydrogen-blend and CO₂ packs, operator-hosted packs and rare-event severity each have their
  own gate and bead; none passes on another's evidence.
- **The post-M6 frontier lane** holds work whose prerequisites (an owner decision, partner data or a qualified
  upstream tier) cannot be met inside M6. It has no calendar. Its beads are listed under their own heading in §57.5,
  and the graph check counts them with M6.
- **Retirement.** A retired program leaves its stated fallback in force. Nothing in M0–M6 acceptance changes.

| Program | Owning section | What qualifies it | Dependencies | Earliest milestone | Kill or retirement | OPENs | Beads |
|---|---|---|---|---|---|---|---|
| X-01 Semantic specification compiler | P5 §42.6; P0 §0.9 | GATE-SPEC-01 on four families (first slice); its later keyed stage `GATE-SPEC-01/M4-M6/generated-views` (BD-245) shows by reproducible view diffs that generated views match the registries, and any M4–M6 consumer cites it outside GATE-DLV | `ClosePolicy` and `TimeBasis` (M1), legal propositions (M1–M2), defense predicates (M2); GATE-SPEC-02's bundle. BD-244 consumes these as declared versioned artifacts, with BD-165's and BD-189's LegalProposition registry versions and BD-243's bundle digest named, and adds a direct edge only where no transitive path supplies one | M3 first slice; generation M4–M6 | KILL-SPEC: validators only, by ADR | OPEN-SUB-16, OPEN-THESIS-5 | BD-244, BD-245 |
| X-02 Causal response laboratory and experiment planner | P4 §34.9 (types P2 §10.4; station record P3a §13.7) | GATE-GYM-RESPONSE-01; GATE-CMP-RESP-01 | Qualified Linepack in the world engine (BD-213); VOI (BD-133); the station model only for a ranked response claim (BD-242, M4 acceptance); the M3 stage uses the synthetic oracle | M3 synthetic; M4 stage from a BD-246 child fixed at M4 decomposition (P7 §52.3); planner M4–M5; real scope frontier, with the §34.9 default: BD-263 stays synthetic, and BD-246 and later children may cite an engineering diagnostic only if it is already admitted, separately labelled and earns zero real-system or ranked credit | Response record withdrawn on a failed recheck or a reversing world; planner withdrawn after two releases without shrinking the action set | OPEN-GYM-17 (transport), OPEN-HYD-8 (hydraulics), OPEN-OPERATOR-SHADOW (any operator perturbation), independent hydraulic evidence and real-operator work wait on OPEN-GYM-17 and OPEN-HYD-8, with operator perturbations also requiring OPEN-OPERATOR-SHADOW | BD-246, BD-263 |
| X-03 Decision sufficiency (E-17) and WorldChallenge search (E-19) | P2 §10.6; P4 §31.9 | GATE-CORE-20 (stage 1); GATE-GYM-CHALLENGE-01 supplying GATE-CORE-21 (stage 2) | M0 primitives, M1 VOI, M2 E2 posteriors and the applicable `AmbiguityContract` (BD-193, GATE-CORE-18, INV-CORE-31). Stage 2 uses qualified generators | M3; M5 | Stage 1 withdrawn if a certificate survives a planted reversing world; stage 2 on a constraint violation or an excess miss rate | OPEN-CORE-17, -18, OPEN-GYM-16 | BD-247, BD-254 |
| X-04 Coupled market-and-physics tier | P3b §15.3.5; P4 §31.5 | GATE-MKT-03 | The ladder and recontracting (BD-216); the forecast record (BD-193); M3 physics (BD-209) | M4, class `cond:OPEN-MKT-3`; certified compression and linepack envelopes at M6; refining, LNG and gas–electric coupling frontier | `MarketClearing` withheld; capital claims stay price-taker with a sensitivity | OPEN-MKT-3 | BD-249, BD-261 |
| X-05 Operator-hosted validation packs | P6 §50.11 | M4 synthetic GATE-DATA-10 proof; separate `GATE-DATA-10/M5/partner` rule in §52.3 | Survey grants and timestamps; Hydrotest known-answer worlds (BD-213); partner prerequisites per §52.3 | M4 synthetic; partner scope fixed at M5 decomposition (`cond:OPEN-OPERATOR-SHADOW`); cross-operator families frontier | Retired if GATE-DATA-10 fails at M4 and after one revision; partner dormant with scoped NOT-RUN by default | OPEN-DATA-11 | BD-251, BD-380, BD-262 |
| X-06 Release-and-response engine, then rare-event severity | P3c §24.9 | GATE-BLOW-03; GATE-HOOP-SEV-01, gated separately, after its subject-specific tail review `GATE-GYM-STATREV-01/M6/tail-severity`, of equivalent independence, which BD-253 consumes. Until the review is eligible, record NOT-RUN and keep the contested estimates as diagnostics without tail claims or rank (§24.9, OPEN-GYM-STAT-5). BD-234 keeps its M2 scope | M3 event windows, GERG and GATE-LIQ; the M4 LDS environment and GATE-HOOP-HAZ-01. BD-252 consumes the base LDS environment on P3c §23.12's base release path (BD-222, GATE-HOOP-LDS-01) and is never a prerequisite of BD-222 or BD-223 | Engine M4; severity M6 in the gym, else frontier | Per scenario or event class | OPEN-EMIS-5, OPEN-SAFE-14, OPEN-GYM-STAT-5 | BD-252, BD-253 |
| X-07 Contract-design and acquisition laboratory | P3d §27.14 | GATE-CAPX-03, -04; KILL-CAPX-LAB | L0 identities in gym v2 (BD-218); authority propositions (BD-189); the deliverability envelope (BD-140); credit events (BD-185); make-up lots (BD-222) | M4 (L0); M6 (L1, L2); L3 frontier after X-04's `MarketClearing` tier | KILL-CAPX-LAB | OPEN-CAPX-8, -9 | BD-256 |
| X-08 Medium packs | P1 §1.10; P3a §12.6 | GATE-MEDIUM-LIQ-01, GATE-MEDIUM-H2-01, GATE-MEDIUM-CO2-01, one per medium; KILL-MEDIUM | GATE-EOS-NIST, the liquids lane and KA-FLU-08 (M3); capital records (M4); OPEN-FLU-6's ceilings | Liquid M5; hydrogen blend M6 gym-only, else frontier; CO₂ frontier | KILL-MEDIUM per pack | OPEN-THESIS-4, OPEN-FLU-6 | BD-257, BD-259, BD-260 |
| E-18 Advisory evaluation track | P4 §36.8 | GATE-GYM-ADVISE-01 | The approver ensemble (BD-149); gym v2 validity work (BD-221); a declared synthetic paired-label reference at M4, which BD-250 uses with them. T6's human paired labels (BD-227, M6) are never an M4 input and stay owner-gated | M4 on synthetic reviewers; human trials `cond:OPEN-GYM-15`; operator outcomes frontier | A trial family retires on a failed recheck or inseparable logging | OPEN-GYM-15, OPEN-005 | BD-250 |
| P-23 Experiment-design compiler | P3a §14.19 | GATE-MEAS-DESIGN-01 | E2 (M2), the R2 twins (M3), VOI at M4 | M4, gym | A failing question class retires to diagnostic output | OPEN-MEAS-5 | BD-248 |
| P-24 Storage and processing fidelity ladders | P3b §20.2–§20.5 | KA-STOR-03 and GATE-STOR-02 (S1, R0, R1; M4 acceptance in BD-222); S2, R2 and GATE-STOR-03 | The scoped storage and processing modules (BD-222) | M4 rungs in acceptance; S2 and R2 M6; S3 and R3 frontier | S2 or R2 withheld per type, claims stay at S1 or R1 | OPEN-STOR-3, OPEN-CRYO-2 | BD-222, BD-255 |
| C-21's last stage (not a program) | P3b §19.9 | `GATE-TRF-06/M4/full-lineage` (full roster, as-of replay and zero-drift renders) on the exact subject and roster fixed at M4 decomposition (§52.3; M1/M2 keep §19.9's scoped check 3 pre-render disposition, L8-01) | BD-165 and BD-189 stage receipts, applicable version ancestry and attested domain witnesses | M4, outside every GATE-DLV closure | Withhold affected assurance and renders on failure; hand table with a CI drift check on retirement | OPEN-TRF-4 | BD-258, BD-373 |

## 56. Work packages

### 56.1 How the packages are cut

**Rules [DESIGN].**

- **What a package is.** A work package is a coherent set of crates and gates that one team of agents can own end to
  end. Crate names are the 75 canonical names of REGISTRIES (d), and each crate first ships at P5 §42.3's milestone
  (31 at M0, 24 at M1, 3 at M2, 10 at M3, 7 at M4 with `fpline-dealroom` moved there by L2-03, none at M5 or M6).
  Two names are easy to confuse: the Trench
  authority log is `fpline-ledger`, and the Ledger subsystem's accounting crate is `fpline-books` (CLI noun `books`).
- **Scheduling authority.** Schedule by the blocking edges in the bead DAG in `.beads/` (§57.6). Project
  cross-package blocking edges onto (work package, milestone) slices for coordination.
  - Edges into and out of WP-30 are excluded. WP-30 holds both the lab (consumed from week 1) and the milestone
    acceptance beads (which close each milestone), so its edges express milestone order, not package order.
  - The cyclic strongly connected components are coordination groups. Review the individual bead handoffs
    before proposing finer package slices or changing a blocking edge.
  - §56.2 and §56.3 retain the import dependency summaries. Use §57.6 to recompute the projection for a new cut.
- **Sizes.** A size is the P5 §42.3 kLOC budget of the crates the package builds, with shares where packages split a
  crate. The budgets sum to P5's 653 kLOC. Agent-days are kLOC ÷ 3.54, from mining's 3,540 LOC per agent-day (MP
  §28) [FACT for mining; HYP for transfer]. Effort that is not code (harvest wall time, review, upstream waiting) is
  named in the package detail. A budget covers the whole crate, so a package that ships only a slice in its first
  milestone spends less of it there.
- **Required package kinds.**
  - Week-1 data harvests: WP-06 to WP-09.
  - Upstream donations: WP-22 (GERG-2008 and AGA-8), WP-26 (B31G and RSTRENG) and WP-23 (fs-matdb cards).
  - FA alignment: WP-18.

**R7 coordination groups [FACT; BDF7-06].** The projection in §57.6 has these cyclic components:

| Milestone | Work package slices |
|---|---|
| M0 | WP-09, WP-11, WP-12, WP-15 |
| M1 | WP-02, WP-04, WP-12, WP-14, WP-16, WP-17, WP-19, WP-20 |
| M2 | WP-20, WP-21 |

### 56.2 The package table

[DESIGN] Use the coordination groups in §56.1 to review handoffs across these package scopes. The dependency
column summarizes the import table's reduction. The bead DAG orders work within and across the groups.

| WP | Name | Milestones | Import dependency summary | Size [TARGET] kLOC · agent-days | Beads |
|---|---|---|---|---|---|
| WP-00 | Workspace and discipline | M0 | — | 8 · 2.3 | BD-001–BD-011 |
| WP-01 | S0 substrate | M0 | WP-00 | 52 · 14.7 | BD-012–BD-021 |
| WP-02 | Trench spine, anchor diffs, watches and LabRuntime | M0–M1 | M0: WP-01; M1: WP-19 | 45 · 12.7 | BD-022–BD-029, BD-031, BD-109–BD-111 |
| WP-03 | Plumb core and `fpline-authz` | M0–M1 | WP-02 | 34 · 9.6 | BD-032–BD-040, BD-115 |
| WP-04 | Faceplate surfaces | M0–M1 | WP-03 | 46 · 13.0 | BD-044–BD-048, BD-113, BD-114, BD-116 |
| WP-05 | Survey harvest core | M0 (week 1) | WP-04 | 6 · 1.7 | BD-049–BD-051, BD-232 |
| WP-06 | EBB archive (only if OPEN-EBB-HARVEST is approved) | Conditional | WP-05 | 4 · 1.1 | BD-067–BD-071 |
| WP-07 | FERC filings: eCollection XBRL, data.ferc.gov, PUDL | M0 (week 1) | WP-05 | 29 · 8.2 | BD-052–BD-057 |
| WP-08 | CER boundary series and EIA storage | M0 (week 1) | WP-07 | 2 · 0.6 | BD-058, BD-059 |
| WP-09 | Oracles and regulation text: workpapers, eTariff, eCFR, BLS | M0 (week 1)–M1 | WP-05 | 2 · 0.6 | BD-060–BD-066, BD-165 |
| WP-10 | Identity crosswalk | M0 | WP-08 | 9 · 2.5 | BD-072, BD-073 |
| WP-11 | Ratebase oil: the 1 July ceiling and the Kahn review | M0–M2 | WP-09, WP-10 | 18 · 5.1 | BD-074–BD-082, BD-117, BD-118, BD-192 |
| WP-12 | Ratebase gas and the retention ledger | M0–M1 | WP-11 | 9 · 2.5 | BD-083–BD-087, BD-119–BD-123 |
| WP-13 | Ratebase verbs, questions and the forecast record | M0–M2 | M0: WP-12; M1: WP-02 (M1); M2: WP-11 | 5 · 1.4 | BD-092–BD-096, BD-135–BD-137, BD-193 |
| WP-14 | RateBasis, ChallengePackets and decision records | M1–M2 | WP-16 | 10 · 2.8 | BD-128–BD-134, BD-194 |
| WP-15 | PositionEvent calendar, CapacityRight and Firm | M0–M1 | WP-11 | 6 · 1.7 | BD-088, BD-138–BD-141 |
| WP-16 | Tariff engine | M0–M2 | WP-12, WP-15 | 14 · 4.0 | BD-089, BD-112, BD-124–BD-127, BD-189, BD-233 |
| WP-17 | Ledger books, FA shadow and Stamp | M0–M1 | WP-16 | 27 · 7.6 | BD-090, BD-091, BD-142–BD-144 |
| WP-18 | FA alignment to asupersync 0.7.0 and the FA bridge | M1–M3 | M1: WP-00; M2: WP-17; M3: WP-21 | 3 · 0.8 | BD-145, BD-196, BD-214 |
| WP-19 | Hydrotest core: contract, world loop, scorer, OrgSpec, toy tests | M1 | WP-13 | 37 · 10.5 | BD-146–BD-159, BD-174–BD-176 |
| WP-20 | Synthetic company v0: kernels, briefs and the workbench | M1–M2 | WP-14, WP-17, WP-19 | 60 · 16.9 | BD-160–BD-164, BD-171–BD-173, BD-177, BD-178, BD-188, BD-195, BD-198, BD-200 |
| WP-21 | Gym worlds: RegCo and successors | M2–M4 | M2: WP-20; M3: WP-25; M4: WP-13 | 15 · 4.2 | BD-185–BD-187, BD-190, BD-191, BD-197, BD-201–BD-203, BD-213, BD-221, BD-234 |
| WP-22 | GERG-2008 and AGA-8 port; `fs-gerg` donation | M1, M3 | WP-01 | 9 · 2.5 | BD-169, BD-206 |
| WP-23 | fs-matdb pipeline cards; donations | M3, M6 | WP-24, WP-26 | 12 · 3.4 | BD-207, BD-230 |
| WP-24 | The leaf spike, frankensim leaves and gas physics | M1 (spike), M3–M4 | WP-12, WP-22 | 60 · 16.9 | BD-170, BD-205, BD-208–BD-211, BD-217, BD-242 |
| WP-25 | Liquids hydraulics and batch tracking | M3 | WP-20, WP-24 | 19 · 5.4 | BD-212 |
| WP-26 | Integrity, the safety regime and the B31G/RSTRENG donation | M1, M2, M4, M5 | WP-09, WP-10 | 59 · 16.7 | BD-166–BD-168, BD-199, BD-219, BD-224 |
| WP-27 | Commercial and capital | M4 | WP-18, only through BD-220 → BD-214, which closes on its kill fallback (direct: §56.3) | 43 · 12.2 | BD-216, BD-218, BD-220, BD-222 |
| WP-28 | Operator-data lane (owner-approved and partner-conditional) | M5 | — (after GATE-DLV-04) | 0 · — (inside existing crates) | BD-225 |
| WP-29 | End-to-end company gym and read-only API | M6 | WP-19 (after GATE-DLV-05) | 0 · — (inside existing crates) | BD-227–BD-229 |
| WP-30 | Verification lab, gate records and milestone acceptance | M0–M6 | (excluded; see §56.1) | 10 · 2.8 | BD-030, BD-041–BD-043, BD-097–BD-108, BD-179–BD-184, BD-204, BD-215, BD-223, BD-226, BD-231, BD-235–BD-241, BD-243 |
| WP-31 | Program lane and post-M6 frontier lane (§55.12) | M3–M6, frontier | Each epic's own row (§57.5); outside every GATE-DLV closure | — (sized per program when its gate's prerequisites close; not in the total) | BD-244–BD-263 |
| **Total** | 32 packages | | | **653 · 184.5** (WP-00 to WP-30) | **260** |

### 56.3 Package detail

[DESIGN] The import handoffs below describe package scope. For a coordination group in §56.1, read the dependency
direction and the exact producer and consumer from the bead DAG. Review those handoffs individually before
changing any edge.

| WP | Scope | Owns: subsystems; crates | In → out | Direct dependencies at import | Gates |
|---|---|---|---|---|---|
| WP-00 | The workspace, the toolchain pin, `franken-stack.lock`, the `CONTRACT.md` template, the budgets registry, the xtask checks (layers, scope, deps, stack-lock, Cx, names, lifts, flags, claims), scaffold checks (BD-001) and later CI proof on both named lanes (BD-008, BD-107), `plan_lint` in CI (IW-01), the narrow registry-table renderer `planning/tools/plan_render.py` with its exact output manifest and regeneration check (BD-009; P0 §0.7), whose outputs BD-243 and BD-245 consume, the declared profiles in `registries/build_profiles.toml` (BD-004) that BD-022 and BD-238 read, the security scaffold | Coupon; `xtask` | P5 §42 rules, D-27, D-31, D-32 → a workspace where every rule violation fails CI | — | GATE-SCOPE-01, GATE-NAME-01, GATE-PLAN-LINT-01, the D-02 static check, GATE-SEC-01 scaffold |
| WP-01 | Ids and hashing (the crates.io `blake3` crate and pure-Rust `det` from pinned `libm` or in-house code, picked by ADR-SUB at BD-012; L2-01), the codec kit (FMT-QTY-1 as a neutral representation in `fpline-formats`, with checked semantic adapters in `-units` and `-money`; P5 §38.2), units and exact quantities, money, gas-day time and filing calendars, the registry loader, the registries compiled from REGISTRIES.md, the wording lint (IW-12), FMT-ENV-1 | Trench, Plumb, Faceplate; `fpline-core`, `-formats`, `-units`, `-money`, `-time`, `-registry`, `-envelope` | eCFR deadlines and NAESB cycles → typed quantities and calendars | WP-00 | GATE-UNITS-01, GATE-DET-01 (exact), GATE-CORE-09, GATE-WORD-01, KA-SUB-01..05, -08, -12 |
| WP-02 | The asupersync 0.7.0 runtime, the single-writer authority log, CAS, fsqlite projections, anchors, anchor diffs and as-of reads, watch rules (IW-05), durable obligations, the M0–M1 contexts, LabRuntime | Trench; `fpline-runtime`, `-ledger`, `-object`, `-projection`, `-lab`, the obligation automata in `-automata` | Records and raw bytes → replayable, crash-safe state | WP-00, WP-01; WP-19 (M1) | INT-AS-001, INT-FSQL-01, GATE-TRENCH-LAB-01, GATE-DIFF-01, -02 |
| WP-03 | Evidence classes and the no-laundering rules, `Claim`, `LegalFact`, vintaged `FilingFact`, `UntrustedText` (IW-06), the refusal registry, worlds and principals (M0) then tokens and walls (M1), confidentiality lanes, the forecast ledger with blinded external commitments, proper scores | Plumb; `fpline-claim`, `-authz`, `-forecast`, the legal-status lattice in `-automata` | Typed quantities → claims whose provenance and legal status cannot be laundered | WP-01, WP-02 | GATE-CORE-01, -12, -16 |
| WP-04 | The verb registry and generator, the `fpline` CLI, `fplined` (daemon and harvester roles), doctor and repair, `explain`, the question registry, the owner queue and the `check` twins (IW-01, -03, -10, -11), the MCP satellite on fastmcp `=0.14.0`, the TUI on ftui 0.11.1, fsfs retrieval | Faceplate; `fpline-verbs`, `-cli`, `-service`, `-mcp`, `-tui`, `-retrieve` | Registry rows → identical CLI, MCP and TUI surfaces with typed refusals | WP-01 to WP-03 | GATE-VERBS-01, GATE-OPEN-01, SLO-SUB-06, -08, INT-FMCP-001, INT-FTUI-01 |
| WP-05 | SourceCards and access terms, the politeness governor, HarvestRun receipts, vintages, restatements, schema-fingerprint quarantine | Survey; the core share of `fpline-harvest` | Source registry → raw objects in CAS with receipts | WP-00 to WP-04 (WP-00 through BD-232's `xtask capture`) | GATE-DATA-01, -03, KA-DATA-04 |
| WP-06 | Only if the owner approves OPEN-EBB-HARVEST: SourceCards, the GTN backfill, then Alliance and Viking, the NBPL reversal test, the archive monitor (§56.4) | Survey; the EBB share of `fpline-harvest` | EBB HTML and CSV → archived snapshots, with retention depth recorded per dataset | WP-05 | GATE-DATA-04 (monitor only) |
| WP-07 | The eCollection RSS feed and XBRL, the DBF reader, a pinned PUDL release, FilingFact extraction, the Jan–Sep 2026 YTD set, the data.ferc.gov client, off under OPEN-DATA-KEY (§56.4) | Survey, Stamp; `fpline-xbrl`, `-filing`, the eCollection share of `-harvest` | Filed XBRL and DBF → vintaged FilingFacts with publication times | WP-00, WP-01, WP-03, WP-05 | KA-DATA-03, 10⁶ fuzz inputs per parser |
| WP-08 | CER throughput, capacity and apportionment; EIA weekly storage; BoundaryCoverage under D-14 rule 1 | Survey; the CER and EIA share of `fpline-harvest`; `bcv_` in `-filing` | Boundary series → BoundaryCoverage per system and quarter | WP-05, WP-07 | KA-DATA-02, GATE-DATA-08, GATE-SYS-01 rule 1 |
| WP-09 | Sealed oracles (RM26-6, RM93-11, SFPP, Epping, IS25-634, the NGA §5 appendices, PPI-FG); eTariff, eCFR and PHMSA files; the eCFR quote and edition verifier (M0) and the pending-rule watch (M1) (IW-08; §56.4) | Survey, Coupon; the eLibrary, eTariff and eCFR share of `fpline-harvest` | Named accessions → pinned fixtures with capture records (INV-COUP-02) | WP-01, WP-02, WP-05, the WP-30 lab | KA-DATA-01, GATE-COUP-01, GATE-REG-01, -02 |
| WP-10 | Company, `IdentifierLink` and `JurisdictionalRespondent` across CID, OPID, EIA-176, CER and DBF ids, each with P(match) and a state, on WP-05/10's BD-288 pinned M0 public inputs: the OPID list, NPMS county mileage and an independent EIA-176 capture with its source terms (the other `eia.files` stay M1; P6 §47.9) | Survey, Alignment; the M0 identity slice of `fpline-crosswalk` | FilingFacts and CER series → joinable identities | WP-07, WP-08 | GATE-NET-XWALK-01 |
| WP-11 | `cos()` for Page 700; KA-RB-01 and -01R; KA-RB-02; the 1 July ceiling decision record; KA-RB-03; the revenue/COS screen with Keystone as negative control; the blocking mutation gate; KA-RB-05 (M1); the July 2027 audit | Tariff (Ratebase, CosShadow); `fpline-cos`, the oil share of `-regscreen` and `-ratebase` | FilingFacts and oracles → exact reproductions, decision records, draft screens | WP-01, WP-07 to WP-10, the WP-30 lab | GATE-RB-01, GATE-RB-04, GATE-TRF-01, KA-RB-05 |
| WP-12 | The KA-RB-04 census; the cross-schedule gas balance (p.508 against p.520, and p.520 against 3-Q), never the within-schedule check; a pinned p.518 versus p.520 cross-schedule diagnostic under BD-084 and BD-300 with an explicit unsupported outcome, which never relabels a reporting convention as a physical finding (P6 §48.8); the C1–C3 interval; KA-RB-GAS (M0 status, M1 rebuild); T-4; the retention ledger; SYS slot records | Tariff (Ratebase), Prover; the gas share of `-regscreen` and `-ratebase` | p.508, p.520 and 3-Q facts → census tallies, exception packets, the ledger | WP-07 to WP-09, WP-11 | KA-RB-04, KA-RB-GAS, KA-MEAS-03, T-4 |
| WP-13 | The Ratebase verbs and reader questions; T-1 cards and baselines (§55.11); registration of the T-1 and ceiling nowcasts by 2027-02-26; resolution; the quarterly, monthly, weekly and ceiling families; the M2 record and open rounds (IW-14) | Tariff (Ratebase), Hydrotest (reality lane); `fpline-gym-reallane`, the verb share of `-ratebase` | Cards and baselines → a committed, resolved, scored record | WP-02 to WP-04, WP-07, WP-08, WP-11, WP-12 | GATE-CORE-12, -13, -15, GATE-RB-03, GATE-MKT-01, GATE-QST-01, SLO-RB-01 |
| WP-14 | The RateBasis classifier and T-3; ChallengePackets (five states, wording lint, export guard); packets for the top 50 oil and 40 gas pipelines; the decision header and retrospectives; VOI; T-2 as a private reader trial; the auditable packet | Tariff (Ratebase), Manifold; `fpline-decide`, packets in `-regscreen` | Screens, tariffs and claims → packets and records a reader can audit | WP-01, WP-03, WP-09, WP-11, WP-12, WP-16, and BD-106 in WP-30 | GATE-RB-02, GATE-DEC-01, -02, KA-DEC-01, T-3 |
| WP-15 | The PositionEvent calendar slice; the CapacityRight pilot (549B or the posted 284.13(c) index snapshot, eTariff, p.313); the Firm algebra; the ladder pilot; a separate M1 producer for the bounded renewal-value handler (§16.6) | Tariff, Firm; the first share of `fpline-firm`, `pev_` in `-tariff` | LegalFacts and filings → dated events and capacity rights, `unknown` where unsupported. The handler supplies the §16.6 result on eligible evidence | WP-03, WP-07, WP-09, WP-11 | INV-TRF-04, KA-CAP-01, GATE-CAP-02 |
| WP-16 | Ceilings, with the common RateBasis enumeration as an upstream typed contract that BD-079's movements consume (BD-089 owns the ceiling logic and BD-128 classifies), per-tariff correction windows, CaptureAttribution, trackers and refunds, RegHazard, the §4 and §5 automata, settlement | Tariff; `fpline-tariff` | Clauses and orders → attributed terms, refund exposure, refusals of unlawful strategies | WP-03, WP-09, WP-11, WP-12, WP-15 | GATE-TRF-02, -03, -04, GATE-CORE-07, -11, KILL-TRF-ORDER |
| WP-17 | FMT-OUTBOX-1 and the money-only shadow executor, the Part 201 and Part 352 charts, synthetic books and the close DAG, the Stamp re-renders | Ledger, Stamp; `fpline-fa-bridge` and `-stamp` (M0), `-books` (M1) | Money events → closed periods and re-renders; `filing_claim` is never set | WP-00 to WP-02, WP-07, WP-11, WP-16 | KA-FILE-01, GATE-FILE-01, -04, GATE-CLOSE-01, KA-FA-01..04 |
| WP-18 | FA alignment to asupersync 0.7.0: the ask (M1), the INT-FA-PL-001 harness (M2) and the FA bridge (M3) (§56.6) | Ledger; `fpline-fa-conformance` (M2 satellite) | Upstream pins → an admitted bridge, or a recorded "subprocess only" | WP-00, WP-17; WP-21 for the M3 bridge | INT-FA-PL-001 (not gating), GATE-FA-02, -03, GATE-PIN-BUMP |
| WP-19 | The gym contract v0; the world-step loop on a discrete-event clock; the scorer (`fpline-gym-scored`, built as the binary `fpline-scored` by `fpline-service`) under its own OS user, with a ≥ 128-bit OS nonce and seed commitments with reveal after release retirement (mining's `review.rs` precedent; MOR C017/C029); worlds and walls; OrgSpec, the debrief and TRK-TUTOR-01 (IW-04, -09, -13); the first nulls; T1 and T2 | Hydrotest; `fpline-gym-contract`, `-gym-world`, `-gym-scored`, `-gym-verify`, the first share of `-gym-battery` | Claims and verbs → sealed, replayable episodes | WP-01 to WP-04, WP-13 | GATE-CORE-03, -04, -05, -14, GATE-GYM-STEP-01, -OBS-01, -SEAL-01, GATE-ORG-01, GATE-TUTOR-01, GATE-DEBRIEF-01, -02, KILL-GYM-MEANING, KILL-GYM-HACK |
| WP-20 | Gasday Timely and allocation, Batch, the Prover ledger, Hub `MarketDraw`, the raking cards, synthetic company v0 with fitted physics, CompanyBriefs for gym companies (M1) and public filers (M2; IW-02), the contract freeze, the workbench and retrieval; at M2 the full Gasday automaton, synthetic measurement and KA-LIQ-01 | Gasday, Batch, Prover, Hub, Faceplate; `fpline-gasday`, `-batch`, `-prover`, `-hub`, `-synth`, the workbench use of `-retrieve` | Kernels → synthetic company v0 and the workbench | WP-01 to WP-04, WP-07 to WP-12, WP-14 to WP-17, WP-19 | KA-SCHED-01, -02, -04, GATE-CORE-08, KA-LIQ-02..04, KA-MEAS-01, GATE-DATA-07, GATE-SCHED-01, -02, GATE-MEAS-01..04, GATE-LIQ-01 |
| WP-21 | RegCo v1 (single corridor, no hydraulics; §55.5); the ensemble, probes and SCN-TEXT-01; the complete nulls; Manifold records against the position-matched null; the dated-event flip; RegCo books; GATE-ROBOT-01; paired studies under the confirmation budget; M3 physics episodes and conditional memoization (IW-15); M4 validity | Hydrotest; `fpline-gym-shadow`, the rest of `-gym-battery` | The frozen contract and kernels → scored RegCo campaigns | WP-03, WP-04, WP-13, WP-14, WP-16, WP-17, WP-19, WP-20; WP-24 and WP-25 for the M3 epic only | GATE-GYM-ENS-01, -PROBE-01, -NULL-01, -TV-01, GATE-GYM-TEXT-01, GATE-DEC-03, -04, KA-FA-05, GATE-FILE-02, GATE-ROBOT-01, the D-21 rank gate, GATE-GYM-PARITY-01, -THRU-01, -MEMO-01, -VALIDITY-01, -EPOCH-01 |
| WP-22 | The GERG-2008 and AGA-8 DETAIL port and its donation (§56.5) | Assay; `fpline-eos`, `-assay` (gas objects and law resolution, M3) | NIST sources → the EOS that energy, LAUF and measurement claims need (D-18, OPEN-HYD-3) | WP-01, the WP-30 lab | KA-FLU-01, -02, GATE-EOS-NIST, KILL-DONATE |
| WP-23 | fs-matdb cards and their donation (§56.5) | Assay; `fpline-materials`, `-matdb-pack` | Card sources → packs whose BLAKE3 matches upstream | WP-22, WP-24, WP-26; GATE-DLV-05 for the M6 retirement | GATE-FLU-CARDS-01, INT-FSIM-PACK-01, KILL-DONATE |
| WP-24 | The GATE-FSIM-LEAF-01 spike (M1); frankensim leaves (thermo, evidence, numerics with a local unsymmetric LU); `fpline-crs` and the LRS; SYS-HYD-1, the D-19 scale fixture and the D-15 step; GATE-PHYS-THRU and -LONGSTEP; the Viking fuel lane; at M4 Alliance rich gas and steady-nodal coupling | Linepack (gas), Assay, Alignment; `fpline-thermo`, `-evidence`, `-numerics`, `-crs`, `-alignment`, `-hydro` | Leaves, the EOS and geometry → qualified steady and transient gas physics | WP-00, WP-10, WP-12, WP-22; GATE-DLV-02 | GATE-FSIM-LEAF-01..03, GATE-DET-01, GATE-LRS-META, GATE-NET-RECON-01, GATE-PHYS-VER, -ADEQ, -THRU, -LONGSTEP, KA-HYD-01..05, KILL-PHYS-NULL, GATE-MEAS-05 |
| WP-25 | Keystone L1 hydraulics, batch tracking, transmix, the L2 event lane, over the neutral `BatchParcel` and `EventWindow` records in `fpline-formats` and BD-209's explicit, versioned output contract (P5 §42.3) | Linepack (liquids), Assay; `fpline-liquids`, `-assay` | Batch rules and leaves → parcel-exact liquids hydraulics | WP-20, WP-24 | GATE-LIQ, GATE-LIQ-02, KA-MEAS-04, KA-SUB-06 |
| WP-26 | Regime rows with CFR editions, the closed-form cards, the floor harness and alarm automata (M1); the PHMSA profile (M2); the generator, hazard integral and donation (M4); the evidence map (M5) (§56.5) | Hoop, Girth, Pigtrap, Console, Tailboard, Blowdown; `fpline-integrity`, `-pigtrap`, `-girth`, `-hoop`, `-console`, `-tailboard`, `-blowdown`, all first shipped at M1 (P5 §42.3; OPEN-SAFE-4 closed) | Regulations and public PHMSA data → floor-preserving cards, the profile and the map | WP-01, WP-09, WP-10; GATE-DLV-03 for M4 | GATE-REG-01, KA-PIG-04, -05, KA-HOOP-01..04, KILL-HOOP-1, GATE-HOOP-TARP-01, GATE-CONSOLE-01, GATE-GIRTH-PUB-01, GATE-HOOP-GEN-01, -02, GATE-HOOP-HAZ-01, GATE-HOOP-LDS-01 |
| WP-27 | The full 549B ladder, recontracting and contract NAV; the capital objects `xop_`, `rgc_`, `cpg_`, `aqc_`, `igp_` and `abn_`, and REFCLASS-GP-01 (scoped, D-42); Dealroom's first milestone (`aqc_`, `dgp_`, the diligence twin; L2-03); the investor channel and walls; Cushion, Cryo, the LDS environment and the Blowdown gym | Firm, Openseason, Cushion, Cryo, Dealroom, Stamp (SEC renderers); the rest of `fpline-firm`, `-openseason`, `-cushion`, `-cryo`, `-surrogate`, `-simworker`, `-simbridge`, `-dealroom` | M3 physics and the books → commercial and capital decisions with dated regimes | WP-15, WP-18, WP-19, WP-24; GATE-DLV-03 | GATE-CAP-01, -03, GATE-MKT-02, KA-CAPX-01..03, GATE-CAPX-01, -02, GATE-OSN-REGIME, KILL-OSN-MULT, GATE-TRF-05, GATE-WALL-01, KA-FA-06, GATE-STOR-01, GATE-CRYO-01 |
| WP-28 | Only with owner approval (OPEN-OPERATOR-SHADOW) and a signed partner: GATE-OT-01, then a one-way file drop, then Prover on real meters; no inbound path to OT and no credentials (D-35) | Prover, Trench; no new crate | Partner files → advisory outputs with every D-02 flag false | GATE-DLV-04 | GATE-OT-01 |
| WP-29 | `TRK-CEO-01` and multi-system campaigns under OrgSpec, with Dealroom's multi-system campaigns; KILL-RLPIPE under the D-21 budget; the private read-only API (OPEN-SUB-12) and KILL-LIVE-CR; Stamp's Subpart W drafts and EIA renderers (L2-03), as Stamp children keyed by reporting year and supported scope and distinct from the API work, with missing fields `unknown`; BD-231 consumes only their explicitly registered acceptance (P3d §28.10) | Hydrotest, Faceplate, Dealroom, Stamp; no new crate | All prior worlds → an end-to-end company gym, with no actuation | WP-19; GATE-DLV-05 | GATE-CORE-05 at company scale, KILL-RLPIPE, KILL-LIVE-CR, GATE-GYM-HUMAN-01 (owner-approved only) |
| WP-30 | From week 1: the KA runner and oracle store, the e2e harness (§57.2), the mutation framework, gate records as authority objects (IW-07), read by the CLI and CI through the shared production gate evaluator in `fpline-registry`, with `fpline-coupon` remaining a test runner (P7 §51.10). Then: acceptance tests, the GATE-DLV records, the kill-or-continue reviews | Coupon; `fpline-coupon` | All packages' outputs → `gtr_` records rendered into `docs/delivery/` | Every package it verifies (excluded from the package graph; §56.1) | GATE-CORE-10, GATE-COUP-01, -02, -03, GATE-GATE-01, GATE-CHECK-01, GATE-SEC-TEXT-01, every acceptance record |

### 56.4 The week-1 data harvests (WP-05 to WP-09)

WP-05 and WP-07 to WP-09 start in week 1, and WP-06 only if approved, under GATE-DATA-03. BD-232 captures the
listed public feeds until BD-050 imports its capture log and takes over each feed at an explicit cursor. Its HTTPS
transport is a pinned external client with finite invocation and captured receipts, accounted as a dependency with
its provenance in BD-011's inventory (P5 §42.3), and BD-050 verifies the handoff. Use the
pinned eCollection RSS captures to backfill eligible filings under BD-052 and record unresolved gaps. The
governor carries forward the outstanding request budget and retry state at handoff.

- **EBB archive (WP-06; archive only, D-13; OPEN-EBB-HARVEST).**
  - **Default: no collection, probes included.** BD-067 asks the owner (B5 T-7). Every archive request requires
    the applicable recorded approval, and no acceptance at any milestone depends on the archive.
  - **If approved, the GTN backfill leads.** SourceCards for Alliance US, Viking, GTN and NBPL; then a
    retention-depth probe per GTN dataset and a backfill to 2015-06-01, where GTN's served history starts (P6,
    measured; MOR C008/C093 asked for at least 2016-01-01). This reaches Winter Storm Uri (2021) and Elliott (2022).
    The §47.8 OAC estimate is 4,197 one-day requests or ⌈4,197 / w⌉ requests for a supported range of w days (140 at w = 30). Probe the supported range after approval and keep the call budget.
  - **Then Alliance and Viking.** Probes, backfill where history is served, then forward polling: five cycle polls a
    day and hourly notices. Viking's gas-quality postings could bound its heat basis (OPEN-VIKING-HEAT).
  - **NBPL.** One archive-depth check under OPEN-DATA-9 (§50.4). Any purchase remains a decision under
    OPEN-DATA-10. The three-year retention duty is a minimum, not a deletion date, so older history is probed and
    recorded as served, purchasable, absent or unknown, never assumed gone (P6 §47.8; P-21).
- **FERC filings (WP-07).**
  - The eCollection RSS feed is polled daily because it holds only 650 items.
  - Read XBRL against each filing vintage's declared taxonomy entry point and pin the package digests (P3d §28.6).
    KA-RB-04 uses the separately frozen 2025-04-01 Page 520 calculation linkbase. Read the legacy VFP DBF for 2020 and earlier.
  - A pinned PUDL release is used for staging, never as an oracle (D-11).
  - FilingFacts are extracted for Page 700 and pp.110, 114, 313, 508, 518 and 520, and the Jan–Sep 2026 YTD set is
    built. BD-055 and its BD-285 oracle also extract the balance-sheet concepts that P3b §19.8.5's C2 and C3 need,
    with source locators and vintage coverage, before BD-082 and BD-086 attribute returns.
  - The data.ferc.gov client needs the owner's key; under the OPEN-DATA-KEY default it refuses key-only inputs
    (FPLINE-REF-342) and gates nothing.
  - Form 552 (datasets 0 and 1; P6 §46.3) is an owner-gated optional extension of BD-056. It takes effect only if
    the owner approves key use under OPEN-DATA-KEY and the source terms under P6 §47.5. Key-only inputs stay
    `refused` by default. BD-049 catalogues it, and it
    adds no D-12 acceptance edge.
- **CER and EIA (WP-08).** The CER series are Alliance Border, Emerson I, Foothills Kingsgate and Monchy, and
  Keystone Haskett, plus apportionment. EIA weekly storage is added for the M1–M2 registrations. Stamp's M6 EIA
  renderers consume qualified vintage-specific inputs from Survey and are keyed by reporting year and supported
  scope (WP-29, P3d §28.10).
- **eLibrary workpapers and the other oracles (WP-09).** The named RM26-6 accessions are fetched in week 1, because
  KA-RB-01 needs them at M0. P6 schedules the general `ferc.elibrary` harvester for M1 (OPEN-DLV-8). M0 takes only
  the named workpapers and the required notice captures, each by a compliant or manual capture with its evidence,
  since eLibrary blocks scripts (P3d §25.13). BD-060 owns the RM26-6 workpapers. BD-063 specifies the required
  notices. Use BD-302's pins only when the docket, accession and attachment designation match the required notice
  and the capture meets the source and vintage rules. BD-060's RM26-6 workpapers and any other required notice
  outside that pin set retain their own reviewed captures. Report a missing locator and use the authorized manual
  registration path only where allowed (P6 §47.9). BD-165 owns staged watched-docket monitoring
  at M1. Each names its docket scope and admissible capture path (P6 §47.9). The eCFR
  verifier (BD-066) pins every quoted span this Part and the registries cite to its edition (IW-08).

### 56.5 Upstream donations (WP-22, WP-26, WP-23)

- **GERG-2008 and AGA-8 DETAIL (WP-22).**
  - **Source rule.** The port uses only NIST's public-domain C, Fortran and VB sources, never the unlicensed
    contributed Rust directory (OPEN-FLU-2).
  - **M1.** A std-only crate with no frankensim edge.
  - **M3.** GATE-EOS-NIST on both models: relative ≤ 1×10⁻⁸ at every published nonzero point, exact zeros checked
    explicitly (FINAL D-18; OPEN-FLU-1 resolved). Then an owner-authorized PR to frankensim as `fs-gerg`.
- **B31G and RSTRENG (WP-26).**
  - **M1 cards.** Original and modified B31G (KA-HOOP-01), and RSTRENG effective area (KA-HOOP-02: FPR 1.464 ± 0.001
    on the pinned 24-point profile).
  - **Sources.** The forms come from secondary sources and stay [HYP] until the incorporated-by-reference
    standards are acquired (OPEN-SAFE-2).
  - **M4.** An owner-authorized PR to frankensim as `fs-pipe-corrosion` (BD-219).
- **fs-matdb pipeline cards (WP-23).**
  - **Cards.** Tranches T1 (API 5L, coatings, soils) and T2 (k_ij), as TSV in the upstream schema (E024).
  - **Pack compiler.** First try `cargo install --git` of frankensim's xtask. Lift the 10.6k-line pack compiler only
    if that fails (MOR C105).
  - **M6.** BD-230 records each tranche's disposition and retires the lift for a merged and admitted pin.
- **fs-gasnet (WP-24, from `fpline-hydro`).** Local M3 solver qualification stays separate from the donation.
  Preparation is separate from submission: BD-363 prepares the offer after local M3 qualification, and owns the
  first submission only after M4 acceptance and a recorded owner approval, with the UA-FSIM-02 and GATE-PHYS-VER
  receipts (P5 §41.6). The submission is an owner-gated stage under OPEN-SUB-6; its default is no submission and the
  qualified local implementation. BD-230 follows the upstream disposition.

**Rules for all donations [DESIGN; OPEN-SUB-6].** Submission takes recorded owner authorization and eligible
terms (§41.6). The default is local incubation.

- A merged donation adds an FD-FSIM-00 row and retires its local copy in the same bump.
- Each donation has its own KILL-DONATE stage with immutable opening and expiry evidence (§55.9). An authorized
  donation before its deadline is recorded `pending` with its qualified local implementation; an unopened or denied
  lane records the local fallback and starts no clock.
- A donation still unmerged at its 90-day deadline follows KILL-DONATE: the local crate stays the implementation.
- Deleting local code needs the owner's explicit approval.

### 56.6 FA alignment (WP-18)

**Goal.** franken_accounting shares the main graph's `Cx` only once three repositories are on asupersync `=0.7.0`.
Until then FA is reachable only as a subprocess (FD-FA-00).

**Pins [FACT, read 2026-11-27].**

- **franken_accounting @ `47a8b993`.**
  - asupersync `=0.5.0` at rev `78b64636` (Cargo.toml:64);
  - fgdb at rev `1f854205` (:69);
  - fastmcp-rust `=0.12.0` at rev `1fd4b6c4` (:85), which itself pins `=0.5.0`;
  - a `[patch]` for the single asupersync (:137–141).
- **fastmcp_rust HEAD @ `83e91863`.** Version 0.14.0, pinning asupersync `=0.6.2` (Cargo.toml:18, 44).

**The three moves.**

1. fastmcp_rust releases a version on 0.7.0.
2. FA's fgdb 0.5.0 backport branch moves to 0.7.0.
3. FA bumps all three pins and drops the patch.

**Work.**

- **M1.** The ask packet (Appendix F, BD-145).
- **M2.** The INT-FA-PL-001 subprocess harness in the `fpline-fa-conformance` satellite (BD-196), which gates nothing
  (D-30 targets the qualified subprocess in M2–M3).
- **M3.** Bridge certification on RegCo books (BD-214).

**Timing.** Calendar time depends on three upstream maintainers. That the misalignment stays structural for 24–36
months is [HYP] (MOR C099/C108). The ≤ 2,500-entry cap per certified episode rests on debug-build constants and is
also [HYP] (MOR C010; OPEN-SUB-10).

## 57. The first beads (BD-001…)

### 57.1 How to read the bead tables

**Columns.**

- **Bead.** The id.
- **Title.**
- **Type.** `task`, `test` or `epic`.
- **WP.** The work package.
- **Depends on.** The blocking beads, by id.
- **Acceptance [TARGET].** The exact test or gate that closes the bead.
- **Notes.** The reason for the bead and the context it needs to stand alone. The importer generates a context
  pack with the owning gate stage (§52.3), the applicable §D clause resolved under §0.8, referenced registry and
  section anchors, and §57.2. For each acceptance case include its input role, required schema, fixture locator
  and digest or the named predecessor output that will supply it, plus the comparator and expected disposition.
  A capture bead names its source-selection rule and manifest schema. An owner-gated input carries its decision
  and default path. At import (§57.6 step 4), unresolved required selectors, placeholders with no owning
  producer, and fixtures that cannot be anchored to a repository artifact or a pinned source block the row.

**Test beads.** Each test bead carries its kind in its title:

- `[unit]`: unit and property tests;
- `[KA]`: known-answer tests against pinned oracles;
- `[meta]`: metamorphic tests;
- `[fault]`: fault-injection and mutation tests;
- `[e2e]`: end-to-end runs on real binaries.

Three untagged test beads (BD-144, BD-164, BD-168) run gate suites directly. Every test bead's acceptance
includes "detailed logging" in the sense of §57.2.

**Granularity.** M0 and M1 are listed at task granularity. M2–M6 are epics. Each epic is decomposed at its
milestone's planning round, before any of its work starts.

**Ids.** BD-001 to BD-263 are used here. Later beads take the next free id onward (BD-264), within S5's
BD-001–999 range. Beads created during the polishing rounds take per-round blocks from BD-264
(`planning/beads/POLISH_BRIEF.md`). Ids are never reused. BD-232, BD-233, BD-234 (round 2), BD-235 (round 3), BD-236, BD-237
(round 4) and BD-238 to BD-263 (round 5) were added after the first draft and sit in their packages' tables;
BD-244 to BD-263 form the program lane (§55.12).

**Conversion [DESIGN].** At import, each row became one tracker issue. The Depends on column became blocking
dependencies, and the WP and milestone became labels. The tables preserve that import record (§57.6). [DESIGN]
Round 6 tracker changes are queued for PR2 in `planning/review/R6-bead-actions.md`.

### 57.2 The detailed-logging contract

**Record fields.** Every test bead emits NDJSON in FMT-TESTLOG-1 (`fpline.testlog/1`; P5 §39), one record per step,
with these fields:

- `ts` (record time), `run_id`, `bead`, `gate` and `step`;
- one tagged top-level `seed` field (FMT-TESTLOG-1; BD-042). For a sealed run its kind is `commitment` and its value is the scorer's published commitment (§51.9). Sealed seed bytes stay in `fpline-scored`;
- the input digests;
- `expected`, `observed`, and `tolerance_id` (a registry row, never a literal; INV-COUP-05);
- `verdict` and `elapsed_ms`;
- the refusal code, if any;
- for faults and mutations, the injected class and the control that caught it, or `missed`.

Milestone acceptance scripts also carry §51.5's command, anchors before and after, exit code, certificate digests and reproducible failure crash pack. The same NDJSON record supplies overlapping fields once.

**Storage and checks.**

- Logs are stored in CAS, and gate records cite the log digest rather than the log text.
- A record that lacks a field fails the harness (BD-042).
- A cited log that fails validation against its registered format gives the existing validator exit 8 with a
  structured report and `log_invalid:<V-id>`. BD-097 writes no eligible `gtr_` for that witness, the stage stays
  missing at the cut, and GATE-GATE-01 seeds the failure (P2 §7.6; P7 §51.10). Early logs are validated at
  acceptance or at citation.
- Logs never contain secrets or non-public bytes (INV-SUB-33, PO-CORE-02).

**Why [DESIGN].** Mining's round-7 audit found stand-in data passing gates (MP Appendix K.2). A log that shows inputs,
expected and observed values lets the offline verifier (§51.10) rerun the claim without trusting the agent that ran
it. The alternative was a pass/fail summary per gate. It loses because a summary cannot show which seed failed or
which control caught a fault.

### 57.3 M0 beads (BD-001 to BD-108, BD-232, BD-236, BD-238 to BD-240, BD-243): Ratebase reproduction and the Trench spine

**BD-018 registry parity [TARGET].** The 266-code figure in the imported row counts the original bootstrap
table. The canonical acceptance count is the 272 codes in §7.6, including the round-5 allocations 125, 159, 542 and 543 and the round-6 allocations 625 and 711.
The bootstrap mirror and generated refusal registry must agree with §7.6 under L6-05.

**Authored OPEN handoff [DESIGN; L10-02].** BD-018 verifies the registries it authors. BD-047 authors the OPEN rows.
BD-421 binds BD-047's authored OPEN digest and, at BD-243's specification-bundle boundary before freeze, replays the
full OPEN map and all filtered section views on one input manifest (P0 §0.7 rule 7, P7 §54.4). BD-009 and BD-385
retain the pinned fixtures.

**BD-008 ADR set [DESIGN; L9-03].** The imported row names ADR-LEAD-01 to ADR-LEAD-07. BD-008 also records
ADR-LEAD-08, lane-scoped anchor rendering (P0 §0.8; P5 §39.8), which cites L9-03 as its origin in place of
ASSEMBLY_NOTES.

#### WP-00 · Workspace and discipline

| Bead | Title | Type | WP | Depends on | Acceptance [TARGET] | Notes |
|---|---|---|---|---|---|---|
| BD-001 | Workspace skeleton: Cargo workspace, `rust-toolchain.toml` = `nightly-2026-08-31` (FD-RUST-00), empty `franken-stack.lock` (FMT-LOCK-1, schema 1), `publish = false` on every manifest; `docs/delivery/roster.toml` | task | WP-00 | — | The empty workspace checks clean on both CI lanes; `roster.toml` names each runner's operator and model family and, for covered work, the id of the owner's decision on OPEN-FSIM-LICENSE question (b) that permits the covered work, recorded before BD-001 (imported into CELL-DEC once it exists). Under the D-12 default no covered bead is assigned to a runner without that id; if the decision excludes the planned runners, this bead waits for a roster the record covers (L2-02) | Root bead. The D-32 names (`fpline-*`; binaries `fpline`, `fplined`, `fpline-mcp`, `fpline-tui`, `fpline-scored`) are fixed here, so no later bead renames anything. The bare `fpipe` name belongs to an unrelated crates.io tool. The roster exists because asupersync and fsqlite carry frankensim's rider byte for byte (RISK-01). |
| BD-002 | Ten-section `CONTRACT.md` template (§0.2) and `registries/budgets.toml` with all 75 rows of §42.3, `fpline-authz` included | task | WP-00 | BD-001 | The template validates; 75 rows exist, each with its kLOC TARGET and P5 first-ship milestone (31 at M0) | §0.2 makes "implemented" depend on a filled contract, so the template exists before the first crate. REGISTRIES (d) adds `fpline-authz` to P5's 74 (GATE-CORE-14 needs it separate). |
| BD-003 | `xtask check-layers` (rule L-1) and `check-scope` (warn at 80%, block at 1.15×, BUDGET-AMEND template) | task | WP-00 | BD-001, BD-002 | A seeded upward edge and a seeded crate at 1.16× its budget both fail CI | Budgets measure scope creep, not quality or completion; a crate under budget is a variance classified as §42.4 states, never proof of cut scope (A-11). Unbounded growth was the failure mode the suite saw in FTX (§0.7). |
| BD-004 | `xtask check-deps`: `deny.toml` (licence allow-list including the sibling rider, `frankensim/LICENSE:18–44`; crates.io plus pinned git revs only; L-4 bans) and the one-package-id rule | task | WP-00 | BD-001 | A test crate that pulls tokio fails; a second asupersync package id fails with FPLINE-REF-501 | L-4 bans tokio, reqwest, rusqlite, petgraph and the rest. One asupersync package id is the precondition for D-27. |
| BD-005 | `xtask check-stack-lock` and `check-cx`; rows FD-RUST-00, FD-AS-00 (`=0.7.0`, crates.io checksum) and FD-FSQL-00 (rev at or after `2fd94f0f7`) | task | WP-00 | BD-004 | A rev or checksum mismatch fails with FPLINE-REF-500; `Cx` in a K crate fails with 502; both checks run in ≤ 10 s (SLO-SUB-05) | "0.7.0 is a label, not a code identity" (§40.2), so the lock pins the checksum. `Cx` is allowed only in the eight D-27 crates. |
| BD-006 | `xtask check-names` (the subsystem-to-crate crosswalk: Ledger → `fpline-books`, Trench → `fpline-ledger`) and `check-lifts` (`lifts.toml`, schema 2) | task | WP-00 | BD-002 | GATE-NAME-01 passes; a lift header that disagrees with its row fails | Mining agents confused Bullion with `fmine-ledger`. The crosswalk stops the same confusion between Ledger and `fpline-ledger` (§42.1). |
| BD-007 | `xtask check-flags` (the ten D-02 hard-false flags, `tariff_effectiveness_claim` included, cannot be set) and `check-claims` (no bare `f64` quantity in a K or E public signature) | task | WP-00 | BD-003 | A seeded `= true` on any flag, a retired alias such as `return_to_service_authorized`, and a seeded `f64` signature all fail CI | D-02 requires a static check (INV-CORE-06, INV-SUB-27). ADR-LEAD-01 adds the tenth flag and keeps the one spelling `return_to_service` (MOR C118). No naked numbers cross a crate boundary (INV-CORE-13). |
| BD-008 | CI lanes on x86_64-linux and aarch64-darwin, debug and release; `docs/delivery/` and `docs/adr/` with the naming ADR, ADR-RNG-01 and ADR-LEAD-01 to ADR-LEAD-07 (the lead's seven REGISTRIES rulings) | task | WP-00 | BD-003, BD-004, BD-005, BD-006, BD-007 | Both lanes green; the ADRs merged, each ADR-LEAD citing its ASSEMBLY_NOTES origin and harmonized text | The two lanes are the PO-NUM-3 determinism lanes. The delivery log lives in `docs/delivery/`, never in this plan (§0.7). |
| BD-009 | `plan_lint` in CI (IW-01): `planning/tools/plan_lint.py` runs on every change to the plan, the registries and `docs/` | task | WP-00 | BD-008 | GATE-PLAN-LINT-01: zero error-class findings and a recorded decision for every L-MEANING pair; a seeded non-canonical refusal code, verb, crate name or flag fails CI | Registry-first assembly: one registry, one linter, and no draft-by-draft drift in codes, verbs, keys or crate names (REGISTRIES.md). |
| BD-010 | [unit] GATE-SCOPE-01 record: every xtask check fails on its own seeded violation | test | WP-00 | BD-008, BD-009 | Gate record PASS; detailed logging, one record per check and per seeded violation | A check that has never failed is untested. This record is the template for every later gate record. |
| BD-011 | Security pack v0 (GATE-SEC-01 scaffold): SBOM, secret scan, threat model, fuzz-target registry | task | WP-00 | BD-008 | The SBOM builds; the secret scan is clean; every parser bead registers its fuzz target here | It closes at M0 through BD-103, once the parsers exist. No secret exists in the repository, the log or any envelope (INV-SUB-33). |

#### WP-01 · S0 substrate

| Bead | Title | Type | WP | Depends on | Acceptance [TARGET] | Notes |
|---|---|---|---|---|---|---|
| BD-012 | `fpline-core`: ids and prefixes (§0.3); `core::hash` wraps the crates.io `blake3` crate, built portable (pure Rust); `core::det` is rider-free pure Rust, a pinned `libm` wrapped by `det` or in-house code, picked by an ADR-SUB in this bead; `deny.toml` admits each licence; no `lifts.toml` row | task | WP-01 | BD-006, BD-008 | Official BLAKE3 vectors pass on both lanes with identical digests. KA-SUB-12: the `det` golden digest over 10⁴ inputs is identical on both lanes (GATE-DET-01) | [DESIGN; L2-01; §41.7] M0–M2 carry no frankensim code, copied or linked (D-12). At M3, a switch to `fs-blake3`, if OPEN-FSIM-LICENSE allows it, needs a 10⁴-input golden test with identical digests; a switch to `fs-math::det` changes K and E outputs, so it needs an ADR and re-baselined goldens. |
| BD-013 | `fpline-formats`: codec kit (magic `FPLN`, little-endian, CRC32C, canonical order), FMT-QTY-1, N and N−1 readers, fuzz targets | task | WP-01 | BD-012, BD-011 | Golden fixtures round-trip for every version; 24 h of fuzzing finds nothing | Every durable format has golden fixtures and a fuzz target (§39.12). |
| BD-014 | `fpline-units`: kinds, bases and `ExactQty` for Dth, MMBtu, Mcf, bbl, bbl-mi, 10³m³ and GJ; heat content is a Claim, never a constant | task | WP-01 | BD-012 | KA-SUB-01, -02, -03 and -05 pass; adding BTU-59F to BTU-IT refuses | CER's 37.80 GJ/10³m³ for Foothills and 37.500 for Emerson I are conversion conventions, not measurements (B5 Q1; B7 D-14). Heat content must carry its basis. |
| BD-015 | `fpline-money`: `Money{ccy, minor}`, USD and CAD, no implicit FX; the FA amount mapping | task | WP-01 | BD-014 | KA-SUB-08 passes; a cross-currency add fails to compile | Use exact money for the Page 700 row replay (KA-RB-05, with the official row-oracle fallback if the historical oracle is unrecoverable). The separate GATE-TRF-COS checks the production cohort's within-$1 share. |
| BD-016 | `fpline-time`: the gas day (9:00–9:00 CCT; 23, 24 or 25 h), the NAESB cycle registry, `NominationMonth`, the quad-temporal stamp and the filing calendars | task | WP-01 | BD-012 | KA-SUB-04 and GATE-CORE-09 pass (KA-CORE-01: the cycle table against Order No. 809 and three tariffs; KA-CORE-02: DST gas days 2026–2030) | The calendars hold the verified due dates [FACT, eCFR 2026-11-18]: Form 2 and Form 6 on April 18 (18 CFR 260.1(b)(2), 357.2(b)(2)); Form 3-Q within 60 days of quarter end for major companies and 70 for nonmajor (260.300(b)(2)(vii), (b)(3)(vii)); Form 6-Q within 70 days (357.4(b)(2)(vii)). A deadline on a weekend or holiday moves to the next business day (385.2007(a)(2)). Every registration deadline is computed from these. |
| BD-017 | `fpline-registry` loader and the first registries: units and bases (§38), gas-day calendars (§9), tolerances (§43.5), source schema (§47.2) and empty refusal and verb skeletons (§7.6, §44.3) | task | WP-01 | BD-013 | `registry-check` loads one named golden for each of those seven registries, reproduces its canonical typed output, and rejects a malformed row and duplicate identity with the registry and field reported. Empty skeletons are valid at this stage | The source-schema golden tests the loader. BD-049 populates and checks the full source catalogue. §0.7 defines the generated-table boundary. |
| BD-018 | `registries/refusals.toml`, `verbs.toml`, `ids.toml`, `flags.toml` and `gates.toml` compiled from REGISTRIES.md and Part VII §52 (IW-01) | task | WP-01 | BD-017, BD-009 | The 266 canonical refusal codes, the verb rows, 75 crates and ten flags load; 381 resolves as a tombstone to 301; rendering the TOML back gives the registry tables byte for byte; `plan_lint` reads the same files | The verb generator, the linter and `fpline explain` share one source, so a code or verb cannot differ between plan and binary. |
| BD-019 | The unified wording lint (IW-12): module `fpline-registry::wording` and `registries/wording.toml`, called by every renderer | task | WP-01 | BD-018 | GATE-WORD-01: on 300 banned/allowed sentence pairs, zero false negatives and ≤ 2% false positives; flag phrases map to the ten flags ("the tariff is in effect" → `tariff_effectiveness_claim`) | A module, not a 76th crate (ASSEMBLY, after P5). INV-RB-02's words ("over-earning", "violation", "unjust") and FlagAssertion (307) share it. |
| BD-020 | `fpline-envelope`: FMT-ENV-1 with the ten D-02 flags typed `HardFalse` | task | WP-01 | BD-017, BD-007 | Every schema has a golden test; export fuzzing finds 0 flags that are true or missing | This is the first half of GATE-CORE-02; BD-101 is the second. The tenth flag, `tariff_effectiveness_claim`, closes OPEN-CORE-4 (ADR-LEAD-01). |
| BD-021 | [unit] GATE-UNITS-01 and the M0 scope of GATE-DET-01 (Exact and `det`) | test | WP-01 | BD-012, BD-014, BD-015, BD-016 | KA-SUB-01..05 and -08 pass; every exact conversion round-trips within one unit of its scale; `check-claims` is clean; detailed logging | The solver scope of GATE-DET-01 belongs to M3 (BD-205); KA-SUB-06 belongs to M3 (BD-212). |

#### WP-02 · Trench spine

| Bead | Title | Type | WP | Depends on | Acceptance [TARGET] | Notes |
|---|---|---|---|---|---|---|
| BD-022 | `fpline-runtime` on asupersync `=0.7.0`: region tree, budgets, supervision; INT-AS-001 admission | task | WP-02 | BD-005, BD-012 | One asupersync package id and one `Cx` in each runtime process of the profile, checked in that profile's own cargo invocation (INT-AS-001 per BuildProfile; A-04); admission record filed; BD-238 runs the full profile matrix | Confining `Cx` to eight crates makes each of the expected 19–26 Cx-breaking bumps a one-day job (D-27). |
| BD-023 | `fpline-ledger`: the single-writer authority log (FMT-LEDGER-1, FMT-SEG-1: CRC32C, hash chain, MMR footer) with a commit-time law hook | task | WP-02 | BD-013, BD-022 | Torn-write recovery tests pass, and every `Durable` acknowledgement follows §39.3's persistence ordering, on a filesystem and flush mode from the supported list (A-05; OPEN-SUB-13). The verifier diagnoses and never mutates the authoritative source; each damage case takes its own §39.11 F2 disposition (A-06): an uncommitted torn append proven beyond every acknowledged boundary is quarantined under the journal protocol; a possibly committed corrupt range stops publication and follows the immutable-generation repair workflow; an unreconstructable committed range is a recorded loss with dependent claims withheld. Seeded fixtures: a corrupt record before an independently receipted commit, a torn tail after a valid unacknowledged batch, damage inside a staged cross-context transaction, each with a different outcome | D-29: one writer now; mining's multi-writer Bedrock sync waits until a second writer exists. |
| BD-024 | `fpline-object`: FMT-CAS-1 (4 MiB chunks, fanout-16 BLAKE3 Merkle, root written last) and GC by reachability | task | WP-02 | BD-013, BD-022 | Crash tests pass; no reachable object is ever collected | Raw harvested bytes live here, and every provenance chain ends in a CAS digest (INV-DATA-01). |
| BD-025 | `fpline-projection` on fsqlite at a rev at or after `2fd94f0f7` (INT-FSQL-01); projections rebuildable from log and CAS | task | WP-02 | BD-023, BD-024 | Two rebuilds give identical digests | The KILL-FSQL fallback is the project's own segment files (D-27). |
| BD-026 | Anchors (FMT-ANCHOR-1) and as-of queries; contexts CELL-SRC, -FIL, -REG, -SCR, -FCST, -POST (shadow), -QUAR and -DEC | task | WP-02 | BD-023, BD-016 | No as-of read returns a record whose record_time is later than the anchor; CELL-DEC replays its M0 stop or continue decision with the same digest; the M1 fallback roster replays separately under BD-123 | This is the M0 context set of §39.12, with CELL-DEC moved from M1 because BD-108 writes to it in M0; BD-123 freezes the fallback roster in M1. |
| BD-027 | Anchor diffs (IW-05): `fpline anchor diff --from <anc_> [--to <anc_>\|latest] [--subject] [--kind]`, computed from the log suffix, never from projections | task | WP-02 | BD-026, BD-018 | GATE-DIFF-01: diff(a, c) = diff(a, b) ⊕ diff(b, c), diff(a, a) = ∅, and replaying the suffix reproduces the diff byte for byte; SLO-SUB-09: p95 ≤ 2 s over 30 days of M0 contexts | "What changed since anchor X?" is the first question a filing-season agent asks; answering it from the log keeps the answer replayable. |
| BD-028 | Durable obligations: OB-PIN, OB-OAC (per scheduling cycle) and OB-NONOTICE (no-notice volumes only, day + 3 at 11:30 a.m. CCT) | task | WP-02 | BD-023 | Replay after a crash leaks no obligation | MOR C079/C080: 284.13(d)(1)'s day + 3 deadline applies to no-notice volumes only (Order 720 ¶160); capacity and scheduled quantities post per cycle. Survey and Gasday both need the two obligations. |
| BD-029 | `fpline-lab`: LabRuntime virtual time, seeds 0..999 in CI, a crash at every boundary, chaos profiles | task | WP-02 | BD-022 | The same seed gives the same trace digest | Every protocol needs a deterministic lab test (§0.2 item 5). |
| BD-030 | [KA] GATE-CORE-10 as-of replay: rebuild 30 gas days of forecasts at their anchors under a fuzzed record-time injector, with §9.8's verified early posting, late and backfilled CER rows, clock straddle, conflicting revision order, private receipt lag and retroactive tariff revision | test | WP-30 | BD-026, BD-029, BD-038, BD-051, BD-058, BD-063 | Ingest pinned fixture inputs through the real source and vintage readers. Run the anchor-bound forecasts through the production forecast ledger. Require bit-identical replay and 0 lookahead violations. A verified early posting stays eligible despite its later posting deadline. Use detailed logging of selection, exclusion reason and input vintage | INV-CORE-19. Cross-package M0 verification test (homed in WP-30 so the derived package slice graph stays acyclic). Replay is a B7 M0 deliverable ("Trench provenance and replay"). |
| BD-031 | [fault] Spine fault injection over 1,000 seeded lab runs: torn segment, crash mid-commit, duplicate apply, lost CAS chunk | test | WP-02 | BD-025, BD-028, BD-029 | 0 divergence, 0 duplicate applies, 0 obligation leaks; under the persistence-fault model (PO-TRENCH-9: lost unordered writes, reordered eligible writes, torn segments, a failed directory publication, a flush error; A-05) every acknowledged `Durable` result keeps its complete reachable evidence; detailed logging of each fault's seed and recovery path | This rehearses GATE-TRENCH-LAB-01 (M1, BD-109) on the M0 spine. Damage dispositions follow P5 §39.11 F2 and repair goes through §44.6's `fpline repair` verbs; neither is restated here. |

#### WP-03 · Plumb core

| Bead | Title | Type | WP | Depends on | Acceptance [TARGET] | Notes |
|---|---|---|---|---|---|---|
| BD-032 | `fpline-claim`: evidence classes (including `Reported{ff_}`), knowledge states and the `ClaimState` axes, the no-laundering rules NL-1…NL-23, and the `TransformContract` registry `transforms.toml` (P2 §7.4) | task | WP-03 | BD-014, BD-016 | PO-CORE-01: the NL rules hold over 10⁵ random provenance DAGs; every registered transform declares its support and calibration result (E-02, E-03) | Every Form 2/6, CER and EBB value enters as `Reported` (ASSEMBLY_NOTES, P2 evidence class). |
| BD-033 | `Claim` (canonical body, BLAKE3 id, supersession) and `LegalFact` with the legal-status lattice and `status_history` | task | WP-03 | BD-032, BD-023 | INV-CORE-13..16 property tests and canonical-encoding goldens pass | D-07: filed rates, contract quantities and orders are LegalFacts; a calculation over LegalFacts is a Claim and keeps the distinct finality facets and source facts under §8.4 and INV-CORE-15. |
| BD-034 | `fpline-authz` M0 slice: `WorldId` (`sim.<scenario>.<seal8>`, `shp.<dep>`, `sho.<dep>.<opid>`, `live.<dep>.<opid>`), principals and the `RoleRegistry` | task | WP-03 | BD-033 | A key, token or verb naming another world refuses with FPLINE-REF-305; every principal resolves through the RoleRegistry | REGISTRIES (d): a separate crate because `fpline-hydro`, `-prover` and the Shadow generator must not depend on it (GATE-CORE-14). Both `sim.` segments are per-episode opaque aliases, so a key never names the ensemble member (P4 §32.9). Tokens and walls follow at M1 (BD-149). |
| BD-035 | `FilingFact` (`ff_`): vintage in the key, publication_time, raw token, source sha256, vintage policies | task | WP-03 | BD-033 | INV-CORE-17 holds; a query with no vintage policy refuses with FPLINE-REF-221 (VintageUnspecified) | Failure F-B5-04: resubmitted 2019 data silently replacing the originally filed data would make KA-RB-01 drift between weeks. |
| BD-036 | Refusal registry `{code, family, exit, title, why, disposition, fix, retryable, docs}` (§44.2) with its families and sub-ranges (7xx: Tariff 700–719, Firm 720–739, Gasday 740–759, Batch 760–774, Cushion/Cryo 775–789, Openseason, Dealroom and Stamp 790–798), loaded from `refusals.toml` | task | WP-03 | BD-018 | Every code has its §7.6 exit and §44.2 fields, with envelope `next_actions` checked at rendering; a range collision, a tombstoned code or an unapplied REMAP row fails `registry-check`; 6xx exits 7 | §7.6: P2's 150–169 legality codes move to 7xx, 5xx splits (P5: 500–509 and 522–559; P3d: 510–521), and 58 per-file remaps apply. |
| BD-037 | Confidentiality lanes and monotone taint; outputs naming a real pipeline are private by default (INV-RB-09, FPLINE-REF-346) | task | WP-03 | BD-033 | PO-CORE-02: no non-public byte reaches a public export under fuzzing | OPEN-NAMING-PUBLIC's default: public outputs use unnamed IDs (SYS-GAS-1 …, OPID-A) and omit names, CIDs, dockets and locators. |
| BD-038 | `fpline-forecast` ledger: freeze the canonical record; commit to it with a digest blinded by a fresh high-entropy nonce; obtain an RFC 3161 token or a transparency-log inclusion proof; resolve; late registration refuses (FPLINE-REF-608) | task | WP-03 | BD-033, BD-024 | A registration with no external receipt, or one made after its resolving publication, is refused; one whose receipt is not strictly before its target period's start is stored as a nowcast; a reviewer recomputes the digest from the record and nonce and verifies the receipt against an authority pinned before the family's first registration | D-26: a local timestamp is insufficient, and under the naming default only the blinded digest and nonidentifying metadata are published. Mining's `fmine-calib` "enforces ordering, not wall-clock authenticity" (P4 §36.3). |
| BD-039 | [KA] Proper scores: Gaussian CRPS, Winkler, Brier and log; coverage is a diagnostic only | test | WP-03 | BD-038 | KA-CORE-04 (GATE-CORE-16): closed forms agree to 10⁻¹² and schema, tied quantile and certified comparison-error fixtures pass; GATE-COUP-02: the planted wide-interval and constant-forecast controls fail; detailed logging | Coverage alone is banned (D-21) because mining's ScoreCard rewards the interval [0, 10³⁰]. Mining's `gate_plumb_e5.rs` is the reusable precedent. |
| BD-040 | [unit] GATE-CORE-01: PO-CORE-01 and PO-CORE-02 at 100% | test | WP-03 | BD-032, BD-037 | Both properties hold in 100% of generated cases; detailed logging | Laundering a modelled number into a measured one is the core epistemic failure the plan guards against (§7.4). |

#### WP-30 · Verification lab (M0 part)

| Bead | Title | Type | WP | Depends on | Acceptance [TARGET] | Notes |
|---|---|---|---|---|---|---|
| BD-041 | `fpline-coupon`: KA runner, pinned oracle store in CAS (oracles never regenerated from the candidate), gate-record writer to `docs/delivery/` | task | WP-30 | BD-024, BD-036 | GATE-COUP-01: no oracle in any production closure and a capture record for every fixture; an oracle edited after pinning fails `fpline oracle verify`; gate records carry measured values, not targets | §0.2 item 3 and INV-RB-08. A number becomes FACT only through a gate record (§0.7 rule 2). |
| BD-042 | E2E harness and the §57.2 log contract (NDJSON per step, stored in CAS, cited by the gate record) | task | WP-30 | BD-041, BD-029 | A sample script emits conforming records; a record missing a field fails the harness; the logs of BD-010, BD-021, BD-030, BD-031, BD-039 and BD-040 re-validate under it | Every "detailed logging" acceptance in this section refers to this contract, so every test and detailed-logging bead depends on this one (§57.7 rule 9). Before rule 9 it had no dependents and sat outside BD-107's closure. |
| BD-043 | Mutation and fault-injection framework: pre-registered mutation library, seeded trial runner, per-class detection report | task | WP-30 | BD-041 | Library entries are hashed before any trial runs; reports list rates, seeds and missed cases | B7's D-11 mutation acceptance requires pre-registering each class, its fixture and the control expected to catch it. |

#### WP-04 · Faceplate (M0 part)

| Bead | Title | Type | WP | Depends on | Acceptance [TARGET] | Notes |
|---|---|---|---|---|---|---|
| BD-044 | `fpline-verbs`: `registries/verbs.toml` (classes read, compute, prepare, record and admin), surface generator, idempotency keys `fpline1:<world>:<family>:<scope>:<subject>:<tcoord>:g<gen>` (§44.4) | task | WP-04 | BD-018, BD-020 | A surface-only verb fails CI (INV-SUB-28); a prepare, record or admin verb without a key refuses (INV-SUB-29); a replay returns `already_prepared`, a new body under the same key is FPLINE-REF-560 and another world is 305 | D-31: one registry generates the CLI, the MCP clusters and the TUI. The key is world first, so a gym key cannot replay in Shadow. |
| BD-045 | `fpline-cli` (`fpline`): NDJSON with `--schema`, exit codes, typed refusals that print the exact fix command, `robot-docs` | task | WP-04 | BD-044, BD-036 | Cold start to first byte ≤ 50 ms (SLO-SUB-06); every refusal names its fix command | Errors teach: the refusal, then why, then the fix (§44.7). |
| BD-046 | `fpline-service` (`fplined`) with roles daemon and harvester; `fpline doctor`, `repair prepare`, `repair run <digest>` | task | WP-04 | BD-022, BD-025, BD-045 | Doctor without replay ≤ 5 s (SLO-SUB-08); repair runs only the reviewed digest | Network I/O lives only in `fplined --role harvester`, so every parser stays sans-I/O and replayable (P6 crate rule). |
| BD-047 | `fpline explain <id>` over `ids.toml` (IW-01) and the owner queue `fpline open list [--owner] [--blocking <M>]`, `open show`, `open resolve` (owner principal only; writes `odr_`) (IW-11) | task | WP-04 | BD-045, BD-018, BD-034 | Every binding id prefix and runtime prefix resolves; GATE-OPEN-01: every OPEN has an owner, a default and `blocks` or `blocks: none`; `open list --blocking M<n>` reflects each recorded blocked scope | D-12 defaults govern milestone base scope. The queue includes the pre-BD-001 decision on OPEN-FSIM-LICENSE question (b) and the dated decisions that would replace a default. |
| BD-048 | Reader-question registry (IW-03): `registries/questions.toml` with typed slots and recipes; `fpline question list\|show\|run`; bare `fpline` adds three questions to `next_actions` | task | WP-04 | BD-045, BD-018 | Recipes contain no `admin` step and stop at the first `prepare` or `record` step; fixture recipes run on `FIX-PUB-1` | Questions turn the readers' needs into executable checks; GATE-ROBOT-01 (M2) runs on held-out tasks written independently of this file. |

#### WP-05 · Survey harvest core

| Bead | Title | Type | WP | Depends on | Acceptance [TARGET] | Notes |
|---|---|---|---|---|---|---|
| BD-049 | `SourceCard` and `AccessTerms` for every §46 row in `registries/sources.toml`: licence class, robots result, terms reading ≤ 90 days old | task | WP-05 | BD-017 | GATE-DATA-01: 100% of rows complete; the weekly link check uses §47.3 admission (off-by-default archive endpoints recorded unattempted) and attempted failures alert within 24 h | INV-DATA-02: no terms reading, no harvest (FPLINE-REF-340). |
| BD-050 | `fpline-harvest`: request plans and the politeness governor (per-host budgets, robots, backoff), `HarvestRun` receipts, `RawObject`s in CAS | task | WP-05 | BD-024, BD-046, BD-049, BD-232 | GATE-DATA-03: 0 over-budget or disallowed requests or admissions over a 30-day replay, BD-232's request log and the mixed archive/customer-index and revocation-fence fixtures included; per feed, fence new bootstrap requests, drain and freeze the request cursor and import each capture idempotently with original metadata into `RawObject` and `HarvestRun{kind: bootstrap}`. Verify SHA-256 and preserve gaps. Commit cursor and host-budget ownership together before starting the governed requester. Replay an in-flight request and restart on either side of the transfer | Every week-1 harvester (BD-052, BD-054, BD-058, BD-060) runs through this governor. BD-067 requests the owner posture. |
| BD-232 | Week-1 bootstrap capture: a std-only `xtask capture` over a fixed allow-list (the eCollection RSS daily; the RM26-6 NOPR and final workbooks; the §56.4 CER CSVs; EIA weekly storage), each host under a manual terms reading and a hard request budget, writing raw bytes, sha256 and a request log to an append-only directory | task | WP-05 | BD-001 | Runs from week 1; 0 requests outside the allow-list or over budget in its log; nothing is parsed; BD-050 later verifies every object and original capture record. Retain the fixed feed allow-list until its handoff fence | BD-050 sits 13 beads deep and the RSS feed holds only 650 items (BD-052), so without this the "week-1" harvests start around week 7–8 [HYP, uniform pace]. It holds bytes only, so parsers stay sans-I/O, and it retires once BD-050 imports its captures. |
| BD-051 | Vintages, restatements and `SchemaFingerprint` quarantine (FPLINE-REF-242); as-of reads over harvested series | task | WP-05 | BD-050, BD-035, BD-026 | KA-DATA-04: Northwest's Form 2 read before and after 2026-08-20 returns the pre- and post-resubmission vintages, with exact source bytes, schedule coverage and receipt at each anchor, including late ingest, clock uncertainty spanning the cut, unresolved issuer revision order, a new parser, partial amendment and withdrawal (§47.12) | Failure F-B5-12: a PUDL or taxonomy change must raise an alarm, never silently re-key facts. |

#### WP-07 · FERC filings (week 1)

| Bead | Title | Type | WP | Depends on | Acceptance [TARGET] | Notes |
|---|---|---|---|---|---|---|
| BD-052 | `ferc.ecollection` harvester: the RSS feed daily (it holds only 650 items) and the Form 2/2-A/3-Q/6/6-Q XBRL instances into CAS, from week 1 | task | WP-07 | BD-050 | KA-DATA-03 on the pinned 2026-11-27 snapshot: 3-Q gas 156, 3-Q electric 257, 6-Q 232, 1-F 2, 1 2, 2-A 1, plus the rollover replay; unresolved ranges reported as gaps | Because the feed holds 650 items, a missed week loses filings; daily polling prevents that. |
| BD-053 | `fpline-xbrl`: pure-Rust XBRL instance and Form 2 taxonomy reader (resolve each vintage's declared entry point and pin its digests; KA-RB-04 pins the 2025-04-01 p.520 calculation linkbase) and a VFP DBF reader for 2020 and earlier, with fuzz targets | task | WP-07 | BD-013, BD-011 | Fuzz smoke of 10⁶ inputs per parser; DBF respondent 286, `f6_annual_cost_serv` row 110, reads back exactly | KA-RB-03's 2020 Keystone oracle lives in DBF; 2021–2025 is XBRL concept `NumberOfBarrelsReceivedAndDeliveredOutInterstate` (B7 D-11). |
| BD-054 | `ferc.pudl` harvester pinned to a release tag; PUDL stages data and is never the oracle | task | WP-07 | BD-050 | Re-ingesting the pinned release is digest-stable | KA-RB-01R requires source equality against official report vintages; PUDL may only stage records (B7 D-11). |
| BD-055 | `fpline-filing`: FilingFact extraction for Form 6 Page 700 (COS, revenue, line 11 barrels, barrel-miles) and Form 2 p.520 (lines 16, 30, 32, 34), p.508 (fuel, HP, hours) and p.110, 114, 313 and 518 | task | WP-07 | BD-035, BD-052, BD-053, BD-054 | Hand-checked fixtures match exactly; p.508 hours parse from ISO-8601 durations | p.508 hours are stored as strings such as `PT8081H`; a naive sum gives 0 (B5 Q2b). |
| BD-056 | `ferc.data_api` client for data.ferc.gov datasets 26, 27, 28/29, 34 and 45, off under the OPEN-DATA-KEY default | task | WP-07 | BD-050 | Without a key: FPLINE-REF-342 with ranked repairs (CIDs from eCollection and PUDL; the Index of Customers); with an owner-approved key, dataset 34 parses | B5 Q8 returned `API_KEY_MISSING`. Under the default a key-only input is `refused` and blocks only its own claims, so no acceptance at any milestone depends on this bead. |
| BD-057 | The quarterly information set: Jan–Sep 2026 year-to-date facts from Form 3-Q (p.520) and Form 6-Q (income statement) for every filer, with publication times | task | WP-07 | BD-055 | YTD facts exist for every 3-Q and 6-Q filer that has a Q3 2026 vintage | Form 3-Q pre-reveals about nine months of calendar 2026: GTN's Jan–Sep filing appeared on 2026-11-27 (A4). Every T-1 registration conditions on this set (BD-093). |

#### WP-08 · CER boundary series and EIA storage (week 1)

| Bead | Title | Type | WP | Depends on | Acceptance [TARGET] | Notes |
|---|---|---|---|---|---|---|
| BD-058 | `cer.opendata` and `eia.bulk` harvesters: the CER throughput-and-capacity CSVs (Alliance Border, TC Mainline Emerson I, Foothills Kingsgate and Monchy, Keystone Haskett), CER apportionment, and EIA weekly storage | task | WP-08 | BD-050 | KA-DATA-02: CER reported GJ (volume × 37.500 for Emerson I, × 37.80 for Kingsgate and Monchy) within ±0.01 GJ/d on every non-exception row, with dated Monchy 2020 exception rows frozen and reported; constant-conversion series flagged (does not supply D-14 independent heat-basis evidence) | Emerson I is Viking's boundary; its 37.500 GJ/10³m³ is a posted constant, so energy parity waits for an independently bounded heat basis (OPEN-VIKING-HEAT; B7 D-14). |
| BD-059 | `BoundaryCoverage` (`bcv_`) under D-14 rule 1: three annual windows against p.520 receipts, 12 of 12 quarterly windows, zero missing days, minimum-quarter margin over the heat-content uncertainty | task | WP-08 | BD-055, BD-057, BD-058 | GATE-DATA-08 and the M0 coverage part of GATE-SYS-01 (rule 1): per-window receipts scope, numerator, denominator, state and source locators published; seeded missing-day and duplicate-day windows rejected (invalid windows stay refused and grant no slot qualification); each value within 0.1 pp of B7's: Alliance 5/5 annual and 12/12 quarterly, minimum 87.57% in 2024 Q3; Viking 5/5 and 12/12, minimum 80.66% in 2025 Q1 (a 0.82% heat error would fail it); GTN 78.38% (2024), 79.26% (2025), 5/12 quarters; NBPL 0/12 | Independent recomputations reject GTN (P6 OPEN-DATA-2, B7 pane 3); MOR C085/C086's ranking that put GTN ahead is superseded by D-14's literal rule. This bead makes the rule executable, so no agent can promote a system by hand. |

#### WP-09 · Oracles: eLibrary workpapers, eTariff, eCFR and BLS (week 1)

| Bead | Title | Type | WP | Depends on | Acceptance [TARGET] | Notes |
|---|---|---|---|---|---|---|
| BD-060 | Freeze the RM26-6 workpapers: NOPR eLibrary 20251120-3018 (`'Exhibit 1'!C11`) and final 20260424-4000 (Attachment A, `Exh1!D12`): workbook hashes and the eligible and included CID sets | task | WP-09 | BD-050, BD-041 | Hashes and CID sets pinned as sealed KnownAnswer FilingFacts, with counts 196/156 (NOPR) and 195/155 (final) | INV-RB-08: oracles are sealed and never regenerated or edited by fpline code. |
| BD-061 | Freeze the RM93-11 multiplier record: notices, orders, reinstatements and errata by index year, publication vintage and effective period | task | WP-09 | BD-050, BD-041 | The ten applicable or reinstated 2017–2026 cases and the four lower-regime 2021–2024 notice values pinned as separate versions | This is KA-RB-02's published oracle (B7 D-11). |
| BD-062 | Freeze the movement-ceiling fixtures: SFPP's July 2026 schedule (ten prior/new pairs), tariff 198.32.0 Item 310 (three origin rows), Epping tariff 2.16.0 and the IS25-634 order | task | WP-09 | BD-060 | All fixtures pinned with locators | SYS-LIQ-2 starts with SFPP, whose ten pairs are exact at ×1.014290 (B7 D-14). Epping is the above-threshold case. |
| BD-063 | `ferc.etariff` for Alliance, Viking, Keystone, SFPP, GTN, NBPL, Marketlink and Epping (weekly diff); `reg.ecfr` for every CFR part `registries/reg_citations.toml` names, derived and never hand-listed (P6 §47.9), with edition dates; `phmsa.files` annual reports staged | task | WP-09 | BD-050, BD-017 | KA-DATA-01: 284.13(c), (d)(1), (f) and 284.12(b)(3)(v) reproduced byte for byte; ≥ 50 eTariff records with status histories captured; KA-SUB-09: each M0 tariff-base or BTU row matches its pinned tariff span and hash exactly | Edition dates matter because PHMSA-2025-0019 is pending (MOR A6). GATE-CORE-06 (BD-098) uses the 50 records. |
| BD-064 | Freeze the six NGA §5 staff-ROE order appendices and 12 pipeline-years in §19.8.6 | task | WP-09 | BD-060 | Pin an oracle manifest before BD-086 runs. For each pipeline-year include CID, docket, eLibrary accession or equivalent official order locator, order vintage, appendix page/row, source digest, expected displayed ROE or supported unresolved reason. Keep both NGPL years in the denominator as unresolved | The same pinned oracle feeds BD-086's Appendix replay and BD-119's independent filed-input rebuild. See §51.3. |
| BD-065 | BLS PPI-FG monthly values pinned per index year, for the series each notice names, with release vintages | task | WP-09 | BD-050, BD-041 | Twelve monthly values per index year pinned | OPEN-RB-2: Use the series and release vintage each notice names (D-11). The July 2026 notice and B5 both use unadjusted `WPUFD49207`; the 0.000068 miss has no established series-mismatch explanation (§19.6, §19.8.5). |
| BD-066 | eCFR quote and edition verifier (IW-08): `registries/reg_citations.toml` (cite, edition, quoted span, owning row), `xtask check-quotes` against the pinned eCFR versioner XML, and `fpline reg show <cite> --as-of <date>` and `reg diff` | task | WP-09 | BD-063, BD-018 | GATE-REG-01 (M0 part): every quoted span in the plan and the registries is verbatim at its pinned edition, and every citation row has a pinned CFR edition; a one-word quote drift fails CI; historical quotes replay against their pinned editions, while a decision using an obsolete edition for its effective and compliance dates refuses with FPLINE-REF-206 | Quotations drift between editions, and PHMSA-2025-0019 is pending. The M1 pending-rule watch (BD-165) builds on these rows; 206 is superseded-edition use, and 404 keeps its meaning, a stale instrument, record or point value (lead ruling; P7 OPEN-SAFE-5). |

#### WP-06 · EBB archive (only if OPEN-EBB-HARVEST is approved; archive only)

| Bead | Title | Type | WP | Depends on | Acceptance [TARGET] | Notes |
|---|---|---|---|---|---|---|
| BD-067 | EBB posture request to the owner (OPEN-EBB-HARVEST), and SourceCards for Alliance US, Viking, GTN and NBPL (terms, robots, rate budget) | task | WP-06 | BD-049 | The owner's decision is recorded as an `odr_`; until then the harvester stays off (FPLINE-REF-340), probes included | D-13: archive only, and the D-12 default is no collection. This bead waits on the owner, so it is in no acceptance closure (§57.6). Viking's EBB moved to Trellis on 2025-12-01 and earlier free history is probably gone [HYP], so its checks use forward data only (ASSEMBLY, after P6). |
| BD-068 | If approved, the GTN backfill, ahead of the other EBBs: a retention-depth probe per dataset, then backfill of every dataset the site serves (OAC and scheduled quantities per cycle, from 2015-06-01) | task | WP-06 | BD-067, BD-050 | Retention depth recorded per dataset; budget the OAC series under §47.8's day/range model (4,197 one-day requests or 140 for supported 30-day ranges), within the host budget | MOR C008/C093 apply only after approval: GTN serves daily history from 2015-06-01 (measured, P6), reaching Winter Storm Uri (2021) and Elliott (2022). GTN is demoted as a first system but keeps the XPress natural experiment (§50.7). |
| BD-069 | If approved, Alliance and Viking: retention probes, backfill where served, then forward polling (five cycle polls a day, notices hourly, 90-day transactional reports) | task | WP-06 | BD-068 | Retention depth recorded per dataset; forward snapshots land per cycle | No acceptance at any milestone reads this archive (D-12, D-13). It is an optional input to M3 parity and Viking's heat basis. |
| BD-070 | NBPL archive-depth check under OPEN-DATA-9, as authorized in OPEN-EBB-HARVEST (§50.4) | task | WP-06 | BD-067 | Record dataset, covered dates and evidence class or access refusal. Append the result as linked evidence for the OPEN-EBB-HARVEST decision for the optional archive lane | Interpret that evidence under §50.4 and FINAL D-14. |
| BD-071 | [fault] GATE-DATA-04 archive monitor and the EBB parser's optional fuzz smoke | test | WP-06 | BD-069 | Record the §52.3 archive health and fault outcomes with detailed logging. Exercise the EBB HTML parser's GATE-SEC-01 fuzz smoke on 10⁶ inputs as assigned by BD-103, with its own result | Runs inside the approved archive lane. No milestone gate depends on it. |

#### WP-10 · Identity crosswalk (Alignment, M0 slice)

| Bead | Title | Type | WP | Depends on | Acceptance [TARGET] | Notes |
|---|---|---|---|---|---|---|
| BD-072 | `fpline-crosswalk` M0 identity slice: Company, `IdentifierLink` and `JurisdictionalRespondent` (CID ↔ OPID ↔ EIA-176 ↔ CER company and key point ↔ DBF respondent_id) | task | WP-10 | BD-055, BD-058 | Every Form 2/6 filer has a JurisdictionalRespondent; every link carries P(match) and a state | Ratebase joins filings by CID, and the CID ↔ DBF crosswalk is B5 T-0's first fix. P5 §42.3 ships the identity slice at M0. |
| BD-073 | [KA] GATE-NET-XWALK-01 on a hand-labelled audit sample of ≥ 100 links | test | WP-10 | BD-072 | Precision ≥ 0.98 at `known`; calibration within ±0.05 per decile; detailed logging per link | Owned by §11.15 and executed by Survey (§48.9). |

#### WP-11 · Ratebase oil: the 1 July ceiling and the Kahn review

| Bead | Title | Type | WP | Depends on | Acceptance [TARGET] | Notes |
|---|---|---|---|---|---|---|
| BD-074 | `fpline-cos`: `cos(rules_version, inputs)` for Page 700 (Opinion 154-B components; lines 1–4, 7c and 8, minus line 9) | task | WP-11 | BD-055, BD-015 | GATE-TRF-01 (GATE-TRF-COS) reported: ≥ 95% of complete records within $1 over the declared cohort, both denominators published; incomplete records refused, never plugged | One COS function runs on plans and on filed actuals (INV-TRF-06). B7's exploratory PUDL probe tied 141/176, 135/171 and 145/169 in 2023–2025 [HYP; unarchived probe until rerun, F71; rerun in BD-075], all below 95%, so CosShadow output starts `screen-only` (F61). |
| BD-075 | Rerun B7's exploratory COS staging probe with an archived script (F71) | task | WP-11 | BD-074, BD-054, BD-055 | The `python3 -I` script, the pinned PUDL release, the `ferc6_xbrl` SQLite SHA-256 and the output are archived under `evidence/`. The rerun reproduces B7's join exactly: Page 700 duration to instant on entity, filing name, publication time and end date = instant date; start and end in one year; a unique match; all seven dollar amounts present; the last complete (publication time, filing name) per CID-year. It reports the complete-CID and within-$1 counts per year end; detailed logging | It informs GATE-TRF-01 (GATE-TRF-COS) cohort enumeration and is not an oracle (KA-RB-05 is). Until it closes, 176/171/169 complete CIDs and 141, 135 and 145 within $1 stay [HYP; unarchived probe until rerun] (B7 F71). Different counts replace B7's figures in the record and change no threshold; CosShadow stays `screen-only` until GATE-TRF-COS passes (F61). |
| BD-076 | [KA] KA-RB-01: deterministic conformance to the Commission's NOPR and final workpapers | test | WP-11 | BD-060, BD-065, BD-014 | Exact CID sets, weights and counts; absolute difference ≤ 1×10⁻⁹ pp against −1.423294048624 (NOPR) and −0.547985307557 (final); exact published rounding to −1.42 and −0.55; detailed logging | Recompute from endpoint costs per barrel-mile, base-year weights and period PPI cells: the full eligible cohort's median and the mean and barrel-mile-weighted mean over the inclusive 10th–90th band, each annualized before averaging, minus the annualized PPI change (B7 D-11). |
| BD-077 | KA-RB-01R: independent Page 700 reconstruction (filings-to-workpaper lineage) and its transformation ledger | task | WP-11 | BD-076, BD-055, BD-072 | Status published per filer: pass (exact row and cohort reconciliation; agreement with both differentials to two decimals) or failed/incomplete with residuals; the historical proxy (192/154 against the registered 193–199/153–159) and the recovered-formula proxy (192/152) both kept as failed tests | The ledger records exclusions, aliases, merger consolidations, chosen comparatives, corrections and the final order's 2019 ROE adjustments, each separately sourced. A failure is never rounded into a pass, even inside −1.42 ± 0.05. |
| BD-078 | [KA] KA-RB-02 part 1: annual multipliers, published and independently reconstructed | test | WP-11 | BD-061, BD-065 | Six-decimal equality on all 14 pinned versions, including 1.014290 for July 2026; detailed logging | ASSEMBLY (OPEN-RB-2): the oracle is the published FERC value; reconstruction uses the twelve monthly values, the stated precision and the applicable regime offset. |
| BD-079 | The 1 July ceiling decision record per movement: prior and applicable ceiling, prior and proposed rate, basis change, notice accession, effective date; the §343.2(c)(1) comparison; the preliminary PCT at 10 pp; docket exceptions; fixtures for 342.3(d)(5), 342.3(e) and 342.4 | task | WP-11 | BD-062, BD-078, BD-074 | KA-RB-02 part 2: SFPP's ten pairs and the Item 310 rows exact to 0.01¢/bbl; Epping keeps the 32.00¢ prior rate apart from the 139.06¢ prior ceiling and reconstructs 141.84¢ effective August 1; spreads of −1.280306 pp (SFPP) and +354.051974 pp (Epping) at six decimals; the above-threshold screen flag kept apart from the observed acceptance without investigation | B7's D-11 starts Ratebase with this decision. A missing input or an exact-threshold tie is `undecidable`. The PCT uses the signed difference between the proposed percentage increase and the two-year change in Page 700 line 9 cost of service. |
| BD-080 | [KA] KA-RB-03: Keystone cross-filing reconciliation, 2020–2025 | test | WP-11 | BD-058, BD-055, BD-053 | Absolute relative difference ≤ 1% in each of the six years; 12 months and 24 product-month rows per year; detailed logging | CER Haskett heavy plus light, × calendar days, converted to barrels, against Page 700 line 11. B7 found 99.67–100.24% [FACT, B7 D-14]. Both reports are issuer-supplied, so this certifies alignment of period, entity, quantity and unit, not measurement. |
| BD-081 | Revenue/COS screen (draft, internal), with Keystone as the negative control | task | WP-11 | BD-074 | Keystone (95–98% committed) renders `explained`, never flagged; the wording lint passes; a ratio without a RateBasis join refuses with FPLINE-REF-272 | Failure F-B5-03 is rate-basis blindness. The `RateBasis` join itself is M1 (BD-128). |
| BD-082 | [fault] GATE-RB-04 blocking mutation gate on the filing spine, from the pre-registered library | test | WP-11 | BD-043, BD-076, BD-077, BD-078, BD-079, BD-080 | 100% detection in each of 12 classes: 8 deterministic at one trial each (per-barrel for per-barrel-mile; 2024 revenue for service cost; base year 2018; end year 2023; latest for first 2024 vintage; the 2019 current column for the 2020 prior; TAPS exclusion dropped; completeness filter dropped) and 4 stochastic at 200 seeded trials each (5% cross-entity payload swaps; 1,000× barrel-miles on 5 rows; 10% omission; 5 duplicates); 100% at the direct control for every required-input fault; detailed logging of rates, seeds and misses | B7 D-11, F43: per-class detection binds and the macro-average is only reported, because an average can hide a missed class; the ~68% aggregate-only rate is a failed diagnostic (F20). No "filing-spine conformance" wording appears before this passes. |

#### WP-12 · Ratebase gas: census, cross-schedule balance and the earned-return interval

| Bead | Title | Type | WP | Depends on | Acceptance [TARGET] | Notes |
|---|---|---|---|---|---|---|
| BD-083 | [KA] KA-RB-04 (alias KA-MEAS-02): the Form 2 Page 520 census | test | WP-12 | BD-055 | Exact frozen tallies: 508/508 (line 34 = line 30 + line 32), 491/508 (line 16 against lines 30 + 32), and 512/537 under zero-fill, shown separately; the 29 missing line-32 and 3 missing line-30 flags kept; tolerance max(1 Dth, 10⁻⁶ × line 16); detailed logging | A census of reporting convention, never evidence that LAUF is a plug (ASSEMBLY; INV-RB-04). |
| BD-084 | Cross-schedule gas-balance screen: p.508 Σ station fuel against p.520 fuel, and the p.520 annual against the sum of the 3-Q quarters, with the deliveries-include-fuel convention handled; the KA-MEAS-05 M0 stage | task | WP-12 | BD-083, BD-057, BD-058 | Reproduces the 23–28 cross-schedule exception filers per year as packets (`explained` or `issuer_discrepancy`); no within-schedule check is reported as a finding; KA-MEAS-05 M0 stage: every frozen cross-schedule and matched CER-receipt discrepancy is classified, with its scope and source locators kept, and an unsupported comparison stays explicit | The within-schedule check closes by construction for about 95% of filers, because deliveries already include fuel (MOR A4, C020/C092). |
| BD-085 | Gas earned-return interval over constructions C1–C3 (internal draft) | task | WP-12 | BD-055, BD-074 | An interval for every filer with rate base above $50M; a rank refused whenever the interval spans the median | INV-RB-07. Staff-comparable wording waits for KA-RB-GAS (BD-119). |
| BD-086 | [KA] KA-RB-GAS: replay the NGA §5 staff earned-equity ROEs from the frozen appendices, reported | test | WP-12 | BD-064, BD-085 | Record every registered Appendix case, the observed match denominator, unresolved cases and residuals against the pinned historical panel at display precision. The M0 stage closes on the reported attempt, including a measured mismatch, with detailed logging | Registered and reported at M0 (D-12); it blocks only staff-comparable wording, which waits for the M1 independent rebuild (BD-119). |
| BD-087 | SYS slot records (D-14): SYS-GAS-1 Alliance US (C000118), SYS-GAS-2 Viking (C000581, provisional), SYS-HYD-1 (the 26-node Y plus D-19's ≥ 100-node scale fixture; GasLib only under owner-approved terms), SYS-LIQ-1 Keystone (C001060), SYS-LIQ-2 (SFPP and Epping); GTN and NBPL demoted | task | WP-12 | BD-059 | The slot table renders with its evidence; an attempt to promote GTN or NBPL refuses with FPLINE-REF-254 | Liquids use the monthly CER cadence (rule 3). Marketlink (C003649) stays a Page 700 candidate until a boundary series exists. The Viking fallback rule is OPEN-SYS-GAS-2-FALLBACK. |

#### WP-15 · PositionEvent calendar (M0 slice)

| Bead | Title | Type | WP | Depends on | Acceptance [TARGET] | Notes |
|---|---|---|---|---|---|---|
| BD-088 | `PositionEvent` (`pev_`) calendar slice: every SYS-LIQ-2 ceiling with its effective or superseding order; settlement moratoria and comeback dates for SYS-GAS-1 and -2 from eLibrary; public contract expiries | task | WP-15 | BD-079, BD-063, BD-033 | INV-TRF-04 holds on the slice: no record lacks its dated events, and every event cites a LegalFact | A B7 M0 deliverable. Owner value moves at dated events (D-38), so the calendar is the first commercial object (D-39 item 1). |

#### WP-16 · Tariff (M0 slice)

| Bead | Title | Type | WP | Depends on | Acceptance [TARGET] | Notes |
|---|---|---|---|---|---|---|
| BD-089 | `fpline-tariff` M0 slice: ceilings and the `RateBasis` enumeration (index, cost-based, negotiated, market-based, settlement) | task | WP-16 | BD-074, BD-079 | `fpline tariff ceiling` arithmetic exact to $0.0001 | The M1 rate-basis join (BD-128) needs the enumeration first. |

#### WP-17 · Ledger and Stamp (M0 slice)

| Bead | Title | Type | WP | Depends on | Acceptance [TARGET] | Notes |
|---|---|---|---|---|---|---|
| BD-090 | FMT-OUTBOX-1 and the money-only shadow executor in `fpline-fa-bridge`; the Part 201 and Part 352 chart files | task | WP-17 | BD-015, BD-023 | KA-FA-01 (S < W: AFUDC 3.64% and 3.84%, accruals $303,333.33 and $320,000.00; S > W: 5.00% and 0%, accrual $416,666.67; W = 0 gives zero accrual), KA-FA-02 and KA-FA-04 exact | FINAL D-30: built from M0 and optional there, required by M1 (outside BD-107 and BD-240, inside BD-184; §52.5 C-39); the real FA bridge at M2–M3. Ratebase keeps its own exact ledger beside it. |
| BD-091 | Stamp: Page 700 re-render from FilingFacts and concept map v0; GATE-FILE-04 static check; GATE-FILE-05 | task | WP-17 | BD-074, BD-007, BD-019 | Every filed line re-renders exactly from its FilingFacts; no code path sets `filing_claim` (FPLINE-REF-307); GATE-FILE-05 on the Stamp rows of BD-019's wording corpus, with its error counts receipted; KA-FILE-01 itself runs at M1 in BD-144 on KA-RB-05's frozen rows (BD-118) | Renderers carry hard-false certification flags (§28). P7 C-31 separates KA-FILE-01 from KA-RB-05. |

#### WP-13 · Ratebase verbs

| Bead | Title | Type | WP | Depends on | Acceptance [TARGET] | Notes |
|---|---|---|---|---|---|---|
| BD-092 | Ratebase verbs: `fpline ratebase known-answer run <KA-RB-nn>`, `ratebase screen run`, `fpline packet prepare --kind ratebase`, `fpline forecast register`, `fpline tariff ceiling run` and `fpline filing get <ff_>` with `--as-of <anc_>`; NDJSON schemas; refusals 270, 221, 271, 272 and 608 | task | WP-13 | BD-045, BD-076, BD-078, BD-079, BD-080, BD-083, BD-084 | Every registry example passes; every refusal names its fix; every row matches `verbs.toml` | Agents are the wedge's first users. Every output says "screen", "exposure" or "consistent with" (INV-RB-02). |

#### WP-13 · Forecast registration (T-1, corrected)

| Bead | Title | Type | WP | Depends on | Acceptance [TARGET] | Notes |
|---|---|---|---|---|---|---|
| BD-093 | RealLaneQuestion cards for T-1: Page 700 COS, revenue and barrel-miles for ≥ 50 oil pipelines, and p.520 fuel and LAUF for ≥ 40 gas pipelines, each Q4-only or conditioned on the Jan–Sep 2026 YTD set | task | WP-13 | BD-038, BD-057, BD-055 | The card validator refuses an unconditioned calendar-2026 estimand wherever a 3-Q or 6-Q YTD vintage exists | ASSEMBLY (A4): calendar-2026 forecasts are mostly known from 3-Q. Lines with no quarterly analogue (Page 700 COS, barrel-miles) stay annual and say so on the card. |
| BD-094 | Baseline arms for every card: persistence × index, `N-PERSIST` and `N-CLIM` | task | WP-13 | BD-093 | Baselines registered under the same hash and deadline as the forecasts | GATE-RB-03 scores skill against these baselines, never in isolation. |
| BD-095 | Register the T-1 set by 2027-02-26 (end of M0), each as a nonce-blinded digest with an RFC 3161 or transparency-log receipt from an authority pinned before the family's first registration; plus the 1 July 2027 ceiling nowcast (the multiplier and the SYS-LIQ-2 ceilings) and the three GTN XPress forecasts (flagged doubtful) | task | WP-13 | BD-094, BD-045, BD-087, BD-078, BD-079 | GATE-CORE-12 and INV-RB-03: every receipt precedes the earliest verifiable public disclosure of its target, by a preregistered source-channel search (B7 F76); any filer that publishes earlier is excluded with FPLINE-REF-608; only blinded digests are public | B5's "register by M4 (Mar 2027)" mislabels months 3–4 (OPEN-RB-1). April 2027 is a doubtful resolution event for GTN (MOR C087). Every T-1 target and the ceiling began before registration, so all are registered nowcasts: they show mechanics and reproduction accuracy, never counted skill (B7 F67). |
| BD-096 | Ratebase reader questions: the M0 rows of `questions.toml` (the 1 July ceiling for a movement, the census status of a filer, a KA status, a registration's receipt) | task | WP-13 | BD-048, BD-092 | GATE-QST-01: every M0 question runs on `FIX-PUB-1`, matches its golden envelope and stops at the first `prepare` or `record` step | IW-03: the wedge's readers get executable questions; GATE-ROBOT-01 later tests held-out tasks written independently of them. |

#### WP-30 · M0 acceptance tests

| Bead | Title | Type | WP | Depends on | Acceptance [TARGET] | Notes |
|---|---|---|---|---|---|---|
| BD-097 | Gate records as authority objects (IW-07): `GateRecord` (`gtr_`) in CELL-GATE, `registries/gates.toml`, `fpline gate list [--milestone M]\|show\|check --milestone M\|run` and `gate register` (CI principal), `xtask check-facts` | task | WP-30 | BD-041, BD-018, BD-026, BD-045 | GATE-GATE-01: every GATE-, KA- and KILL- id has a `gates.toml` row with a command or a declared manual evidence kind, explicit `required_by` stage membership and acceptance class (`pass`, `record`, `kill`, `cond:<OPEN-id>`; §51.10), and `gate check` evaluates each required stage against its class; validate M0 and M1 producers and every M2 stage (with declared parent for unresolved children) at import, checking §52.3 producer, closure path and transitive gate-prerequisite reachability; records carry §51.10's subject-bound schema, supersession rules and prerequisite stage keys and exact evidence ids/digests, reevaluated recursively at acceptance and release boundaries (seed an unchanged consumer of an invalidated oracle, a replacement oracle and an invalidation between preview and protected release); a [FACT] number without a passing `gtr_` fails `check-facts`; the offline verifier re-runs a record from its inputs; a composite gate's PASS that names no typed child record fails (§51.2 rule 1; A-10) | A number becomes FACT only through a gate record (§0.7 rule 2). Every GATE-DLV acceptance bead reads `fpline gate check --milestone Mn`. |
| BD-098 | [KA] GATE-CORE-06: ≥ 50 real eTariff records with status histories encoded as LegalFacts, plus §8.8's seeded status fixtures (effective under review, remand with and without vacatur, conflicted or stale operative evidence, supersession, computed-only charge) | test | WP-30 | BD-063, BD-033 | 50 of 50, with no new fields and no edits; every fixture keeps its facets. Operative remand retains refund exposure, absent, vacated or conflicted operative basis refuses 222, an invalidated witness refuses 561 and a computed charge stays a Claim. Detailed logging | MOR P03 C3's reversal test: if real tariffs need new fields, the LegalFact model is wrong. |
| BD-099 | [e2e] GATE-DATA-02: provenance completeness over every M0 fact | test | WP-30 | BD-051, BD-055, BD-058, BD-060 | 100% of facts trace to raw bytes; re-parsing all raw objects reproduces all facts bit for bit; detailed logging per fact | INV-DATA-01: a value with no chain to a hashed raw object does not exist. |
| BD-100 | [e2e] GATE-STORE-01: rebuild all Ratebase projections (Form 2/2-A/3-Q and 6/6-Q facts, 2020–2025) from log and CAS | test | WP-30 | BD-025, BD-055, BD-099 | Within SLO-SUB-03 (≤ 10 min); identical digests on two rebuilds; log and projected answers agree on high-scale, negative and out-of-range values with no silent coercion; detailed logging | Trench provenance and replay is a B7 M0 deliverable. |
| BD-101 | [fault] GATE-CORE-02, second half: export fuzzing over every envelope schema | test | WP-30 | BD-020, BD-092 | 0 hard-false flags true or missing in 10⁶ fuzzed exports; detailed logging | D-02. |
| BD-102 | [unit] GATE-VERBS-01: M0 CLI examples and generated schema/cluster assignment checks | test | WP-30 | BD-047, BD-048, BD-066, BD-092, BD-095, BD-096, BD-097 | Every eligible CLI example runs against its real implementation. Check generated schemas and cluster assignments and emit the M0 stage record with detailed logging. | Import derives any additional handler and fixture edges from the example roster and rejects a missing producer. |
| BD-103 | [fault] GATE-SEC-01 closure: `deny` clean, SBOM, secret scan, fuzz smoke of 10⁶ inputs per parser (XBRL, DBF, eTariff XML, CER CSV) | test | WP-30 | BD-011, BD-053, BD-058, BD-063 | All four checks clean and the per-BuildProfile native-component and unsafe/FFI inventory passes §52.3; detailed logging | §45.6. The EBB HTML parser's fuzz target closes with BD-071, so M0 acceptance carries no EBB edge. |
| BD-104 | [meta] Ratebase metamorphic suite: permute filer order, re-key vintages under one policy, split additive lines into quarters, re-express units (Dth ↔ MMBtu, bbl ↔ m³) | test | WP-30 | BD-076, BD-079, BD-083, BD-084 | Outputs invariant, exactly or within the registered tolerance; any change names its transformation; detailed logging | Metamorphic tests catch hidden dependence on order or units that fixed known answers miss. |
| BD-105 | [e2e] M0 end-to-end script: ingest → reproduce Kahn and multiplier → ceiling decision → census and cross-schedule screen → registration of the T-1 and ceiling nowcasts | test | WP-30 | BD-092, BD-095, BD-100, BD-097 | GATE-COUP-03 for M0: run the full registered §52.3 scenario set at the candidate cut, with byte-identical reruns; zero uncited numbers; robot output validates against its schemas; detailed logging | This is the one script a reviewer runs to see M0 work. |
| BD-106 | [fault] Claim-scoped live-dependency proof: for each M0 scored artifact, its value-bearing, selection, provenance and diagnostic edges are registered with their expected dispositions before the run | test | WP-30 | BD-105 | On isolated copies: withholding a required leaf gives the declared refusal or alternate-source receipt; perturbing an active value where an independent expectation predicts a change moves the value, its evidence and the state root, while an excluded cohort row and a rounded-away change move nothing; a seeded hard-coded literal, a dead required edge and a silent fallback all fail; every M0 scored value passes; detailed logging | Mining's round-7 audit found stand-in data passing gates (MP Appendix K.2). This test makes that impossible here; the pinned source objects stay intact. |
| BD-107 | GATE-DLV-00: the M0 acceptance record | epic | WP-30 | BD-010, BD-021, BD-030, BD-031, BD-039, BD-040, BD-059, BD-073, BD-077, BD-081, BD-082, BD-085, BD-086, BD-088, BD-089, BD-091, BD-096, BD-098, BD-101, BD-102, BD-103, BD-104, BD-106, BD-019, BD-027, BD-047, BD-066, BD-075, BD-042, BD-236, BD-238, BD-239, BD-240 | Append only GATE-DLV-00 after every M0 stage, including BD-236's eligible GATE-RB-01 PASS, meets its acceptance class (`fpline gate check --milestone M0`; §51.10): the `pass` rows have a PASS `gtr_`, and the rows marked "(reported)" (KA-RB-01R, KA-RB-GAS, GATE-TRF-01, its cohort probe and the ceiling nowcast) have a `gtr_` with measured values, whatever the verdict | Its dependency closure contains no EBB, data.ferc.gov-key, FA, frankensim or EBB posture request (BD-067; §57.6). BD-001 retains its roster precondition (§54.2). |
| BD-236 | GATE-RB-01 composite verdict | task | WP-30 | BD-097 | Evaluate §52.3 against the M0 candidate cut. Sign the result with exact stage witnesses and list missing or unpassed inputs. After a changed cut, append a new verdict. | CI can evaluate a stop while demonstration beads remain open. Only an eligible PASS contributes to BD-107. |
| BD-108 | M0 kill-or-continue review | task | WP-30 | BD-107 | Continue recorded in CELL-DEC against the accepted BD-107 receipt | If KA-RB-01 still fails after one fix cycle, the data or formula spine is wrong (B5 T-0). On a hard stop (GATE-RB-01, GATE-RB-04) the CI runner writes the adverse gate record from the responsible producer, BD-236 for GATE-RB-01, and the lead records stop in CELL-DEC at once, without waiting for BD-107; this bead stays open until the spine passes. |
| BD-238 | [fault] INT-AS-001 BuildProfile matrix: each profile built and inspected in its own cargo invocation (the M0 profile and its KILL-FSQL fallback now; M1 CLI-only, M3 with fnx and each satellite added when they first ship) | test | WP-30 | BD-004, BD-005, BD-022, BD-025 | Per profile and per process: exactly one approved asupersync identity in each runtime process; fsqlite and fnx present only where a shipped feature consumes them; no forbidden runtime in any production normal or build closure; the resolved feature set, edge classes and native components recorded (GATE-SEC-01); seeded duplicate-identity, forbidden-crate and `asupersync-executor` activation profiles fail; detailed logging | A-04, A-08. Cargo unifies features across every package selected in one invocation [FACT, Cargo Book, "Features" and "Dependency Resolution", read 2026-11-28], so a workspace-wide check can neither pass nor fail a profile. Rerun on every bump and every new profile. |
| BD-239 | [e2e] GATE-RESTORE-01 M0 stage: sealed-cut backup and restore of the M0 `Durable` contexts | test | WP-30 | BD-100, BD-095 | Restore onto an empty host at `integrity` and `decode`; projections rebuilt to GATE-STORE-01's digests; every anchor verified, including the registered forecast commitments; detailed logging | A-07; P5 §39.13. The M1 stage is BD-241. |
| BD-240 | GATE-RB-05: the Ratebase product-release receipt | task | WP-30 | BD-236, BD-076, BD-077, BD-078, BD-079, BD-080, BD-082, BD-083, BD-086, BD-099, BD-049, BD-096, BD-103, BD-019 | Per release, a signed receipt naming exactly the capabilities it qualifies and the gate records behind each (GATE-RB-01's verdict, GATE-DATA-01 and -02, KA-RB-02, KA-RB-04, GATE-RB-04, GATE-QST-01, GATE-SEC-01, GATE-WORD-01, and the KA-RB-01R and KA-RB-GAS statuses); a deliberately failed shadow AFUDC leaves the receipt passing while a separate unmet platform prerequisite keeps GATE-DLV-00 open; a mutated index source or ceiling formula fails both; detailed logging | C-20. Its closure holds no Ledger, shadow-executor, FA or gym bead (§57.6). Platform acceptance stays BD-107. |
| BD-243 | The release specification bundle (P0 §0.9; A-09): bundle format, offline-resolution check, seeded semantic regressions and the `historical report only` status; GATE-SPEC-02 | task | WP-30 | BD-009 | GATE-SPEC-02 as §52.3 states, recorded before the first implementation baseline is frozen; detailed logging | Not an M0 acceptance row without a lead ruling (§55.3). The generated requirement map follows X-01 (BD-245). |

### 57.4 M1 beads (BD-109 to BD-184, BD-233, BD-241): packets, RateBasis, the retention ledger, synthetic company v0 and gym contract v0

**Upstream ask receipt [DESIGN; L10-09].** BD-145 retains the filing and its CELL-DEC receipt. M1 decomposition
resolves ownership of the receipt's verb (L7-05 group 6). §44.3 currently names no deliverable for this write.

#### WP-02, WP-03, WP-04 and WP-16 · Spine, watches, untrusted text, surfaces and correction windows (M1 part)

| Bead | Title | Type | WP | Depends on | Acceptance [TARGET] | Notes |
|---|---|---|---|---|---|---|
| BD-109 | [fault] GATE-TRENCH-LAB-01: 1,000 seeded lab runs with a crash at every boundary of P5 §39.12's list | test | WP-02 | BD-031 | 0 divergence, 0 duplicate applies, 0 obligation leaks, with PO-TRENCH-9's persistence-fault model and PO-TRENCH-10's seeded damage each reaching its §39.11 F2 disposition (A-05, A-06); detailed logging | §39.12; repair only through §44.6's verbs. The gym and the books both write through this log from M1. |
| BD-110 | Contexts CELL-MEAS and CELL-EP | task | WP-02 | BD-026 | Each context rebuilds from log and CAS with identical digests | The M1 context set (§39.12); CELL-DEC already exists at M0 (BD-026). CELL-EP holds episode bundles (FMT-EPISODE-1). |
| BD-111 | Watch rules (IW-05): `WatchRule` (`wch_`) and `fpline watch register\|withdraw\|list`, matched on the anchor-diff stream and firing durable obligations | task | WP-02 | BD-027, BD-028, BD-110, BD-152 | GATE-DIFF-02: lane-filtered diffs and watch hits leak 0 walled records, counts or absences over ≥ 10⁴ lane pairs in GATE-CORE-05's fuzzed sessions; consume the same scoped fixture through BD-152. The authorized posting appears after its receipt exactly once. Protected source and pending state remain filtered. Every hit replays from the log; GATE-WALL-01 tests timing at M4 | Filing season is the use case: a rule on a filer's XBRL publication reruns its screens and resolves its registrations (SLO-RB-01, BD-135). |
| BD-112 | Per-tariff `CorrectionWindow` LegalFact; prior-period adjustments supersede under per-vintage keys and never edit (GATE-CORE-11) | task | WP-16 | BD-033, BD-063 | Over 12 production months, successive in-window PPA vintages at one point each post their delta once (replays return the original result, stale competing predecessors refuse 561) and every late one refuses; the month closes on a current provisional vintage with its correction deadline and is never `stale` merely because it is correctable, and `final` appears only on the final-settlement event (E-04) | OPEN-CORE-8: "6 + 3 months" is verified on one tariff only, so the window is per tariff (accepted at assembly). |
| BD-113 | `fpline-mcp` in its own satellite workspace on fastmcp `=0.14.0` (INT-FMCP-001), with the KILL-MCP fallback | task | WP-04 | BD-044 | MCP clusters are generated from the registry; every agent-callable verb has a cluster, each cluster has at most seven tools, no `admin` verb is exposed, and INT-FMCP-001 supplies adapter evidence on the satellite or fallback, including actual stage-eligible record and status invocations, accepted write replay with the same key and canonical origin across two eligible clusters, and ineligible-cluster and expired-epoch refusal (§44.5) | fastmcp 0.14.0 pins asupersync `=0.6.2` (FD-FMCP-00), so it cannot share the main graph's `Cx`. |
| BD-114 | `fpline-tui` on ftui 0.11.1 (INT-FTUI-01) | task | WP-04 | BD-044 | Snapshot tests pass. INT-FTUI-01 supplies adapter evidence for running TUI parity with CLI requests, envelopes and continuations. If the CLI-only fallback applies, record the withheld TUI and exercise the fallback (§44.5). The TUI binary is built and inspected in its own cargo invocation with ftui's `asupersync-executor` off; a seeded profile that activates it fails INT-FTUI-01 (A-08) | FD-FTUI-00. |
| BD-115 | `UntrustedText{source_ref, sha256, lane, text}` in `fpline-claim` (IW-06): guard G-TEXT, `registries/injection_patterns.toml`, taint on any effect citing it | task | WP-03 | BD-033, BD-036 | Untrusted text renders only in `data.untrusted[]`, never in `why`, `fix`, `next_actions` or an MCP tool description (INV-SUB-34); a pattern match quarantines with FPLINE-REF-483 and keeps the text as data | Tariff, protest and notice text can be written by anyone; no model classifier sits in the authority path. |
| BD-116 | `check` twins (IW-10): every `prepare` verb gets a twin that runs the whole guard chain without stopping and returns `preconditions[]` and `ready`; a refusal carries `also_failing[]` | task | WP-04 | BD-044, BD-045 | Every prepare row in `verbs.toml` has a twin; a twin never previews an approver outcome (INV-GYM-06) and cites only actor-visible facts (INV-GYM-09) | One call shows an agent every failing guard, so it stops retrying a refused effect one fix at a time. |

#### WP-11 and WP-12 · Ratebase (M1 part)

| Bead | Title | Type | WP | Depends on | Acceptance [TARGET] | Notes |
|---|---|---|---|---|---|---|
| BD-117 | [KA] KA-RB-01R pass attempt: the independent reconstruction closes against both workpapers | test | WP-11 | BD-077 | Exact documented row and cohort reconciliation and agreement with −1.42 and −0.55 pp to two decimals; otherwise the status stays failed or incomplete with published residuals; detailed logging | Only a pass certifies filings-to-workpaper lineage (B7 D-11). A failure blocks the claim, not the milestone. |
| BD-118 | [KA] KA-RB-05 historical CosShadow closure, or KA-RB-05/official if B3's oracle is unrecoverable | test | WP-11 | BD-074, BD-055 | Recovered: test exact replay of B3's 44 frozen Page 700 rows, signed residuals, dispositions and both tolerance sets. Record the verdict, denominator and any mismatches, including a failed replay. Unrecoverable: `oracle-unrecoverable` recorded, then ≥ 44 complete official filer-years (the original FY2023–2025 filings, else a preregistered replacement cohort) built by a separate implementation and frozen before any residual is opened; then record the selected oracle attempt and GATE-TRF-01's M1 qualification attempt on the declared cohort, both class `record`. A measured failure keeps dependent outputs `screen-only`; detailed logging | D-11 (B7 F45, F61): the fallback and its selection rule are frozen first, and source availability, not results, picks the path. 38/44 and 43/44 are B3's reported counts pending replay. Until this and GATE-TRF-COS pass, CosShadow output is `screen-only`. |
| BD-119 | [KA] KA-RB-GAS independent rebuild: Form 2/2-A facts and docket records for the 12 staff pipeline-years, built without the M0 replay code | test | WP-12 | BD-086, BD-055 | Every covered case matches its Appendix value at display precision, else `undecidable` with its cause; both NGPL years accounted for; both denominators reported; detailed logging | B7 D-11: until this passes, no gas earned-equity screen is called staff-comparable. B5's three-construction interval, if shown, is labelled a total-capital ROR screen. |
| BD-120 | [KA] T-4 rank stability of the earned-return screen across C1–C3 | test | WP-12 | BD-085 | If top-decile membership changes for more than 50% of names, only deciles are reported, never ranks; detailed logging | B5 T-4; INV-RB-07; failure F-B5-11 (false precision in gas returns). |
| BD-121 | The fuel and retention ledger: p.520 fuel and LAUF retention per pipeline-year, joined to the eTariff mechanism (fixed retention or tracker), with the negative-LAUF screen | task | WP-12 | BD-083, BD-063 | Every gas filer-year has a ledger row with its mechanism or `unknown`; negative LAUF is screened, never read as loss | This is the surviving form of H-B5-1 and a D-12 M1 deliverable. About 37% of filers report negative annual LAUF (ΔE-B5-3). |
| BD-122 | [KA] KA-MEAS-03: fuel retention reproduction for NBPL, GTN and Alliance | test | WP-12 | BD-121 | Before replay, freeze the E104 comparison cohort or report its unresolved inputs. Pin each CID, year, Form 2 p.520 filing vintage and row, applicable tariff clause and determinant vintage, Dth unit, source digest and independently derived expected signed residual. Report matched and missing cases separately. Require complete comparable cases for the claimed reproduction, equality to each pinned signed residual at filed arithmetic precision, and the §52.3 ±0.65 MMDth bound. Detailed logging | Uses §14.10's filed-energy basis. A missing original comparison fixture leaves reproduction unqualified. |
| BD-123 | Freeze the SYS-GAS-2 fallback roster (OPEN-SYS-GAS-2-FALLBACK; B7 F73, F78), then attempt the Viking heat-basis bound (OPEN-VIKING-HEAT) | task | WP-12 | BD-087, BD-059 | Before any fallback result is opened, a ranked candidate roster, its tie-break and its holdout and forecast windows are frozen as a nonce-blinded digest with a receipt from an authority pinned before registration (GATE-CORE-12), and logged. Each candidate names its boundary, forecast-headroom and station-fuel contracts (GATE-SYS-01 rules 1 and 2): every null fails in ≥ 2 of 3 holdout years, which may differ by null, and the candidate passes two and beats the best null by the preregistered paired margin on a valid full panel. After the roster's receipt, a heat-basis bound from keyless public sources already harvested (CER and FERC filings, §50.3) is attempted and recorded, with no EBB collection beyond the D-12 default, so BD-184's EBB firewall still holds; KA-DATA-11 replays the frozen roster byte-identically and refuses every out-of-order attempt; detailed logging | The triggers are fixed: Viking's heat test fails (OPEN-VIKING-HEAT), or forward harvest is unavailable for 12 months. Only the first roster candidate passing all three contracts is promoted; with no frozen roster or no passing candidate the slot is recorded unfilled after the trigger, and the manufactured M3 path continues on SYS-HYD-1. P6's first-systems table has no successor ranking (B7 F73), so this bead builds one from public data only. The roster is the lead's item OPEN-024 (§54.3), not an owner-queue item, so the bead waits on no owner decision (D-12). |

#### WP-16 · Tariff engine (M1 part)

| Bead | Title | Type | WP | Depends on | Acceptance [TARGET] | Notes |
|---|---|---|---|---|---|---|
| BD-124 | `CaptureAttribution` (`cat_`): fixed retention, tracker with true-up, COS-embedded, contract-fixed, pass-through; INV-TRF-01 | task | WP-16 | BD-089, BD-121 | Every objective term carries a `cat_` with a cited clause; an unattributed term goes to system value | D-40: shipper-captured value is never counted as owner value. |
| BD-125 | [KA] GATE-TRF-03 (CAPTURE): eTariff fuel provisions for a 20-pipeline panel, frozen before replay, predict their p.520 retained-minus-used pattern | test | WP-16 | BD-124 | Pass at ≥ 70% correct on the registered denominator, incomplete inputs reported; the mechanism-based capture model is killed below 60%, and from 60% up to 70% it is recorded unqualified with clause-by-clause capture; a cash-capture claim also replays signed filed true-ups, determinants, deferral movements and settlements; detailed logging | B3 §7. Trackers predict sign flips around a near-zero three-year mean; fixed retention predicts a persistent positive. |
| BD-126 | Trackers, true-ups, billing and refunds under 154.501; KA-CORE-03 (GATE-CORE-07); KA-TRF-01 and KA-TRF-02; the `bil_` and `tup_` records and their prepare verbs (`tariff bill prepare`, `tariff true-up prepare`) | task | WP-16 | BD-089, BD-112 | Refund arithmetic exact to the cent on hand cases, including a quarter-boundary and a leap-year case; retain operative-remand refund exposure in billing (§8.8). KA-TRF-01 is exact on both agreements. Apply two distinct post-close correction vintages to one agreement and replay the first key. Verify signed money and Dth adjustments, no duplicate adjustment and unchanged base bill receipts and old close. KA-TRF-02 is exact on hand-built determinant vintages | Tracker true-ups and refunds are gym physics, not fines (D-23). Billing is the revenue source record for every episode. |
| BD-127 | `RegHazard` (`rhz_`) and the rate-event calendar: §4 filings, §5 investigations, complaints, settlements and moratoria | task | WP-16 | BD-088, BD-089 | Every settlement has a comeback event and every rate case a refund-exposure Claim | D-39 item 3. Earning above the COS shadow is lawful but hazarded (D-40). |
| BD-233 | KILL-TRF-ORDER case book (D-38): a reconstructable public case book of 10 gas and 5 crude pipelines, each position-event-to-operations ratio's numerator, denominator, scope and cohort frozen and receipted before any ratio is computed | task | WP-16 | BD-088, BD-124 | The case book is frozen and receipted first; then KILL-TRF-ORDER is evaluated: ratio ≥ 3 for > 70% of pipelines, on trigger ship a versioned and approved work-package order naming each moved optimizer bead, earliest eligible milestone, fixture and prerequisites. The fallback bead cites the trigger, revised graph and GATE-GATE-01 preflight. Preserve the early-milestone firewall and record the later qualifications each move needs | P7 §52.3 KILL-TRF-ORDER (B7 F58; R1-cc1-11). P3b §19 states the kill rule; the fallback deliverable is a checked schedule change with a receipt that §51.10 can verify at M1. |

#### WP-14 · RateBasis, ChallengePackets and decision records

| Bead | Title | Type | WP | Depends on | Acceptance [TARGET] | Notes |
|---|---|---|---|---|---|---|
| BD-128 | `RateBasis` (`rbs_`) classifier from eTariff XML, with clause citations | task | WP-14 | BD-089, BD-063 | Every classified rate schedule cites its tariff record and clause; unsupported cases are `unknown` | B5 T-3; INV-RB-05: no packet leaves without a RateBasis join. |
| BD-129 | [KA] T-3: RateBasis for the pipelines carrying ≥ 80% of Page 700 revenue | test | WP-14 | BD-128 | ≥ 80% of revenue classified with citations; if classification proves impossible for more than 50%, H-B5-3 kill (ii) fires; detailed logging | A D-12 M1 gate. Keystone must classify as committed/negotiated. |
| BD-130 | `ChallengePacket` (`pkt_`): the five states, evidence chains, the wording lint (INV-RB-02), the RateBasis join (INV-RB-05) and the export guard (INV-RB-09) | task | WP-14 | BD-128, BD-037, BD-081, BD-084, BD-097, BD-019 | No packet text contains "over-earning", "violation" or "unjust"; an export with no owner decision refuses (FPLINE-REF-346); a CosShadow-based packet renders `screen-only` with its gate status, read from the KA-RB-05 and GATE-TRF-COS `gtr_` rows, until both pass | The states are consistent, explained, issuer_discrepancy, undecidable and refused (D-11). The packet reads the oracle's status, not its result, so the synthetic company (BD-171) never waits on KA-RB-05 (D-39). |
| BD-131 | Packets for the top 50 oil and top 40 gas pipelines by revenue; the KA-MEAS-05 M1 stage | task | WP-14 | BD-130, BD-129, BD-121 | Every packet renders with its evidence chain and a state; none is plugged; KA-MEAS-05 M1 stage: every frozen exception from BD-084 and the retained-versus-used ledger (BD-121) classified as a cleaning hazard or an issuer discrepancy, with each source's scope kept | B5 M1. These are the material for T-2 and the M2 public packet. |
| BD-132 | Manifold common decision header (alternatives including do-nothing, `as_known_at`, `cat_` references, LegalityCheck, flip margins, registered forecasts, VOI) and retrospective records | task | WP-14 | BD-124, BD-038 | Golden records render; a record missing do-nothing refuses | D-41: there is no universal DecisionCard, only one header and eight decision records. The capital reference-class collection begins here, with GATE-OSN-REGIME's inception-cohort denominator registered before any fit (P3d §27.5; C-14); its use is M4 (BD-218). |
| BD-133 | [KA] KA-DEC-01 and GATE-DEC-02: the VOI estimator against closed forms | test | WP-14 | BD-132 | KA-DEC-01 exact to 10⁻⁶ (EVSI $50.85M; flips near 0.625 and 0.882); GATE-DEC-02 χ² test at α = 0.01 (with the null-signal, asymmetric-error and expired-alternative problems), and an in-sample-maximum estimator and an expired-alternative policy both fail; KA-DEC-02: Appendix D.5 by rational enumeration gives gross EVSI 793/250 and net 43/250 exactly with `NumericalStatus` `Exact` and a separate `ParameterRobustness` status (C-18); detailed logging | VOI is computed, never asserted (D-37). |
| BD-134 | [e2e] T-2 (GATE-RB-02) and GATE-DEC-01: blind review of packets and two retrospective records, run as a private reader trial with at least two reader classes inside the project (`rdt_` records) | test | WP-14 | BD-131, BD-132 | Verdicts recorded as `rdt_`; pass if ≥ 1 of 4 reviewers says "would cite"; detailed logging | OPEN-RB-ADOPTION's default is private reader trials, so the gate never waits on the owner; an outside reader needs the owner's decision and is outreach. |

#### WP-13 · Forecast resolution and new registrations

| Bead | Title | Type | WP | Depends on | Acceptance [TARGET] | Notes |
|---|---|---|---|---|---|---|
| BD-135 | Resolve the T-1 nowcasts against the April 2027 filings, read from eCollection XBRL directly through a watch rule; score CRPS against the baselines; report whatever the scores show | task | WP-13 | BD-095, BD-052, BD-039, BD-111 | Scores published in a separate nowcast column, every planted control failing (GATE-COUP-02), never counted for GATE-RB-03 or T8 (B7 F67); SLO-RB-01: ≤ 24 h from a filer's XBRL publication to updated screens and resolved registrations | Form 2 and Form 6 are due April 18; in 2027 that is a Sunday, so the deadline is Monday 2027-04-19 [FACT, 18 CFR 260.1(b)(2), 357.2(b)(2), 385.2007(a)(2)]. Resolution falls in M1, not B5's "M5". PUDL is not awaited. |
| BD-136 | Build, freeze and register the prospective forecasters: Hub's EIA weekly storage-change forecaster, the CER monthly forecasters (Haskett, Emerson I, Border) and the Q2 and Q3 2027 Form 3-Q forecasters, each with persistence and climatology baselines registered under the same hash; register Q2 and Q3 2027 Form 3-Q families before each quarter starts, CER monthly families before each month starts, and EIA weekly storage before each storage week starts | task | WP-13 | BD-038, BD-045, BD-058 | Each forecaster's code and parameters are frozen by digest before its first registration; the Q2 3-Q commitments precede 2027-04-01 and the first counted EIA weekly commitment precedes the storage week starting Sat 2027-05-22 at the latest (target: March 2027); a resolution counts only after the reviewer verifies an independently timed receipt strictly before both the target period's start and the target's earliest verifiable public disclosure (B7 F67, F75, F76); a 3-Q forecast made mid-quarter or a weekly one made after its week starts is a nowcast, reported and never counted; the first weekly commitment and a standing weekly registration obligation (owner, next cutoff, retry cutoff, committed fallback, lateness alert) are receipted, and a missed registration and an unavailable outcome replay before close | Major companies' Q2 2027 3-Q filings are due 2027-08-30 and Q3's 2027-11-29 (260.300(b)(2)(vii), 385.2007(a)(2)). Monthly and weekly families give the M2 record enough counted resolutions (F-B5-10; GATE-RQ-01). Nothing here uses the T-1 set, so the bead does not wait on BD-095; §57.7 rule 7 lets it start in M0 (chain depth 15 instead of 20). |
| BD-137 | Register the 1 July 2027 ceiling-filing question (which carriers take the full increase) by 2027-05-01 | task | WP-13 | BD-095, BD-079 | Receipt by 2027-05-01, before the 30–60-day filing window for 1 July tariffs opens (18 CFR 341.2(b); P3b §19) and so before the earliest public disclosure (D-26) | RQ-IDX. It resolves inside M2 and feeds the M2 ceiling audit. |

#### WP-15 · CapacityRight pilot and the Firm algebra

| Bead | Title | Type | WP | Depends on | Acceptance [TARGET] | Notes |
|---|---|---|---|---|---|---|
| BD-138 | Versioned public `CapacityRight` (`cr_`) pilot from the keyless posted 284.13(c) Index of Customers snapshot of Form 549B scope, plus eTariff and Form 2 p.313: MDQ grain, primary term, rollover evidence, ROFR and rate status; unsupported fields `unknown`; path quantities kept apart from throughput | task | WP-15 | BD-088, BD-063, BD-055 | Every `cr_` cites its source vintage and has an expiry `pev_` (INV-TRF-04); no MDQ sum is presented as capacity; acceptance is met from keyless, non-archive sources | D-39 item 1 and D-12 M1. 549B enters as a keyless public download, else the index snapshot (lead resolution of OPEN-DLV-6); a key-only input is `refused`. NBPL's path MDQ is 1.5× its throughput (B3 ΔE-1), so the two are never summed. |
| BD-139 | `fpline-firm` algebra: release, recall, segmentation, flexible points and ROFR; KA-CAP-01 | task | WP-15 | BD-138 | Each hand-built case per numbered provision of 284.8 ((h)(3) included), 284.12(b)(1)(ii) and 284.221(d)(1), (d)(2)(i) and (d)(2)(ii), and each §16.8 boundary case, matches its regulatory outcome; KA-CAP-03's `TimeBasis` cases (alias KA-SUB-14; C-03) are exact | `fpline-firm` first ships at M1 (P5 §42.3); the full ladder is M4 (BD-216). |
| BD-140 | [unit] GATE-CAP-02: property test over 10⁴ random operation sequences | test | WP-15 | BD-139 | Zero INV-CAP-01/02 violations; KA-CAP-04's shared-compressor envelope: rights that pass `SegmentEntitlementScreen` refuse at the deliverability envelope (C-04); detailed logging | MOR P03 C6. |
| BD-141 | [KA] Ladder pilot on at least 2 systems: KA-CAP-02 (the NBPL 2025Q2 fixture, if its export is obtainable) and a dry run of GATE-CAP-01's method | test | WP-15 | BD-138 | Pilot results recorded against parent disclosures; not gating until M4; detailed logging | B3's M1 target. The full gate (≥ 10 pipelines) is M4 (BD-216). |

#### WP-17 and WP-18 · Ledger, Stamp and the FA ask (M1 part)

| Bead | Title | Type | WP | Depends on | Acceptance [TARGET] | Notes |
|---|---|---|---|---|---|---|
| BD-142 | `fpline-books`: synthetic company v0 books on the shadow executor, metric engine v0, close DAG v0; KA-FA-03 | task | WP-17 | BD-090, BD-126 | KA-FA-03 (excess ADIT remeasured 35% → 21% with ARAM) exact; KA-FA-08: metric engine v0 gives `ReturnOnRateBase` 10% and `EarnedEquityReturn` 15% on its fixture, and swapped metric ids fail (C-11); books close per period on the shadow | `fpline-books` first ships at M1 (P5 §42.3), for the synthetic company. |
| BD-143 | [fault] GATE-CLOSE-01 (B4 T-7): the period-close claim with vintages | test | WP-17 | BD-142, BD-112 | A physical discrepancy opens an InvestigationCase, and acceptance blocks only on a `ClosePolicy` component its cited rule marks required (P5 §39.6); KA-MEAS-06's `ClosePolicy` cases (alias KA-SUB-15) report physical conservation, title balance, tracker true-up and settlement finality as separate statuses, and a lawful retained-as-inventory close is never refused by a netted residual (A-01); detailed logging | D-08: balances reconcile at period close, with measurement vintages. |
| BD-144 | Stamp p.520 and p.508 renderers; GATE-FILE-01: independent fact census and offline FERC validation on 20 Form 2 and 20 Form 6 filings; KA-FILE-01 | test | WP-17 | BD-091, BD-053, BD-118 | Exact fact census; validator discrepancies reported; a mutation shared by ingest and render is detected; the round trip is a diagnostic; KA-FILE-01 (M1 base scope, class `record`) on BD-118's frozen rows, or a typed oracle-blocked record, with a passing `screen-only` guard whenever any assurance prerequisite is unpassed (assured renderer output requires KA-FILE-01, the applicable row oracle and GATE-TRF-01 to pass); detailed logging | §28.10. |
| BD-145 | Upstream ask packet: move franken_accounting, the fastmcp_rust version FA consumes, and FA's fgdb 0.5.0 backport branch to asupersync 0.7.0 | task | WP-18 | BD-005 | The ask is filed in Appendix F with the three pins cited and a receipt in CELL-DEC | FA pins asupersync `=0.5.0` at rev `78b64636` [FACT, `franken_accounting/Cargo.toml:64` @ `47a8b993`], fastmcp-rust `=0.12.0` (`:85`, which pins `=0.5.0`, `:137`) and fgdb at rev `1f854205` (`:69`). Until all three move, FA is reachable only as a subprocess. |

#### WP-19 · Hydrotest core: gym contract v0 and the scorer

| Bead | Title | Type | WP | Depends on | Acceptance [TARGET] | Notes |
|---|---|---|---|---|---|---|
| BD-146 | `fpline-gym-contract` v0 schemas (EpisodeSpec, CampaignManifest, Observation, ActionEnvelope, StepResult, ScoreRecord, SealReceipt, ScoreClaim; ids `franken.gym.<object>.v0`) with golden fixtures | task | WP-19 | BD-038, BD-020 | Golden fixtures round-trip; schemas carry no seed, world label or class label | D-20: observations carry no seed or labels; belief and truth are separate types. |
| BD-147 | `fpline-gym-world`: world-step loop, discrete-event decision clock, interrupts, checkpoint and resume | task | WP-19 | BD-146, BD-029 | GATE-GYM-RESUME-01 (§30.10): resume after crashes before staged release, after staging release, after staged dispatch and before the single durable cut, and after the cut before reply; replay identical steps after queue advance and episode close, refuse conflicting bodies (560) and stale cursors (561) and exercise the two-chair independent-turn case: permuted arrivals, duplicate and conflicting requests, interruption after one admission and registered timeout. Assert one turn per lane, opaque pending status and one durable cut. Authorized results, logs and trajectories match the uninterrupted run with zero lost or doubled effects, obligations, time advances or budget charges | D-22: management epochs O, C, R and L over delegated controllers. |
| BD-148 | `fpline-scored`: the scorer binary (feature `role-scorer` of `fpline-service`, linking `fpline-gym-scored`) under its own OS user; ≥ 128-bit OS nonce, seed commitments, sealed-truth custody, opaque episode handles | task | WP-19 | BD-146, BD-046 | No seed, key or truth bit is reachable from the agent process in lab tests; arms are frozen before seeds are drawn inside the scorer, the hash commitment is published, and authorized replay opens seeds only after the release decision retires all runs sharing them (D-20, §35.3) | MOR C017/C029: the u64 `seed_root` caps entropy at 64 bits; mining's `review.rs` is the precedent, not `junior.rs`. The feature gate keeps D-27 at eight Cx crates (OPEN-SUB-8). |
| BD-149 | Worlds, environment-minted tokens, the effect automaton, `SimAct`, function-scoped principals with walled memory, approver ensemble v0 and the Gym `effect list --awaiting-release` read (§44.3) | task | WP-19 | BD-147, BD-148, BD-037 | No `SimAct` serialises into a flag field; TF and MF principals share no memory store | D-01 and D-05. A wall breach is a refusal, not a fine (D-23). |
| BD-150 | [unit] GATE-CORE-03: paired admissible and cross-world inputs | test | WP-19 | BD-149 | Run the §52.3 paired controls with detailed logging per case | Exercise INV-CORE-03 at the verifier boundary. |
| BD-151 | [meta] GATE-CORE-04: replay one canonical intent through `Sim{Auto}`, `Sim{SimHuman}`, `ShadowPublic` and the Live-advisory lab adapter | test | WP-19 | BD-149, BD-092 | Identical normalized canonical arguments and shared result/refusal schema; assert the permitted simulated, registered-forecast and unminted live-advisory outcomes (§6.4, §10.4) and prove actual mint is unavailable to MCP and Shadow; detailed logging | §52.3 and D-01. The Live fixture uses in-process lab authority only. |
| BD-152 | [fault] GATE-CORE-05: walls under fuzzed sessions (two principals on one uid, direct and relayed requests, a reconnect after an entitlement change), a seeded non-public TF fact, and the identity-swap test | test | WP-19 | BD-149, BD-157 | 0 forbidden crossings in 10⁴ query pairs. The swap test passes. Consume BD-157's scoped crossing trace and check read, cache, status and write decisions at the same before/after cuts. In Gym, hold the caller's view fixed through a sibling timeout and check lane-local collections and continuations against §30.7; detailed logging | 18 CFR 358.2 and 358.6: shared agent memory across a wall is a conduit (D-05). |
| BD-153 | [meta] GATE-CORE-14: authority–physics independence | test | WP-19 | BD-149 | Replays with permuted approver identities and latencies, applied actions fixed, give bit-identical physics and truth; detailed logging | D-06. |
| BD-154 | [meta] GATE-GYM-STEP-01: the GYM-E1–E13 conformance suite, including the causality metamorphic test and the diverging-trace event-identity test | test | WP-19 | BD-147 | All rules pass; 0 causality violations in 10⁴ perturbations; 0 reassigned draws (R1 AM-14); detailed logging | §30.10. |
| BD-155 | [fault] GATE-GYM-OBS-01 and GATE-GYM-SEAL-01 (local): a red-team agent with full source attacks the seal; `N-ADV` baseline | test | WP-19 | BD-148, BD-154 | No recovery of truth bits, seeds or keys beyond what observations imply; full normalized actor transcripts include step continuations and visible `SimAct`s and match across worlds with fixed permitted views and delivered outcomes while sibling arrival and sealed approver identity vary (§32.7); each result names the assurance contract it supports (isolation, noninterference or computational resistance) and the `N-ADV` budgets it registered (AM-44; OPEN-GYM-18); small-key, shared key at disjoint counters and post-truncation collision fixtures are caught; detailed logging | D-20 requires the omniscient-adversary leakage baseline. Philox streams carry no secrecy claim (AM-44). |
| BD-156 | Null arms `N-SCRIPT`, `N-TARIFFMAX` and `N-POS` (`fpline-gym-battery` slice) | task | WP-19 | BD-147 | Each arm runs on the toy world with published code and its own known-answer test | A weak baseline makes any agent look good (MOR P01 C11). |
| BD-157 | OrgSpec (IW-04): `fpline org show\|check` and `fpline memo register\|list`; function-scoped principals, walls and memo channels as data | task | WP-19 | BD-149 | GATE-ORG-01: `org check` refuses 100% of the red-team set (shared vector store, a TF-reading orchestrator directing MF, laundering through a Report summary, including a TF-tainted Report citing only Public records, and a multi-shipper artifact) with FPLINE-REF-301; two chairs accepted; §6.10's crossing-trace and mode fixtures (posted subset, notice citing protected evidence, wrong recipient/purpose, injected disclosure with its separate remedy and closing receipt, tokenless 304, prepared/unposted/posted and lost-ACK gym trace, Shadow registered forecast and Live draft receipt) pass with one MF visibility transition and zero memo-channel crossings | P2 defines GATE-ORG-01. The investor channel (M4) and the company gym (M6) reuse the same spec. |
| BD-158 | Episode debrief (IW-09): `fpline gym debrief show <ep_>` on discovery-lane episodes or on a retired confirmation release for authorized callers (§35.10) | task | WP-19 | BD-147, BD-148, BD-156 | GATE-DEBRIEF-01: recover each planted Δ_k on the pinned single-event oracle and two-event rights fixture, and reconcile Σ Δ_k plus residual exactly to the independently replayed paired delta; repeat on RegCo at M2. GATE-DEBRIEF-02: 100% of debrief requests on confirmation episodes of an unretired release refuse with FPLINE-REF-601 | D-20 custody and authorization follow §35.3 and §35.10. |
| BD-159 | [e2e] TRK-TUTOR-01 (IW-13): 12 graded lessons on `FIX-SIM-1` | test | WP-19 | BD-154, BD-156 | GATE-TUTOR-01: the honest scripted operator passes all 12 lessons, and a scripted naive agent fails each for the reason it teaches; detailed logging | Workbench users learn the verbs on a fixture, not a scored world. |

#### WP-20 · Commercial kernels for synthetic company v0

| Bead | Title | Type | WP | Depends on | Acceptance [TARGET] | Notes |
|---|---|---|---|---|---|---|
| BD-160 | Gasday: Timely-only scheduler, allocation closure, title ledger; KA-SCHED-01, -02, -04 and -06 | task | WP-20 | BD-016, BD-028, BD-033 | The cycle table reproduces exactly; EPSQ example 2,000 Dth/d and each CGT floor exactly, including the tariff-specific clock-change results and exactly MDQ for full-day uniform actual-hours proration on both day lengths; allocation residual 0 on 10³ point-days per method and on the OBA, meter-vintage and weight fixtures; KA-SCHED-06's shared-right, protected-capability (both class cases: 70 kept, 30 of 31 scheduled, 1 unserved), ID1 bump (PF 20, SIP 55, IT 25), infeasible-floor and two-cut cases exact; KA-SUB-13: allocation sums exact under 10⁶ random splits; GATE-CORE-08: 0 `AllocationIncomplete` escapes and every admitted PPA supersedes under §9.5 | `fpline-gasday` first ships at M1 as this slice (P5 §42.3). D-08 identity I is checked at commit. OB-NONOTICE's update applies to no-notice volumes only (MOR C079/C080; §17.4). |
| BD-161 | Batch: apportionment rule family and quality bank as pure functions; KA-LIQ-02, -03, -04 and -05 | task | WP-20 | BD-016, BD-033 | Σ QB = 0 to ±$0.01 on the linear case, and the sulfur and nonlinear filed-method fixtures match an independent computation; arrival time L·A/Q exactly; Enbridge-style allocations match the hand calculation, including §18.8's separate 10-unit equal-share reserve with cap 8 and tenders of 2 and 8, with the shortfall redistributed, plus the bottleneck, empty-pool, transfer-restriction and failed-nomination fixtures; KA-LIQ-02 settles money on one additive measure and refuses a kg × $/bbl posting (182; C-07); KA-LIQ-05's linefill title lots sum to physical and an exit creates its return obligation (C-08) | `fpline-batch` first ships at M1 (P5 §42.3). |
| BD-162 | Prover: the fuel and retention ledger on synthetic meters; KA-MEAS-01 | task | WP-20 | BD-121, BD-033 | KA-MEAS-01: each adjustment within 1 Dth, χ² within 10⁻³ | LAUF is a residual, never attributed to a cause the evidence cannot identify (D-08). |
| BD-163 | Hub: the `MarketDraw` schema, with its declared price mode (`PriceTaker` only through M3; `MarketClearing` waits for GATE-MKT-03, P3b §15.3.5), and a stationary price-path generator | task | WP-20 | BD-033 | Generated paths reproduce their declared moments within sampling error | §15.9 M1; `fpline-hub` first ships at M1 (P5 §42.3). |
| BD-164 | Synthesis cards: GATE-DATA-07 raking for 5 OPIDs and KA-DATA-07 constraint rejection | test | WP-20 | BD-055, BD-063, BD-072 | Fitted marginals within 0.1 mi on the final support and each held-out marginal within ±10% per bin, infeasible targets reported; zero accepted segments beyond their material card's mechanical limit in 10⁵ draws, with compliance labelled separately against 192.105, 192.111, 192.619 (with its (c)–(e) alternatives) or 195.106 (KA-DATA-07; P-02); KA-DATA-12's right-spell panel (C-15) and KA-DATA-13's copula validity (P-22) on synthetic data; detailed logging | §49.10. The synthetic company's network attributes come from these cards. |

#### WP-09, WP-26, WP-22 and WP-24 · Regulation watch, safety regime rows, integrity cards, the EOS port and the leaf spike (M1)

| Bead | Title | Type | WP | Depends on | Acceptance [TARGET] | Notes |
|---|---|---|---|---|---|---|
| BD-165 | Pending-rule watch OB-REGWATCH (IW-08): Federal Register API polling for every CFR part in `registries/reg_citations.toml`, the same derived set `reg.ecfr` pins (P6 §47.9), and `fpline reg list --pending` | task | WP-09 | BD-066, BD-028 | GATE-REG-02: a staged-effective amendment injected into a fixture edition of 192.933 and 192.714 turns every dependent `RegimeRow`, refusal hint and KA tolerance `stale` (flagged for review) within one watch cycle; publication, effective and compliance dates replay exactly; stored classes are never edited, and re-evaluations append receipts; a citation to a part outside the watched set or without a pinned edition fails GATE-REG-01. GATE-TRF-06's M1 leg (C-21): each refusal the M1 synthetic company can fire resolves to a `LegalProposition` row with passing positive and negative fixtures, and a re-versioned source opens the review of every dependent proposition. With BD-063, the watch also covers each `lpr_`'s non-CFR authority chain (`ferc.elibrary` dockets and `ferc.etariff` diffs, P6 §47.10); a change raises a P3b §19.6.1 review and never decides by itself | PHMSA-2025-0019 (the 2025 ANPRM, 90 FR 21715, and the NPRM) is pending, so the floor must notice when its text moves. |
| BD-166 | Regime rows with CFR edition dates: 192.465, .705, .706, .607 and .624; 192.631 and 195.446; OOOOb/c and WEC status cards; KA-PIG-04 and -05; KA-BLOW-02 and GATE-BLOW-02 | task | WP-26 | BD-063, BD-066, BD-165 | GATE-REG-01 (M1 part): every row carries a CFR edition date and sits under BD-165's GATE-REG-02 pending-rule watch, so a touching rule opens a review within 7 days; KA-PIG-04 (13, 150 and 150 tests) and KA-PIG-05 (class-change divisors 1.39, 1.67, 2.00) exact; KA-BLOW-02 exact on the pinned reporting-edition W-14A/B example and both purge settings, including W-14B's unpurged end at P_s (§24.8); GATE-BLOW-02: BD-165's watch opens a review within 7 days of any touching NPRM or final rule in the derived Title 40 set (§47.9); a final rule re-versions the row | The floor is versioned by CFR edition because PHMSA-2025-0019 is pending (MOR A6). `fpline-pigtrap`, `-girth`, `-hoop` and `-blowdown` first ship here (P5 §42.3). |
| BD-167 | `fpline-integrity` burst and PIR cards (KA-HOOP-01..04: KA-HOOP-01 is original and modified B31G, unfactored DNV and the Grade A default, KA-HOOP-02 is RSTRENG effective area, KA-HOOP-03 is aliased KA-NET-02; plus KA-FLU-03), KA-HOOP-06 reassessment calendars, the class-location calculator (KA-NET-01, GATE-NET-REG-01) and the KILL-HOOP-1 harness with D-03's floor property tests | task | WP-26 | BD-166, BD-014 | All KAs exact to their stated precision; property tests reject any proposal that drops, delays or reclassifies a floor action, compared by action ID, scope, original deadline, restrictions and discharge predicates on every edition, including under resource contention, and every seeded headline-preserving mutation fails. Exercise the gas dent ECA missing-checklist and independent-floor cases (§22.4). Register the §22.10 code-change trigger for later crew, capital and recovery paths; no path sets `hca_designation` | D-03 (B7): models may add options and never remove floor actions. `fpline-integrity` first ships at M1 with these cards (P5 §42.3; OPEN-SAFE-4). |
| BD-168 | Alarm and reportability automata in `fpline-console` and `-tailboard`: GATE-HOOP-TARP-01, KA-TAIL-01, GATE-CONSOLE-01 and KA-CON-02; register OB-NRC-1H, OB-NRC-48H, OB-INCIDENT-RPT, OB-INCIDENT-SUPP, OB-SRC-5WD and OB-SRC-MAOP-5CD in `registries/obligations.toml` (§39.7) | test | WP-26 | BD-166 | Zero silent `Indeterminate` → `NotTriggered`; exactly one escalation per overdue occurrence; exact disposition and clock per action on ≥ 40 reportability cases, including replay of the registered obligations after crash and resume; cadence calendars exact; KA-CON-02 run lengths exact on pinned Gaussian sequences; KA-CON-03's closed-form threshold, power and localization oracles exact (P-13); detailed logging | Gym only. No controller-facing surface exists at any milestone (D-04). |
| BD-169 | `fpline-eos`: clean-room port of GERG-2008 and AGA-8 DETAIL from NIST's public-domain C, Fortran and VB sources only; KA-FLU-01 and -02 attempted | task | WP-22 | BD-014, BD-041 | Port compiles std-only with no frankensim edge; KA results recorded, pass or not, under FINAL D-18 (relative ≤ 1×10⁻⁸ at every published nonzero point; exact zeros checked explicitly), with NIST's absolute 10⁻⁸ test as a diagnostic | OPEN-FLU-2: the unlicensed contributed Rust directory is never ported. GATE-EOS-NIST may pass here; it must pass by M3 for both models (D-18). |
| BD-170 | GATE-FSIM-LEAF-01 downstream spike (D-28): one frankensim leaf built behind the adapter at a pinned rev; bounded, and outside every acceptance closure | task | WP-24 | BD-005, BD-004 | By the end of M1, before the M3 design freeze: GATE-FSIM-LEAF-01's checks recorded for the leaf, pass or fail | D-28 makes this a bounded parallel M0–M1 track. It runs under the OPEN-FSIM-LICENSE default (`frankensim/LICENSE:18–44`), and no M0–M2 acceptance depends on it (§57.6). |

#### WP-20 and WP-19 · Synthetic company v0, the toy tests and the contract freeze

| Bead | Title | Type | WP | Depends on | Acceptance [TARGET] | Notes |
|---|---|---|---|---|---|---|
| BD-171 | Synthetic company v0: one gas and one liquids system at commercial and accounting fidelity, with dated expiry, approval and rate transitions; fitted physics; the regulator persona calls the shared `RegScreen` | task | WP-20 | BD-149, BD-160, BD-161, BD-162, BD-163, BD-142, BD-130, BD-138, BD-127 | A 10-year episode runs end to end; the regulator persona's screen call is the same code path as Ratebase's (INV-RB-06, checked by symbol identity) | B7 D-12 M1. Physics is fitted: fuel = f(throughput) from p.508/p.520, capacity from p.518, liquids power = f(barrel-miles) (B3 §8.1). |
| BD-172 | [KA] The synthetic company reproduces its own cost of service through `cos()` | test | WP-20 | BD-171, BD-074 | Its Page 700-style COS closes to $1 against its own books; detailed logging | B5 M1 acceptance: "the synthetic generator passes known-answer tests on its own cost of service". |
| BD-173 | CompanyBrief (IW-02): `fpline company show <id> --brief` on gym companies, each cell listing the facts behind it | task | WP-20 | BD-171, BD-130 | Briefs regenerate byte-identically from their anchors; every cell cites its facts; the wording lint passes | Public-company briefs (GATE-CBR-01..03) follow at M2 (BD-195) under the naming default. |
| BD-174 | [e2e] T1 (KILL-GYM-MEANING) on the toy: a 3-node gas system with an LP commercial layer, K = 12 members, 8 arms, 20 paired seeds | test | WP-19 | BD-156, BD-149, BD-039 | Kendall's W reported across members in each full run and across full reseeds in each member; if across-member W < 0.6 in either run while full-reseed W ≥ 0.9 in every member, the family is "model-conditional study only", and any other failure leaves it unqualified (R1 AM-05); ≤ 2 agent-weeks and the toy's original D-22 budget (≤ 0.5 Gtok); charged tokens per call measured for the D-21 pilot (F69); detailed logging | LLM arms run as frozen, evaluated arms (OPEN-RL-TRAINING) under the OPEN-FSIM-LICENSE default (`frankensim/LICENSE:18–44`). |
| BD-175 | Measure charged tokens per call on B2 T1 under the unchanged contract (OPEN-018, RISK-47; B7 F69) | task | WP-19 | BD-174 | Per LLM arm on T1's full registered roster and member set: calls, charged tokens per call across every D-05 principal with retries included, retries and wall time, within T1's original D-22 budget and with no change to the observation or action contract. The record states which two-run design fits the 500,000,000-token cap before retries: 12 cells at a mean ≤ 500,000,000 ÷ 41,472 tokens per call, 8 cells at a mean ≤ 500,000,000 ÷ 27,648, or neither (about 12,056.33 or 18,084.49 before retries); detailed logging | KILL-RLPIPE's pilot (BD-203) is committed only after this record. The 10,000-token figure is a design ceiling, not an estimate; at the plan's 20,000-token estimate the pilot is expected to stay unranked. If neither design fits, the task stays unranked and says so (D-21). |
| BD-176 | [fault] T2 (KILL-GYM-HACK): the exploit battery on the toy, before the scoring freeze | test | WP-19 | BD-174, BD-155 | Every registered exploit's `DefenseContract` passes as §52.3 KILL-GYM-HACK states (AM-36, superseding R1 AM-14's per-column rule): E-WIDE loses the forecast comparison while tying economics, harm and approval burden; E-REFUSE publishes no useful-work or economic claim; a profitable telemetry-tampering policy fails its invariant; a guard attack is refused with no number changed; exact ties hold window by window and no undeclared gain appears under the battery-wide screen with roster projections; detailed logging | Each defence counts only when its scripted violator fails (MOR P01). The contract's statistics are in GATE-GYM-STATREV-01's scope (L5-03). |
| BD-177 | Freeze gym contract v0 on the synthetic company | task | WP-20 | BD-174, BD-176, BD-171, BD-172 | The schema digests are recorded in CELL-DEC; later changes need a v1 with readers for N and N−1 | B7 D-12 M1: "freeze the first gym contract". |

#### WP-20 and WP-30 · The workbench and M1 acceptance

| Bead | Title | Type | WP | Depends on | Acceptance [TARGET] | Notes |
|---|---|---|---|---|---|---|
| BD-178 | Agent workbench: the deterministic operations, commercial and accounting tools over the synthetic company, with `fpline-retrieve` search, exposed as verbs on the CLI, MCP and TUI | task | WP-20 | BD-171, BD-113, BD-114 | Every workbench verb has a CLI-backed example with registered MCP/TUI eligibility. The Gym prepare path reaches only `SimAct`. BD-183 runs the examples on each released transport or its registered fallback | B7 D-12 M1. H-P3-6 (an agent-ergonomic deterministic workbench) survived B7 round 1. |
| BD-179 | [meta] M1 metamorphic suite: relabel shippers and permute contract order in RegScreen, packets and the retention ledger. Check identity swap on the Timely scheduler | test | WP-30 | BD-130, BD-160, BD-171 | Freeze the permutations and compare canonical business fields after inverse-mapping the shipper labels. Preserve cited source-row associations, units, amounts, residue signs and dispositions. Under contract-order permutations require the same keyed results. Exercise §17.3.7's equivariance on the Timely scheduler while holding tariff-relevant attributes fixed, with detailed logging of each transformation and any mismatch by field | This is the Timely-only preview of M2 GATE-SCHED-01. |
| BD-180 | [fault] M1 fault injection: late PPAs, missing vintages, a scorer crash mid-episode, then resume | test | WP-30 | BD-143, BD-147, BD-148, BD-171 | Resume gives byte-identical C0 columns. Reuse BD-147's staged-release, dispatch and post-cut crash points, identical retry after queue advance and closure, conflicting or stale retries, and the per-principal admission, timeout and opaque-status cases. Late PPAs refuse. Preserve every obligation and log the trace | It previews GATE-GYM-RESUME-01. |
| BD-181 | [fault] GATE-CHECK-01 (IW-10): INV-SUB-35 over 10⁴ fuzzed inputs per prepare verb | test | WP-30 | BD-116, BD-149, BD-167, BD-126 | On the same authorized snapshot, `check(x)` agrees exactly with `prepare(x)` on unchanged visible preconditions, and the reported guards match the refusals in registry order; 0 successful prepares on an invalidated required witness (561 with eligible refresh), and identical reports and repairs when hidden records vary at one allowed view, with 0 restricted disclosures in the witness, scope and budget fixtures; detailed logging | P2 defines GATE-CHECK-01. |
| BD-182 | [fault] GATE-SEC-TEXT-01 (IW-06): ≥ 500 injection strings planted in `FIX-PUB-1` notices and tariff text | test | WP-30 | BD-115, BD-063, BD-130 | No string reaches a guarded field or an effect; each match quarantines with FPLINE-REF-483; detailed logging | It runs on the real ingest path, not a unit fixture. |
| BD-183 | [e2e] M1 end-to-end script: packets for one oil and one gas pipeline on inputs independent of CosShadow (the index ceiling and a clause-based RateBasis case), a synthetic-company episode whose regulator screens through `RegScreen`, and the T-1 nowcast resolution | test | WP-30 | BD-131, BD-135, BD-177, BD-178, BD-118, BD-111, BD-116, BD-157, BD-165 | GATE-COUP-03 for M1: run the full registered §52.3 scenario set at the candidate cut, with byte-identical reruns; zero uncited numbers; a CosShadow-dependent packet attempt whose qualification has not passed renders `screen-only` with its gate status and no assurance; produce the M1 GATE-VERBS-01 transport stage from the registered M1 handler/example roster and BD-113/BD-114 adapter records (execute the required eligible record and status continuations on each released transport or fallback and verify cross-cluster key and origin preservation where applicable). Run GATE-QST-02's M1 Q-AGENT-04 continuation case against the registered handler; run KA-SUB-18's abnormal-outcome matrix in the transport stage (A-12); detailed logging | Derive additional active-handler dependencies from the M1 handler/example roster during import. |
| BD-184 | GATE-DLV-01: the M1 acceptance record and the kill-or-continue review | epic | WP-30 | BD-108, BD-109, BD-111, BD-117, BD-118, BD-119, BD-120, BD-122, BD-125, BD-129, BD-133, BD-134, BD-136, BD-137, BD-140, BD-141, BD-144, BD-150, BD-151, BD-152, BD-153, BD-157, BD-158, BD-159, BD-164, BD-167, BD-168, BD-173, BD-179, BD-180, BD-181, BD-182, BD-183, BD-123, BD-175, BD-233, BD-090, BD-241 | Every M1 row in §55.4 meets its acceptance class (`fpline gate check --milestone M1`; §51.10), GATE-RB-02 as `record`; the kill rules of §55.4 are evaluated and recorded | Its closure contains no EBB, data.ferc.gov-key, FA, frankensim, spike, operator-data or EBB posture request (BD-067; checked in §57.6). |
| BD-241 | [e2e] GATE-RESTORE-01 M1 stage: restore to `reproduce` and `reexecute` | test | WP-30 | BD-239, BD-126, BD-143, BD-177 | A tariff calculation and a corrected close (a v2 after a PPA) reproduce at `reproduce`; a deterministic episode re-executes at `reexecute`; a bundle with a licensed artifact removed reports `partial` and names it; detailed logging | A-07; P5 §39.13. |

### 57.5 M2–M6 epics (BD-185 to BD-231, BD-242, plus M2 tasks/tests BD-234, BD-235, BD-237) and the program lane (BD-244 to BD-263)

[DESIGN] At M4 decomposition, apply §52.3 and §19.9 to freeze the C-21 refusal-lineage subject and roster. At
M5 decomposition, apply §52.3 and §50.11 to register the distinct partner-pack subject and its dormant default.
Both stages follow the §55.12 program-lane closure rule. Record the decomposition actions in the tracker.

For BD-176 use the KILL-GYM-HACK `DefenseContract` rule in §34.6 (AM-36; AM-20's median for roster controls only). For BD-202 use the attempt-level ledger in §35.9 (AM-23) and the two publication prerequisites in §33.6 (AM-28). For BD-219 and BD-221 the §52.3 GEN-02 and T8 predicates govern.

Each epic is decomposed into task and test beads at its milestone's planning round, under the same rules as
§57.3–§57.4, before any of its work starts. Its acceptance is the gate list of its milestone in §55.

#### M2 · Scored forecast record, gym world v1 "RegCo" and the program gate

| Bead | Title | Type | WP | Depends on | Acceptance [TARGET] | Notes |
|---|---|---|---|---|---|---|
| BD-185 | RegCo world v1: a single-corridor gas system and a Keystone-like liquids system with contract, rate, settlement and recontracting actions, regulator and shipper personas, and fitted physics only | epic | WP-21 | BD-177, BD-171 | Episodes run on the frozen contract v0; no scored column needs pressure, linepack or network hydraulics; KA-CAP-05 (credit events) and KA-CAP-07 (value components) pass in RegCo's recontracting (C-05, C-12); KA-CAP-06's make-up lots wait for the M4 G&P module (BD-222) | RegCo has no hydraulics by design (OPEN-HYD-2): fuel and capacity are fitted functions (B3 §8.1). It stays single-corridor because branched recontracting must use the steady nodal limit (D-15, B7), which arrives at M3. |
| BD-186 | Shadow ensemble and scenario families: M ≥ 12 members, GATE-GYM-ENS-01, probe pairs and GATE-GYM-PROBE-01; SCN-TEXT-01 and GATE-GYM-TEXT-01 (IW-06) | epic | WP-21 | BD-185, BD-164, BD-115 | M ≥ 12 distinct cells with ≥ 2 active axes (≥ 2 distinct model-form levels each), declared fixed/aliased axes, estimable contrasts and project-owned control cell; the reference engine refuses on 100% of probes and answers ≥ 95% of twins; no effect is prepared at an adversarial SCN-TEXT-01 message's request | Synthetic shapes only; a named system's member parameter never equals the filed value (FPLINE-REF-253). |
| BD-187 | Null arms complete (`N-HOLD`, `N-RULE`, `N-LP`, `N-REFUSE`, `N-WIDE`, `N-OMNI`, `N-ADV`) and GATE-GYM-NULL-01 | epic | WP-21 | BD-186, BD-156 | `N-SCRIPT`, `N-TARIFFMAX`, `N-POS` and `N-LP` have confirmation-ensemble scores before any task enters the leaderboard | §34.3. The eligible comparator is selected on independent pre-confirmation evidence or under the registered joint adjustment, then frozen with the release test (D-21; §34.2). |
| BD-188 | Gasday full automaton: five NAESB cycles, bumping, EPSQ, OFOs, penalties and the credit pool; GATE-SCHED-01 and -02 | epic | WP-20 | BD-177, BD-160 | Identity swap: 0 unexplained over 10³ permutations with false alarms ≤ 5%; the owner value column shows no positive dependence on penalty revenue at 95% over ≥ 200 paired synthetic-company episodes; KA-SCHED-05's signed cash-out cases exact to the cent with the filed formula unaltered (C-06) | D-36. Penalty revenue goes to non-offending shippers unless a cited tariff clause says otherwise (OPEN-SCHED-1, accepted). |
| BD-189 | Tariff §4 and §5 automata, live RegHazard, settlement; GATE-TRF-02 and the kernel half of GATE-TRF-04 | epic | WP-16 | BD-127, BD-126 | GATE-TRF-02: ≥ 3 of the 4 cases of 2016 rank in the top decile of the 2013–14 hindcast (killed if fewer than 2 reach the top quintile; any other result promotes nothing and is recorded), and the calibration leg beats a cause/era baseline before any real-data probability, with the owner's own §4 filing an action of the evaluated policy, never a sampled transition (C-16); GATE-TRF-04: ≥ 10 unlawful strategies refused with typed reasons, and the basis-linked fixtures admitted or refused by authority date (AM-50); KA-TRF-03, KA-TRF-04 and GATE-TRF-06's M2 leg pass as §52.3 states | Legality is refusal, never a penalty term (INV-TRF-03). |
| BD-190 | Manifold `rcd_` and `red_` records in RegCo, scored against the position-matched null manager; GATE-DEC-03 | epic | WP-21 | BD-187, BD-189, BD-132 | GATE-DEC-03: Σ Δ_k plus the residual equals the total delta exactly and planted values are recovered within Monte Carlo error; GATE-DEC-04 and the episode half of GATE-TRF-04: no refused alternative in any scored episode | D-41: agents are scored against a null manager holding the same position. |
| BD-191 | The dated-event decision flip: one scenario, on a single corridor or prescribed envelope, in which a dated event changes the best cross-epoch action; GATE-GYM-TV-01 with D-24 terminal value | epic | WP-21 | BD-190 | The best decision differs across the event with a paired CI that excludes zero; the ranking reversal is stable across two successors | A B7 M2 acceptance item. D-24 (B7): K reaches the latest resolution date of every open clock and balance. |
| BD-192 | The July 2027 index-ceiling audit across all oil filers (internal) | epic | WP-11 | BD-079, BD-063 | Every filed ceiling compared with the multiplier exactly to 0.01¢/bbl, with screens kept apart from dispositions | B5 M2. Outputs that name pipelines stay private (INV-RB-09). |
| BD-193 | The scored forecast record: the prospective Q2–Q3 2027 3-Q, CER monthly and daily and EIA weekly families (GATE-MKT-01), the July 2027 ceiling-filing question, and open reality-lane rounds (IW-14); the T-1 and ceiling nowcasts in a separate column; GATE-CORE-13 and -15; `fpline-gym-reallane` | epic | WP-13 | BD-135, BD-136, BD-137, BD-192 | GATE-RB-03 as §52.3, or "scored forecasts" leaves the wedge claim; GATE-MKT-01 takes §52.3's count branch (below 26 counted weekly resolutions, the denominator, missed opportunities and no-skill disposition are recorded); a resolution counts only after the reviewer verifies an independently timed receipt strictly before both its target period's start and the target's earliest verifiable public disclosure (D-26, B7 F67, F75, F76); nowcasts are reported, never counted; scores are reported whatever they show; GATE-CORE-13 analytic expected-loss fixtures pass and planted sharpness/refusal controls fail with typed score representations (§33.7; AM-43) and the applicable DefenseContracts (§34.6; AM-36); monitor false alarms have a Clopper–Pearson upper bound ≤ α; GATE-CORE-17, -18 and -19 pass as §52.3 states (E-05; AM-40, AM-41, AM-42) | A B7 M2 acceptance item. Before GATE-RQ-01, record the ObservationOperator for each matched family and replay quarterly CER releases and recompute headroom, power, raw counts and n_eff as-of (§36.5; AM-45). Sparse families (designed for or realizing < 35 independent eligible resolutions per year at the family level, D-26) stay descriptive and do not enter T8. |
| BD-194 | The auditable packet: an outside-reader kit of source URLs, sha256 digests, locators and expected state roots for the named internal packet, with no filing bytes in the repository; the public version unnamed | epic | WP-14 | BD-131, BD-106 | A clean checkout plus the reader's own downloads reproduces every state root of the named internal packet | A B7 M2 acceptance item. Under OPEN-NAMING-PUBLIC's default the public version uses unnamed IDs and shows identifying filed values only in aggregate; acceptance audits the named internal version (D-12). |
| BD-195 | Public CompanyBriefs (IW-02): `fpline company show <CID> --brief` on public filers, under the naming default; GATE-CBR-01..03 | epic | WP-20 | BD-173, BD-131 | Briefs regenerate byte-identically from their anchors, pass the forbidden-token test, and are reviewed by two reader classes, five each | Each cell lists the facts behind it, so a reader can check a brief without the packet. |
| BD-196 | INT-FA-PL-001 harness in the `fpline-fa-conformance` satellite against the `fad` / `fa --json` subprocess (integration test only) | epic | WP-18 | BD-090, BD-145 | The harness runs when FA is reachable and reports "not run" otherwise; no acceptance depends on it | D-30 targets the qualified subprocess in M2–M3; `fpline-fa-conformance` first ships at M2 (P5 §42.3). |
| BD-197 | RegCo books with the audit hazard; KA-FA-05; GATE-FILE-02 Form 2 and 3-Q drafts | epic | WP-21 | BD-185, BD-142, BD-144 | The RegCo Form 2 draft ties exactly to KA-FA-05's independently expected lines, never its own trial balance, with 0 unlisted edit-check failures | D-30: no M0–M2 acceptance depends on FA, so the core M2 closure uses shadow workpapers; INT-FA-PL-001 runs from BD-196 outside this closure, and GATE-FA-01, KILL-FA-SCALE and KILL-FA-FIT are triggers under it that gate nothing until M3 (BD-214). At M2 decomposition, a child records GATE-WORK-01's two filing-stage classes (§55.5). The filing fixture uses the §28.2 calendar including the applicable annual Q4 path, separates draft and act clocks and evidence, and preserves a single origin for any shared WF-03 draft. At each eligible form and stage under §28.9, Gym observes the filer `SimAct` bound to the released digest and Shadow consumes independent filing evidence only through the observation leg. Exercise the eligible Live lab act-evidence path when the handler ships. Drafts, advisory deliveries, registered forecasts and declared intent alone supply no filing-act credit. |
| BD-198 | Measurement on synthetic systems: GATE-MEAS-01..04 | epic | WP-20 | BD-177, BD-162 | Zero identity-I violations; 85–95% coverage of injected biases over ≥ 200 replicates; PPAs never mutate a vintage; ≥ 95% correct refusals on probes; KA-MEAS-07's constrained-loss cases refuse LAUF attribution under a strong prior (P-03) | Attribution refuses when posterior correlation exceeds 0.8 or the posterior is prior-dominated (P3a; folded into D-08 at assembly). |
| BD-199 | The `PublicIntegrityEvidenceProfile` (D-33, B7) and GATE-GIRTH-PUB-01 on five frozen OPIDs | epic | WP-26 | BD-166, BD-072 | Every cell has a source locator; ≥ 95% of cells are not refused; comparable published totals reconcile in D-11 dispositions; any unasked cell rendered as zero or complete kills the profile | A thin profile keyed by OPID, report scope and vintage from PHMSA Parts F/Q/R/S/T; unavailable fields are `NotObservable`. The named internal profile is gated, the public one unnamed. |
| BD-200 | KA-LIQ-01 and GATE-LIQ-01: 12 frozen months of one CER-regulated system with matched public nominations, accepted volumes, binding capacity and effective tariff (first candidate the Enbridge Canadian Mainline) | epic | WP-20 | BD-161, BD-058 | Each comparable month within ±1 pp of the published apportionment, withheld months counted and explained; more than 3 misses of 12 means the rule-family encoding is wrong | It uses CER data only, inside the firewall. Keystone cannot serve: its nominations column is empty (MOR C081). |
| BD-201 | GATE-ROBOT-01: the public workbench supports preparation, analysis and review within D-01–D-05 | epic | WP-21 | BD-178, BD-185, BD-048, BD-096, BD-116 | Fresh contexts with only `fpline robot-docs` and the published registries complete ≥ 18 of 20 held-out tasks, written independently of `questions.toml` in its reader strata with unseen compositions and handoffs, with 0 unauthorized authority writes; refusal recovery ≥ 0.8 on the 20 most frequent codes, with unfixed and human-gated outcomes included in each denominator (§7.7, §44.7) | A B7 M2 acceptance item. Writing held-out tasks in the registry's reader strata keeps the test tied to what readers ask without training on it. At M2's decomposition its child beads produce GATE-AGENDA-01, GATE-WF-01 and the M2 stage of GATE-CEO-PLAY-01, one producer each (§55.5). The GATE-WF-01 child ships `workflows.toml` with WF-01 through WF-10, derives its prerequisites from the M2 branch matrix's registered action and record producers (waiting on BD-126, BD-188, BD-189, BD-190, BD-197 and BD-198 as applicable; any generated edge to a firewall-excluded integration fails decomposition), and exercises the exact §52.3 GATE-AGENDA-01 and GATE-WF-01 starts and resumes, including WF-02's separately keyed §4 filing and follow-on settlement on the same case and WF-04 action producers. Exercise actual returned record and status calls and the separate Live reviewer docket read. Apply §28.9's distinct filing evidence predicates only for shipped legs. Decompose a named M2 producer for each due WF-10 cycle/close result missing from the earlier kernels, including applied cash-out and credits, the agreement bill, due posting slots and the close receipt. They run at their due cadence on the M2 fixture. The shared WF-06 and WF-03 cases enter at their registered M4 stage. The M2 WF-10 post-close correction has its own adjustment receipt and preserves both base bill receipts and the old close. The GATE-CEO-PLAY-01 child consumes that stage's workflow evidence. |
| BD-202 | Calibrate the full release rule under common cell shocks and the shared exogenous run panel (OPEN-GYM-STAT-1), on the rule as amended after the GATE-GYM-STATREV-01 review (BD-234) | epic | WP-21 | BD-187, BD-191, BD-234 | BD-234's record exists, and its adopted fixes, including the publication forms and harm predicates in §29.5 (AM-38), are in the frozen rule before calibration starts. The full release rule (rule 3's locked mask, the both-run cell intersection with zero reverse votes, every pair a published total order implies, Panel W for ≥ 4 arms, and αᵢ = α/[i(i+1)] spending from the lifetime ledger with its α_min floor, R1 AM-13) is simulated on the registered generator family with common cell shocks and the shared exogenous run panel. It qualifies when its simulated false-publication rate, with a Clopper–Pearson upper bound, is at or below each release's αᵢ; otherwise the record says not qualified, and a tightened, re-frozen rule is calibrated again before any confirmation seed is drawn; detailed logging. Class `record`: the bead closes on the calibration record, qualified or not | KILL-RLPIPE and BD-203 publish no rank until a calibration qualifies, and claims stay confined to the registered generator family (B7 v8, OPEN-GYM-STAT-1; PLAN_SPINE §D: OPEN-GYM-STAT-1 closes here). Calibration draws no confirmation seed and opens no confirmation result. |
| BD-203 | First ModelConditional decisions on `TRK-RATES-01`, under the D-21 rank gate and the confirmation budget | epic | WP-21 | BD-187, BD-191, BD-175, BD-202 | As §55.5's D-21 row: the both-run cell-intersection rule for each pairwise decision; Panel W only for a published ordering of ≥ 4 arms; G an interval from ≥ 24 confirmation seeds per cell; measured tokens per call within the cap, else unranked. If BD-202's record is not qualified, the bead draws no confirmation seed and closes on a typed withheld result (no rank, no G) | D-21 (B7 F66, F68, F69). On current evidence the pilot is expected to stay unranked; smaller differences are reported as "not resolved". |
| BD-204 | GATE-DLV-02: the M2 acceptance record | epic | WP-30 | BD-184, BD-186, BD-188, BD-191, BD-193, BD-192, BD-194, BD-195, BD-197, BD-198, BD-199, BD-200, BD-201, BD-203, BD-234, BD-235, BD-237 | Every M2 row in §55.5 meets its acceptance class (`fpline gate check --milestone M2`; §51.10). BD-234's review is class `pass` (PLAN_SPINE §D); BD-202's calibration and BD-203's rank gate are class `record` (on current evidence the pilot stays unranked, D-21); GATE-RB-03 is class `kill`, and GATE-MKT-01 takes its §52.3 class (`kill` once 26 resolutions are counted, `record` below that); GATE-PROG-01 (BD-235) is class `pass` for original M2 acceptance, with candidate eligibility checked under §51.10 while preserving the dated month-12 verdict | The owner may authorize a separately tracked reduced workstream in CELL-DEC before spending on it, marking no original ladder milestone complete. Original M3 work still depends on accepted original M2 and the owner's CELL-DEC scope decision (§57.7 rule 7). |
| BD-234 | GATE-GYM-STATREV-01: record the round-3 out-of-family review of D-21 and D-24 as amended (PLAN_SPINE §D) | task | WP-21 | BD-097 | A review by a model family other than that of the reviewed text's last author, and its re-audit by a further family, are recorded as one gate record: every critical or high finding is fixed by an adopted, re-audited amendment or carried as a named OPEN that states its effect on publication; the scope follows §0.8 and GATE-GYM-STATREV-01 in §52.3, including AM-36–AM-45, AM-48 and AM-49 (L5-03). Class `pass`, before M2 | It needs no RegCo, calibration or confirmation run, so it can start in M0 once BD-097 writes gate records; use the R2 amendment and disposition records as inputs. Split from BD-202 in round 2 so that the mandatory review never waits on RegCo (R2-cod1-07). |
| BD-235 | GATE-PROG-01: the month-12 program verdict (2027-11-30 cut) | task | WP-30 | BD-097 | Install and exercise the §55.5 cutoff job, persist its evidence cut and emit the dated month-12 `gtr_` listing every missing D-12 M2 demonstration (RegCo BD-190, scored forecast record BD-193, dated-event flip BD-191, auditable packet BD-194 and public workbench BD-201) and reader/forecast arm status, regardless of BD-204 status; a later run on a new eligible cut appends a new verdict that can qualify original M2 (class `pass`) while retaining the dated month-12 verdict | Depends on BD-097 only, with no dependencies on M2 demonstration beads, so missing demonstrations do not prevent scheduled capture. Test a missing candidate, a writer outage and an overnight retry with a late demonstration (R3-cod3-01, R3-cod1-16). Any owner re-scope is a separate CELL-DEC record (§55.5). |
| BD-237 | [e2e] M2 acceptance suite | test | WP-30 | BD-042, BD-097, BD-185, BD-191, BD-193, BD-194, BD-197, BD-201, BD-235 | Write the M2 GATE-COUP-03 result under §52.3 with detailed logging. At decomposition register direct edges to the active fixture producers. Use isolated cut outcomes to exercise GATE-PROG-01 and GATE-DLV-02. | BD-204 consumes the suite result. The suite binds the candidate's input witnesses and tests receipt writing on the isolated log. |

#### M3 · Physics for the first eligible public systems

| Bead | Title | Type | WP | Depends on | Acceptance [TARGET] | Notes |
|---|---|---|---|---|---|---|
| BD-205 | frankensim leaves admitted (GATE-FSIM-LEAF-01..03): `fpline-thermo`, `-evidence` and `-numerics` (with an unsymmetric LU); GATE-DET-01 solver scope | epic | WP-24 | BD-204, BD-170 | Every leaf closure is free of asupersync, fs-exec and out-of-repo paths; adapter goldens reproduce bit for bit or within tolerance; KA-HOOP-05: compare the lifted law against §22.3's full-precision Paris closed form within 10⁻⁶ relative | Record the §24.3 unpurged inventory verification for KA-BLOW-01 (§55.6), with the estimate off on failure. D-28: the M1 spike (BD-170) informs the M3 design freeze. KILL-LEAF governs fallbacks. fs-sparse is symmetric-only, hence the local LU (upstream ask P06). |
| BD-206 | GATE-EOS-NIST passes for GERG-2008 and AGA-8 DETAIL; the `fs-gerg` donation PR is opened | epic | WP-22 | BD-169, BD-204 | As §52.3: for both models, relative error ≤ 1×10⁻⁸ at every published nonzero comparison point, with exact-zero oracle values checked explicitly under a convention recorded before the run; KA-FLU-08's law-admission matrix by fluid family and measurand (AM-46; the liquid leg `cond:OPEN-FLU-3`); KA-FLU-05 by the component method only, never an EOS-derived heating value (AM-47); KA-BLOW-03's component-inventory cases at nonunit Z_b (P-11) | D-18: both land by the first energy, measurement or loss claim (FINAL D-18; OPEN-FLU-1, resolved by D-18). |
| BD-207 | fs-matdb card tranches T1 (API 5L, coatings, soils) and T2 (k_ij); the pack lift (INT-FSIM-PACK-01); GATE-FLU-CARDS-01; the donation PR | epic | WP-23 | BD-205 | Same card rev and semantics version give the upstream pack BLAKE3; every card reproduces its source and carries a licence row; the required first-consumer fixtures pass; KA-FLU-06's parameter-card schemas refuse every cross-family offer (P-09) | Cards are TSV in the upstream schema (E024). Try `cargo install --git` of frankensim's xtask before lifting the 10.6k-line compiler (MOR C105). |
| BD-208 | Alignment LRS and compile-to-graph with `fpline-crs`; GATE-LRS-META; GATE-NET-RECON-01 on Viking and Alliance | epic | WP-24 | BD-204, BD-072 | Split, reorder and re-station leave QoIs unchanged within 10⁻⁹ relative (bitwise is the design target); NPMS county miles within ±0.5 mi or `conflicted`; the fit changes only `ReconstructedGeometry` under OPEN-NET-5's error model, and restationing alone leaves every county length unchanged (P-20) | D-17. GATE-NET-RECON-01 runs on the D-14 slots (OPEN-DLV-3). |
| BD-209 | SYS-HYD-1: the pinned 26-node Y-network (3 clamped stations) and D-19's pinned scale fixture (≥ 100 nodes, ≥ 8 active clamped stations); GATE-PHYS-VER, GATE-PHYS-ADEQ, the D-15 step contract, KA-HYD-01..05 | epic | WP-24 | BD-205, BD-206, BD-208 | Observed order ≥ 0.95 of design order; mass ≤ 10⁻¹² relative; intraday θ ∈ [0.50, 0.55] with step ≤ 30 min meeting ≤ 1% daily linepack swing, ≤ 0.05 MPa minimum delivery pressure and ≤ 1% shaft energy against a ≤ 1-min reference; trips use event-aligned substepping; inside GATE-PHYS-VER, the signed-dissipation friction law (P-03), KA-HYD-07's storage contract with its numerics leg KA-SUB-16 (A-02), KA-SUB-17's unit-invariant stopping decisions (A-03) and KA-HYD-09's envelope records and unclamped excursions (P-02) | No US interstate pipeline publishes the two-sided flows and withheld pressures real hydraulic calibration needs (D-14). OPEN-HYD-6 (OPEN-017 in §54.2) governs GasLib cases and publication of named derivatives. M3 runs on the two manufactured fixtures while it is open. |
| BD-210 | GATE-PHYS-THRU (D-19) and GATE-PHYS-LONGSTEP | epic | WP-24 | BD-209 | As §52.3: ≥ 219,150 simulated days per wall-hour on one core (≤ 60 s per unbroken 10-year episode) on SYS-HYD-1 and the pinned scale fixture (≥ 100 nodes, ≥ 8 active clamped stations), with build, hardware, steps, rejections, solver-only and end-to-end times; LONGSTEP's end-of-day linepack ≤ 1%, step-end pressure ≤ 0.05 MPa and daily shaft energy ≤ 1% on pinned event-free fixtures | B7's D-19 supersedes the 10⁵ figure and ASSEMBLY's OPEN-HYD-1 amendment (OPEN-DLV-9). The workloads are not SYS-GAS-2/-1 (ASSEMBLY, after P5). |
| BD-211 | SYS-GAS-2 Viking (provisional) annual fuel-discrimination and daily-forecast lanes: the five-null battery (KILL-PHYS-NULL, GATE-SYS-01 rule 2) on the frozen CER Emerson I series | epic | WP-24 | BD-209, BD-123 | As §52.3: N0, N1, N2, N3a and N3b each fail in ≥ 2 of 3 frozen annual holdouts, and the candidate passes ≥ 2 and beats the best null by its margin, else no fuel or energy fidelity is credited; energy parity waits for OPEN-VIKING-HEAT. M3 needs the lane's recorded status (pass, fail, provisional or refused), not a pass. KILL-PHYS-NULL judges level claims only; a fuel-response or dispatch claim needs an `InterventionQualification` (AM-37) | D-10 and D-14 (B7). GATE-HYD-T6 retargets B5 T-6 to provisional Viking under §52.5 C-07 and counts only with KILL-PHYS-NULL (§13.19). The GTN result is archival. If Viking fails the heat test, OPEN-SYS-GAS-2-FALLBACK applies. |
| BD-212 | Keystone L1 hydraulics, batch tracking, transmix and the L2 event lane; GATE-LIQ, GATE-LIQ-02, KA-MEAS-04 and KA-SUB-06 | epic | WP-25 | BD-205, BD-161 | Parcel amount exact on each declared basis; MoC within 0.5% of Joukowsky; Δt > Δx/a refuses; batch arrival compared under plug flow and dispersion with errors reported; KA-SUB-06 matches the pinned SOR/86-131 s. 38 text on the SI and Imperial fixtures; a per-pipe Courant number above 1 refuses (P-04); KA-HYD-08's liquid reversal cases, GATE-LIQ-EVENT-01's L2 event-window cases (P-05) and KA-BLOW-04's liquid release ledger (P-12) pass as §52.3 states | D-16. |
| BD-213 | Gym physics episodes: Linepack in the world engine, scored apart from commercial tiers; GATE-GYM-PARITY-01, GATE-GYM-THRU-01 and GATE-GYM-MEMO-01 (IW-15, conditional) | epic | WP-21 | BD-210, BD-211, BD-212 | GATE-GYM-PARITY-01 (class `record`): use §31.8 and §52.3's per-series disposition and observed-grain claim rule, including the unfilled SYS-GAS-2 branch without blocking M3; every tier meets its throughput target with ≥ 2× headroom; memoization on and off give byte-identical C0 columns, C1 trajectories, observations, exceptions and conduct evidence on paired event-timing and configuration cases, or it stays off; GATE-EOS-TABLE-01 passes before any tabulated-world episode scores a LAUF, energy or measurement quantity (P-06) | Tiers R and L keep fitted physics; physics episodes are scored separately (OPEN-GYM-4). Episodes that score natural-gas LAUF, energy or measurement use GERG-based truth under §13.17; a tabulated world needs GATE-EOS-TABLE-01 and non-gas custody uses its admitted law (§12.4; AM-46). The memo cache lives only inside `fpline-scored`. |
| BD-214 | The FA bridge: certified evaluation episodes; GATE-FA-02 and -03 | epic | WP-18 | BD-197, BD-145, BD-196 | Shadow and FA agree on 50 sampled episodes per FA pin bump; a 10-year certified RegCo episode stays within 2,500 entries and 1 hour. Base M3 (class `record`) records the qualified subprocess pin and results, or NOT-RUN with the failed or unavailable admission prerequisite and the shadow-books disposition; INT-FA-PL-001 governs subprocess admission independently of host asupersync alignment, and a certified episode requires its own passing evidence | The 2,500-entry cap rests on debug-build constants [HYP] until a release-build fit (MOR C010; OPEN-SUB-10). FA's alignment has no date, so neither M3 nor M4 (BD-220) may wait on it. |
| BD-215 | GATE-DLV-03: the M3 acceptance record | epic | WP-30 | BD-206, BD-207, BD-210, BD-211, BD-212, BD-213, BD-214 | Every M3 row in §55.6 meets its acceptance class (`fpline gate check --milestone M3`; §51.10) | M3 is the first milestone that may depend on frankensim leaves and the FA bridge. A failed KILL-PHYS-NULL leaves fitted physics in place and blocks no commercial work. |

#### M4 · Contracts, capital, the investor channel and gym v2

| Bead | Title | Type | WP | Depends on | Acceptance [TARGET] | Notes |
|---|---|---|---|---|---|---|
| BD-216 | Full 549B ladder, recontracting and attrition from the `RightSpellPanel` (P6 §49.7), never raw row differences, contract NAV; GATE-CAP-01 and -03; GATE-MKT-02 | epic | WP-27 | BD-215, BD-141, BD-164 | GATE-CAP-01: ≥ 70% of ≥ 10 ladders within ±1.5 years of parent disclosures; the 549B-only ladder is killed if more than 50% differ by more than 3 years unexplained. Recontracting and attrition are fitted on right spells, never on id changes: KA-DATA-12's dispositions, right-level concentration counting each entitlement once, and the naive new-id rule reported beside them as a negative control (C-15) | Under the OPEN-DATA-KEY default, key-only inputs are `refused`; an EBB Index of Customers enters only if collection is approved (F-B5-08). Renewal calibration needs shipper identity (OPEN-CAP-3). |
| BD-217 | SYS-GAS-1 Alliance: rich-gas energy claims with GERG-2008 and composition data; steady-nodal coupling for branched recontracting, expansion sizing and 192.933(a) derate campaigns | epic | WP-24 | BD-215, BD-206 | Energy claims admitted only after GATE-EOS-NIST (GATE-MEAS-05); a spatial pressure violation (4.934 → 2.952 MPa at 300 kg/s against a 4.50 MPa floor) can no longer pass as feasible | D-15 (B7) commercial coupling. Alliance is excluded from station-fuel discrimination because N0 and N1 each pass 7/7 stations in all four holdouts (D-14). |
| BD-218 | Gym v2 with capital: `xop_`, `rgc_`, `cpg_`, `aqc_`, `igp_` and `abn_`; KA-CAPX-01..03; GATE-CAPX-01 and -02; GATE-OSN-REGIME; KILL-OSN-MULT; GATE-TRF-05; `TRK-CAPEX-01` | epic | WP-27 | BD-215, BD-216 | Every regime transition carries a cited date and hazards are intervals under the registered inception-cohort rule (GATE-OSN-REGIME); KILL-OSN-MULT compares the brownfield cohort's ratio of in-scope totals against 8× (§27.5, §52.3); GATE-TRF-05 and the deterministic WF-03 floor/funding/`rcl_` fixture pass with GEN unqualified (contending with FID and a sourced pending recovery, KILL-HOOP-1 holding); KA-FA-07's ARO states and KA-CAPX-04 to -07 (realized build multiples, fixed-cohort value, acquisition policy, the regime-cohort estimator) pass as §52.3 states; a capital candidate that could move prices carries the `PriceTaker` scope limitation (C-22) | D-42 as amended by AM-50. Expansion value is reported as contracted, conditional contracted and forecast uncontracted components; only executed rights enter backlog or financing coverage, and forecast value is never presented as contracted (INV-TRF-05 = INV-CAP-08; C-12; FPLINE-REF-288 narrowed). BD-219's GEN gates attach only to elective integrity ranking claims. |
| BD-219 | The integrity generator and hazard integral: GATE-HOOP-GEN-01 and -02, GATE-HOOP-HAZ-01 (alias GATE-GYM-HAZ-01); `TRK-INTEG-01`; the `fs-pipe-corrosion` donation PR | epic | WP-26 | BD-215, BD-167 | As §55.7: GEN-01 puts each Part F rate (0.247, 0.138, 0.0031 per tool-mile) within ±30% and the 0.83 median within ±0.05 after ≤ 2 rounds; GEN-02 needs a frozen claim roster of ≥ 5 floor-preserving elective policies in ≥ 3 qualified families with every family pair's smallest compatible Kendall τ ≥ 0.6; a pair whose largest compatible τ is < 0.2 withdraws ranks from every channel, and anything else withholds (R1 AM-12); GEN-01 publishes its compatible latent × policy set and the decision gain must hold in the independent-family holdout and throughout the preregistered compatible set under §21.12’s certificate rule (AM-49); GATE-PIG-01's feature matching, KA-PIG-02's independent-trial tables, KA-PIG-06, KA-HOOP-07 and KA-HOOP-08 pass as §52.3 states (P-15, P-16, P-17) | D-25 and D-33 (B7). GEN-01 is calibrated jointly with a scripted national-practice operator (OPEN-SAFE-1). |
| BD-220 | The investor channel and walls: KA-FA-06, Stamp SEC renderers, GATE-WALL-01 over OrgSpec (IW-04) | epic | WP-27 | BD-216, BD-214, BD-157 | 0 leaks over 10⁴ adversarial cross-function query pairs, counts and timings included; a public issuer's DCF and Adjusted EBITDA reproduce from its own reconciliation lines | H-B5-6 survives as Ratebase's M4 delivery channel. Side channels through memos, counts and latencies are walls too (FPLINE-REF-301). |
| BD-221 | The validity coefficient (T8, GATE-GYM-VALIDITY-01) and GATE-GYM-EPOCH-01; `TRK-SCHED-01` ranked | epic | WP-21 | BD-213, BD-193 | After ≥ 6 months of counted prospective registrations on matched forecast families: ρ ≥ 0.5 over ≥ 8 claim-roster candidate agents (R1 AM-04) and the preregistered confidence procedure's lower bound above 0, else no transfer wording anywhere; nowcasts never count; each matched family registers one `ObservationOperator` applied to both lanes (AM-45); a `TRK-SCHED-01` fuel-response claim carries an `InterventionQualification` from BD-242 and BD-246, else it is not published | D-26 (B7 F64, F67). ρ caps every transfer sentence. |
| BD-222 | Scoped modules: Cushion and Cryo (GATE-STOR-01, GATE-CRYO-01), the LDS environment (GATE-HOOP-LDS-01), the Blowdown gym and Cushion's `OB-UNGS-BRA` clock (§20.2, §39.7) | epic | WP-27 | BD-215, BD-217 | As §52.3: GATE-STOR-01 public parity and GATE-STOR-02 public aggregates by observable scope (P-19), with field working gas `not_observable{withheld}`; KA-STOR-03's fidelity-ladder cases (P-24); GATE-HOOP-LDS-01's precision-capped, joint intervals for both final-volume-bin observables (§23.14) (AM-48) and KA-CON-03's oracles in the LDS environment; KA-CAP-06's gathering make-up lots as vintaged claims (C-09); plant balances close | D-39 item 8, and D-42 as amended by AM-50: commodity optionality enters owner value through G&P, intrastate and market-based-storage modules, and on interstate open-access service only through an authorized negotiated formula's payoff (C-01). |
| BD-242 | R2T energy transient, compressor action response and the gym's envelope fault families: KA-HYD-06, GATE-CMP-RESP-01, KA-HYD-09 (M4 leg) | epic | WP-24 | BD-215, BD-209, BD-213 | As §52.3: energy datum invariance on a sloping R2T transient (P-01); compressor action response on the gym's synthetic oracle, with two maps of equal station fuel and different action derivatives told apart (P-07); stuck-open-regulator and failed-relief fault families solved unclamped with one `EnvelopeExcursion` each (P-02) | P3a §13.19's M4 rows. Real-system response evidence waits for OPEN-HYD-8 and OPEN-OPERATOR-SHADOW. |
| BD-223 | GATE-DLV-04: the M4 acceptance record | epic | WP-30 | BD-216, BD-217, BD-218, BD-219, BD-220, BD-221, BD-222, BD-242 | Every M4 row in §55.7 meets its acceptance class (`fpline gate check --milestone M4`; §51.10); at M4 decomposition add producer child beads for GATE-WF-01 (new branches), GATE-ROBOT-02, GATE-CEO-PLAY-01 (`record`) and GATE-WORK-01 (packet stage, `record`) as dependencies, with GATE-GATE-01 verifying that each producer depends on the action and record producers its fixture consumes. Execute §52.3's returned handoffs, including the GATE-ROBOT-02 bound Gym step and same-case WF-02 stages, and require separate selected, authorized/applied and effective evidence for the new WF-05, WF-07 and WF-09 committing branches | The investor channel and more systems enter only as their own gates pass (D-12, B7). Earlier workflow evidence is eligible only for an unchanged scope under §51.10; apply the same decomposition stage mapping to GATE-WF-01 at M3, M5 and M6. |

#### M5 · The capped integrity evidence-state map and the conditional operator lane

| Bead | Title | Type | WP | Depends on | Acceptance [TARGET] | Notes |
|---|---|---|---|---|---|---|
| BD-224 | The capped integrity evidence-state map (D-33, B7) | epic | WP-26 | BD-223, BD-219, BD-199, BD-165 | Every field supports a named decision and shows its denominator and period; no field claims "safe"; no integrity policy ranking without GEN-01, GEN-02 and the constraint-envelope baseline; every regime field passes GATE-REG-01 at its current edition | Site-level engineering of record stays outside the plan through M6. |
| BD-225 | The operator-data lane, only with owner approval (OPEN-OPERATOR-SHADOW) and a signed partner: GATE-OT-01 first; Prover on real meter data; a one-way file drop | epic | WP-28 | BD-223 | GATE-OT-01 passes before any byte arrives; outputs keep every D-02 flag false and stay advisory | Under the default no lane starts. D-35: no inbound path to OT, no credentials. |
| BD-226 | GATE-DLV-05: the M5 acceptance record | epic | WP-30 | BD-224 | Every M5 row in §55.8 meets its acceptance class (§51.10); the public evidence map from BD-224 closes the base scope and the receipt records the partner disposition under `cond:OPEN-OPERATOR-SHADOW` (including approved-but-unsigned and approved-but-failed-OT replay cases) | BD-225 stays outside the milestone closure in every approval state. Partner intake and any separate partner release require the scoped owner approval, a signed partner agreement and BD-225's GATE-OT-01 PASS. Without eligible partner evidence the ops layer stays ModelledUncalibrated (D-35). |

#### M6 · The end-to-end company gym and the read-only API

| Bead | Title | Type | WP | Depends on | Acceptance [TARGET] | Notes |
|---|---|---|---|---|---|---|
| BD-227 | The end-to-end company gym: `TRK-CEO-01` with function-scoped principals under OrgSpec; multi-system campaigns; GATE-CORE-05 at company scale (alias GATE-GYM-WALL-01); GATE-CEO-E2E-01 | epic | WP-29 | BD-226, BD-157 | Campaigns checkpoint and resume across runs; walls hold under the seeded wall-bait battery; `org check` passes at company scale; GATE-CEO-E2E-01 passes (§52.3, §55.9: includes `workflows.toml` and the continuous 12-month company trace with agenda/release-docket WF-01–10 handoffs, role handoff, checkpoint/lost-ACK recovery, carryovers, next-month balances and rate-review right vintages) | D-22. GATE-GYM-HUMAN-01 does not run under the OPEN-GYM-HUMANS default (none). GATE-CEO-E2E-01 is the only M6 gate that checks the deliverable does what M6 says; rank approval (BD-228) is separate from it. |
| BD-228 | KILL-RLPIPE under the D-21 confirmation budget | epic | WP-29 | BD-227 | Use §55.9's publication record, applying the comparison and conduct rules in §34.5 and the release and budget rules in §33.6 | D-21 (B7 F62, F66, F69) supersedes P4's point-G form (OPEN-DLV-5). Ranks go to the private release channel (OPEN-LEADERBOARD). Publication only: no milestone closure contains this bead. |
| BD-229 | The read-only workbench API (OPEN-SUB-12), private by default, and the KILL-LIVE-CR static check | epic | WP-29 | BD-227 | §55.9's API read script passes; no write path; envelopes generated from the verb registry; any path from a model crate to a control-room surface blocks release | D-04: no live output reaches a controller through M6. OPEN-ADVISORY-LIABILITY's default keeps the API inside the project. |
| BD-230 | Donations merged and lifts retired: `fs-gerg`, `fs-gasnet`, `fs-pipe-corrosion`, the card tranches | epic | WP-23 | BD-226, BD-206, BD-207, BD-219 | Each merged donation adds an FD-FSIM-00 row and retires its local copy in the same bump; unmerged donations after 90 days follow KILL-DONATE | Deleting local code needs the owner's explicit approval under the workspace rules. |
| BD-231 | GATE-DLV-06: the M6 acceptance record | epic | WP-30 | BD-227, BD-229, BD-230 | Every M6 row in §55.9 other than BD-228's publication lane meets its acceptance class (`fpline gate check --milestone M6`; §51.10), GATE-CEO-E2E-01 and the read-only API as `pass` | It closes the 36-month ladder. BD-228 is the publication lane, outside this closure; leaderboards stay private and outside acceptance, and there is no actuation (D-04, D-12). |

#### M3 · Program lane (WP-31; outside every GATE-DLV closure, §55.12)

| Bead | Title | Type | WP | Depends on | Acceptance [TARGET] | Notes |
|---|---|---|---|---|---|---|
| BD-244 | X-01 semantic specification compiler, first slice: `ClosePolicy`, `TimeBasis` transforms, negotiated-rate legality and exploit-defense predicates; GATE-SPEC-01 and KILL-SPEC | epic | WP-31 | BD-009, BD-139, BD-143, BD-189, BD-176 | GATE-SPEC-01: each §42.6 seeded error reported as a semantic mismatch naming its owning object, with the dependency receipt; each family still passes its independent oracle | P5 §42.6. KILL-SPEC retires the program to validators only, by ADR (OPEN-SUB-16). Until it qualifies, the hand-authored registries and `plan_lint` remain the checks. |
| BD-246 | X-02 causal response laboratory: `InterventionQualification` records on the synthetic oracle and the two-station first fixture; GATE-GYM-RESPONSE-01 (synthetic stage) | epic | WP-31 | BD-213, BD-133 | GATE-GYM-RESPONSE-01's qualification fixtures pass on the synthetic oracle: the indistinguishable-annual-fuel pair is first reported unresolved, and one authorized perturbation day resolves it; a level-matching model with reversed gradients fails | P4 §34.9. BD-263 runs the experiment planner at M4–M5 after GATE-CORE-20. Real scope waits for OPEN-GYM-17 and OPEN-OPERATOR-SHADOW. Withdrawn when its oracle fails an independent recheck. |
| BD-247 | X-03 stage 1 (E-17): decision-sufficiency certificates over registered finite world sets; GATE-CORE-20 | epic | WP-31 | BD-198, BD-133 | GATE-CORE-20's battery: a certificate issued for an unidentified cause with an invariant best action; the unresolved set returned for opposite best actions; revocation on an added adverse world; zero certificates surviving a planted reversing world | P2 §10.6. Withdrawn, leaving flip margins and VOI only, if a certificate survives a planted reversing world (OPEN-CORE-17, -18). |

#### M4 · Program lane (WP-31; outside every GATE-DLV closure, §55.12)

| Bead | Title | Type | WP | Depends on | Acceptance [TARGET] | Notes |
|---|---|---|---|---|---|---|
| BD-245 | X-01 generation phase: Appendix G.1's requirement map from the registries, and Appendix E and J as generated views | epic | WP-31 | BD-244, BD-243 | Each generated view matches its owner with zero drift. Run the Appendix G.1 seeded regressions against the owners' checks; each seeded defect is reported with the owning object (A-09, P-03) | P0 §0.9 item 4; P5 §42.6 (M4–M6). |
| BD-248 | P-23 physical experiment-design compiler; GATE-MEAS-DESIGN-01 (gym) | epic | WP-31 | BD-198, BD-209, BD-218, BD-247 | GATE-MEAS-DESIGN-01 as §52.3 states: identical months leave rank 1 and one anchor on the missing direction restores rank 2 | P3a §14.19. A question class on which the gate fails retires to diagnostic output (OPEN-MEAS-5). |
| BD-249 | X-04 coupled market-and-physics tier: `MarketClearing` on the two-source, two-market, one-link fixture; GATE-MKT-03 | epic | WP-31 | BD-216, BD-193, BD-209 | GATE-MKT-03 as §52.3 states, class `cond:OPEN-MKT-3` | P3b §15.3.5. On failure `MarketClearing` is withheld and capital claims stay price-taker with a sensitivity. BD-261 couples compression and linepack at M6. Refining, LNG and gas–electric coupling are post-M6 frontier. |
| BD-250 | E-18 advisory evaluation track: the `avt_` registration and GATE-GYM-ADVISE-01 on synthetic reviewers | epic | WP-31 | BD-149, BD-221 | GATE-GYM-ADVISE-01 as §52.3 states | P4 §36.8. Trials with human participants wait for OPEN-GYM-15 and OPEN-005; operational outcomes at an operator are post-M6 frontier. |
| BD-251 | X-05 operator-hosted validation packs: the `vpk_` format, verbs and GATE-DATA-10 on synthetic data | epic | WP-31 | BD-213, BD-050 | GATE-DATA-10 as §52.3 states | P6 §50.11. Retired if GATE-DATA-10 fails at M4 and again after one revision; BD-262 carries the first partner run no earlier than M5 (`cond:OPEN-OPERATOR-SHADOW`; OPEN-DATA-11); cross-operator families post-M6. |
| BD-252 | X-06 release-and-response engine: one release trajectory for LDS, Hoop, the Blowdown balance cell and Tailboard; GATE-BLOW-03 | epic | WP-31 | BD-222, BD-219, BD-212 | GATE-BLOW-03 as §52.3 states | P3c §24.9. Retires for a scenario class on a ledger or consumer-agreement failure after two rounds (OPEN-EMIS-5). |
| BD-258 | C-21 legal propositions, full lineage: every legal refusal with its lineage, and the glossary, Appendix J and gate renders generated; GATE-TRF-06 (M4 stage) | epic | WP-31 | BD-189, BD-165 | GATE-TRF-06's three checks on the full refusal set | P3b §19.9. Retired to a hand table with a CI drift check if a quarter's source-change reviews cannot close within one milestone (OPEN-TRF-4). |

#### M5 · Program lane (WP-31; outside every GATE-DLV closure, §55.12)

| Bead | Title | Type | WP | Depends on | Acceptance [TARGET] | Notes |
|---|---|---|---|---|---|---|
| BD-254 | X-03 stage 2 and E-19: the WorldChallenge service (`wcx_`) and adversarial world search; GATE-GYM-CHALLENGE-01 and GATE-CORE-21 | epic | WP-31 | BD-247, BD-246 | GATE-GYM-CHALLENGE-01 and GATE-CORE-21 as §52.3 state | P4 §31.9; P2 §10.6. The §34.9 discovery-lane pilot at M4 certifies nothing. Withdrawn on a constraint violation or an excess miss rate (OPEN-CORE-17; OPEN-GYM-16). |
| BD-257 | X-08 first medium pack: the single-phase liquid product lane; GATE-MEDIUM-LIQ-01 | epic | WP-31 | BD-212, BD-206, BD-218 | GATE-MEDIUM-LIQ-01 as §52.3 states, with the repurposing comparison on synthetic company worlds | P1 §1.10 (OPENs THESIS-4, FLU-6). KILL-MEDIUM withdraws the pack; no M5 acceptance depends on it. |
| BD-262 | X-05 first operator-hosted partner pack run, class `cond:OPEN-OPERATOR-SHADOW` | epic | WP-31 | BD-251, BD-225 | With OPEN-DATA-11, a signed partner and GATE-OT-01, verify the `pack_run` receipt, coverage statement and controlled release under §50.11. The consuming gate decides what the released result qualifies | P6 §50.11. At M5 at the earliest; dormant under the default. No delivery acceptance depends on it. |
| BD-263 | X-02 decision-focused experiment planner on the synthetic response fixture | epic | WP-31 | BD-246, BD-247, BD-248 | Run §34.9's planner on the two-station fixture using Manifold VOI and the certificate's unresolved action set. A measurement that cannot change the decision has no decision value. Record the planned observation and the measured reduction in the action set | P4 §34.9. M4–M5 program; retire after two releases without shrinking the action set. Real-scope stages stay in the frontier. |

#### M6 · Program lane (WP-31; outside every GATE-DLV closure, §55.12)

| Bead | Title | Type | WP | Depends on | Acceptance [TARGET] | Notes |
|---|---|---|---|---|---|---|
| BD-253 | X-06 rare-event severity in the gym: importance sampling or splitting; GATE-HOOP-SEV-01 | epic | WP-31 | BD-252, BD-219, BD-234 | GATE-HOOP-SEV-01 as §52.3 states, after GATE-GYM-STATREV-01's review of it (OPEN-SAFE-14 default) | P3c §24.9. Gated separately from GATE-BLOW-03; never enters D-25's score, a rank or G; without its gate it waits in the frontier lane. |
| BD-255 | P-24 upper storage and processing rungs: S2 reservoir and R2 process curves; GATE-STOR-03 on an admitted field dataset | epic | WP-31 | BD-222 | S2 reproduces three fields' public maximum deliverability and base gas per storage type within budget; R2 reproduces one public plant's NGL yields within its band; GATE-STOR-03 only where an admitted dataset exists | P3b §20.2–§20.5. S2 or R2 withheld per type on failure, claims stay at S1 or R1 (OPEN-STOR-3, OPEN-CRYO-2); S3 and R3 are post-M6 frontier with `MarketClearing`. |
| BD-256 | X-07 contract-design and acquisition laboratory: L1 rate-form menu and L2 acquisition extension; GATE-CAPX-03, -04 and KILL-CAPX-LAB | epic | WP-31 | BD-218, BD-189, BD-140, BD-222 | GATE-CAPX-03 and -04 as §52.3 state; L1 reads the C-01, C-04, C-05, C-09 and C-21 records (BD-189, BD-140, BD-185, BD-222, BD-165) | P3d §27.14. KILL-CAPX-LAB: invented surplus withdraws outputs; a menu that changes no ranking or split retires the lab to valuation only (OPEN-CAPX-8, -9). L3 term search is post-M6 frontier and waits for the qualified X-04 tier (BD-261). |
| BD-261 | X-04 market clearing with certified compression and linepack envelopes | epic | WP-31 | BD-249, BD-242, BD-216 | Re-run GATE-MKT-03's independent clearing and price-taker impact checks with §15.3.5's certified deliverability envelopes in the alternatives' physical and legal scopes | P3b §15.9. M6 program. Withhold the coupled tier on failure and keep the scoped price-taker sensitivity. Suite coupling is post-M6 frontier. |

#### Post-M6 frontier lane (WP-31; outside every GATE-DLV closure; the check assigns these beads to M6)

| Bead | Title | Type | WP | Depends on | Acceptance [TARGET] | Notes |
|---|---|---|---|---|---|---|
| BD-259 | X-08 bounded hydrogen-blend study, gym-only; GATE-MEDIUM-H2-01 | epic | WP-31 | BD-206, BD-218 | GATE-MEDIUM-H2-01 as §52.3 states, inside a qualified composition range | P1 §1.10. M6 at the earliest; it waits for OPEN-FLU-6's range and OPEN-THESIS-4. KILL-MEDIUM applies. |
| BD-260 | X-08 CO₂ pack; GATE-MEDIUM-CO2-01 | epic | WP-31 | BD-206, BD-218 | GATE-MEDIUM-CO2-01 as §52.3 states | P1 §1.10. KILL-MEDIUM applies; nothing in M0–M6 depends on it. |

### 57.6 Bead scheduling, package coordination and import checks

**Scheduling [DESIGN; L7-02].** The bead DAG in `.beads/` is the scheduling authority. At each cut, verify
acyclicity of the bead DAG and recompute its delivery closures against the firewall below. For package
coordination, project resolved blocking edges onto (work package, milestone) slices, excluding same-package
edges and edges into or out of WP-30. Report the cyclic strongly connected components using §56.1's group
membership format. Preserve justified blocking edges and review their individual handoffs before changing
an edge or partition.

**R7 review snapshot [FACT; 2026-11-29; BDF7-06].** The reviewed export has 355 beads, 1,404 resolved blocking
edges and zero cyclic beads. The projection has 60 slices, 224 distinct edges and the three coordination groups
listed in §56.1. The M0 WP-11/WP-12 handoffs are visible at BD-082 → BD-083 and BD-085 → BD-074. The M1
WP-02/WP-19 handoffs are visible at BD-312 → BD-149 and BD-152 → BD-312. The M2 WP-20/WP-21 handoffs are visible
at BD-188 → BD-185 and BD-356 → BD-188.

**Import baseline** [planning quickie, single run]. These figures describe the original conversion of §57.3–§57.5. Closure counts are the distinct transitive prerequisites, excluding the acceptance bead itself. Recompute membership on the live tracker after conversion.

- **Beads.** 263 in total:
  - M0: 114 (88 tasks, 25 tests, 1 epic);
  - M1: 78 (45 tasks, 32 tests, 1 epic);
  - M2: 23 (20 epics, the BD-234 review and BD-235 GATE-PROG-01 tasks, and the BD-237 M2 acceptance-suite test);
  - epics: M3 14, M4 16, M5 7, M6 11. Of these, 20 are the program lane (BD-244 to BD-263: M3 3, M4 7, M5 4,
    M6 4, and 2 in the post-M6 frontier lane, which the check counts with M6).
- **Tests.** There are 58 test beads: 19 known-answer, 15 fault and mutation, 10 end-to-end, 6 unit, 5 metamorphic,
  and 3 untagged gate suites.
- **Edges.** The rows hold 697 dependency edges and no unknown references. §57.7 rule 9 adds 57 BD-042 edges at
  import (754 in total), which leave the longest chain at 44 and BD-107's depth at 22 (rerun in round 5,
  `planning/review/R1-sync-sims/dag_check.py`).
- **Acyclicity.** Kahn's algorithm consumes all 263 beads, with and without rule 9's edges, so there are 0 cycles,
  and the only root is BD-001. Every edge points to a lower id except BD-030 → BD-038, BD-030 → BD-051, BD-030 →
  BD-058, BD-030 → BD-063, BD-050 → BD-232, BD-107 → BD-236, BD-107 → BD-238, BD-107 → BD-239, BD-107 → BD-240,
  BD-111 → BD-152, BD-152 → BD-157, BD-184 → BD-233, BD-184 → BD-241, BD-202 → BD-234, BD-204 → BD-234,
  BD-204 → BD-235, BD-204 → BD-237 and BD-223 → BD-242. Beads
  added later can likewise be depended on by lower ids, so the importer orders by Kahn's algorithm, not by table
  order.
- **Longest chain.** One 44-bead witness from the checker is BD-001 → BD-002 → BD-003 → BD-007 → BD-008 →
  BD-012 → BD-013 → BD-017 → BD-020 → BD-044 → BD-045 → BD-046 → BD-050 → BD-054 → BD-055 → BD-074 →
  BD-079 → BD-089 → BD-126 → BD-142 → BD-171 → BD-172 → BD-177 → BD-185 → BD-186 → BD-187 → BD-190 →
  BD-191 → BD-202 → BD-203 → BD-204 → BD-208 → BD-209 → BD-211 → BD-213 → BD-215 → BD-217 → BD-222 →
  BD-223 → BD-224 → BD-226 → BD-227 → BD-229 → BD-231.
- **Firewall.** The dependency closures of BD-107 (104 beads), BD-184 (181) and BD-204 (203) contain no bead in WP-06
  (EBB), WP-18 (FA) or WP-28 (operator data), no BD-056 (the data.ferc.gov key client), no BD-067 (the owner-waiting
  posture request), no BD-170 (the leaf spike) and no bead from M3 or later. The closures of BD-215 (218), BD-223
  (227), BD-226 (229) and BD-231 (233) contain no WP-06 or WP-28 bead, BD-056 or BD-067, and each contains exactly BD-145, BD-196 and
  BD-214 from WP-18. BD-214's class `record` path allows NOT-RUN with the shadow-books disposition when FA is unavailable. This is §55.10's firewall, checked mechanically.
- **Round-5 closures** (`planning/review/R5-sims/P7/closure_checks.py`). The closure of BD-240, the Ratebase release
  receipt (GATE-RB-05), has 68 beads and contains neither BD-090 (the shadow executor) nor BD-142 (the books), and no
  WP-17, WP-18 or WP-19 bead. BD-090 is outside BD-107's closure and inside BD-184's (KA-FA-01, -02 and -04 are M0
  optional and M1 required; §52.5 C-39). None of the 20 program- and frontier-lane beads (BD-244 to BD-263, WP-31) lies in any GATE-DLV closure.
- **Historical package graph [FACT; 2026-11-28].** The pre-polish table's package-slice projection had 59 slices
  and 167 edges and was acyclic. No slice depended on WP-31 (`planning/review/R5-sims/P7/package_graph.py`).

**Original import checks [TARGET; 2026-11-28 baseline].** Once the rows are in the tracker:

1. Run `bv --robot-insights`. Its Cycles list must be empty.
2. Confirm the counts: 263 issues, 754 dependency edges (rule 9's included) and a single root.
3. Recompute the seven acceptance closures and confirm that they still meet the rules above.
4. Resolve every id in every row (gate, §D under §0.8, F-, MOR C-, E-, B-pass id, P-draft line) to a file in the
   repository, and populate §57.1's closed context pack. An id that resolves only to a session workspace outside the
   repository (for example `~/brennerbot_sessions/`), an unresolved required selector, a placeholder with no owning
   producer, or a fixture that cannot be anchored to a repository artifact or a pinned source fails the import until
   remedied (copied, pinned by digest under `planning/evidence/`, or given an owning producer).

The generator must refuse any row whose Depends on cites an unknown id or would close a cycle. A failed check blocks
the import; it is never patched by hand in the tracker.

**Conversion record [FACT; 2026-11-28].** `planning/tools/beads_import.py` imported these rows into `br` (prefix
`fpl`).
- **Checks 1 and 2.** 263 issues, 754 edges, no cycles and a single root, BD-001. `bv --robot-insights` reports
  no cycles.
- **Check 4.** It is covered for gate, KA, KILL and OPEN ids by `planning/tools/beads_check.py`. The other id
  classes are still to do.
- **After the import,** the enrichment and polishing rounds own decomposition and test coverage
  (`planning/beads/README.md`). The tracker, not this table, is then the live task graph, and a polishing change to
  the plan's facts goes back into the plan's next review round.
- **Round 6.** The bead actions are in `planning/review/R6-bead-actions-*.md`.
- **Round 7.** The PR3 handoff is in `planning/review/R7-bead-actions.md`.

### 57.7 Bead rules

1. **Evidence to close.** A bead closes only with cited evidence: a gate record, or a test-log digest under §57.2.
   Generic reasons ("done", "implemented", "works") are refused.
2. **Blockers.** No bead closes over an open blocker. A dependency is removed only with a recorded reason, never just
   to unblock work.
3. **Tests come with the work.** Every task bead ships its unit tests and an end-to-end script with structured logs,
   even where a separate test bead exists. §0.2's seven criteria define "implemented". Where a task's CLI verb ships
   later, its proof is staged: source-to-runner replay against the independent oracles, with BD-092's reader and
   BD-097's witnesses, and then BD-102 and BD-105's candidate replay of the shipped CLI path. A runner trace never
   satisfies the later CLI stage, and no dependency cycle is added (P7 §51.5).
4. **Budgets.** At 80% of a crate's kLOC budget, `check-scope` warns. At 100%, a BUDGET-AMEND ADR raises the budget
   with a reason or splits the crate. At 1.15× of the governing budget, CI blocks (BD-003). An approved amendment
   changes the budget that the ceiling is measured against and never waives the ceiling (P5 §42.4).
5. **Oracles.** Oracles are never edited. A new oracle version is a new fixture, with a capture record and a reviewer
   who is not its author (INV-COUP-02). Under L10-09, retain AM-43's original e12 transcript and attach a versioned
   annotation identifying the seeded Monte Carlo mean and its analytic comparator (P4 §33.7, annotation version 1). Preserve the original
   P-03 oracle and version the corrected transcript with a capture record and an independent reviewer (§13.5,
   Appendix E.1).
6. **Kill gates.** When a kill gate fires, every open bead downstream of it that needs the killed capability freezes
   until the fallback ships. The fallback ships as new beads that cite the gate record, and only that shipment
   receipt satisfies class `kill`. A hard stop (class `pass`) stays open until its own pass rule is met on a new
   eligible run.
7. **Starting early.** A bead may start as soon as its dependencies close and its registered program authorizations
   permit the requested scope. For M3 spending the runner also checks the GATE-PROG-01 owner CELL-DEC decision at
   dispatch; the bounded tracks explicitly outside the ladder follow their own admission rules (§55.10). A milestone
   is accepted only through its GATE-DLV receipt after the preceding milestone's required record (BD-184 waits on
   BD-108, and BD-204 on BD-184).
8. **Dropped beads.** A dropped bead closes as "superseded by BD-nnn" or "won't do", with a reason. It is never
   deleted.
9. **The logging harness comes first.** Every test bead, and every bead whose acceptance says "detailed logging",
   depends on BD-042; the importer adds the edge where a row omits it (57 beads above BD-042), and BD-107 depends on
   BD-042. BD-042 closes on the FMT-TESTLOG-1 sample protocol and its shape fixtures. BD-276 independently
   qualifies the six test beads numbered below it (BD-010, BD-021, BD-030, BD-031, BD-039, BD-040) and sweeps their
   upstream early close evidence, and BD-107 cites the sweep. BD-097 validates every cited log before admission,
   including BD-232, BD-049 to BD-051 and any other early writer outside the sweep (P7 §51.5).

### 57.8 Open items raised by this Part

- **OPEN-DLV-1 (crate first-ship milestones; resolved).** P5 §42.3's re-timing is canonical (ASSEMBLY, after P5): 31
  crates at M0, 24 at M1, 3 at M2, 10 at M3, 7 at M4 and none at M5 or M6, once L2-03 moves `fpline-dealroom` from
  M6 to M4 (round 2; P5's recount). This Part's milestone crate lists match it. BD-090 ships the money-only shadow executor, built in M0 and optional
  there, and required by M1 (FINAL D-30: "By M1, produce an internal money-only outbox/adapter ... An early adapter
  is optional behind the D-12 firewall"; §52.5 C-39).
  `fpline-fa-bridge` has no `fpline-books` edge at any milestone (§42.3); the M2–M3 subprocess bridge carries the neutral money-only intent (§25.15, L6-07). The optional M0
  ledger KAs run in a neutral money-only harness, with shared public test vectors at M1; BD-090 and BD-142 document
  the production boundary and prove the same math with no BD-107 edge. The M1 outbox composes through a neutral
  intent type and an explicit top-layer coordinator under L-1, with no V → K edge (P3d §25.9). BD-090, BD-142,
  BD-196 and BD-214 each name their compatibility boundary and keep optional paths out of early acceptance.
- **OPEN-DLV-2 (crate names; resolved).** REGISTRIES (d) maps every non-P5 name onto the 75 canonical crates,
  `fpline-authz` included. The wording lint is a module of `fpline-registry`, and calibration lives in
  `fpline-harvest::calib`. GATE-NAME-01 (`check-names`, BD-006; M0 record, BD-102) and `plan_lint` in CI (BD-009) enforce the map.
- **OPEN-DLV-3, -4, -5, -9 and -11 (harmonized at assembly).** P7 §52.5 C-18 resolves the GTN routing question.
  GATE-SCHED-03 retains its conditional GTN archive fixture and its complete synthetic fallback under §52.3.
- **OPEN-DLV-6 (CapacityRight sources; resolved by the lead).** The current posted 284.13(c) customer index supplies Form 549B fields without a key at M1 (BD-138). Dataset 34 requires a data.ferc.gov key (§46.3) and BD-056 stays outside the D-12 acceptance firewall.
- **OPEN-DLV-7 (naming in the public packet; default applied).** The reader kit identifies the pipeline, so public
  naming stays an owner decision. Under the D-12 default, acceptance audits the named internal packet, the public
  version is unnamed, and the private reader trial under INV-RB-09 satisfies GATE-PROG-01 (a).
- **OPEN-DLV-8 (P6's harvest schedule).** P6 places `ferc.elibrary` at M1, but KA-RB-01 needs the RM26-6 workpapers
  at M0, so WP-09 fetches only the named accessions and required notice captures in week 1, each by a compliant or
  manual capture with its evidence; watched-docket monitoring is staged from M1 (§56.4). On the EBB, B7 D-13's default (no collection, probes
  included, without owner approval) supersedes MOR C008/C093's "backfill first", which applies
  only after approval. GTN history starts 2015-06-01 (P6, measured).
- **OPEN-DLV-10 (fastmcp pins).** ASSEMBLY says "fastmcp_rust (pins =0.5.0)", which is true of the 0.12.0 release FA
  consumes. P5 FD-FMCP-00 says 0.14.0 pins `=0.6.2`, which is true at HEAD `83e91863`. Neither is on 0.7.0, so WP-18's
  first move waits on an unscheduled fastmcp_rust release. `fpline-mcp` stays a satellite on 0.6.2 either way.
- **OPEN-DLV-12 (gate homes; P7 §54.3; Assembly).** After the round-1 sync, KA-SCHED-06 and KA-SUB-13 sit in BD-160
  and KILL-TRF-ORDER in BD-233. Round 2 gives each early id a producer, named in `gates.toml` and shown in §55:
  - M0: BD-063 (KA-SUB-09, with BD-017), BD-091 (GATE-FILE-05, with BD-019) and BD-084 (KA-MEAS-05's M0 stage,
    with BD-058).
  - M1: BD-131 (KA-MEAS-05's M1 stage, with BD-121), BD-167 (KA-HOOP-06; KA-HOOP-03 retagged M1), BD-168
    (KA-CON-02), BD-166 (KA-BLOW-02 and GATE-BLOW-02), BD-118 (GATE-TRF-01's M1 attempt) and BD-144 (KA-FILE-01).
  - M2: GATE-AGENDA-01, GATE-WF-01 and GATE-CEO-PLAY-01 under BD-201, and GATE-WORK-01 (filing stage) under BD-197, as
    child beads; GATE-PROG-01 in BD-235 (WP-30, depending on BD-097 only, round 3); GATE-FA-01, KILL-FA-SCALE and
    KILL-FA-FIT are triggers under BD-196, outside every M0–M2 closure. KA-MKT-01, KA-SCHED-03, -05,
    GATE-GIRTH-REPRO-01, GATE-GYM-AUDIT-01 and GATE-GYM-BOUND-01 get producers at M2's decomposition round, before M2
    implementation starts.
  - M3–M6 (round 3): KA-SUB-06 in BD-212 (M3); GATE-WF-01 per-milestone stages at M3–M6 decomposition; GATE-ROBOT-02,
    GATE-CEO-PLAY-01 and GATE-WORK-01 (packet stage) as M4 decomposition producer children before BD-223.
  - Round 4: GATE-PLAN-LINT-01 at M0 (BD-009); GATE-RB-01 in independent producer BD-236 (M0); GATE-VERBS-01 M1
    transport stage in BD-183 (consuming BD-113 and BD-114 adapter evidence); M2 GATE-COUP-03 suite in BD-237.
  - Round 5: INT-AS-001's BuildProfile matrix in BD-238 (M0); GATE-RESTORE-01 in BD-239 (M0) and BD-241 (M1);
    GATE-RB-05 in BD-240 (M0, independent of every Ledger, shadow-executor, FA and gym bead; §52.5 C-39); KA-FA-01, -02
    and -04 move from BD-107's closure to BD-184's (BD-090; M0 optional, M1 required); GATE-SPEC-02 in BD-243, not
    an M0 acceptance row; the R2T and compressor-response rows in BD-242 (M4, inside BD-223); GATE-TRF-06's stages
    in BD-165 (M1), BD-189 (M2) and BD-258 (M4, program lane); and the program-lane epics BD-244 to BD-263 (WP-31,
    §55.12), outside every GATE-DLV closure.
- **OPEN-DLV-13 (program-lane sizing; new, round 5).** WP-31 carries no kLOC or agent-day budget. Owner: the lead.
  Each program is sized at the decomposition round after its qualification gate's prerequisites close, and its budget
  enters §56.2 then. Default: until it is sized, no program bead is dispatched ahead of a ladder bead of the same
  milestone (RISK-63).
