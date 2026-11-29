# franken_accounting digest for franken_pipelines

**Purpose.** This digest covers franken_accounting (FA), the required money layer of franken_pipelines. It describes what FA's plan says, what FA's code does today, how franken_mining connects to it, and what a simulator and gym for US oil and gas pipeline companies would need from FA.

**Sources read (read-only).**
- Plan: `/Users/jemanuel/projects/franken_accounting/COMPREHENSIVE_PLAN_FOR_THE_DESIGN_OF_FRANKENACCOUNTING.md`, 3,014 lines, cited below as **P:line**. §0–§19 and Appendices A–H were read in full. §20.1 (lines 1279–2611) was skimmed for structure.
- Repo files: `README.md` (**R:line**), `AGENTS.md` (**AG:line**), `Cargo.toml`, `registries/*.toml`, and source files under `crates/`.
- Mining plan: `/Users/jemanuel/projects/franken_mining/COMPREHENSIVE_PLAN_FOR_THE_DESIGN_OF_FRANKENMINING.md` §21 (lines 4260–4800), §27.2 and Appendix F asks. Cited as **M:line**.

**Repo state.** FA HEAD is `86f817fa` (2026-11-27 16:15 −0500), 3,401 commits. The README's verified-status banner says "Verified at 46e48c36102d (2026-11-23): **RED**" (R:24).

**Facts versus inference.** Any statement about FERC or GAAP that is not a quotation from FA or mining is domain knowledge. FERC Form page numbers and some account numbers are marked "verify". They are recalled, not checked against the current form instructions.

---

## A. Thesis and non-negotiables

### A.1 The thesis in one paragraph

FA claims that bookkeeping has never composed the techniques that each solve a piece of the problem:
- REA ontology;
- bitemporal time;
- immutable event-sourced journals;
- Fowler-style reversal and replacement lineage;
- audit data standards;
- AS 2401 journal-entry testing;
- transparency logs;
- deterministic simulation.

FA composes them on FrankenGraphDB and asupersync (P:7–29). The result is supposed to be one immutable journal from which a company's books can be:
- posted, closed and restated;
- audited and litigated;
- investigated;

by accountants, regulators, courts and AI agents, "without ever trusting a mutable balance" (P:3).

### A.2 The six bets (P:22–29)

| Bet | Statement | What it means for a pipeline sim |
|---|---|---|
| **A1 One Posting Universe** | No balance rows. Every balance, trial balance, statement and aging is a deterministic fold over immutable entries at a `(book, branch, known-at, effective)` coordinate. Chart, calendar, policies and rules are journaled objects too. | Rate base, plant balances, imbalance positions and regulatory assets are always recomputable. A sim must never treat its own running totals as truth. |
| **A2 Bitemporal + period law mechanized** | Effective civil date plus recorded `CommitSeq`. "FY2024 as it stood on 2025-03-03" is a selector. Close, reopen and restate are journaled, authorized and enforced at commit. | A rate case can use "test-period books as known at filing date" while later true-ups land as distinguishable lineage. |
| **A3 Evidence-native, outsider-verifiable** | Every entry carries a content-addressed provenance closure: documents, event, rule version, principal or agent, approvals, rate documents. The offline `fa-verify` checks bundles. | Tariff sheets, FERC orders, meter statements and allocation reports become evidence. A regulator persona can verify filings offline. |
| **A4 The ledger is a graph (REA)** | Accounts, entities, parties, instruments, documents and findings are vertices. Legs, ownership, settlement and supersession are edges. Forensics are graph queries and `fnx` algorithms. | JV and undivided-interest ownership, affiliate (related-party) flows and shipper-to-pipeline money flows are queryable. |
| **A5 Exact + deterministic** | Amounts are `i128` mantissas at the unit's fixed scale. Every rounding, allocation and FX step names a registered law. Every report replays byte-identically. | Cost-of-service and billing can be reproduced to the cent. That gives a reward signal that cannot drift. |
| **A6 Agent-native, counterfactual branches** | Typed intents with dry-run plans and errors that teach. Agents work on drafts and promotion needs authority. What-if and but-for analyses are branches. | This is a gym primitive: an agent proposes, an approver persona promotes, and rate-case or M&A what-ifs are scenarios. |

### A.3 The judgment boundary and anti-goals (load-bearing for franken_pipelines)

**Judgment stays outside FA.** FA is "the *mechanical* layer". Materiality, which GAAP treatment applies, the ASC 606 five-step analysis, reserve adequacy and tax positions are "the province of agent skills and human professionals that *act on* this system" (P:43–45). FA "never silently applies a judgment". It never auto-balances, picks an account, rounds without a law, or decides a period is probably open.

**Implication.** Every pipeline-specific judgment lives in a franken_pipelines domain pack, not in FA. This includes:
- whether ASC 980 applies;
- whether a compressor contract contains a lease;
- whether a make-up right is probable of exercise;
- the AFUDC rate;
- depreciation-study rates;
- the allowed ROE.

FA records which policy version and which principal made each call. Mining reached the same conclusion: "FA has no plugin or domain-pack concept", so the pack lives entirely in the consumer (M:4303).

**Anti-goals (P:47–49).** FA is:
- not an ERP (no procurement, inventory, payroll or HR workflow, "though their subledgers can be modeled as books");
- not a payments processor;
- not a UI product;
- "not a tax engine or a GAAP interpreter";
- not a blockchain;
- not a SaaS.

Two absolutes: FA never uses floats for amounts, and it never stores an authoritative balance.

### A.4 Constitution (§1, P:68–83). These rules bind any integration.

1. **Closed dependency universe.** Owner Franken projects are allowed. First-party code may not import serde, tokio, chrono, rust_decimal or sqlite (P:70).
2. **`#![forbid(unsafe_code)]` everywhere.** There are no unsafe islands (P:71).
3. **`Cx` everywhere.** Canon rules and Lantern procedures run with **no clock, entropy, network or filesystem** capability. "Today" must be a declared input (P:72). This matches franken_pipelines' asupersync lab determinism directly.
4. **Exactness is constitutional.** Amounts are `{unit, mantissa: i128}`. Every rounding, allocation and FX step is law-named. There is no tolerance (P:73).
5. **Append-only.** Correction is supersession with lineage. Derived data is "never more authoritative than the journal" (FA-INV-04) (P:74).
6. **Recorded time is never user-supplied.** `recorded_at` is the `CommitSeq`. Wall-clock instants enter only as journaled `TimeEvidence` ticks (P:75).
7. **Period law at commit.** A post-versus-close race is a substrate witness conflict, not a batch report (P:76).
8. **Authorization precedes observation.** Capabilities are macaroons with accounting caveats. SoD is a commit-time constraint (P:77).
9. **One artifact, three postures.** An embedded library, a CLI with robot mode, and an MCP server hosted by `fad`, which owns the single writer lease (P:78).
10. **Deterministic by default.** The same evidence closure gives byte-identical output and a certificate (P:79).
11. **Typed claims.** The order is invariant > proof > bounded_model > statistical > slo > benchmark (P:80).
12. **Costs are registered.** Every operation class maps to a substrate barrier chain (Appendix G) (P:81).
13. **Prohibited shortcuts.** No mutable balance column, soft delete, period flag flip, separate audit log, wall-clock-reading rule, or "interim" global lock. "Early code may implement a *subset* … never a substitute" (P:82).
14. **FrankenGraphDB is consumed, never forked.** Missing substrate capabilities get permanent-correct interim postures (P:83).

AGENTS.md repeats these as twelve doctrine rules and adds a list of things agents get wrong (AG:133–161). Two of them: "Do not convert currencies with a rate you typed. Rates are documents." and "Do not write to trunk from an Agent-profile capability."

### A.5 Review-round decisions that constrain topology (P:51–64)

- **One functional currency per book.** An entity with a different functional currency gets its own book, and reporting-currency amounts exist only as `Translation` outputs. US pipelines are USD-only, so this is harmless.
- **`Closed` stays adjustable** under `post_closed`. `Locked` is hard. Reopen needs a case.
- **Engagement objects are in-core**: materiality parameters, proposed adjustments and the summary of uncorrected misstatements (SUD).
- **Litigation production tooling ships in 1.0.**
- **US GAAP registry sets are the 1.0 deliverable.** IFRS is progressive. Nothing regulatory-utility (FERC or ASC 980) is planned.
- **Recorded time is CommitSeq.** Instants are TimeEvidence ticks, a permanent design.
- **The `fa` exit-code dictionary is a strict superset of `fgdb`'s.**
- **Native read path only.** FA calls `Database::query` and `execute_certified`.

### A.6 What this means for franken_pipelines

- FA is a **system of record with proofs, not a throughput engine**. The plan admits it "will not match TigerBeetle's transfer throughput, and should not claim to" (P:1268). One writer per book (P:1271).
- FA has **no regulated-utility vocabulary at all**. The repo contains zero occurrences of "FERC", "ASC 980", "regulatory asset", "AFUDC", "ASC 410", "ASC 815" or "take-or-pay" (grep across `*.md`, `*.toml` and `*.rs`). Everything pipeline-specific is either chart and statement data that franken_pipelines supplies, or upstream asks.
- FA's strongest gifts to a gym are four:
  - replayable certified rewards (A5);
  - unforgeable history, so an agent cannot "fix" last quarter (A1/A2);
  - draft and promotion separation, so agents propose and approver personas authorize (A6);
  - forensic procedures that can act as integrity monitors on agent behavior (A4, §11).

---

## B. Object model and kernel

### B.1 Substrate, books and coordinates

- **A book is one FrankenGraphDB database** (one directory, one `manifest.root`). It has three label-partitioned graphs: `ledger`, `evidence` and `system` (P:243).
- **Consumed substrate surfaces** (P:91–117; Appendix H P:2972–3010):
  - the single-writer `Database` (`WriteTxn` with point-read witnesses, first-committer-wins);
  - the Chronicle commit stream (`FOR SYSTEM_TIME AS OF SEQ`);
  - `delta_since` (change feed for registers);
  - `execute_certified`/`replay`;
  - `open_memory`;
  - Prism/`fnx` graph algorithms.
