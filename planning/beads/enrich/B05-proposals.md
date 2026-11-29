# B05 enrichment proposals

Graph, decomposition and `[DESIGN, proposed at enrichment]` items raised while enriching batch B05 (27 beads).
No dependency was changed and no bead was created, closed or deleted; the polishing rounds act on this file.
Each section below comes from the worker that enriched the named beads and is reproduced unedited.

| Section | Beads | Proposals |
|---|---|---:|
| F1 | BD-109, BD-110, BD-111 | 11 |
| F2 | BD-113, BD-114, BD-115, BD-116 | 18 |
| F3 | BD-117, BD-118, BD-119, BD-120 | 14 |
| F4 | BD-121, BD-122, BD-123 | 16 |
| F5 | BD-112, BD-126, BD-127 | 18 |
| F6 | BD-124, BD-125, BD-233 | 10 |
| F7 | BD-128, BD-129, BD-130, BD-131 | 13 |
| B05main-F8 | BD-132, BD-133, BD-134 | 17 |
| **Total** | 27 beads | **117** |

---

<!-- source: F1 -->

## F1 proposals (BD-109, BD-110, BD-111)

### Graph edges
- **BD-109 (fpl-bd-109-4qe) is missing edges to the owners of its boundary groups.** Its upstream closure (BD-031, BD-042 and their ancestors) lacks BD-026 (fpl-bd-026-r6j, anchors: "retry after anchor advance"), BD-046 (fpl-bd-046-k82, `repair prepare|run`: "head advance after repair review, interrupted repair publication"), BD-111 (fpl-bd-111-0lz, watch enqueue and retry), BD-147 (fpl-bd-147-ckh, agent-exchange journal and resume) and BD-149 (fpl-bd-149-e8u, effect successors on one slot, unauthorized recovery), and BD-110 (fpl-bd-110-wzs, the M1 contexts the gym and books write through). Proposed: add BD-109 → each of these, or split BD-109 into per-group test beads, each depending on its owner.
- **BD-110 (fpl-bd-110-wzs) has only one dependent (BD-111).** The writers into its contexts do not depend on it: BD-121 (fpl-bd-121-s6p, fuel and retention ledger, CELL-MEAS's named first use), BD-112 (fpl-bd-112-ouz, PPA vintages and OB-PPA), BD-143 (fpl-bd-143-i0kv, period-close claims) and the episode-root publisher in BD-147/BD-148 (fpl-bd-147-ckh, fpl-bd-148-6tr; OB-EP). Proposed: add those edges to BD-110.

### Missing bead
- **CELL-AUD has no owning bead.** §39.12 lists CELL-AUD as an M1 context, §45.3 defines the `AccessEvent` and 543 `AccessAuditUnavailable`, and BD-152 (fpl-bd-152-bee) tests it under GATE-CORE-05, but no task bead builds it. R5-dispositions-P5 asked for a new bead for "the AccessEvent policy and CELL-AUD (M1)". Proposed: a new task bead (next free id) in WP-02/WP-03, or widen BD-110 to "CELL-MEAS, CELL-EP and CELL-AUD", with BD-152 depending on it.

### [DESIGN, proposed at enrichment] items to ratify
- BD-109: fixture-to-F2 disposition map — torn tail after valid unacknowledged batch → (a); damage inside a staged cross-context transaction → (b); corrupt record before an independently receipted commit with no reconstruction source → (c), plus a variant with an independent copy → (b). (A-06 requires "different outcomes" but the plan gives no map.)
- BD-109: the persistence-fault model is a fault-injecting storage backend in `fpline-lab`; fixture names `FIX-DAMAGE-TORN-TAIL`, `FIX-DAMAGE-STAGED-XCTX`, `FIX-DAMAGE-CORRUPT-BEFORE-RECEIPT`.
- BD-110: CELL-MEAS and CELL-EP batches commit `Durable` (the plan assigns durability by content, not per context).
- BD-110: CELL-EP's single writer scope is the gym-host role's episode-commit principal, adopting only roots with a valid `fpline-scored` receipt (§39.2 names no CELL-EP principal; CELL-GATE's "CI gate-runner principal" is the precedent).
- BD-111: `watch` key scope = owning principal's lane, subject = spec digest (§44.4 registers the `watch` family without scope and subject).
- BD-111: `watch withdraw` commits a terminal revision; open OB-WATCH items still resolve or take an explicit withdrawn disposition (token conservation, §39.7).
- BD-111: an OB-WATCH automaton file (`registries/automata/watch.toml`); §39.7 lists only posting, effect, harvest, episode, close and nomination automata.
- BD-110/BD-111: anchor-diff kinds for CELL-MEAS (new vintages, close-status changes, reconciliation cases) and CELL-EP (bundle roots published) are not in §39.8's kind list; BD-027's kind registry should add them so GATE-DIFF-01's algebra covers the M1 contexts.

---

<!-- source: F2 -->

## B05 fork F2 proposals (BD-113, BD-114, BD-115, BD-116)

### Graph edges (missing upstream producers)

- **BD-113 (fpl-bd-113-mbh) → BD-046 (fpl-bd-046-k82).** INT-FMCP-001 runs over real transport to `fplined`, using
  server-issued session credentials, the expired-policy-epoch case and the 508 connect-time schema check (§44.5,
  §40.3). BD-113 depends only on BD-044, so `fplined` is not upstream of it.
- **BD-113 (fpl-bd-113-mbh) → BD-149 (fpl-bd-149-e8u).** INT-FMCP-001 exercises policy epochs, eligible Gym clusters
  and the 309 refusal of interactive/admin authority. Worlds, tokens and principals at M1 are BD-149's.
- **BD-113 (fpl-bd-113-mbh) and BD-114 (fpl-bd-114-8uq) → BD-042 (fpl-bd-042-c2s).** Both are task beads. Their
  INT-FMCP-001 / INT-FTUI-01 adapter evidence feeds BD-183's gate record, and §57.7 rule 3 requires an e2e script with
  structured logs. Rule 9 adds the BD-042 edge only for test beads or "detailed logging" rows. Either add the edge or
  add "detailed logging" to the rows.
- **BD-114 (fpl-bd-114-8uq) → BD-046 (fpl-bd-046-k82) and BD-045 (fpl-bd-045-q8j).** The TUI connects to `fplined` with
  a session credential, and INT-FTUI-01 compares against the CLI.
- **BD-114 (fpl-bd-114-8uq) view producers.** The M1 views (Ratebase packets, memo inbox, episode viewer with the Gym
  release docket) need BD-130 (fpl-bd-130-5us) / BD-131 (fpl-bd-131-j1c), BD-157 (fpl-bd-157-ls1) and BD-147
  (fpl-bd-147-ckh) / BD-149 (fpl-bd-149-e8u). Either add the edges, or state in the row that snapshots run on pinned
  envelope fixtures and live parity runs at BD-183. The enriched body takes the second reading.
- **BD-113 / BD-114 vs BD-238 (fpl-bd-238-mncl).** BD-238's row says the satellite and M1 profiles are "added when they
  first ship". Nothing assigns those profile additions. Proposal: BD-113 adds the `fpline-mcp` satellite profile and
  BD-114 adds the TUI profile (and "M1 CLI-only" when the fallback applies), each rerunning BD-238's matrix.
- **BD-116 (fpl-bd-116-f0a) → BD-149 (fpl-bd-149-e8u).** BD-116's acceptance names INV-GYM-06 and INV-GYM-09, which
  need the approver ensemble and the BeliefWorld principals. The enriched body tests them structurally at BD-116, and
  BD-181 (which depends on BD-149) tests them behaviourally. Alternatively, move the behavioural part of the row to
  BD-181.
- **BD-113 (fpl-bd-113-mbh) vs BD-116 (fpl-bd-116-f0a).** The twins are MCP-callable verbs and count toward the ≤ 7-tool
  cluster cap, but BD-113 does not wait on BD-116. Proposal: BD-113 → BD-116, or an explicit cap re-check in BD-183's
  transport stage (which already depends on BD-116).
- **BD-115 (fpl-bd-115-5nd) parser wiring.** §47 step 3 (M1) says free text from parsers "becomes `UntrustedText`", and
  BD-182 runs "on the real ingest path" (it depends on BD-063 and BD-115). No bead owns wiring the eTariff, EBB and
  PHMSA text-bearing parsers to the constructor. Proposal: either a small task bead (WP-03 or WP-05) depending on
  BD-115 and BD-063, or a scope line in BD-115 plus the edge BD-115 → BD-063.

### Plan wording conflict

- **KILL-MCP fallback wording (BD-113, fpl-bd-113-mbh).** §44.5 says "KILL-MCP substitutes the generated stdio JSON-RPC
  server". §52.3 KILL-MCP, FD-FMCP-00 and Appendix F say "hand-written stdio JSON-RPC". The enriched body reads it as a
  hand-written transport loop serving the registry-generated catalog, as D-31 and INV-SUB-28 require. Candidate §52.5
  entry.

### [DESIGN, proposed at enrichment] items needing ratification

- **BD-113.** Byte-identical regeneration of cluster and tool definitions from the same `verbs.toml` digest.
- **BD-114.** Snapshot goldens at a fixed terminal size.
- **BD-115.**
  - The `sha256` preimage: the text's exact UTF-8 bytes as carried.
  - The `injection_patterns.toml` row schema `{id, class, pattern, version, source_rule}`, with the registry version
    recorded in parse and ingest receipts.
  - Quarantine mechanics: `quarantine[{pattern_id, span}]` on the value, a 483 event in the ingest receipt, a 483
    warning on render, and 483 on any attempt to bind quarantined text into a guarded field or effect argument.
  - The type-level G-TEXT mechanism: envelope `why`/`fix`/`next_actions` accept only registry-sourced typed values.
  - The wording-lint treatment: verbatim text in `data.untrusted[]` is quoted data, and sentences copied out of it are
    linted (INV-SUB-36 is silent on this).
- **BD-116.**
  - The twin naming rule: `<noun> [<sub>] prepare` → `<noun> [<sub>] check`. Prepare-class verbs without the word
    `prepare` (`effect withdraw`, `effect reconcile`) use `effect check <family>`.
  - The twin keeps the same input schema, modes and MCP cluster as its prepare.
  - The twin reports a would-be 560 as a failing precondition and never claims the key.

---

<!-- source: F3 -->

# B05 fork F3 proposals (BD-117, BD-118, BD-119, BD-120)

## Graph and registry proposals

- **BD-120 (fpl-bd-120-j15): T-4 has no §52.3 row and so no `registries/gates.toml` id.**
  - BD-184's acceptance runs `fpline gate check --milestone M1` (§51.10), which reads gates.toml. So T-4 needs a
    registered row.
  - Proposal: a §52.3 row for T-4 with kind R (or D) and class `kill`. The fallback is "deciles only; every rank
    refuses 271". The register then states that the fallback ships.
  - The same gap exists for T-3 (BD-129, fpl-bd-129-8ek, another fork's bead). Flagged only.
- **BD-118 (fpl-bd-118-6qj) runs GATE-TRF-01's M1 attempt but does not depend on BD-075 (fpl-bd-075-wvx).**
  - BD-075 is the archived rerun of B7's staging probe. It "informs GATE-TRF-01 cohort enumeration" and replaces the
    [HYP] counts (F71).
  - Proposal: consider an edge BD-075 → BD-118, so the M1 attempt is not run while the cohort-probe figures are still
    [HYP].
  - Low priority: BD-184 waits on BD-108 and so on M0 closure anyway.
- **BD-120 (fpl-bd-120-j15) has no edge to its rendering consumers.**
  - The T-4 verdict binds BD-130 (fpl-bd-130-5us), BD-131 (fpl-bd-131-j1c) and the CompanyBrief B2 rank rendering,
    but none depends on BD-120.
  - Proposal: either add BD-120 → BD-131, or make the channels read the T-4 `gtr_` at render time, in the same way
    BD-130 reads the KA-RB-05 and GATE-TRF-COS `gtr_` rows. A test in BD-131 or BD-183 should then probe a rank
    request under `deciles_only`.
- **BD-119 (fpl-bd-119-mix) needs 2012–2015 Form 2/2-A inputs.**
  - The plan's Form 2 XBRL census covers 2021–2025, and earlier years are DBF-era records (KA-RB-03 uses DBF for 2020).
  - BD-055's acceptance (fpl-bd-055-v6n) does not say it extracts DBF-era Form 2/2-A pages 110, 114, 313 and 518.
  - Proposal: confirm BD-055's scope covers those years and forms, or add a capture/extraction task upstream of
    BD-119 (with BD-072's CID ↔ DBF crosswalk), plus a docket-record capture manifest for the six §5 orders.

## [DESIGN, proposed at enrichment] items introduced in the bead bodies

- **BD-117 (fpl-bd-117-8oz):** the per-workpaper verb form `fpline ratebase known-answer run KA-RB-01R --oracle
  nopr|final`, mirroring §19.8.8's KA-RB-01 verb. `fpline gate run KA-RB-01R` is grounded.
- **BD-118 (fpl-bd-118-6qj): the freeze-before-results mechanism.**
  - The plan says "frozen before any residual is opened" but names no mechanism.
  - Proposed: the archive-search log, the availability verdict, the selection rule and the oracle manifest digest are
    written as a `gtr_` stage `freeze` in CELL-GATE.
  - The replay stage cites it in `prerequisite_witnesses`, and the CELL-GATE sequence proves the order.
  - A replay with no prior freeze stage is refused.
  - Optional hardening: an RFC 3161 receipt, as GATE-CORE-12 uses.
- **BD-118 (fpl-bd-118-6qj): the official fixture builder's placement.** It is a lab-lane tool outside every
  production closure, with no `fpline-filing` and no `fpline-cos`, enforced by GATE-COUP-01.
- **BD-119 (fpl-bd-119-mix): "both denominators".** Read as (a) the 12 registered pipeline-years and (b) the covered
  (non-`undecidable`) cases. A staff-comparable claim cites both.
- **BD-119 (fpl-bd-119-mix): the closed list of `undecidable` causes.** `missing_filing`, `vintage_unresolved` (221),
  `treatment_unresolved:<item>`, `docket_record_missing` and `appendix_input_undisclosed`.
- **BD-119 (fpl-bd-119-mix): the recipe name `staff-roe`** for `fpline ratebase screen run`. §19.8.8 lists only
  `ror-interval` and `rev-cos`.
- **BD-119 (fpl-bd-119-mix): the rebuild equations.** Written in the §19.5 rate-base form and the §25.7
  `EarnedEquityReturn` definition. Income-tax and revenue-adjustment treatment follows each appendix's documentation,
  and an undocumented treatment yields `undecidable`.
- **BD-120 (fpl-bd-120-j15): the churn metric.** churn = 1 − |D_C1 ∩ D_C2 ∩ D_C3| / |D_C1 ∪ D_C2 ∪ D_C3|, with a
  threshold of 0.50 (≤ passes). Pairwise churns are logged as diagnostics.
- **BD-120 (fpl-bd-120-j15): the population and evaluation rules.**
  - The population is frozen once per reporting year and shared across C1–C3.
  - The construction that applies BD-085's "$50M rate base" threshold is unspecified in the plan, so BD-085 must
    register it.
  - T-4 is evaluated per year, and fails if any year fails.
  - The top decile is inclusive at the 90th percentile, with ties included.
- **BD-120 (fpl-bd-120-j15): the `deciles_only` output format.** Each name shows its decile interval
  [min_k decile, max_k decile].
- **BD-120 (fpl-bd-120-j15):** the gates.toml id `T-4` for `fpline gate run T-4`.

---

<!-- source: F4 -->

# B05 · fork F4 proposals (BD-121, BD-122, BD-123)

## Graph and decomposition

1. **Proposed edge: BD-121 depends on BD-110.**
   - **Where.** BD-121 (fpl-bd-121-s6p) and BD-110 (fpl-bd-110-wzs).
   - **Why.** §39.2 lists CELL-MEAS's M1 use as "M1 (fuel and retention ledger)". Persisted ledger claims belong in CELL-MEAS, but BD-121 has no edge to the bead that creates it.
2. **Proposed edge: BD-179 depends on BD-121.**
   - **Where.** BD-179 (fpl-bd-179-i2gc) and BD-121 (fpl-bd-121-s6p).
   - **Why.** BD-179's M1 metamorphic suite permutes shippers and contracts in "RegScreen, packets and the retention ledger". It depends on BD-130, BD-160 and BD-171 but not on BD-121, which produces the ledger.
3. **No producer for the eTariff fuel-provision capture.**
   - **Where.** BD-121 (fpl-bd-121-s6p), BD-124 (fpl-bd-124-ykn) and BD-125 (fpl-bd-125-kc2).
   - **The gap.** §55.4 lists the M1 dataset "eTariff fuel provisions for 20 pipelines", which GATE-TRF-03 needs. BD-063 (fpl-bd-063-g42) captures only seven named pipelines plus ≥ 50 status-history records. No bead names the capture for the 20-pipeline panel or for the ledger's all-filer mechanism join.
   - **Proposal.** Add a capture bead under §57.1 (a source-selection rule and manifest schema), or extend BD-063's acceptance.
   - **Consequence if left.** Otherwise BD-121's "mechanism or `unknown`" acceptance can pass vacuously. In the meantime, require BD-121 to report the classified share.
4. **The fallback advance run has no owning bead.**
   - **Where.** BD-123 (fpl-bd-123-3w2) and BD-211 (fpl-bd-211-xvb0).
   - **The gap.** The advance runs the roster candidates in order after trigger T1 or T2: BC, headroom, then the five-null fuel battery, stopping at the first pass. BD-123 only freezes the roster and attempts the heat bound. BD-211 is the M3 Viking-lanes epic.
   - **Proposal.** BD-211's M3 decomposition should include a "SYS-GAS-2 fallback advance" task that depends on BD-123 and carries the roster receipt. Alternatively, add a separate M3 bead.

## Items marked [DESIGN, proposed at enrichment]

5. **BD-121 (fpl-bd-121-s6p): ledger `mechanism` values.**
   - **Proposal.** Ledger `mechanism ∈ {fixed_retention, tracker, unknown}`. A row also carries the cited clause when the tariff shows non-in-kind (cost-based or cash) recovery, for BD-124's COS-embedded class.
   - **Plan gap.** §14.3's `FuelRetentionLedger` fields have `tariff_basis` and `rate_ref` but no `mechanism` field. Either map the mechanism into `tariff_basis`, or add the field by ADR.
6. **BD-121 (fpl-bd-121-s6p): crate layering.**
   - **The issue.** §14.3 places `FuelRetentionLedger` in `fpline-prover`, whose dependencies are claim and eos. The mechanism join reads eTariff LegalFacts, and `fpline-prover` has no `fpline-tariff` edge.
   - **Proposal.** Carry `lf_` references through `fpline-claim` types, or confirm the layering in §42 (check-layers, L-1).
7. **BD-121 (fpl-bd-121-s6p): per-year negative share.** Report the per-year negative-LAUF share against ΔE-B5-3's 34–39 of about 103, as a sanity check inside acceptance criterion 4.
8. **BD-122 (fpl-bd-122-ez3): harness location and tolerance rows.**
   - **Harness.** It lives in `fpline-prover` test fixtures.
   - **Tolerance rows.** The `registries/tolerances.toml` row ids for "filed arithmetic precision" (exact, 0 Dth) and "±0.65 MMDth" are not named in the plan. Add them; INV-COUP-05 forbids literals.
9. **BD-122 (fpl-bd-122-ez3): pre-freeze replay.** "Replay before the manifest freeze" is a harness failure with no named refusal code. Make it an explicit harness rule, or name a code.
10. **BD-123 (fpl-bd-123-3w2): heat-attempt record.**
    - **Proposal.** Write the heat-basis attempt as a new Viking `bcv_` vintage. §50.2 makes the heat basis, ε̄ and its source `bcv_` fields.
    - **Plan gap.** The plan names no separate record for the attempt.
11. **BD-123 (fpl-bd-123-3w2): roster record prefix.** `FallbackRoster` has no runtime prefix in §0.3. Propose one through the prefix registry.
12. **BD-123 (fpl-bd-123-3w2): commitment domain tag.** The roster commitment's domain-separation tag is unnamed; §10.4 names `fpline.fc.v1` for forecasts only. Propose `fpline.roster.v1`.
13. **BD-123 (fpl-bd-123-3w2): pre-receipt refusal code.**
    - **The gap.** KA-DATA-11 seeds attempts to compute a pool system's BC, headroom or fuel battery before the receipt. §50.10 names FPLINE-REF-254 only for promotion out of order or without a prior receipt, so the pre-receipt computation has no named code.
    - **Proposal.** Use 254 with cause `roster_unreceipted`, or register a code in §7.6.

## Plan inconsistencies noticed (for §52.5 or §54; not edited)

14. **BD-123 (fpl-bd-123-3w2): access-terms spelling.** §50.10 ranking criterion (2) reads `automated_access ∈ {allowed, silent}`, but §46's `AccessTerms` defines `automated_access` as {permitted, silent, prohibited, unknown}. The spelling differs ("allowed" against "permitted").
15. **BD-123 (fpl-bd-123-3w2): E1 filing count.** §50.10 E1 requires "the three latest annual Form 2 and twelve 3-Q filings". D-14 and §50.2 source Q1–Q3 from Form 3-Q and Q4 from Form 2, which gives nine 3-Q filings over three years. Clarify whether "twelve" means the twelve quarterly windows.
16. **BD-123 (fpl-bd-123-3w2): roster owner designation.** §50.10 and §44.3 say "designated roster owner in S or L" but do not say how the designation is recorded. BD-123's body leaves it to the lead, under OPEN-024.

---

<!-- source: F5 -->

# B05 fork F5 proposals (BD-112, BD-126, BD-127)

## Graph and decomposition

- **BD-126 (fpl-bd-126-nsk) → BD-098 (fpl-bd-098-re3), missing edge.** GATE-CORE-07 / KA-CORE-03 requires "a Gym
  invoice using the operative remand fixture from GATE-CORE-06" (§8.8, §52.3). BD-098 owns GATE-CORE-06 and its
  seeded remand fixtures, but it is not in BD-126's upstream closure. Either add the edge or let BD-126 build its own
  copy of the remand fixture. The edge is better, so the oracle is not duplicated (INV-COUP-02).
- **BD-126 (fpl-bd-126-nsk) and BD-149 (fpl-bd-149-e8u), issuance path.** §19.2 says "the issued bill [is] a
  LegalFact". In the gym that needs a `SimAct` by the `BillingIssuer` role and the effect automaton (BD-149), which is
  not upstream. The proposal is that BD-126 proves the prepare/replay/key behaviour through BD-044's keyed prepare
  path, and that issuance via `SimAct` is asserted downstream in BD-171 or BD-181. Otherwise add BD-126 → BD-149.
- **BD-112 (fpl-bd-112-ouz), no logging-harness edge.** BD-112 is a task bead whose acceptance does not say
  "detailed logging", so rule 9 adds no BD-042 edge, and BD-042 is not in its closure. §57.7 rule 3 still requires an
  e2e script with structured logs. The options are to add BD-112 → BD-042 (fpl-bd-042-c2s), or to accept §57.2-shaped
  NDJSON that BD-042 validates later.
- **BD-112 (fpl-bd-112-ouz), period-close producer.** GATE-CORE-11's pass rule speaks of the monthly close, but the
  Prover close (BD-162 fpl-bd-162-im07; BD-143 fpl-bd-143-i0kv) is downstream of BD-112. [DESIGN, proposed at
  enrichment] BD-112 runs GATE-CORE-11 on fixture period-close claims built directly in `fpline-claim`. BD-143 then
  re-runs the finality and settlement-axis cases on the real close. Alternatively, split GATE-CORE-11 into a
  BD-112 stage and a BD-143 stage.
- **OB-PPA owner.** §39.7 registers OB-PPA (owner §14), whose clock reads the tariff window. No M1 bead names
  registering its automaton row (BD-028 covers OB-PIN, OB-OAC and OB-NONOTICE only). Candidates: BD-112 (it supplies
  the deadline), BD-160 (fpl-bd-160-fm1) or BD-162 (fpl-bd-162-im07).
- **Chargeability-by-date record (§19.6).** The chronology resolver and its three fixtures (notice-driven rate,
  explicit suspension with later refund, amended filing superseding a proposed date) are assigned to no M0/M1 bead.
  Billing (BD-126) reads operability from the LegalFact status meanwhile. Assign it to BD-126, BD-127 or BD-189
  (fpl-bd-189-y1xq).

## Registry and wording gaps

- **PPA prepare route.** §9.5 and §44.4 define family `ppa`, and §6.6 gives it to `MeasurementAuthority`. But §44.3
  registers no domain prepare verb for it, and the `effect prepare <family>` list does not name it. Register exactly
  one route (CI rejects overlaps). [DESIGN, proposed at enrichment] the default is `effect prepare ppa`.
- **PPA slot coordinate.** WF-10 (§5.3) gives the in-window PPA slot as `(point or meter, gas day,
  source-correction identity)`, while §9.5 and §44.4 put the original production month in the tcoord. BD-112 follows
  §9.5 and §44.4. Reconcile WF-10's text.
- **Fresh key for an already-posted source correction (BD-112).** §9.5 requires one posting per source correction
  "even if a caller presents a fresh key", but it names no response. [DESIGN, proposed at enrichment] respond with
  the existing slot and its receipt; the test asserts the posting count.
- **End of production month (BD-112).** Shoshone's window runs "from end of production month". The instant
  (calendar midnight or the 9:00 a.m. CCT gas-day boundary) is unstated. [DESIGN, proposed at enrichment] make it a
  per-tariff payload parameter.
- **Shoshone fixture capture (BD-112).** The only verified window is Shoshone §11.6 (B4 §1 row 23), and Shoshone is
  not on BD-063's M0 eTariff list. [DESIGN, proposed at enrichment] BD-112 captures `FIX-CW-SHOSHONE` with a capture
  record and a non-author reviewer (INV-COUP-02).
- **Billing refusal codes (BD-126).** §19.3, §19.9 and §19.10 say a missing determinant vintage and a missing or
  mismatched agreement determinant refuse, but they name no code. [DESIGN, proposed at enrichment] use 221
  `VintageUnspecified` for the missing vintage, and register a code (or cite an existing one) for an
  agreement/shipper/scope mismatch.
- **154.501(d) day count (BD-126).** §8.4's formula divides by 365 in every year. At enrichment, worked example 8-A
  reproduces exactly ($5,751,441.17; interest $261,441.17) with /365 in leap year 2028 and with daily accrual through
  the payment date inclusive. [DESIGN, proposed at enrichment] freeze those conventions in FIX-CORE-03 only after
  the regulation's day-count text is read.
- **`tariff hazard run` registry row (BD-127).** The verb appears in §19.10 and Q-EXEC-01 (M1, GSL, refusal 221) but
  has no §44.3 row. [DESIGN, proposed at enrichment] register `tariff.hazard.run`, class `compute`, modes GSL.
- **§5 exposure Claim (BD-127).** The acceptance requires "every rate case a refund-exposure Claim". §5 relief is
  prospective only. [DESIGN, proposed at enrichment] a §5 case carries an exposure Claim with `retroactivity:
  ProspectiveOnly` and zero refund.
- **Sealed hazard read in G (BD-127).** [DESIGN, proposed at enrichment] an attempt to read the sealed RegHazard law
  refuses 601 `SealedTruthAccess`.
- **Fixture and script names.** `FIX-CORE-11-12M`, `FIX-CW-SHOSHONE`, `FIX-TRF-01`, `FIX-TRF-02`, `FIX-CORE-03`, the
  BD-127 synthetic gym law and the `e2e/bd112_…`, `e2e/bd126_…` and `e2e/bd127_…` script paths are [DESIGN,
  proposed at enrichment].

---

<!-- source: F6 -->

## F6 (BD-124, BD-125, BD-233) proposals

### Graph (edges; not applied)

- **BD-125 (fpl-bd-125-kc2) → BD-097 (fpl-bd-097-en2)** and **BD-233 (fpl-bd-233-fzuy) → BD-097**. Both write a class-`kill` `gtr_` to CELL-GATE through `fpline gate register`, and BD-233's fallback needs a GATE-GATE-01 preflight. BD-097 is not upstream of either bead. Today they only meet BD-097 through BD-184.
- **BD-125 → BD-038 (fpl-bd-038-o2f)** and **BD-233 → BD-038**. Each must freeze its panel or case book and receipt it before any result is computed. BD-038 owns the nonce-blinded digest and the RFC 3161 or transparency-log receipt machinery (the GATE-CORE-12 discipline), and it is not upstream of either bead. BD-123's analogous freeze has the same need.
- **BD-233 → BD-138 (fpl-bd-138-zfv), the CapacityRight pilot.** The recontracting stakes in the numerator need 549B or 284.13(c) expiry and MDQ ladders for 15 pipelines. BD-088's `pev_` slice covers only the SYS-LIQ-2 ceilings, the SYS-GAS-1/-2 moratoria and public expiries.
- **Consider BD-171 (fpl-bd-171-1nj7) → BD-124 (fpl-bd-124-ykn).** INV-TRF-01 and D-40 require a `cat_` on every objective term. If the synthetic company v0 episodes score owner value, they need `cat_`, but BD-124 is not in BD-171's closure. The polishing round should confirm whether v0 scores owner value.

### Decomposition and scope gaps

- **eTariff capture for the GATE-TRF-03 panel (BD-125).** BD-063 harvests eTariff for seven systems, of which only four are gas (Alliance, Viking, GTN, NBPL). The 20-pipeline panel needs about 16 more pipelines' fuel and LAUF provisions, captured with capture records (§51.3) before the freeze. BD-121's "mechanism or `unknown`" for every gas filer-year has the same gap. Proposed: a capture task (WP-09 or WP-16) upstream of BD-121 and BD-125, or a widened BD-063 scope.
- **No fallback bead pre-exists for KILL-TRF-ORDER.** Under §57.7 rule 6 the fallback ships as new beads that cite the trigger `gtr_`. That is consistent, but the importer and polishing rounds should know that BD-184 can close a fired KILL-TRF-ORDER only after a bead created at trigger time ships.

### [DESIGN, proposed at enrichment] items written into the bodies

- **BD-124:**
  - The `cat_` evaluator takes the `MarketDraw` state as plain caller-passed data. `fpline-tariff` lists only claim, money and time as dependencies in §42.3, so it does not link `fpline-hub`.
  - The module name is `fpline-tariff::capture`.
  - The golden `cat_` rows use the four BD-063 gas systems plus Keystone.
- **BD-125:**
  - The frozen panel manifest fields: selection rule, CIDs, `TRF-` clause locator and sha256, mechanism, predicted pattern, 3-year window, a `tolerance_id` for the near-zero mean, denominator rule and incomplete-input rule.
  - The manifest is stored in CELL-DEC.
  - Exactly 60% falls in the unqualified band and exactly 70% passes. This is read from "from 60% up to 70%" and "≥ 70%".
  - The pre-receipt refusal code is proposed as 256 `HeldOutWindowRead`, the nearest existing §7.6 code, rather than a new one.
- **BD-233:**
  - The case-book row schema: N_i = owner-captured position-event stakes with dated `pev_` and `cat_`; D_i = owner-captured operations capture by `cat_` class; a common scope, unit and horizon.
  - The cohort rule is unspecified in the plan. The proposal keeps NBPL (D-14 historical case) and Keystone as candidates and states tie-breaks.
  - Edge cases: D_i = 0 with N_i > 0 counts as ≥ 3. An undecidable row counts as below 3, so §52.3's ">70% at ≥3" and §19.9's "<3 for ≥30%" become exact complements, and class `kill` never meets an undefined "neither" outcome. Intervals are tested at the lower end of N and the upper end of D.
  - The case book is stored in CELL-DEC and lives in `fpline-tariff`.
  - The candidate optimiser beads for a move are BD-198 and BD-209 to BD-213, plus BD-217. The plan names none.
- **The KILL-TRF-ORDER undecidable-row rule is a register-level gap.** Neither §52.3 nor §19.9 says how an unreconstructable row counts, so a 10-pass / 1-undecidable / 4-fail case neither passes nor fires. The polishing round should fix it in `gates.toml` before registration (§54.5 rule 6).

---

<!-- source: F7 -->

# B05 fork F7 proposals (BD-128, BD-129, BD-130, BD-131)

## Graph and decomposition

1. **Missing capture bead for the T-3 eTariff cohort.** BD-128 (fpl-bd-128-9en) and BD-129 (fpl-bd-129-8ek) need eTariff
   records for every carrier in the top 80% of Page 700 revenue. §47.9 registers `ferc.etariff` for 8 systems only
   (Alliance, Viking, Keystone, SFPP, Epping, Marketlink, GTN, NBPL), and BD-063 (fpl-bd-063-g42) lists 7. eTariff has
   no system-wide bulk XML (R6 §3.2). Proposal: add a capture bead, "revenue-ranked eTariff capture for the T-3 cohort",
   depending on BD-063 and BD-055, with BD-128 depending on it. Per §57.1 it should name its source-selection rule (the
   frozen Page 700 revenue ranking) and its manifest schema. The alternative is to widen BD-063's scope.
2. **T-3 (and T-4) have no §52.3 id or `gates.toml` row.** T-3 is a B5 short label (§0.3), yet §55.4 lists it as an M1
   acceptance row, and BD-184 (fpl-bd-184-v6sm) evaluates M1 rows through `fpline gate check --milestone M1` (§51.10;
   BD-097 GATE-GATE-01 requires a row per GATE-/KA-/KILL- id). Proposal: register T-3 as a §52.3 row (for example
   `GATE-RB-06 [T-3]`) with class `kill`, pass ≥ 80% evidenced coverage, and trigger "impossible > 50%". Do the same for
   T-4 (BD-120). For the lead.
3. **T-3's 50–80% band has no consequence.** Under §51.10's `kill` class, an outcome that neither passes nor fires
   closes the row only where the row defines it. Proposed default, written into BD-129 as `[DESIGN, proposed at
   enrichment]`: T-3 stays not passed, the measured values are recorded, and packets show per-carrier basis coverage.
   The lead should rule.
4. **BD-131 (fpl-bd-131-j1c) lacks edges to the gas-screen status it renders.** Gas ROR packets use BD-085's C1–C3
   interval (fpl-bd-085-7kg), must respect T-4's decile-only rule (BD-120, fpl-bd-120-j15), and must label
   staff-comparable ROE `undecidable` unless KA-RB-GAS's rebuild passed (BD-119, fpl-bd-119-mix). None is reachable from
   BD-131. Proposal: add BD-131 → BD-085. For T-4 and KA-RB-GAS, use either edges BD-131 → BD-120 and BD-131 → BD-119,
   or the BD-130 pattern of reading their `gtr_` status (R1-cc1-17), so the packets never wait on a pass.
5. **BD-130 (fpl-bd-130-5us) quotes tariff clause text, but there is no edge to BD-115 (fpl-bd-115-5nd,
   UntrustedText/G-TEXT).** BD-182 tests injection over packets and depends on both. Proposal: add BD-130 → BD-115, or
   BD-128 → BD-115 because the classifier ingests tariff text, so packets carry `UntrustedText` by construction.
6. **BD-130 has no edge to BD-092 (fpl-bd-092-ypt),** which ships the M0 `fpline packet prepare --kind ratebase` verb,
   schemas and refusals that BD-130 completes for M1. Proposal: add BD-130 → BD-092.

## Registry and interface items (`[DESIGN, proposed at enrichment]`)

7. **No read verb for `rbs_` or `pkt_`.** §44.3 has `packet prepare` only. Proposal: `fpline packet show <pkt_>`
   (read) and a RateBasis read, either `fpline tariff basis show --cid <cid> [--item] [--as-of]` or an extended
   `tariff band show`. Both nouns and the `show` verb are in the closed vocabulary.
8. **`rbs_` storage and evidence class.** BD-128 proposes `rbs_` as a derived Claim citing `TRF-` LegalFacts and stored
   in CELL-SCR, by analogy with `cat_` (§19.2). Its `unknown` reasons are `no_record`, `no_basis_clause`,
   `conflicting_clauses`, `ceii_withheld`, `parse_failed` and `confidential_agreement`. A key family `rbs` would be
   needed if records are written by a keyed operation.
9. **T-3 metric definitions (BD-129).** These were not fixed by the plan:
   - the denominator D is total Page 700 revenue of the frozen year;
   - the numerator counts confirmed shares only;
   - "impossible" means terminal `unknown` reasons;
   - `parse_failed` or unattempted carriers are `unresolved`, and the record is incomplete until there are none;
   - the report year is the latest complete vintage at the anchor (FY2025 at M1), first-filed vintage.
10. **T-3 diagnostic from B5 §7.2.** B5's T-3 also asks to "re-run Q3 within index-rate pipelines only". The plan keeps
    B5 Q3 as dated diagnostics only. BD-129 includes the re-run as a labelled diagnostic, never a finding.
11. **BD-131 roster rules.** These were not fixed by the plan:
    - oil is ranked by filed Page 700 revenue;
    - gas is ranked by Form 2 pp.300–301 total gas operating revenue;
    - both use the latest complete year (FY2025 at M1), with ties broken by CID;
    - both are frozen before computation;
    - the FY2026 filings append new states through watch rules.
12. **BD-131 KA-MEAS-05 exception definition.** An ordinary tracker over- or under-recovery with its true-up period is a
    tracker item, not an exception. Only differences the cited mechanism does not account for are classified.
13. **BD-131 CosShadow dependency rule.** A packet is CosShadow-dependent when its screen consumes `cos()` in the
    CosShadow role (the Page 700 COS identity). Ceiling and PCT, cross-schedule, retention and ROR-interval packets are
    not. The lead should confirm whether the rev-cos ratio on filed line 9 counts as CosShadow-dependent. BD-183's
    "inputs independent of CosShadow" lists only the index ceiling and a clause-based RateBasis case.

## Checked, no change needed

- The export-guard code is consistent. INV-RB-09, §19.8.8 and BD-037 cite FPLINE-REF-346, and §7.6 lists 346 as
  `RealPipelineNamed` (owner §47). These are the same refusal, so there is no mismatch.

---

<!-- source: B05main-F8 -->

## BD-132, BD-133, BD-134 (enriched by the B05 main worker)

### Graph and decomposition

- **BD-132 (fpl-bd-132-y3q): missing edge from BD-088 (fpl-bd-088-5fg).**
  - INV-DEC-02 requires every decision record to reference a `PositionEvent` (`pev_`), and §26.1 doctrine 3 attaches
    records to dated position events.
  - The `pev_` calendar slice is BD-088, which is not upstream of BD-132. `br dep tree` shows only BD-089, BD-121
    and BD-124 on the tariff side.
  - Proposal: add BD-088 → BD-132, or state in BD-132 that M1 retrospective records carry a historical `pev_` built
    inside the bead.
- **BD-132 (fpl-bd-132-y3q): possible missing edge from BD-127 (fpl-bd-127-dzt).**
  - §26.10's `red_` retrospective candidate (the Northern Border 2024 comeback) needs `rhz_` and the rate-event
    calendar.
  - Proposal: add BD-127 → BD-132, or restrict the two GATE-DEC-01 retrospective records to `fid_` cases (ACP, MVP,
    Constitution, KXL).
- **BD-132 (fpl-bd-132-y3q): no M0 bead owns §26.13's M0 deliverables.**
  - §26.13 puts "header schema, `pkt_` shared with Ratebase, Q-DEC registry rows" at M0, but no §57.3 bead owns the
    header schema or the Q-DEC-01..05 rows of `registries/questions.toml`.
  - BD-132 absorbs the header schema at M1.
  - Proposal: name an owner for the Q-DEC rows, for example the question-registry bead, or BD-132.
- **BD-132 (fpl-bd-132-y3q): the local VOI estimator has no explicit owner.**
  - §26.13 puts "the local VOI estimator" at M1, and BD-133 tests it, but no task bead builds it.
  - The enrichment places it in BD-132 [DESIGN, proposed at enrichment].
  - Alternative: split out a task bead "local VOI estimator (§26.5)" between BD-132 and BD-133.
- **BD-132 (fpl-bd-132-y3q): the bead is large; consider a split.** It carries the header, eight family shells,
  AltStats, flips, `wcm_`, VOI, retrospective records and the GATE-OSN-REGIME denominator. A split along those
  lines:
  - (a) header, family shells and guards G-DEC-1..7;
  - (b) flip margins and `wcm_`;
  - (c) the VOI estimator;
  - (d) the retrospective records for GATE-DEC-01;
  - (e) GATE-OSN-REGIME inception-cohort enumeration and registration. This is a capture task, so under §57.1 it
    needs a source-selection rule and a manifest schema.
- **BD-134 (fpl-bd-134-p8x): an M1 acceptance item has no owning bead.**
  - §19.8.10's M1 acceptance lists "≥ 3 trials in each of ≥ 4 reader classes", the OPEN-RB-ADOPTION decision rule.
    BD-134 only needs ≥ 2 classes and 4 reviewers.
  - The enrichment has BD-134 report the count.
  - Proposal: make the owner explicit, as BD-134 or BD-184.

### [DESIGN, proposed at enrichment] items to ratify

- **BD-132 (fpl-bd-132-y3q).**
  - `manifold ... run` verbs are class `compute` and `manifold ... show` verbs class `read`. §26.12 says only "read
    or compute".
- **BD-132 (fpl-bd-132-y3q).**
  - Appendix D's eight cards (D.1–D.8) are the golden records for "Golden records render".
  - Their outputs are planning arithmetic, so they are re-derived independently before freezing.
- **BD-132 (fpl-bd-132-y3q).**
  - The GATE-OSN-REGIME denominator is registered as a nonce-blinded, externally receipted commitment through
    BD-038's ledger.
  - The plan says only "registered before any outcome is read".
- **BD-133 (fpl-bd-133-zcd).**
  - GATE-DEC-02's K is not fixed by the plan.
  - Proposed: K ≥ 6, made up of the three named problems (null-signal near-tie, asymmetric error, expired
    alternative) plus D.3, D.4 and D.5.
- **BD-133 (fpl-bd-133-zcd).**
  - KA-DEC-02's binding-season staged fixture has no numbers in the plan.
  - Proposed: extend D.3's states with a precedent-agreement commitment stage.
  - The numbers are pinned as an `FMT-ORACLE-1` fixture by a non-author reviewer, with a rational-enumeration oracle.
- **BD-133 (fpl-bd-133-zcd).**
  - The supporting closed forms are derived at enrichment and are not plan numbers:
    - net(a) = 24.68a − 22.04 at q = 0.15;
    - net(q) = 36.08q − 5.24 at a = 0.9, giving −1.632 at q = 0.10 and +1.976 at q = 0.20.
  - They agree with the plan's crossings (0.893, 0.145) and interval ends (−0.322, +0.666).
- **BD-134 (fpl-bd-134-p8x).**
  - "Blind" review mechanics:
    - no reviewer sees other verdicts or the project's expectation;
    - artifact order is randomized per reviewer from a registered seed;
    - verdicts are frozen in `rdt_` before any debrief.
  - The plan, and B5, say only "blind".
- **BD-134 (fpl-bd-134-p8x).**
  - `rdt_`'s artifact field (§54.1: a `pkt_` or a `cbr_`) is extended to admit a retrospective decision record
    (`fid_`/`red_`), with a `decision_changing` field.
  - Without it, GATE-DEC-01's verdicts have no typed home.
- **BD-134 (fpl-bd-134-p8x).**
  - No registered verb writes `rdt_`.
  - Proposed: a `record`-class verb in `verbs.toml`. A new sub-noun needs an ADR, since the vocabulary is closed.
- **BD-134 (fpl-bd-134-p8x).**
  - The gate record states the reviewer kind (human or model agent) under §0.1 rule 3 ("agent agreement is not
    evidence").

### Consistency notes (no change requested)

- **BD-134 (fpl-bd-134-p8x).** §55.4's acceptance table lists GATE-RB-02 with a pass rule. §52.5 C-33 says that
  under the default it is reported, not an M1 acceptance item, and BD-184 reads it "as `record`". These are
  consistent under §51.10's `record` class. The enrichment uses `record`.