- **Planned substrate capabilities with FA interim postures:**
  - valid-time contracts (R-VT);
  - branches (R-BR; drafts are intent logs and scenarios are scratch-book replays);
  - Ripple materialized views (R-REG; FA's own maintainer actor);
  - escrow (R-ESC; `LimitCell` CAS);
  - MMR transparency (R-MMR; FA's journal-level accumulator, permanent);
  - UDF VM (R-VM; Canon tree-walking interpreter);
  - HLC instants (R-HLC; TimeEvidence ticks);
  - Graph-SSI (R-SSI);
  - erasure (R-ERASE; feature-flagged absence).
- **Coordinate.** `BookCoordinate { book, branch, known_at: Head|AsOfSeq|AsOfTime, effective: All|Period|Range|AsOf|YearToDate|InceptionToDate }`. The default is `trunk@head, All` (P:389).

### B.2 REA on a property graph (§4.1, P:241–304)

**Ledger vertices (P:249–265).** All are Strict schema.

| Vertex | Key properties |
|---|---|
| `Book` | `base_unit` (the one functional currency), `calendar_ref`, `gaap ∈ {USGAAP, IFRS, Tax, Statutory, Management, Custom}`, `mode: Full \| AdjustmentLayer(of)`, `opening_date` |
| `LegalEntity` | `functional_unit` = book base. Multiple entities make `legal_entity` a **mandatory balancing dimension** and the balance law holds per (unit, entity) (P:252). |
| `Account` | `type` (Asset, Liability, Equity(Contributed\|RE\|AOCI\|NCI\|FundBalance), Revenue(PL\|OCI), Expense, Contra, OffBalance, Memo, Statistical); `normal_balance`; `posting: Leaf\|Summary`; `unit_policy: Single\|AnyCurrency\|AnyUnit`; `closes_to`; `clearing_policy`; `control_of`; `dimension_requirements`; `balance_limit`; valid-time `[opened, closed)` (P:253) |
| `Dimension`/`DimensionValue` | Kinds: LegalEntity, CostCenter, Department, Project, Product, Region, Fund, Grant, Segment, Party, Custom (P:254). **Implemented:** only 8 fixed kinds plus legal_entity plus party, no Custom (`crates/fa-model/src/ids.rs:444`). |
| `Unit` | `kind ∈ {Currency, Commodity, Share, Time, Count, Custom}`, immutable `scale` (P:255) |
| `FiscalCalendar`/`Period` | Calendar kinds Monthly12, 4-4-5, 4-5-4, 5-4-4, 52/53-week, Custom. Period kinds Normal, Adjustment, Opening, Closing, Historical. States Future → Open → SoftClosed → Closed → Locked (P:256). |
| `Entry` | The atom, with inline legs (§B.3) |
| `Leg` | A derived projection |
| `Register` | A derived fold with TigerBeetle's four fields: debits/credits × posted/pending (P:259) |
| `Party` | Customer, Vendor, Employee, Bank, Investor, RelatedParty, Government, Other. **Implemented** (`rea.rs:49`): Customer, Vendor, Employee, Bank, RelatedEntity, BeneficialOwner, Regulator, Counterparty. |
| `Instrument` | Plan: BankAccount, Loan, Security, FixedAsset, Lease, Derivative, Wallet. **Implemented** (`rea.rs:99`): BankAccount, CreditFacility, Card, Security, Loan, Lease, Contract, CustodyWallet, Deposit. **No FixedAsset or Derivative.** |
| `Event` | The REA economic event. Plan: Sale…Depreciation plus Custom. **Implemented** (`rea.rs:707`): a closed 8-value enum (Sale, Purchase, Receipt, Payment, Shipment, Return, Accrual, Depreciation). **No Custom.** |
| `Subledger` | AR, AP, FixedAssets, Inventory, Payroll, Cash, Investments, Custom |
| Control objects | `RestatementCase`, `DraftSet`, `CloseRun`, `Scenario`, `StatementIssuance`, `MigrationRun`, `Engagement`, `ProposedAdjustment`, `TimeEvidence` … |
| Versioned data | `StatementDefinition`, `RegisterDefinition`, `RuleVersion`, `Policy` |

**Evidence vertices:** `Document`, `Attestation`, `BankLine`, `ImportReceipt`, `Principal` (human, service or agent, with program, model and session lineage), `Approval`.

**System vertices:** `Capability`, `AccessEvent`, `Finding`, `Certificate`, `Bundle`, `DecisionCard` (P:267–269).

**Edges (P:271–298):**
- `POSTS_TO`, `FOR` (dimension), `IN_UNIT`, `CHILD_OF` (valid-time hierarchies);
- `SUPERSEDES {kind: Reverses|Replaces|Reclassifies|Restates|Revises|Corrects|Resolves}`, `RESOLVES`;
- `DERIVED_FROM` (Entry→Event), `GENERATED_BY` (Entry→RuleVersion);
- `EVIDENCED_BY {role}`, `APPROVED_BY`, `ATTESTS`;
- `SETTLES`/`MATCHES`/`UNSETTLES` (open-item application and bank matching);
- `OWNS {pct}`/`CONTROLS {basis}`/`RELATED_TO {basis}` (valid-time ownership, the consolidation and related-party graph);
- `MIRRORS` (Instrument→GL account), `INTERCOMPANY_WITH`;
- `PAID` (derived Party→Party money-flow projection), `CITES` (Finding→evidence), `READ` (access log).

**Immutability model (P:304).** There are three kinds of object:
1. **Payload objects** (entries, documents, attestations, approvals, certificates) are immutable in every field.
2. **Lifecycle objects** (period, case, close run, draft, finding) have an immutable body. Their history is the sequence of `LifecycleTransition` control entries, and their status is a rebuildable projection.
3. **Projections** (legs, registers, open-item cells, LimitCell/UsageCell) are rebuildable and never authoritative.

A **control record** is an `Entry` of a control class with `legs = []` and a typed `ControlPayload`. Opening a period or activating a rule never fabricates zero legs.

### B.3 The canonical entry (§4.2 P:306–351; Appendix A P:2657–2716)

`Entry` is one vertex whose canonical payload holds its ordered legs inline. Fields:
- `class`, `effective_date: Option<DateDay>` (None only for book-scoped controls), `effective_period` (discriminator for adjustment and closing periods), `document_date`;
- `description: Erasable<String>`, `legs`, `control`, `unit_totals` (redundant, for O(1) balance checks);
- `base_totals` (functional-currency valuation with `fx_law_oid`, `rate_doc_oids` and one absorbed `residual`);
- `idempotency_key` (≤ 64 bytes);
- `origin: Intent|Rule{rule_version_oid,event_ref,inputs_digest}|Migration|Control|Sweep`;
- `principal_ref`, `session_ref`;
- `proposal_digest` (BLAKE3 of the proposal, which approvals bind), `approvals`, `evidence [{document_oid, doc_commit, role}]`;
- `supersession`, `pending {timeout_ns, resolution_of, disposition}`, `external_ids`, `tags` (≤ 32);
- `plan_certificate_oid`, `entry_digest`.

`LegPayload` has `{side, account_ref, amount, base_amount?, dimension_set (sorted), memo?, settles: [{target_leg, amount}]}`. Leg mantissas are **non-negative**. A reversal is a side swap, never a signed storno (P:359).

**Identity is derived, never allocated (P:391–393):**
- `vid(Entry) = H("fa:vid:entry:v1" ‖ book ‖ principal_scope ‖ idempotency_key)`;
- `vid(Reversal) = H(… ‖ target_vid)`, so two reversals of one entry collide as `AlreadyLive`;
- `vid(Account) = H(book ‖ code)`.

Duplicate keys become point conflicts, with no scan and no serialization point. This is the property that makes a simulator's idempotent outbox safe.

**Storage form.** The substrate stores scalars only, so an entry is a `_fa_payload: Bytes` plus scalar mirrors (`_fa_digest`, `class`, `effective_day`, `idempotency_key`). Legs mirror `amount: Decimal` when representable. FA-INV-16 checks that mirrors equal the payload (P:351).

**Limits (`registries/limits.toml`):** `max_entry_bytes = 8,388,608`, `max_legs_per_entry = 4096`, `max_batch_entries = 8190`.

**Statistical and memo legs (P:349).** Memo and OffBalance legs balance among themselves. Statistical accounts admit **single-sided** legs when the unit's `balance_policy = SingleSided`. Implemented single-sided units are `HOUR` and `EACH` (`registries/units.toml:116,125`).

### B.4 Folio, the posting kernel (§5, P:405–511)

**Pipeline (P:411–433).** There is exactly one door for writes:
1. ADMIT: capability check before observation.
2. RESOLVE: account codes at the effective date, dimensions, units, periods, open items.
3. CANON: rule evaluation under a stripped `Cx`.
4. ABACUS: exact totals, FX base valuation, allocation conservation.
5. LAWS:
   - balance per unit, per entity and base;
   - leaf-only, unit policy, required dimensions;
   - Appendix C admissibility, supersession validity, pending rules;
   - SoD, idempotency;
   - **post-evaluation authorization of every generated leg**.
6. PLAN: legs, register deltas, period decision, SoD decision, evidence heads and certificate. This is what `--dry-run` returns.
7. COMMIT: one bounded substrate transaction with point-read witnesses on Period state, Account effectivity and open items.
8. ACK: `EntryRef{vid,digest}`, marker, certificate, `next_actions`.
9. DERIVE: asynchronous register maintenance.

Steps 1–6 are pure on a pinned snapshot. "The period closed between my dry run and my commit" is a typed conflict (exit 6), not a silent post (P:435).

**Balance law (P:437–443; FA-INV-01 P:2911).**
- Debits equal credits exactly **per unit**, per (unit, legal_entity) in multi-entity books, and in base (functional) currency under the FX law.
- The rounding residual is absorbed into one designated converted leg's valuation, never a new leg.
- Cross-unit settlement routes through a registered `AnyCurrency` conversion account with explicit realized-FX legs.
- `ApplyPayment`/`ApplyReceipt` carry typed `differences` (Discount, ShortPay, Writeoff, BankCharge, RealizedFx) "so no difference between cash and the open amount ever becomes a plug".
- An unbalanced proposal is refused with the per-unit imbalance. A residual leg may be *suggested*, never applied.

**Why this matters for pipelines.** The per-unit balance law works for any unit, not only currency. If a balanced `DTH` (dekatherm) or `BBL` unit existed, a **volumetric system balance** would be enforced by the kernel: receipts = deliveries + fuel + LAUF + Δinventory/linefill + Δimbalance. Every volumetric entry would be refused unless it balances in Dth. This is FERC Form 2's "Gas Account" identity as a commit-time law (see E). The blocker is that no such unit is registered (C.6).

**Registers are folds (P:445–457).** Cell key: (book, branch, account, unit, period, dimension_subset_key). A read is `register ⊕ fold(tail)`, so it is never stale in the answer. `RegisterCheckpoint`s bound historical folds. `fa verify registers` refolds and compares `fold_digest`. Functional-currency folds are separately registered measures (P:447). The interim maintainer runs over `delta_since`.

**Two-phase entries (P:459–469).** `Pending` reserves amounts. Exactly one `Resolution` resolves it, with disposition `Posts{source_ordinals}` (a per-leg balanced sub-vector), `Voids` or `Expires`. Rules:
- resolution is unique by identity;
- expiry is a journaled sweep at committed TimeEvidence ticks;
- every resolution removes the full original pending amount;
- availability equations follow TigerBeetle's semantics.

Pipeline use: nominations or credit holds, prepayments and capacity-release escrow. All would be mechanically representable, but TimeEvidence makes expiry tick-driven (see D.8 on simulated clocks).

**Limits (P:471–475).** Account `balance_limit` is an escrow domain. Until escrow lands, it is a per-account `LimitCell` CAS. `Balancing` legs move `min(requested, available)`.

**Subledgers (P:477–479; FA-INV-12).**
- A native subledger is **one control leaf with a required `party` dimension plus the open-item graph**, never an account per customer.
- An external subledger posts a summary entry that names the digest of the detail batch it summarizes.
- A batch whose detail does not fold to the summary is refused.

This is the mechanism mining uses, and pipelines should use it too: shipper billing detail stays in the sim and summaries go into FA.

**Application and reconciliation (P:481–487).** `settles` on legs creates `SETTLES` edges. Over-application is refused. A reversal derives `UNSETTLES`. Open amount = original − ΣSETTLES + ΣUNSETTLES. Bank lines are matched by `MATCHES {method, confidence}`. Heuristic matches are proposals that a principal confirms. Open items also carry **maturity terms** (Appendix A extension 33, P:2621–2640): installment due dates, Disputed status and due-date aging, with v2 covering debit receivables.

**Batches, migration, idempotency (P:489–505).**
- `PostBatch` is atomic and ordered, one substrate transaction.
- Migration uses staged `MigrationRun`s (OpeningOnly | PeriodBalances | FullDetail), invisible until `Finalize`, which ties out to legacy trial balances.
- Idempotency: the same key with the same canonical request returns the recorded outcome. The same key with different bytes is refused (`IDEMPOTENCY_CONFLICT`, FA-REF-032). Outcomes are durable before acknowledgement.

**Write-path choreography (P:507–511).** One publication per commit (capsule-first, marker-last, two fsyncs). There is **no group commit** (R-GC). Batching happens at the intent level. Aggregate-dependent plans (Closing, Revaluation, PriorPeriodAdjustment) need `current_head == aggregate_basis_seq` at publication. `registries/intents.toml` classifies each intent class as `point` or `aggregate`.

### B.5 Abacus, exact money (§6, P:515–553)

- **Amounts.** `Amount{unit, mantissa: i128}` at the unit's immutable scale. Products and quotients use arbitrary-precision intermediates from FrankenSymPy (`fsym-bigint`, `fsym-rational`, `fsym-budget`) under a `Cx`-backed `ArithmeticBudget` (P:519–523). `fgdb-bigint` is the independent oracle.
- **Rates.** `Rate` is a reduced `BigRational` with a canonical `FAR` codec (P:549).
- **Rounding laws** (P:527): HalfUp, HalfDown, HalfEven, HalfAwayFromZero, HalfTowardZero, Ceiling, Floor, TowardZero, AwayFromZero, plus regime laws.
- **Allocation laws** (`registries/allocation_laws.toml`), all implemented: LargestRemainder, ProRataResidualToNamed, **Waterfall** (line 28), **Tiered** (line 40; marginal bands with per-band destination weights, P:533), EqualSplitResidualFirst, **ByUnitsThenValue** (two-key; R:2366–2380). Each conserves totals exactly.
- **FX laws** (`registries/fx_laws.toml`): 11 laws, including SpotClose, PeriodAverage, SettlementCarryingBasis, TranslationCurrentRate, RemeasurementTemporal, RemeasurementIas29Hyperinflation, YearEndCloseCarrying and SettlementSpotCarrying, plus difference kinds (Discount, ShortPay, Writeoff, BankCharge, RealizedFx).
  - **Rate documents are currency-only.** The CLI contract says "base_unit is the book's functional currency, quote_unit is the foreign currency" (`crates/fa-cli/src/fx.rs:26`). There is no commodity price Rate (USD/Dth, USD/bbl).
- **Lot laws** (`registries/lot_laws.toml`): FIFO, LIFO (US-GAAP and US-TAX only, refused under IFRS), SpecificId, WeightedAverage.
  - A **Lot** is a paired (quantity leg, cost leg) open item on an `AnyUnit` account. Relief creates `RELIEVES{quantity,cost}` (`crates/fa-registers/src/lots.rs` header; P:545).
  - `fa dispose` derives inventory relief under the account's journaled lot law.
- **Conversion laws** (`registries/conversion_laws.toml`) carry exact rational factors (hours↔days, troy oz→g, splits). They name units (`XAU_OZ`, `GRAM`, `KG`, `OZ`, `DAY`, `DOZEN`) that **are not in `units.toml`**, which has 13 units: USD, EUR, GBP, JPY, CHF, CAD, AUD, KWD, BTC, ETH, SHARE, HOUR, EACH. Those conversion rows are latent.
  - "Implicit conversion forbidden". Mcf→Dth uses a **variable** heat-content factor that comes from measurement, so it could never be a fixed `ConversionLaw` row.

### B.6 Almanac, time, periods and close (§7, P:557–603)

- **Axes (P:561).** Known-at is `CommitSeq`, effective is a civil `DateDay`, and branch is the third coordinate. Omitted known-at means head and omitted effective means all time. Neither ever means "now".
- **TimeEvidence (P:569–573).** `fad` journals ticks `{observed_utc_ns, source: DaemonClock|AuthorityDocument|SubstrateMarker}`. `AS KNOWN AT <instant>` resolves through tick brackets. Timed holds, auto-reversal schedules and capability expiry key off **committed ticks**.
- **Calendars (P:575–577).** Monthly12, 4-4-5 family, 52/53-week and Custom are pure generators with golden vectors through 2100. Adjustment, Opening and Closing periods are ordinary periods. A book has one calendar.
- **Period law (P:579–583; FA-INV-03; Appendix C P:2832–2856).**

  | Class \ State | Open | SoftClosed | Closed | Locked |
  |---|---|---|---|---|
  | Original | Admit | `post_softclosed` | Refuse | Refuse |
  | Adjusting, Reclassification, Replacement | Admit | Admit | `post_closed` + 1 approval | Refuse |
  | Restatement | Refuse | Refuse | inside Approved case, `restate`, 2 approvals | same |

  Migration is admitted only in Historical or Opening periods inside an open run. Every transition is a `PeriodControl` entry with approvals.
- **Selectors (P:585–587).** `AS KNOWN AT`, `FOR PERIOD`, `EFFECTIVE AT|BETWEEN`, `AT BRANCH`, `AS ORIGINALLY REPORTED` (pinned to the first `StatementIssuance`, else the first Lock), `AS ISSUED TO <audience>`, `AS REPORTED IN <certificate>`.
- **Close (P:589–591).** `CloseRun` is a DAG of `CloseTask`s, rehearsed on a branch first.
  - Year-end `Closing` entries are incremental (they re-close only deltas).
  - `closes_to` routes nominal accounts to retained earnings, AOCI or fund balance.
  - No opening-balance entries exist except Migration.
  - Stock versus flow is a property of the statement line.
- **Accruals (P:593–595).** `auto_reverse_on` mints a scheduled reversal at the later of a tick or the period-open batch. Schedules are cancelled by lineage. `RecurringSchedule` mints proposals at ticks.

### B.7 Palimpsest, classes, supersession, restatement, migration (§8, P:607–664)

- **Entry classes (P:611–634):** Original, Pending, Resolution, Reversal, Replacement, Reclassification, Adjusting, Closing, Allocation, Revaluation, Elimination, Migration, Revision ("little r"), Restatement ("Big R", ASC 250), PriorPeriodAdjustment, PeriodControl, SchemaControl, PolicyControl.
  - Note: `registries/intents.toml:62` says Elimination is "currently unsupported by the posting kernel".
- **Netting laws (P:636–640).** Reverses is an exact negation preserving original valuations. Replaces is paired with its reversal in one batch. Reclassifies is a partial negation plus new legs. Restates, Revises and Corrects are deltas.
  - Reason codes (`reason_codes.toml`): DataEntryError, WrongAccount, WrongPeriod, WrongAmount, Duplicate, **EstimateChange**, **PolicyChange**, Fraud, AuditAdjustment, **RegulatoryDirective**, Other.
  - RegulatoryDirective fits FERC-ordered refunds, disallowances and reclassifications natively.
- **Restatement case lifecycle (P:642–646).** Proposed → Determined (8-K 4.02 clock) → Rehearsed (diff certificate) → Approved (dual control, approvers did not prepare) → Posted (one batch) → Disclosed → Closed. `PolicyChangeRetrospective` uses the same machinery.
  - Pipeline use: a FERC audit finding that forces reclassification of prior-year O&M to plant, or an ASC 980 discontinuation.
- **Erasure (P:652–660).** Amounts, accounts and lineage are never erasable. PII fields are `Erasable<T>`. Crypto-erasure is an unavailable feature-flagged absence. `LegalHold` pins scope.
- **Migration (P:662–664).** Three modes with a cumulative tie-out chain. Legacy recorded time is provenance only (`AS KNOWN AT` before genesis returns `BeforeBookGenesis`). In the interim, legacy open items are imported net of their applications.

### B.8 Docket, evidence (§9, P:668–696)

- **Document (P:672).** Content-addressed, with a public commitment `doc_commit = BLAKE3("fa:doc:v1"‖kind‖length‖chunk_root)` over a 4 KiB chunk Merkle tree, which allows redacted disclosure of chunks. Storage is inline by default, or external with a fetch proof.
  - Kinds are **registry data** (`registries/evidence_policy.toml`): Invoice, Bill, Receipt, Contract, BankStatement, Check, WireConfirmation, Remittance, PurchaseOrder, ReceivingReport, Rate, Confirmation, Representation, BoardMinutes, CourtOrder, Memo, Email, Spreadsheet, Image, Disclosure, Workpaper, Other.
  - There are no meter statements, measurement tickets, tariff sheets, FERC orders, nominations or gas-quality reports.
- **Provenance closure and evidence minimum (P:676; FA-INV-05).**
  - An Intent-origin Original, Adjusting or Reclassification entry needs at least one admissible document, or an explicit `ManualAssertion` with a reason code.
  - A Rule-origin entry inherits its event's evidence.
  - Supplemental evidence is a new object.
- **Custody grades (P:680).** ThirdPartySigned, Connector, HumanUpload, AgentUpload, Generated.
  - An entry whose only evidence is AgentUpload or Generated is **self-sourced**. The Agent profile may commit it only on a draft, and promotion needs a human `Reviewed{against}` attestation.
  - Parsed text served to agents is marked `untrusted_content`.
  - Anything a simulator generates is `Generated`. That forces the "evidence triple" pattern described in D.3.
- **Attestations (P:684).** Signed claims: Prepared, Reviewed, Reconciled, `RegisterEquals` (an immutable balance assertion with drift monitoring), Confirmed, Examined, Represented.
- **Bank formats (P:688).** camt.052/053, BAI2, OFX/QFX, MT940, CSV. Statement continuity is checked.

### B.9 Canon, typed intents and rules (§10, P:700–765)

**Intent catalog (P:708–734; fields at Appendix B, P:2795–2830):**
- PostEntry, PostBatch, RecordEvent;
- RecordInvoice/RecordBill, ApplyPayment/ApplyReceipt;
- Reserve/PostReserve/VoidReserve, Accrue/Defer, Reclass, Reverse/Replace, Allocate;
- Revalue/Translate, Depreciate/Amortize;
- MatchBank/ConfirmMatch/AssertBalance;
- chart, period, close, case, evidence, Migrate;
- IssueStatements, engagement and production;
- governance (IssueCapability, LegalHold, ErasureCut);
- drafts and scenarios (ForkDraft, PromoteDraft, ForkScenario, DiffBranches).

Every intent returns `{outcome, entry_refs, plan_certificate, register_deltas, warnings, next_actions}`. Irreversible classes (LockPeriod, PostCase, ErasureCut, Migrate) **require** `confirm_plan`. Amounts are strings like `"1234.56 USD"`. JSON numbers are refused (P:2830).

**The planned rule language (P:736–753)** is total, pure and typed. It allows folds over declared inputs, table lookups (`tax_table.apply`, `revenue_map[…]`), quantity × price with unit typing, and law-named rounding. Rule versions are content-addressed and activated by `PolicyControl` with an effective range. Different books can bind different rule versions to the same event (P:753).

**The implemented grammar is far narrower** (`crates/fa-canon/src/parse.rs:4–16`):

```text
rule    := 'rule' NAME 'v'N 'for' 'event' KIND ['produces' CLASS] '{' [inputs] [authority] stmt* '}'
type    := 'date' | 'amount' '(' "UNIT" ')'
term    := factor (('*' | '/') INT)* ['round' LAW]
factor  := '(' expr ')' | "AMOUNT UNIT" | NAME | 'event' '.' 'resource' '(' "LABEL" ',' "UNIT" ')'
```

Consequences:
- Multiplication and division are **only by integer literals**. There is no variable × rate, no tables, no conditionals and no folds.
- Input types are date and amount only.
- The event kind must be one of the 8 fixed kinds.
- Outputs are Original or `produces Adjusting`.
- An `authority` block bounds the rule's generated cells with gross ceilings.

Mining recorded the same: "Canon cannot multiply variables, divide or use tables… Canon rules are **account determination only**" (M:4298).

Implemented workflow (R:2582–2610): `fa rule check|propose|list|show|activate` (dual Human approvers) `|eval|derive|backtest|test`. `derive` is re-derived inside the commit and refused unless it reproduces exactly (FA-INV-05 rule-reproduction).

### B.10 Statements and Concordat (§12, P:829–853)

- **Definitions as data (P:833).** `StatementDefinition{kind, lines[{code, mapping: AccountSetExpr|Formula, sign, subtotal_of}], comparatives, presentation_unit, rounding_law}`.
  - The mapping must partition leaf accounts (FA-INV-04 `mapping-partition`).
  - RollForward lead schedules, cash-flow classification and `tieout.filing(xbrl)` are included.
  - **Implemented:** company layouts are activated by two Human approvers (R:229–260). Custom statements can be functional-currency and presentation-rounded with residual lines.
- **Multi-book (P:835–837).** There is one Book per basis. `AdjustmentLayer(of)` books hold only reason-coded differences (the SAP extension-ledger pattern). `recon.book_to_book` is the M-1/M-3 bridge.
  - **Implemented:** `fa recon anchor|post|book-to-book|intercompany` (`registries/verbs.toml`, verb `recon`; `crates/fa-journal/src/adjustment_layer.rs`). Plan V27 still lists "cross-book basis layers" as remaining (P:2491), so treat this as partial.
- **Consolidation (P:839–841).** `ConsolidationRun` on a branch, eliminations by rule, NCI and CTA.
  - **Implemented** (`crates/fa/src/consolidation.rs` header): single-book, multi-entity, shared functional unit, "single-parent ownership forests", eliminations from `OWNS` edges and account roles, NCI, an equity proof. "**Nothing is posted**."
  - Cross-book consolidation and posted eliminations are deferred to `fa-76hy`.
- **FX (P:843–845).** Remeasurement (temporal method) and Translation (current-rate method, CTA) are distinct, delta-cumulative laws.
- **Regulatory schedules and XBRL (P:851–853).**
  - **Implemented:** FFIEC 041 and FR Y-9C schedules (`crates/fa-statements/src/regulatory.rs:32`, `enum RegulatoryForm` is closed). Edit registries `registries/regulatory_edits/FFIEC041@2026Q1.toml` are labeled "ILLUSTRATIVE".
  - XBRL 2.1 export is validated against a vendored US-GAAP calculation linkbase.
  - **FERC forms and the FERC XBRL taxonomy are absent.**

### B.11 Lantern, forensics (§11, P:769–825)

Procedures are registered, deterministic, certified computations under a stripped `Cx`. Output is `statistical`-class evidence, never an invariant (P:773, P:805). Families:
- **JET (P:777):** unusual accounts and preparers, period-end timing, post-closing, thin descriptions, round amounts, manual-versus-rule, weekend, self-approved, suspense aging, intercompany unmatched;
- **digit analytics:** Benford, threshold splitting / structuring, relative size factor, duplicates, sequence gaps;
- **graph:** related-party exposure, circular flows, layering, concentration, communities, kiting, Ponzi motif, shell signature;
- **tracing laws:** LIBR, FIFO, LIFO, pro rata, restitution;
- **solvency and lookback:** preferences with computed defenses, fraudulent transfer, `damages.but_for` on scenario branches;
- **reconciliation, cutoff, aging, matching, sampling:** MUS with seeds, `completeness.unrecorded_liabilities`, `events.subsequent`, **`expense.capitalization`**, `party.master_changes`, `payroll.ghost`.

Populations are selected by **account role** (`registries/account_roles.toml`, 17 roles: suspense, intercompany, receivable, payable, fixed_asset, accrued_expense, inventory, cash, investor_capital, …), never by code or name.

There are 71 registered procedures, 12 corpus-calibrated (P:1412). Findings are immutable vertices with `CITES`. Review and dismissal carry lineage. Engagement objects (§11.12, P:825) cover materiality parameters, ProposedAdjustment, SUD under rollover and iron-curtain methods, confirmations, and AS 1215 documentation lock.

**Gym relevance.** `expense.capitalization`, `jet.period_end_timing`, `jet.manual_vs_rule`, `reversal.patterns` and `cutoff.period_boundary` are ready-made monitors for agents that game earnings or DCF. Two examples: capitalizing integrity O&M, and pushing maintenance capex into growth.

### B.12 Notary, proofs (§13, P:857–891)

- **Journal accumulator.** A Merkle Mountain Range over leaf envelopes in commit order, kept off the write path.
- **TransparencyCheckpoints** are signed by the book key and optionally cosigned by **witnesses** (auditor, regulator) under a WitnessPolicy (P:869).
- **Bundles (`.fab`)** are deterministic. They contain entries, provenance closures, inclusion proofs, register fold proofs, statements and findings. A detached `ProductionReceipt` signs the body (P:871).
- **Completeness scopes** are labeled precisely (P:861): SeqRangeComplete, ScopeIndexComplete, FilterAttested.
- **`fa-verify`** is std-only with its own BLAKE3 and Ed25519 (P:879).
- **Replay certificates (P:891).** Every report names its full closure. `fa certificate status` returns `Current|SupersededBy`.

Pipeline relevance:
- A FERC auditor or rate-case intervenor persona can be a checkpoint witness.
- A Page 700 or Form 2 schedule can be filed as a certified, replayable artifact.
- `AS REPORTED IN <certificate>` reproduces the exact filed numbers years later. That is the core of rate-case evidentiary hygiene.

### B.13 Steward, governance and SoD (§14, P:895–921)

**Caveats (P:903):** books, entities, account subtrees, periods, dimensions, `ops` (a closed list), classes, `amount ≤`, `daily_total ≤` (UsageCell CAS), `known_at ≤ seq`, `branch = <draft>`, redaction, `expires_at`, `requires_dry_run`. Authority is re-checked at commit.

**SoD (P:909):** `sod_policy.toml` defines approver counts, roles and exclusions for Restatement, PPA, Reopen/Lock, ActivateRule, ErasureCut and IssueCapability(restate).

**Profiles (P:913):**
- **Agent:** branch-confined and dry-run-required. It cannot approve, close or restate. Creating a Party or Instrument, or changing bank identifiers, needs promotion by a human. An agent approver never shares a model family with the preparer.
- Preparer, Approver, Controller, Auditor, Regulator/Examiner, Investigator, Receiver/Trustee, Production, Witness.

**Implementation.** `fa-steward` is a 107-line crate. Evaluation lives in `fa-policy` (10.8 KLOC). SoD binds **asserted** principal names in the owner posture, and approvals are not yet principal-signed (V19, P:2483). Mining labels FA SoD evidence "HYPOTHESIS-grade" until V19 closes (M:4302).

### B.14 Teller, the agent surface (§15, P:925–1086; Appendix D P:2858–2899)

- **One verb registry** (`registries/verbs.toml`, 849 KB) generates the CLI, the daemon RPC and the MCP tools. A parity gate fails CI on drift.
- **Robot mode.** NDJSON envelope `{v, event, book, coordinate, data, certificate, authority, warnings, next_actions}`.
- **Exit codes** `0/2/3/4/5/6/7/8`; 1 is never emitted:

  | Code | Meaning |
  |---|---|
  | 0 | ok |
  | 2 | usage |
  | 3 | accounting-law refusal |
  | 4 | environment |
  | 5 | foundation or I/O |
  | 6 | conflict |
  | 7 | safety block |
  | 8 | verification failure |

- **Refusals** are objects `{refusal_id, code FA-REF-NNN, what_failed, where, why{law|policy|matrix}, fix{command}, alternatives}` (P:2864).
- **Intent inference** suggests but never executes a corrected write verb (P:996).
- **Mega-commands:** `fa triage --json`, `fa next`, `fa explain balance`, `fa doctor`.
- **MCP** clusters have at most 7 tools each, with at most 40 exposed by default. Amounts are strings only. Mistake detectors catch floats, instants given as dates, summary accounts and self-approval (P:1018).
- **Embedded API.** `fa::Book::open → session(cap) → plan(intent) → commit(plan)`. Every method takes `&Cx` (P:935–959). `AsyncBook<V>` accepts the host's purpose contexts and filesystem, so the lab runtime can drive it (R:2014–2038).
- **Drafts** are intent logs promoted by replay with full revalidation. **Scenarios** are deterministic replays of the trunk prefix plus scenario intents into an `open_memory` scratch book, with a `SeqMap` and `scope: accounting_objects_only` (P:961).

### B.15 Verification doctrine, invariants, costs, foundation ledger

- **16 invariants** (Appendix F, P:2909–2926):

  | ID | Invariant |
  |---|---|
  | FA-INV-01 | balance |
  | FA-INV-02 | append-only |
  | FA-INV-03 | period law |
  | FA-INV-04 | registers are folds |
  | FA-INV-05 | evidence closure |
  | FA-INV-06 | exactness |
  | FA-INV-07 | bitemporal visibility |
  | FA-INV-08 | supersession lineage |
  | FA-INV-09 | idempotent intents |
  | FA-INV-10 | authorization and SoD |
  | FA-INV-11 | determinism and replay |
  | FA-INV-12 | subledger = control |
  | FA-INV-13 | cross-book and consolidation conservation |
  | FA-INV-14 | tamper evidence |
  | FA-INV-15 | two-phase and limits |
  | FA-INV-16 | projections = payload |

  Each is split into clauses with checker entrypoints and `waiver = "forbidden"`.
- **Oracles.**
  - `fa-reference` is an independent single-threaded oracle with its own limb arithmetic and no engine dependency (P:1100).
  - External oracles: Beancount/hledger differential, TigerBeetle corpus, ADS/SAF-T round trips, XBRL, and public forensic case studies (P:1104–1111).
  - `fa-sim` runs the whole system under the asupersync lab with DPOR and crash points (P:1115).
- **Operation-cost registry** (Appendix G, P:2942–2970). Each class maps to substrate transactions. A single-entry post is 1 publication. "No hot object on the write path" has two scoped exceptions: LimitCell and UsageCell.
- **Performance gates** (§17, P:1145–1167) are provisional, for example single-entry post p99 < 15 ms warm and batched ≥ 20k entries/s. **"0/20 SLOs are active"** (P:1428).

---

## C. Implementation reality

### C.1 Headline

From the README banner (R:24–27):

> "Status (2026-11-23): implementation in progress."

The workspace already has a broad set of working parts:
- library, CLI, daemon with writer lease, and MCP tools;
- exact money and calendars;
- G0 registries;
- chart templates, periods, posting and reversal;
- register folds and verify targets;
- certified trial balances, statements and open-items reports with byte-for-byte replay;
- StatementIssuance with as-originally-reported, as-issued-to and as-reported-in views;
- `fa explain` (7 subjects);
- `fa query` (GQL plus the FA profile);
- signed checkpoints, `.fab` bundles and offline `fa-verify`;
- Lantern;
- drafts and scenarios;
- the full restatement-case lifecycle;
- reviewed CloseRuns with a **bounded task DAG** (automatic task generation still open, `fa-4o0`);
- issued capabilities and AccessEvents;
- "Accrue and Defer … invoke explicitly selected Canon rules in the Adjusting family … the first rule-backed business-intent family; broader business-intent dispatch remains open (`fa-c34`)".

**Qualification is RED (P:1287–1433).**
- On 2026-11-22 the reviewed source failed to build the CLI README harness (E0425 and E0499 at `cli.rs:7113` and `matching.rs:126`). This was later repaired: Tier 0 passed at `46e48c36`.
- The full gate has never produced a release verdict.
- 0 of 20 SLOs are active.
- All 7 Lean lanes and 4 model lanes are dormant.
- The forensic procedure grew from 4,174 to 40,473 vertex-scan rows between 1k and 10k entries (R:24).
- Scoreboard: of 55 §19 criteria, 36 are declared working, 2 are lawful refusals and 17 are absent. By gate:

  | Gate | Working / total |
  |---|---|
  | G0 | 13/13 |
  | Genesis | 9/11 |
  | G1 | 5/7 |
  | G2 | 6/10 |
  | G3 | 3/8 |
  | G4 | 0/6 |

  Four "working" probes accept observations too weak to settle them (P:1416–1418).

**Beads.** `.beads/issues.jsonl` holds 522 issues: 242 closed, 160 in progress, 120 open.

### C.2 Crates (measured: `.rs` LOC / `#[test]` count; 1.18 MLOC and 7,535 tests in 1,478 files)

| Layer | Crate | LOC | Tests | Notes |
|---|---|---:|---:|---|
| Foundation | `fa-money` | 9,931 | 125 | Abacus, FrankenSymPy rationals |
| | `fa-time` | 3,662 | 48 | calendars, civil dates |
| | `fa-registry` | 18,709 | 107 | generated registry readers and G0 checks |
| Model | `fa-model` | 14,664 | 94 | REA enums, ids, entry codec |
| Laws | `fa-canon` | 5,133 | 28 | narrow grammar (B.9) |
| | `fa-policy` | 10,803 | 71 | caveats, SoD, ceilings |
| | `fa-intents` | 2,528 | 21 | |
| Kernel | `fa-journal` | 202,404 | 1,277 | Folio |
| | `fa-registers` | 53,512 | 284 | maintainer, lots, folds |
| | `fa-escrow` | 390 | 5 | LimitCell |
| | `fa-palimpsest` | 1,830 | 15 | |
| Evidence | `fa-docket` | 3,659 | 10 | |
| | `fa-notary` | 30,503 | 256 | accumulator, bundles, in-house Ed25519 |
| Analytics | `fa-statements` | 16,813 | 80 | includes `concordat.rs` and `regulatory.rs` |
| | `fa-lantern` | 48,681 | 300 | |
| | `fa-query` | 5,148 | 31 | |
| Governance | `fa-steward` | 107 | 1 | effectively a stub |
| Interop | `fa-formats` | 28,132 | 193 | ADS, SAF-T, XBRL, camt/BAI2/OFX/MT940, Beancount/hledger, Part 370, load files |
| Surface | `fa` (facade) | 217,182 | 1,340 | consolidation, certificates, scenarios |
| | `fa-cli` | 233,563 | 1,066 | `cli.rs` is 1.1 MB |
| | `fad` | 12,447 | 79 | |
| | `fa-mcp` | 22,192 | 132 | |
| | `fa-verbs` | 2,659 | 21 | |
| | `fa-demo` | 2,930 | 3 | |
| Verification | `fa-verify` | 150,300 | 1,251 | std-only |
| | `fa-reference` | 13,674 | 38 | |
| | `fa-oracles` | 43,011 | 551 | WorldCom, Enron, BLMIS cases |
| | `fa-gen` | 2,587 | 5 | |
| | `fa-bench` | 7,997 | 35 | |
| | `fa-conformance` | 2,573 | 15 | |
| | `fa-fuzz` | 2,255 | 12 | |
| Tools | `registry-check` | 2,738 | 21 | |
| | `xtask` | 3,852 | 20 | |

**Planned but uncreated:** `fa-types`, `fa-claim`, `fa-sim-harness`, **`fa-concordat`**, `fa-sim` (P:1458 refresh). Multi-book and consolidation live inside `fa-statements` and `fa`.

**Pins (Cargo.toml):**
- asupersync git `78b64636` (=0.5.0), `default-features = false`;
- fgdb git `1f854205` (a newer backport than the plan's `b323bd17`);
- toolchain `nightly-2026-08-31` (`rust-toolchain.toml`);
- fastmcp-rust 0.12.0 at `1fd4b6c4`, in `fa-mcp` only.

### C.3 CLI verbs actually present (`registries/verbs.toml`: 89 `[[verb]]`, 304 events, 34 MCP clusters, 138 MCP tools)

| Family | Verbs (subcommands) |
|---|---|
| Orientation | `doctor`, `triage`, `next`, `capabilities`, `robot-docs (guide, exit-codes, examples, schema)`, `help`, `demo init` |
| Book and chart | `book (create, info, fork)`, `chart (import, list, show, templates, open, close, promote, role, roles, lot-policy)`, `unit list`, `law (list, show)`, `calendar (show, periods)`, `entity`, `party (add, relate, bind, identifiers, ownership, list)`, `instrument (add, profile, list)`, `dimension (add, list, require, close, constrain, constraints)`, `subledger (add, list, show, verify, detail, feed, verify-feed, reconcile-feed)` |
| Posting | `post`, `commit`, `batch`, `invoice`, `bill`, `receipt`, `payment`, `settle`, `accrue`, `defer`, `reclass`, `reverse`, `replace`, `reserve`, `post-reserve`, `void-reserve`, `resolve`, `allocate`, `depreciate`, `amortize`, `dispose`, `event (record, show, list)`, `rule (check, propose, list, show, activate, eval, derive, backtest, test)`, `schedule (recurring, asset, sweep)`, `fx (rate, routes, revalue, translate, remeasure)` |
| Time and close | `period (create, list, open, soft-close, close, lock, reopen)`, `close (map, routes, year-end, dry-run, start, status, step, run)`, `approve` |
| Branches | `draft (new, plan, list, show, promote, discard)`, `scenario (fork, run, list, show, diff, discard)`, `branch list`, `diff` |
| Restatement and audit | `case (open, determine, rehearse, approve, post, disclose, close, show, list, diff)`, `engagement (open, list, show, sud, file, complete, carry-forward)`, `adjustment (propose, book, pass)` |
| Reads | `tb`, `statement`, `gl (detail, roll-forward, aging, cash-flow, lots)`, `open-items`, `explain (balance, entry, evidence, refusal, period, register, lineage)`, `query`, `search`, `entry show`, `consolidate`, `cash-policy (define, activate, show)`, `recon (anchor, post, book-to-book, intercompany)` |
| Evidence | `document (add, read, redact, disclose, custody, erase, hold, attest, attach, extract, import, list, show, retention)`, `assert-balance`, `bank (import, fetch, match, confirm, unmatch, history, status, reconcile, reconciliation)`, `match three-way` |
| Forensics | `procedure (list, run, calibrate)`, `jet`, `benford`, `trace`, `sample (uniform, mus, stratified, evaluate)`, `finding (record, runs, list, show, review, export, replay)` |
| Proofs | `checkpoint (create, list, witness, witness-key)`, `proof (signed-checkpoint, checkpoint, state, inclusion, consistency, suffix, prefix, access-log, balance, evidence-disclosure)`, `bundle produce`, `production`, `produce`, `exhibit mark`, `replay`, `certificate status`, `verify (book, registers, entities, open-items, availability, usage, accumulator, projections, schedules, periods, fx-conversion, replay, close, export, search, retention)`, `registers (materialize, advance)`, `recover (projections, outcomes)` |
| Interop | `export (ads, saft, csv-gl, beancount, hledger, ndjson, xbrl, warehouse, part370)`, `migrate (open, stage, finalize, abandon, show, import)` |
| Governance | `capability (issue, list, show, revoke)`, `principal key`, `access log` |

Pipeline-relevant verb semantics, from verb summaries in `verbs.toml`:

- **`schedule asset` / `depreciate` / `amortize`.** "Immutable source-bound finite **straight-line** asset schedules". Each is bound to one acquisition leg with `--periods N --salvage` (`crates/fa-cli/src/asset.rs:23`). There is no group or composite rate method, no units-of-production method and no rate-change path.
- **`allocate`.** Allocates an explicit total or "a journal-derived period balance" across account and dimension cells under any registered law, with reviews and approvals.
- **`fx revalue|translate|remeasure`.** FX-only; there is no commodity version.
- **`consolidate`.** A single-book multi-entity read that posts nothing.
- **`recon book-to-book`.** Adjustment-layer and Schedule M-1 bridges.
- **`subledger feed|verify-feed|reconcile-feed`.** External-summary subledgers (FA-INV-12 external form).
- **`statement regulatory`.** FFIEC 041 and FR Y-9C only.
- **`chart import`** accepts a file or one of three templates: `us-gaap-smb`, `ifrs-sme`, `us-bank-call-report` (`templates/charts/`).

### C.4 Hard limits observed in code (these become upstream asks)

| Limit | Evidence |
|---|---|
| Units are a **compiled registry** of 13 rows. Books commit to the unit table. "Extra units in a newer executable are not silently installed into an older book." The authorized backfill is pending, and there is "no unit evolution". | `registries/units.toml`; R:485–508 |
| Rate documents are FX-only | `crates/fa-cli/src/fx.rs:26` |
| Canon: multiplication only by INT literals; inputs are date or amount only; no tables or folds; fixed event kinds | `crates/fa-canon/src/parse.rs:4–16` |
| EventKind is a closed 8-value enum | `crates/fa-model/src/rea.rs:707` |
| Dimension kinds are fixed at 8 (+ legal_entity, party) | `crates/fa-model/src/ids.rs:444` |
| No FixedAsset or Derivative instrument kinds | `rea.rs:99` |
| Elimination class unsupported by the kernel | `registries/intents.toml:62` |
| Consolidation is single-book and posts nothing; cross-book consolidation with CTA is deferred (`fa-76hy`) | `crates/fa/src/consolidation.rs` |
| RegulatoryForm is a closed enum (FFIEC041, FRY9C); edits are "ILLUSTRATIVE" | `crates/fa-statements/src/regulatory.rs:32`; `registries/regulatory_edits/` |
| Depreciation schedules are per-asset straight-line only | `crates/fa-cli/src/asset.rs:23` |
| Account types in the implemented registry are 8 tags (Asset … OffBalance) | `registries/account_types.toml` |
| Approvals do not yet bind `effects_digest`/`target_coordinate`; 66 of 90 shipped verbs lack invariant capability mapping (as of 11-20) | P:1488 (fa-0hs4.30) |
| Erasure is unavailable | P:654, R-ERASE |

### C.5 Performance and scale

- **Single writer, one publication per commit, no group commit** (P:509, P:1271).
- **Measured by mining (debug build):** per-post latency 118 ms rising to 439 ms over 300 posts, modeled as t(n) = 0.118 s + 1.07 ms × entries already in the book (M:4296, M:4704–4706). Mining treats this as KILL-1 risk (M:4400–4405) and files it as FD-FA-16.
- **FA's own evidence:** a forensic procedure's vertex scan grew 10× from 1k to 10k entries (R:24). `op_witness` metering missed O(N) scans in 4 of 9 operations (P:1488–1489, fa-0hs4.27).
- **Consequence for pipelines.** Plan on **summary posting**: per contract-month invoice, per system-month gas account and per close task. Keep the target book size at 10⁵ entries or fewer until FD-FA-16-equivalent work lands (see D.8 sizing).

---

## D. The mining integration contract as template (M:4260–4800)

### D.1 Doctrine (M:4270–4289)

1. **FA is the only book of record.** The consumer never computes an authoritative balance. Balances are FA folds cited by certificate. If an ERP exists, FA is a reconciling analytical book and every difference is a cited register item.
2. **The consumer owns operational truth and estimates; FA owns the mechanical record.** Every money-moving estimate enters FA as a certified computation document (`Workpaper`) on the entry it supports. Mining's list is NRV, depletion, ARO PV, impairment, MTM and royalties. The pipeline analogs are cost of service, AFUDC, depreciation, imbalance valuation, fuel trackers and ARO.
3. **No second posting universe.** Physical detail enters only as reviewed summaries (FA-INV-12 external form).
4. **Judgment is with humans.** Every policy choice is a named, versioned consumer policy object with an approver.
5. **Agents prepare; humans authorize.**

### D.2 Bridge mechanics (M:4305–4361)

- **Transport (M:4307–4315).**
  - Primary: `fad` hosts each book, and `fmine-fa-bridge` shells out to `fa --json`, using the NDJSON envelope, exit codes and refusal objects.
  - Fallback: a signed **intent outbox**. Intent bytes and idempotency keys are identical on both paths, so switching cannot double-post.
  - Agents use `fa-mcp` on drafts.
  - Embedded `fa::Book` is used **only** in a conformance workspace. "**No FA crate appears anywhere in the FrankenMining graph**" (M:6247–6256), so FA's toolchain and pins are not imposed.
- **Topology (M:4317–4324).** One book per (functional-currency group × primary basis), with `legal_entity` as the balancing dimension. Secondary and statutory books are full books until AdjustmentLayer is surfaced. A management book carries the metric tags. JV-operator books produce `.fab` bundles for partners. A non-operator imports the operator's certified statements as evidence. A `registries/books.toml` maps (site, entity) to books.
- **Granularity (M:4326–4335).** One external-subledger summary per (site, flow family, month, book). Close entries are one per site-month-book. Sales are per shipment or invoice. "**Truck-, assay- and shift-level postings are prohibited**."
- **Merkle-folded detail (M:4337–4347).**
  - Each (account, side, dimension tuple) becomes one external detail row whose `source_digest` is the MMR root of the consumer's ledger slice. That lets an auditor descend from an FA leg to daily movements.
  - Self-imposed limits are ≤ 128 rows, ≤ 32 legs and ≤ 8 KiB per entry. These are mining's limits; FA's are 4,096 legs and 8 MiB. Overflow splits deterministically.
  - Idempotency key grammar is `fmine1:<book>:<slot_kind>:<site>:<family|step>:<period>:g<gen>`. `gen` increments only via supersession.
- **Posting-slot automaton (M:4348–4361).**
  ```text
  Planned → Prepared{workpaper_digest} → Imported{doc_oid} → Reviewed{attestation}
          → Planned@FA{plan_digest} → Committed{EntryRef, cert}
  ```
  - exit 3 or 7 → Refused (human triage, never auto-modified);
  - exit 6 → Replan, or ALARM on IDEMPOTENCY_CONFLICT;
  - timeout → Indeterminate → reconcile by key;
  - drift → Replace (open period: Reversal + Replacement at g+1) or Adjusting EstimateChange (closed period).

### D.3 Evidence and principals (M:4363–4370)

Every summary cites the **evidence triple**:
1. the consumer's Workpaper (grade Generated);
2. at least one non-self-sourced document (survey, lab certificate, weighbridge, invoice);
3. an independent human `Reviewed{against: workpaper_digest}` attestation.

Service principals use Production or Preparer profiles with caveats (`entities ⊆ site`, `accounts ⊆ subtree`, `amount ≤`, `requires_dry_run`). They never use Agent on trunk.

### D.4 Interim postures (M:4372–4380)

| Gap | Interim posture | Switch-over |
|---|---|---|
| Metal units | Money-only legs; quantities in Workpaper rows | Prospective only, no back-posting |
| Custom dimensions | Chart-leaf encoding plus the eight-kind map; never repurpose `fund` or `grant` because they drive fund-balance closing (M:4299) | — |
| Custom events | PostEntry/PostBatch; RecordEvent only for Shipment and Sale | — |
| Tiered NCI and cross-book consolidation | Consumer computes attributable figures citing FA certificates | When `fa-76hy` lands, the consumer's computation becomes an oracle |

### D.5 Acceptance suite INT-FA-001 (M:4382–4398) and KILL-1 (M:4400–4407)

FA-ACC-01…13 are, in order:
1. envelope and exit dictionary;
2. identical PostBatch twice;
3. same key with different members → exit 6;
4. external Workpaper with 128 / 129 / non-folding rows;
5. Generated-only evidence refused on trunk;
6. Original into a Closed period → FA-REF-010, while Adjusting with approval is accepted;
7. replay is byte-identical;
8. bundle → `fa-verify`, and a 1-byte tamper → exit 8;
9. 10⁵-entry book: p99 ≤ 2 s per post;
10. unbalanced metal leg → FA-REF-001;
11. a second `fad` → FA-REF-018;
12. kill `fad` between dry-run and commit over 1,000 lab seeds;
13. PostBatch of external summaries.

KILL-1 has two tiers:
- **Scale (month 9):** if FA-ACC-09 fails, post monthly only.
- **Fit (month 15):** if units are still missing, build a local certified ledger with FA as a draft adapter.

"**Never fork FA, never build a GL**."

### D.6 Domain pack, metric engine, close (M:4439–4719)

- **Domain pack.** A 17-part pack in the consumer. Each part names what the consumer computes and which FA intent records it. Examples: NRV becomes `Adjusting` PostEntry; DD&A becomes an Adjusting rule with an amount input; hedges become PostEntry and Reclass; JV billing uses RecordInvoice and RecordBill.
- **Metric engine (M:4473–4560).**
  - One authority per number: FA owns actuals as certified rows, and the consumer owns definitions.
  - `metric(rules_version, inputs)` runs identically on plan and actual.
  - Variants are named adjustment layers.
  - An undecomposable gap is a refusal.
  - LMDI (log-mean Divisia index) waterfalls give exact, order-independent decomposition.
- **Close.** The consumer orchestrates 16 close steps. They become `CloseTask` vertices once FA's CloseRun is complete (M:4680–4701).
- **The binding constraint is human review, not FA's writer (M:4703–4719).** Monthly summaries keep reviewer utilization ρ ≈ 0.25. Daily summaries put it at ρ = 7.5.

### D.7 Mining's FA asks: which have since landed (from current FA code)

| Mining ask (M:8762–8777) | FA state at `86f817fa` |
|---|---|
| FD-FA-01 metal/mass units | **Still absent** (13 units). Conversion rows exist for unregistered XAU_OZ/GRAM. |
| FD-FA-02 tiered NCI, cross-book consolidation, CTA | Partial: single-book forests with partly owned intermediates, nothing posted. Cross-book still `fa-76hy`. |
| FD-FA-03 custom dimension kinds | **Absent** |
| FD-FA-04 custom REA event kinds | **Absent** |
| FD-FA-05 Canon expressiveness | **Absent** (INT-only multiply). Accrue and Defer dispatch to Adjusting rules. |
| FD-FA-06 non-currency Rate documents | **Absent** |
| FD-FA-09 FixedAsset/Derivative instruments; Depreciate/Amortize | Depreciate and Amortize **landed** (straight-line, acquisition-bound). Instrument kinds still absent. |
| FD-FA-10 AdjustmentLayer and book-to-book | **Landed at CLI** (`recon anchor/post/book-to-book`). Plan V27 still lists cross-book basis layers as remaining. |
| FD-FA-11 Tiered, ByUnitsThenValue | **Landed** |
| FD-FA-12 CloseRun DAG | **Partial**: a bounded task DAG with atomic completion and restart. Automatic task generation is open. |
| FD-FA-14 authenticated SoD (V19) | Partial: issued Human tokens exist, but there are no principal signatures on approvals. |
| FD-FA-16 O(n) per-post growth | Open |

### D.8 Adapting the template to franken_pipelines (DESIGN recommendation)

#### Book topology

Use one FA book per regulated legal entity per basis. Each interstate pipeline company is typically its own FERC respondent.
- **Primary book: FERC regulatory basis**, a full book with a Part 201 or Part 352 chart. FERC books are the jurisdictional books of record, and rate base and Form 2/6 derive from them.
- **GAAP book as an `AdjustmentLayer(of: FERC)`** holding reason-coded differences:
  - ASC 980 non-application;
  - cost-of-removal reclass;
  - AFUDC-equity versus ASC 835-20 capitalized interest;
  - purchase-accounting push-down versus FERC original cost with 114/115 acquisition adjustments.
- **A tax layer** for MACRS or bonus depreciation, with Schedule M-3 reason codes.
- **A management book** for DCF and segment tags.
- **A holdco/MLP consolidation book.** Cross-book consolidation is still missing in FA, so the sim computes it and cites certificates, exactly as mining does for JVs.

A gas pipeline and its affiliate gathering or storage companies are separate entities. In a single multi-entity book they can use FA's per-(unit, entity) balancing and native `consolidate`, because they share USD.

#### Posting granularity

Volumes are large. A mid-size interstate system might have 200–500 shippers, 1–3k contracts and 500–2,000 points, with daily scheduled quantities in the 10⁴–10⁵ contract-point-days per month range. **Never post daily nominations, allocations or meter reads.**

Post per month:
- shipper invoices, one per shipper-month (or external-subledger summaries per shipper class with Merkle-folded detail);
- one volumetric gas-account summary per system or zone, once balanced energy units exist;
- one entry per close task: depreciation by FERC plant account, AFUDC by project, ADIT, ad valorem tax accrual, fuel tracker true-up, imbalance cashout, regulatory asset amortization, rate-refund provision.

That is roughly 1–3k entries per book-month, or 12–36k per year. A 10-year episode then exceeds FA-ACC-09's 10⁵ envelope, so long-horizon episodes need either coarser posting or the upstream scale fix.

#### Gym loop (three tiers)

1. **Fast training mode.** A sim-internal shadow ledger runs on the same chart and laws for per-step rewards. It is never presented as authoritative (the analog of mining's G-BULL-1).
2. **Certified mode.** Evaluation, leaderboard and "audit" episodes post to FA monthly, and rewards come from certified FA reads (`fa tb/statement --certify`, `fa replay`).
3. **Differential conformance.** A shadow-ledger-versus-FA fold comparison runs on sampled episodes. This mirrors FA's own `fa-reference` doctrine (P:1100).

Agents run under the Agent profile on drafts. Simulated controller and approver principals promote. Lantern procedures run on every certified month as integrity monitors: `expense.capitalization`, `jet.*`, `reversal.patterns`, `cutoff.period_boundary`.

#### Embedded versus subprocess

franken_pipelines is asupersync-native, so embedding `AsyncBook<V>` under the shared lab runtime (R:2014–2038) would give deterministic virtual time, fault injection and fast `create_memory` resets. That is valuable for a gym.

The cost is adopting FA's exact pins in franken_pipelines' closure:
- asupersync `78b64636`;
- fgdb `1f854205`;
- `nightly-2026-08-31`;
- the patch-crates-io trick.

Mining rejected this to avoid pin coupling (M:6247–6256).

Recommendation: subprocess and outbox for the production posture (copying mining). An embedded lab adapter in an isolated `fpipe-fa-conformance` workspace for deterministic gym evaluation and FA-ACC-style tests.

#### Time

Gas day runs 9:00 a.m. to 9:00 a.m. Central Clock Time (NAESB). The sim should compute the gas day and pass it as `effective_date`. FA takes civil dates only and refuses instants (FA-REF-100).

Compressed simulated years break TimeEvidence-driven features: timed holds, scheduled reversals, recurring schedules and capability expiry key off committed ticks with `observed_utc_ns`. Run them under the lab virtual clock, or supply `AuthorityDocument` ticks. This needs an upstream "simulation clock" grade (F-12).

#### Idempotency grammar

Use `fpipe1:<book>:<slot_kind>:<entity>:<system|zone|contract-class>:<period>:g<gen>`, reusing mining's slot automaton.

#### Evidence triple

1. sim Workpaper (Generated);
2. third-party-like evidence: simulated meter or measurement statements, shipper-confirmed allocation statements, tariff sheets, FERC orders. All are Generated in a sim. A gym needs either an explicit "simulated third party" connector grade, or acceptance that every entry needs a reviewer attestation (F-9);
3. reviewer persona attestation.

---

## E. Pipeline accounting needs matrix

### E.0 Legend

- **NATIVE.** Works today with FA as implemented, using only data franken_pipelines supplies: chart files, dimension values, statement layouts and documents.
- **EXT-DATA.** Needs franken_pipelines-supplied definitions through FA's existing data mechanisms (chart import, custom statements with dual approval, account roles, allocation inputs, Workpapers). No FA code change.
- **EXT-PACK.** The amount is computed in the franken_pipelines domain pack and posted through generic intents (PostEntry, Accrue, Allocate, Reclass) with Workpaper evidence. FA records but does not compute.
- **UPSTREAM.** Needs FA code or registry change (see F).
- **MISSING.** No FA mechanism and no clean extension path.

### E.1 Matrix

| # | Need | FA mechanism | Class | Gap / note |
|---|---|---|---|---|
| 1 | FERC USoA gas chart (18 CFR Part 201): e.g. 101, 106, 107 CWIP, 108, 114/115 acquisition adjustments, 117.1–117.4 base and system gas, 164.1, 182.3, 186, 190/281–283 ADIT, 219 AOCI, 229 rate-refund provision, 230 ARO, 254; 403, 403.1, 407.3/407.4, 408.1, 410.1/411.1, 411.10, 418.1, 419.1, 432, 449.1; 489.1–489.4, 495; 806, 810, 812, 813, 823, 850–867, 920–935 (verify current account list) | `fa chart import` from file; leaf/summary hierarchy; valid-time accounts; `closes_to` routes; account roles | **EXT-DATA** (chart), with UPSTREAM for a shipped `ferc-gas-usoa` template and roles | Account codes are free text ≤ 64 characters, so "117.1" is fine. Regulatory asset/liability is not an account type, only Asset/Liability plus roles (F-15). |
| 2 | FERC USoA oil (18 CFR Part 352): carrier property (Acct 30), accrued depreciation (31), noncarrier property, operating oil supply; revenues by gathering, trunk, delivery, allowance oil, storage/demurrage, rental, incidental; oil losses and shortages (verify numbering) | same | **EXT-DATA** / UPSTREAM template | Allowance oil and losses are volumetric and need BBL units (F-1). |
| 3 | Gas plant instructions: original cost, retirement units, overhead capitalization, plant acquisition adjustments | PostEntry/Reclass; `project` dimension; Lantern `expense.capitalization` | **EXT-PACK** | The capitalize-versus-expense judgment is in the pack. FERC's 2005 pipeline-assessment-cost guidance (integrity assessments expensed; verify docket AI05-1) is a pack policy. |
| 4 | Form 2 / 2-A / 3-Q financial statements (pp. 110–121 balance sheet, income, retained earnings, cash flow; verify) | Custom `StatementDefinition`s with partition lint and dual-Human activation (R:229–260); certified, replayable; `IssueStatements` with `issued_to: Regulator`; `AS REPORTED IN` | **EXT-DATA** | FERC's comparative layouts can be custom definitions. There is no `RegulatoryForm::FercForm2` and no FERC edits registry (F-6). |
| 5 | Form 2 supporting schedules (plant by account, accumulated depreciation, CWIP, AFUDC overhead procedure p. 218, regulatory assets/liabilities, ADIT, revenues by service, O&M by function; verify page numbers) | RollForward lead schedules (P:833), `gl roll-forward`, custom definitions | **EXT-DATA** + **EXT-PACK** | Roll-forwards by FERC account are native. Narrative and rate-computation pages (AFUDC formula, depreciation rates) come from the pack. |
| 6 | Form 2 volumetric "Gas Account – Natural Gas" (receipts, deliveries, fuel, LAUF, storage; ~p. 520) and Shipper Supplied Gas (~p. 521) (verify) | The per-unit balance law would enforce it natively if a balanced Dth unit existed (P:437); Statistical/Memo accounts | **UPSTREAM** (F-1) | Today, volumes must live in Workpapers or single-sided EACH/HOUR, which is semantically wrong. |
| 7 | Form 6 / 6-Q financials and carrier-property schedules | Custom definitions as in row 4 | **EXT-DATA** | Same RegulatoryForm gap. |
| 8 | **Form 6 Page 700** (Annual Cost-of-Service-Based Analysis): O&M, depreciation, AFUDC depreciation, deferred-earnings amortization, rate base, rate of return, return, income-tax allowance, total cost of service versus interstate revenues, barrels and barrel-miles (Opinion 154-B trended original cost; verify line set) | GL folds for O&M, depreciation and revenue lines; formula lines | **EXT-PACK** + **UPSTREAM** (F-7) | Rate base and TOC write-up, deferred earnings, WACC × rate base, tax allowance and barrel-miles are non-GL inputs and products of rates. Custom statements cannot bind declared non-GL inputs or multiply by a Rate (the FFIEC "declared Instrument inputs" are recorded but not read, `crates/fa-cli/src/regulatory.rs` header). |
| 9 | FERC XBRL filing (Forms 1/2/6 moved to XBRL; Order 859, verify) | XBRL 2.1 export validated against the vendored US-GAAP calculation linkbase (P:853) | **UPSTREAM** (F-6) | Needs the FERC taxonomy vendored and a concept map. |
| 10 | **Cost-of-service ratemaking**: rate base = plant − accumulated depreciation − ADIT ± working capital ± regulatory assets/liabilities; COS = O&M + depreciation + taxes other + income tax allowance + return; SFV rate design | Certified reads of FERC-book folds; scenarios for rate-case what-ifs (`fa scenario fork/run/diff --certify`); `AS KNOWN AT` test-period freezes | **EXT-PACK** | COS is a metric over certified rows, like mining's AISC engine (M:4473). Rate design (reservation and usage charges, zones, discounts) is pack logic. Store the filed COS as a certified computation document. |
| 11 | **AFUDC** (Gas Plant Instruction 3(17)): Ai = s(S/W) + d·[D/(D+P+C)]·(1−S/W); Ae = (1−S/W)·[p·P/(D+P+C) + c·C/(D+P+C)]. Debit 107, credit 432 (borrowed) and 419.1 (equity). Accrues monthly on CWIP by project. | `project` dimension on CWIP; Accrue/PostEntry; Canon account determination | **EXT-PACK** | Canon cannot compute rate × balance (F-4). Under ASC 980 the GAAP layer keeps AFUDC equity; without ASC 980, the GAAP layer reverses it and books ASC 835-20 capitalized interest (layer reason code). |
| 12 | **ADIT / excess ADIT**: book-tax timing (190, 281–283); TCJA excess ADIT → 254 regulatory liability, amortized via ARAM or other methods; 2018 Revised Policy Statement (no income tax allowance for MLP pipelines) and Form 501-G (verify) | Tax `AdjustmentLayer` with reason codes; `recon book-to-book` as the M-1/M-3 bridge (P:837) | **EXT-PACK** + **EXT-DATA** | Deferred-tax computation (temporary differences × rate) is pack logic. Policy regime changes are versioned policy objects. |
| 13 | **Depreciation studies and group depreciation**: composite rates by FERC plant account on monthly average balances; retirements charged to 108 at original cost with no gain or loss; negative net salvage (cost of removal); prospective rate changes per rate case | `fa schedule asset`/`depreciate` is **per-asset straight-line only** (`asset.rs:23`); Allocate with journal-derived balances; recurring fixed entries | **EXT-PACK** now, **UPSTREAM** (F-5) | Group depreciation (rate × average balance by account and vintage, rate versions with effective dates, retirement without gain or loss, removal-cost tracking) is the core regulated-plant need, and FA lacks it. |
| 14 | Allowed ROE and capital structure (hypothetical versus actual; DCF/CAPM evidence) | Rate documents (FX-only today); Policy/Contract documents; certified inputs | **EXT-PACK**; UPSTREAM for non-FX `Rate` (F-3) | Allowed ROE should be an evidence document cited by every COS and AFUDC computation. |
| 15 | **ASC 980 regulatory assets/liabilities** (980-340, 980-405; discontinuation 980-20; disallowances 980-360) | Asset/Liability leaves (182.3, 254, 186) with a role; deferral via PostEntry/Defer; amortization via schedule (straight-line) or recurring entries; discontinuation as a `PolicyChangeRetrospective` or prospective-write-off case | **EXT-DATA** + **EXT-PACK**; UPSTREAM role (F-15) | The probable-recovery judgment stays outside FA. The policy object "ASC 980 applies to entity X from date D" lives in the pack. FA records RegulatoryDirective or PolicyChange reason codes natively. |
| 16 | Rate refunds (rates collected subject to refund; 229/449.1; refunds with FERC interest per 18 CFR 154.501, verify) | Accrue with an `EstimateChange` true-up; open items per shipper on a liability control leaf with `party`; settlement on refund | **NATIVE** mechanics + **EXT-PACK** amounts | Interest computation is pack logic. |
| 17 | Fuel trackers / periodic rate adjustments (fuel and LAUF true-ups into regulatory asset/liability) | PostEntry/Accrue; volumetric part needs units | **EXT-PACK** + UPSTREAM (F-1, F-3) | Valuing the over/under-retained Dth needs a commodity price. |
| 18 | **ASC 606: firm transportation reservation revenue** (stand-ready, ratable), usage and interruptible, park and loan | RecordInvoice per shipper-month; native AR subledger (one control leaf plus `party`, P:479); recurring fixed entries for ratable recognition | **NATIVE** | The performance-obligation analysis is outside FA (P:45). |
| 19 | **ASC 606 MVC / deficiency payments / make-up rights / breakage** (606-10-55-46..49) | Deficiency billing creates a **credit open item on a contract-liability leaf** (party-dimensioned). Make-up usage `settles` it against revenue. Expiry or breakage settles to revenue. Maturity terms give expiry dates (Appendix A ext. 33, P:2621) | **NATIVE** mechanics + **EXT-PACK** (breakage estimate) | This is a strong fit: open-item lineage gives an auditable make-up-rights roll-forward. Expiry is not automatic (no "open item expires at date" sweep), so the pack posts it. |
| 20 | ASC 606 non-cash consideration (fuel retained in kind, POP percentage retained) at fair value; capital reimbursements / contributions in aid of construction as contract liabilities | PostEntry with valuation Workpaper; contract-liability open items; `Defer` | **EXT-PACK** + UPSTREAM (F-3) | Fair value of in-kind gas needs a commodity Rate document. |
| 21 | ASC 606 contract assets, variable consideration, negotiated or discounted rates | PostEntry/Accrue; `Contract` instrument; Contract documents | **EXT-PACK** | — |
| 22 | **ASC 842 leases** (compression rental: lease identification versus service contract; ROU asset, lease liability, straight-line operating cost or finance interest plus amortization; FERC lease account guidance, verify) | `InstrumentKind::Lease` (metadata); schedule asset (straight-line ROU amortization); PostEntry for interest accretion | **EXT-PACK** | There is no PV or effective-interest law and no lease schedule object (F-8). |
| 23 | **ASC 410 AROs** (FERC Order 631, verify: 230, 403.1, 411.10 plus regulatory asset/liability for rate-recovery timing differences); layered revisions; often "indeterminate settlement date" for onshore lines | Accrue/PostEntry; Workpaper (PV, credit-adjusted risk-free rate); `EstimateChange` | **EXT-PACK** | Layers and accretion are computed outside FA (F-8). Mining has the same need (M:4450). |
| 24 | **ASC 815 commodity derivatives / hedging** (POP and keep-whole NGL and frac exposure; swaps and collars; cash-flow hedge AOCI and reclassification; NPNS elections) | PostEntry/Reclass; AOCI routing via `closes_to` | **EXT-PACK** + UPSTREAM (F-3, F-10) | There is no Derivative instrument kind, no commodity Rate and no MTM law. Designation documentation is a Contract or Memo document. |
| 25 | **ASC 323 equity-method JVs** (123.1 / 418.1; share of investee income, distributions, basis-difference amortization) | `RELATED_TO` with basis "ASC 323 / IAS 28" and "ASC 323-30 / IFRS 11" (`registries/relationship_bases.toml:68,75`); `OWNS{pct}` valid time; investee as its own FA book whose certified statements are evidence | **EXT-PACK** | There is no equity-method pickup law. Mining files the same gap (FD-FA-13). |
| 26 | Undivided interests (co-owned pipeline segments, proportionate presentation; ASC 810-10-45-14 / industry practice, verify) and operator joint-interest billing | `Allocate` with weights = ownership %; RecordInvoice/RecordBill for JIB; `party` dimension per co-owner | **NATIVE** (allocation) + **EXT-PACK** | ByUnitsThenValue suits throughput-weighted cost sharing. |
| 27 | **Gas imbalances** (shipper and OBA, monthly cashout at index tiers; NAESB/Order 587 practice) | Volumetric: a party-dimensioned imbalance account in Dth (needs F-1). Monetary: cashout invoices as AR/AP open items; tiered cashout penalties via `Tiered` allocation | **UPSTREAM** (F-1, F-3) + **EXT-PACK** | Once Dth exists, each shipper's imbalance is a native fold per party, and the cashout settles the quantity and money open items. That pairing is analogous to the lot (quantity, cost) mechanism. |
| 28 | **Linefill / base gas / working gas inventory** (117.1 noncurrent base gas, 117.2 system balancing, 164.1 current working gas; liquids linefill as a noncurrent asset; LIFO/FIFO/WAC; LCNRV/LCM) | **Lots** on AnyUnit accounts: paired quantity and cost legs, FIFO/LIFO/SpecificId/WeightedAverage, `fa dispose`, `gl lots` (P:545; `lots.rs`) | **NATIVE design**, blocked by **UPSTREAM** units (F-1) | This is an excellent fit once BBL and DTH exist. Write-downs are pack-computed Adjusting entries. |
| 29 | **Fuel retention in kind** (tariff retention percentage; compressor fuel used; operational sales or purchases of excess or deficit) | Multi-unit entries balance per unit: shipper receipt in Dth splits into "owed to shipper" and "retained fuel". Consumption moves retained → fuel used. Monetary valuation is separate | **UPSTREAM** (F-1) + **EXT-PACK** valuation | See E.3. |
| 30 | **LAUF** (residual of receipts − deliveries − fuel − Δinventory − Δimbalance) | Under the per-unit balance law the LAUF leg must be **explicit** and evidenced (no plug, P:439). Lantern could monitor LAUF trends | **UPSTREAM** (F-1, F-11 procedure) | FA's "no silent plug" principle is right here: LAUF becomes an evidenced, reason-coded leg. |
| 31 | **MLP partnership accounting**: LP/GP capital by class, IDRs, two-class EPU (ASC 260-10-45-60+, verify), distributions declared or paid, preferred units, ATM issuances | Equity leaves per unit class (or `party`-dimensioned partner capital); **`Tiered` allocation law** for IDR splits (marginal bands with per-band weights, P:533); `Waterfall` for priority returns | **NATIVE** (allocation mechanics) + **EXT-PACK** (per-unit thresholds → totals; income allocation) | Year-end close routes per account only (`chart/closing.rs`). Allocating net income across partner classes needs a pack-posted Allocation (F-14). |
| 32 | **Distributable cash flow (DCF)** and coverage; Adjusted EBITDA; maintenance versus growth capex | Custom StatementDefinition with formula lines over certified folds; `project` dimension values or separate CIP leaves for maintenance and growth; `cash-policy` classification | **EXT-DATA** + **EXT-PACK** | DCF is non-GAAP: definitions are versioned pack data (mining's `rules_version` doctrine, M:4481). `expense.capitalization` monitors gaming. |
| 33 | **Multi-book: GAAP, FERC, tax, management** | One full FERC book plus `AdjustmentLayer` GAAP/tax books (`recon anchor/post/book-to-book`); Canon rule activations per book (P:753) | **NATIVE (partial)** | Cross-book consolidation and translation are missing (F-13). Layer semantics are partial per V27. |
| 34 | Holdco / MLP consolidation of multiple pipeline entities (each with its own book) | `consolidate` works only within one multi-entity book and posts nothing | **UPSTREAM** (F-13) | Interim: one multi-entity book per consolidation group when all entities share USD. That works natively, but entities then share one calendar and chart. |
| 35 | Affiliate transactions (FERC Standards of Conduct; affiliate gas marketing, related-party disclosures) | `RELATED_TO` bases; `graph.related_party_exposure`; `jet.intercompany_unmatched`; `recon intercompany` | **NATIVE** | Good gym monitor for affiliate self-dealing. |
| 36 | Ad valorem, franchise and other taxes (408.1) | Accrue with auto-reverse; recurring fixed entries | **NATIVE** | — |
| 37 | Rate-case test period and "books as known at filing" | `AS KNOWN AT`, `AS REPORTED IN <cert>`, `StatementIssuance{issued_to: Regulator}`, certificate status | **NATIVE** | This is one of FA's distinctive advantages. |
| 38 | FERC audit findings → restatement or reclassification | Restatement / Revision cases with dual control; reason `RegulatoryDirective` | **NATIVE** | — |
| 39 | M&A of pipelines (original-cost rule versus purchase accounting; 114/115; push-down; ASC 805 PPA) | Migration runs for acquired books; GAAP layer for PPA; scenarios for diligence | **NATIVE** mechanics + **EXT-PACK** | The PPA judgment is outside FA. |
| 40 | Capacity release, PAL and storage services; NAESB invoicing | Invoices and open items; `party` dimension | **NATIVE** | — |

### E.2 Topic notes

**FERC USoA and FA's chart model.**
- Leaf-only posting, valid-time account effectivity and summary rollups map well onto FERC's numbered accounts, as do partition-checked statement mappings (FA-INV-04 `mapping-partition` stops an unmapped FERC account from silently vanishing from Form 2) and journaled chart changes.
- `type` and `normal_balance` are fixed at creation, so a contra like 108 must be created with its intended normal balance.
- Do not misuse `fund` or `grant` dimensions: they drive fund-balance closing (M:4299).
- Natural dimension mapping:

  | FA dimension | Pipeline meaning |
  |---|---|
  | `region` | system > zone > segment |
  | `cost_center` | function: transmission, storage, gathering, A&G |
  | `project` | AFE / work order (CWIP, AFUDC) |
  | `product` | service type: FT, IT, PAL, storage |
  | `segment` | ASC 280 segment |
  | `department` | spare: compressor station or district |
  | `party` | shippers, interconnects/OBA counterparties, co-owners, affiliates |

- Meter or point and contract are high-cardinality keys. They belong in the sim's detail ledger, with Merkle-folded digests in the summary row (M:4337). Do not make them FA dimensions.

**Cost of service, AFUDC, ADIT and depreciation: the sim's domain pack.**
- These are formulas over certified balances plus non-GL regulatory parameters: allowed ROE, capital structure, debt costs, depreciation-study rates, net salvage, tax rates and ARAM schedules.
- Follow the mining metric-engine doctrine. One function `cos(rules_version, inputs)` runs on forecast inputs (rate-case planning) and on FA-certified actuals (true-ups and Page 700). Every parameter is a cited document. The filed result is a certified computation document attached to an `IssueStatements` record.
- FA's job is to make the inputs exact, time-pinned (`AS KNOWN AT` the filing) and replayable. Rate-case "what-ifs" are FA scenarios whose `scenario diff --certify` becomes the evidentiary bridge.

**Group depreciation is the single largest functional gap for regulated plant.**
- FERC's group/composite method has four features:
  1. Monthly provision = rate(account, version) × average plant balance.
  2. Retirements credit plant and debit 108 at original cost, with no gain or loss.
  3. Cost of removal and salvage flow through 108.
  4. Rate changes are prospective from the rate-case effective date.
- FA's `schedule asset` is per-acquisition-leg straight-line.
- Until F-5 lands, the pack computes provisions per FERC account and posts one `Adjusting` entry per account-month, citing the depreciation-study rate document.
- GAAP reclassifies accumulated non-legal removal costs from 108 to a regulatory liability in the GAAP layer.

**ASC 606 make-up rights fit FA's open-item lineage.** One deficiency invoice creates a credit open item on, for example, "Contract liability – make-up rights", party = shipper. Each later make-up use is a settlement leg, which reduces the open item and recognizes revenue. Expiry or breakage settles the remainder to revenue under a pack-computed estimate with `EstimateChange`. `fa open-items` and due-date aging then give the auditable make-up roll-forward with no extra machinery.

**ASC 980 as policy objects.**
- Model ASC 980 applicability per entity as a versioned pack policy with approvers.
- In the FERC primary book, regulatory assets and liabilities are ordinary leaves.
- In a non-980 GAAP layer, reason-coded layer entries reverse them, for example reason "ASC980-NotApplied".
- Discontinuation (ASC 980-20) is a dual-control case whose rehearsal diff certificate shows the write-off.

**Volumes need balanced energy and liquid units.**
- FA's per-unit balance law is unit-agnostic and its lot law already pairs quantity and cost. With `DTH` (or MMBtu) and `BBL` registered as **balanced** commodity units, the physical side of a pipeline becomes a first-class, kernel-enforced journal: Form 2 Gas Account, fuel, LAUF, linefill, imbalances and storage.
- Today the 13-unit compiled registry and the "new units are not installed into older books" rule (R:485–508) block this. Mining has the identical ask (FD-FA-01, P0).
- Heat-content conversion (Mcf × Btu/cf → Dth) is a **measured** factor, so it must be an evidence-bound conversion: a rate document or measurement document with a law, not a static ConversionLaw (F-2).

### E.3 Illustrative month-end journal for a gas pipeline (once F-1 and F-3 exist)

These are illustrative entries in FA intent terms. Volumes are in DTH and amounts in USD. Accounts use FERC-style codes.

1. **Receipts and deliveries summary**, external-subledger summary per zone and month. Detail is shipper × point × day in the sim, with the Merkle root in `source_digest`.
   - `Dr 117.3-SystemGasInPipe DTH 1,000,000 / Cr 2xx-GasOwedShippers DTH 1,000,000 {party: shipper…}`. This is the receipts side; in practice it is a multi-leg entry per shipper.
   - `Dr 2xx-GasOwedShippers DTH 975,000 / Cr 117.3-SystemGasInPipe DTH 975,000`. These are deliveries.
2. **Fuel retention** at the tariff percentage of 1.5%: `Dr 2xx-GasOwedShippers DTH 15,000 / Cr 117.x-RetainedFuel DTH 15,000`.
3. **Fuel consumed** (measured): `Dr 854-CompressorFuel(stat) DTH 14,200 / Cr 117.x-RetainedFuel DTH 14,200`. If the sim keeps volumetric P&L on Statistical accounts, it must use a balanced memo counterpart; F-1 must define whether energy units on P&L accounts balance.
4. **LAUF**, explicit and evidenced by a measurement report: `Dr 823/LAUF(stat) DTH 2,100 / Cr 117.3-SystemGasInPipe DTH 2,100`.
5. **Imbalance roll.** The residual on `2xx-GasOwedShippers` by party is the imbalance. Cashout invoices settle the quantity and USD open items, with Tiered penalty bands.
6. **Monetary valuation of retained-fuel gain or loss** under a commodity Rate document (F-3): Revaluation-class or Adjusting entry `Dr/Cr 117.x (USD) / Cr/Dr 495-OtherGasRevenue or fuel tracker 182.3/254`.
7. **Billing.** RecordInvoice per shipper-month: reservation (ratable), usage, fuel surcharge, cashout. Deficiency or MVC invoices create contract-liability open items.
8. **Close tasks:**
   - group depreciation by account (pack);
   - AFUDC by project (pack);
   - ADIT (tax layer);
   - ad valorem accrual;
   - rate-refund provision;
   - regulatory asset amortization;
   - ARO accretion (pack);
   - `IssueStatements` (Form 3-Q) with the certificate retained.

---

## F. Concrete upstream asks for franken_accounting

Each ask lists why pipelines need it, where in FA it lands, the interim posture until it exists, and an acceptance test. Asks shared with mining are tagged **[=FD-FA-xx]**, which doubles the demand signal.

### P0: blocking a faithful pipeline book

**F-1 Balanced energy and liquid units, with journaled unit addition [=FD-FA-01].**
- **Ask:** Register `DTH` (and/or `MMBTU`), `MCF`, `BBL`, `GAL` and `MWH` as `kind = "commodity"` units with **balanced** policy. Allow a book to adopt new unit versions via an authorized, journaled `fa unit add`, closing the README's pending "authorized backfill".
- **Why:** Form 2 Gas Account, fuel retention, LAUF, imbalances, linefill, base gas and allowance oil all need kernel-enforced volumetric balance.
- **Locus:** `registries/units.toml`, unit-table commitment in book genesis, R:485–508.
- **Interim:** quantities stay in the sim's flow ledger and Workpaper rows, and FA is money-only.
- **Acceptance:** an unbalanced DTH entry → FA-REF-001; lot relief on BBL under WeightedAverage; an existing book adopts DTH prospectively with no back-posting.

**F-2 Evidence-bound variable conversion (heat content).**
- **Ask:** A conversion law whose factor comes from a retained measurement or Rate document (Mcf × Btu/cf → Dth) rather than a static rational, with HalfEven rounding and provenance on the entry.
- **Why:** Mcf→Dth varies by meter and month, and the plan forbids implicit conversion (`conversion_laws.toml`, `implicit_conversion = "forbidden"`).
- **Interim:** the sim converts and posts Dth only.
- **Acceptance:** replay reproduces Dth from the cited gas-quality document; a changed document gives a different digest.

**F-3 Non-currency `Rate` documents and a commodity valuation/remeasurement law [=FD-FA-06].**
- **Ask:** Rate documents `USD per DTH` or `USD per BBL` (index price, cashout tiers, fuel valuation), plus laws for:
  - valuing commodity legs into USD (`base_amount` analog for commodity units);
  - period-end commodity revaluation (inventory LCNRV inputs, imbalance revaluation).
- **Locus:** `registries/fx_laws.toml`, `crates/fa-cli/src/fx.rs:26`.
- **Interim:** the pack values everything and posts USD-only entries with a Workpaper.
- **Acceptance:** an imbalance cashout entry whose USD legs reproduce from the cited index Rate document.

**F-4 Canon expressiveness [=FD-FA-05].**
- **Ask:**
  - `Rate` and quantity input types;
  - unit-typed quantity × price (DTH × USD/DTH → USD);
  - variable × rate products with a named rounding law;
  - table inputs (tariff matrices by zone and service, depreciation-rate tables);
  - bounded folds over declared inputs;
  - conditionals;
  - `produces Allocation|Revaluation`.

  All of these are in the plan (P:736–753) but not the grammar (`parse.rs:4–16`).
- **Why:** to compute tariff billing (reservation × MDQ × days, usage × rate, fuel %), AFUDC, group depreciation and refund interest inside FA with rule-reproduction proofs, rather than as opaque pack amounts.
- **Interim:** Canon as account determination only, as in mining.
- **Acceptance:** a `firm_transport_invoice v1` rule backtests identically to the sim's billing engine over a golden corpus.

**F-5 Group/composite depreciation law family (regulated plant).**
- **Ask:** A depreciation schedule kind keyed by plant account (and optionally vintage) rather than one acquisition leg:
  - versioned rates with effective dates (rate-case changes, prospective);
  - provision on average monthly balance from a journal-derived fold;
  - retirement entries that debit accumulated depreciation at original cost with no gain or loss;
  - cost-of-removal and salvage accounts;
  - a negative-net-salvage option.
- **Locus:** `crates/fa-cli/src/asset.rs` (currently straight-line), Canon or allocation laws, closing tasks.
- **Interim:** the pack posts one Adjusting entry per account-month citing a depreciation-study document.
- **Acceptance:** a 3-year fixture with mid-life rate change, retirements and removal cost; `fa verify schedules` refolds; GAAP layer reclassifies removal-cost reserve.

**F-6 FERC regulatory forms and taxonomy.**
- **Ask:** Extend `RegulatoryForm` (`crates/fa-statements/src/regulatory.rs:32`) with `FercForm2`, `FercForm2A`, `FercForm3Q`, `FercForm6` and `FercForm6Q`:
  - schedule definitions as data;
  - an edits registry (`registries/regulatory_edits/FERC2@YYYY.toml`), with `source = "illustrative"` until published edit criteria are vendored;
  - a vendored FERC XBRL taxonomy and concept map for `fa export xbrl`.
- **Interim:** custom StatementDefinitions with dual-Human activation (works today); non-XBRL output.
- **Acceptance:** a synthetic pipeline's Form 2 balance sheet and income pages tie to the certified trial balance; XBRL validates; `AS REPORTED IN` reproduces filed bytes.

**F-7 Certified statements with declared non-GL inputs and rate formulas (Page 700, cost of service).**
- **Ask:** Let a StatementDefinition declare typed external inputs bound to retained documents, then use them in formula lines with law-named rounding, with the documents in the certificate closure. Inputs include allowed ROE, capital structure, cost of debt, TOC write-up, deferred-earnings balance, throughput and barrel-miles. The FFIEC "declared Instrument inputs" concept exists but is "not read" today (`crates/fa-cli/src/regulatory.rs` header).
- **Why:** Page 700 and any COS schedule mix GL folds with regulatory parameters and operational statistics.
- **Interim:** the pack computes and attaches a certified Workpaper.
- **Acceptance:** Page 700 replays byte-identically, and changing the ROE document changes the output digest.

**F-8 Present-value / effective-interest schedule law (leases, AROs, contract financing components).**
- **Ask:** A registered schedule law for PV at inception and periodic accretion or interest (ARO layers, lease liabilities, significant financing components), with rate documents and layer identity. Upward revisions use the current rate; downward revisions use the historical layer rate.
- **Interim:** the pack computes and posts.
- **Acceptance:** an ASC 410 layered fixture and an ASC 842 finance-lease fixture reproduce to the cent.

**F-9 Simulation and connector evidence grades for gyms.**
- **Ask:** A registered provenance grade, for example `SimulatedThirdParty(connector, sim_seed)`, admissible only in books whose genesis declares a simulation profile. It would satisfy evidence minimums for simulated meter statements, shipper confirmations and FERC orders without misrepresenting them as real. Certificates and bundles would label it explicitly.
- **Why:** today all sim output is `Generated`/self-sourced (P:680), so every entry needs a human review. That makes certified-mode episodes reviewer-bound (the mining ρ analysis, M:4703–4719).
- **Interim:** a reviewer-persona principal attests each summary.
- **Acceptance:** a simulation-profile book accepts these; a production-profile book refuses them with a teaching refusal.

**F-10 Instrument kinds `FixedAsset`, `Derivative` (and `Contract` sub-kinds: firm transport, gathering MVC, storage, OBA) [=FD-FA-09].**
- **Locus:** `crates/fa-model/src/rea.rs:99`.
- **Why:** to attach plant, derivatives and contracts to GL mirrors, documents and relationship graphs.
- **Acceptance:** `fa instrument add --kind Derivative` mirrors a hedge asset leaf; `graph.*` procedures see them.

**F-11 Custom REA event kinds and custom dimension kinds [=FD-FA-03, FD-FA-04].**
- **Event kinds:** Nomination, ScheduledQuantity, Allocation, MeterReceipt, Delivery, FuelRetention, Imbalance, Cashout, CapacityRelease, Injection, Withdrawal.
- **Dimension kinds:** system/zone, service_type, rate_schedule.
- **Locus:** `rea.rs:707`, `ids.rs:444`.
- **Interim:** PostEntry/PostBatch with chart-leaf encoding.
- **Acceptance:** Canon rules bind custom event kinds; dimension-filtered TB certifies.

**F-12 Simulation clock source for TimeEvidence.**
- **Ask:** A `TimeEvidence.source = SimulationClock{episode, virtual_ns}` grade so that ticks can advance at simulated speed in sim-profile books and drive expiry, scheduled reversals and recurring schedules deterministically. Today only DaemonClock, AuthorityDocument and SubstrateMarker exist (P:571); the lab virtual clock is "the one legitimate way" and "only under fa-sim" (AG rule 6).
- **Acceptance:** a 10-year episode with monthly recurring entries and timed holds runs under virtual time with byte-identical replay.

### P1: important for fidelity and scale

**F-13 Cross-book consolidation with posted eliminations, and holdco/MLP roll-ups [=FD-FA-02, fa-76hy].**
- Posted `Elimination` entries (class currently unsupported, `intents.toml:62`), multi-parent ownership and certificate-bound member books.
- Needed for MLP parent consolidation of separate FERC-respondent books.

**F-14 Equity-method and partnership laws [=FD-FA-13].**
- (a) An equity-method pickup procedure: investee certified income × `OWNS{pct}` at the period end, with basis-difference amortization, producing a plan.
- (b) Partnership income allocation at close: closing routes that allocate net income across partner-capital classes under a registered allocation law (Tiered for IDRs).
- Today `closes_to` maps account to account (`crates/fa-journal/src/chart/closing.rs`).

**F-15 Regulatory account roles and a regulated-utility chart template.**
- Add roles to `registries/account_roles.toml`: `regulatory_asset`, `regulatory_liability`, `cwip`, `afudc_borrowed`, `afudc_equity`, `accumulated_depreciation`, `adit`, `rate_refund_provision`, `contract_liability`, `system_gas`, `linefill`, `imbalance`.
- Ship `templates/charts/ferc-gas-usoa.json` and `ferc-oil-usoa.json` beside `us-bank-call-report.json`.
- Optional Lantern consumers: regulatory asset aging, CWIP aging without AFUDC cessation, imbalance aging.

**F-16 Per-post O(n) growth and the scale envelope [=FD-FA-16].**
- Prove the cost of the posting path is constant in book size, using the `op_witness` repair `fa-0hs4.27` and the vertex-scan growth (R:24).
- Publish a release-build FA-ACC-09-style measurement at 10⁵ and 10⁶ entries.
- Pipelines with 10-year episodes need about 1–4×10⁵ entries per book.

**F-17 Open-item expiry automation.**
- A registered sweep that settles open items reaching a declared maturity or expiry to a named account under policy: make-up-right expiry, capacity-release credits.
- Today maturity terms exist (P:2621) but expiry relief is manual.

**F-18 Difference kinds for pipeline settlements [~FD-FA-07].**
- Extend `ApplyReceipt` differences (`fx_laws.toml` difference kinds) with: ImbalanceCashout, FuelTrueUp, RateRefund, NegotiatedRateDiscount, DeficiencyCredit.
- This keeps settlement residuals typed rather than plugged (P:439).

**F-19 Pipeline document kinds [~FD-FA-08].**
- Add to `evidence_policy.toml`: MeasurementStatement, AllocationStatement, Nomination/ScheduledQuantity confirmation, TariffSheet, RegulatoryOrder (FERC order or opinion), GasQualityReport, RunTicket/BOL, DepreciationStudy, RateCaseFiling.
- Each needs admissible-kind rows per rule family.

**F-20 Authenticated delegated reviewer (V19) [=FD-FA-14].**
- Principal-signed approvals and delegated reviewers, so a gym's reviewer persona and a production controller are distinguishable and SoD evidence is not "HYPOTHESIS-grade" (M:4302).
- This also flips mining's daily-posting feasibility (M:4719).

### P2: nice to have

- **F-21 Commodity-price scenario branches at scale.** Scenario forks are scratch replays of the whole trunk prefix (P:961). Rate-case and M&A what-ifs over long histories need substrate branches (R-BR) or checkpoint-seeded scratch books.
- **F-22 Pipeline Lantern procedures:**
  - LAUF anomaly trend (statistical, calibrated on fa-gen-style labeled scenarios);
  - affiliate preference in capacity allocation (graph);
  - integrity O&M capitalization drift (an extension of `expense.capitalization`).

---

**Bottom line.** For franken_pipelines, FA is a strong, uncompromising mechanical core:
- exact arithmetic;
- unforgeable bitemporal history;
- evidence closure;
- certified, replayable reports;
- agent drafts with authorized promotion;
- forensic monitors;
- open items, lots, allocation laws (Tiered for IDRs, ByUnitsThenValue), adjustment-layer books and restatement cases that already cover much of ASC 606, MLP and multi-book mechanics.

It has **no regulated-utility vocabulary**, and its four biggest blockers for pipelines are:
1. no balanced energy and liquid units (F-1/F-2);
2. FX-only Rate documents (F-3);
3. a Canon grammar that cannot multiply by variables (F-4);
4. per-asset straight-line depreciation only (F-5).

Add the RED qualification status and the unresolved per-post O(n) growth. The correct integration copies mining's contract (subprocess plus outbox, monthly Merkle-folded summaries, the evidence triple, the slot automaton, an INT-FA acceptance suite, never fork). Cost of service, AFUDC, ADIT, group depreciation, ASC 980 policy and Page 700 live in a franken_pipelines domain pack over FA-certified rows, until the upstream asks land.
