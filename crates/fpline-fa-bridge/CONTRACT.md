# Crate Contract: fpline-fa-bridge

- Crate: fpline-fa-bridge
- Layer: V
- Subsystem: Ledger (outbox, shadow executor)
- First ship: M0 (`optional shadow`, `M1 (internal adapter)`, `M2–M3 (subprocess bridge)`)
- Bead: BD-090 (`fpl-bd-090-iwe`)
- **Earliest consuming bead:** `BD-142` (`fpl-bd-142-mhb`)
- Direct dependencies: `fpline-core`, `fpline-formats`, `fpline-money`, `fpline-time`, `fpline-units`
- Excluded from `BD-107` (`GATE-DLV-00`) and `BD-240` (`GATE-RB-05`) product closures (`D-12` firewall, `R5 C-20`); carries no `fpline-books` edge (`§25.15`, `§42.3`).

## Purpose

Implement the canonical `FMT-OUTBOX-1` (`obx_`) neutral money-only accounting intent codec and log,
the deterministic money-only `ShadowExecutor` (`ShadowUncertified`), the importable FERC Uniform
System of Accounts chart loader with partition lint and `G-FA-6` verification-marker enforcement
(`registries/charts/ferc_part_201.toml` and `registries/charts/ferc_part_352.toml`), and the three
pure accounting computations behind the `D-12` firewall: AFUDC (`KA-FA-01`, pack part 2, 18 CFR
Part 201 Gas Plant Instruction 3(17) / 173 FERC para 61,248 para 77), composite group depreciation
(`KA-FA-02`, pack part 1, `§25.4.1`), and the additive LMDI-I revenue bridge (`KA-FA-04`, `§25.7`).
This crate provides no M0–M2 acceptance credit and never acts as an authoritative general ledger.

## Inputs

- Neutral typed money-only intent payloads referencing the implemented `PostEntry` catalog subset
  (workflow candidates `Accrue`, `Reclass`, `RecordInvoice`, `RecordBill`, and `Allocate` compile
  strictly into `PostEntry` lines; any unsupported operation or physical unit is refused).
- World-first idempotency keys (`fpline1:<world>:fa.<slot_kind>:<book>:<entity>.<scope_unit>:PM<yyyy-mm>:g<gen>`),
  string-formatted exact money amounts (`"<major>.<minor> USD"` or `"<major>.<minor> CAD"` — JSON
  numbers refused before write), Gregorian civil `effective_date` (`YYYY-MM-DD` — timestamp
  instants refused), evidence references, workpaper lineage bindings `(workpaper_digest,
  expected_predecessor, compat_version)`, and preparer authentication tags.
- Chart-of-accounts TOML documents (`registries/charts/ferc_part_201.toml` for gas pipelines,
  `registries/charts/ferc_part_352.toml` for oil pipelines).
- For gas operations, `ChartOfAccounts::part201_accruals()` imports
  `registries/charts/ferc_part_201_accruals.toml` followed by the original gas chart
  from the newline before its first `[[account]]`. The combined bytes determine
  the chart digest. Existing replays retain their original chart and digest.
  The additional [Part 201](https://www.law.cornell.edu/cfr/text/18/part-201)
  accounts 232, 236, 242, 408.1 and 923 require a citation, cost center and party.
- Exact capital inputs and rational annual rates for AFUDC (`W`, `S`, `s`, `D`, `d`, `P`, `p`,
  `C`, `c`, cancellation state, milestone staleness, ready-for-service reduction); exact balances,
  prospective rational depreciation rates, retirements, removal costs, and salvage for group
  depreciation; per-contract base/comparison revenues and factor pairs (plus additive entry,
  expiry, and non-multiplicative lines) for the LMDI bridge.

## Outputs

- Canonical `FMT-OUTBOX-1` JSON document bytes (`obx_`), body BLAKE3 digest (`blake3:<64 hex>`),
  deterministic FA entry identity `H(book || principal_scope || idempotency_key)`, preparer
  signature envelope, and `OutboxWriteOutcome` (`Prepared` or `AlreadyPrepared`).
- Immutable `ShadowFold` tagged unconditionally with `basis_state = BasisState::ShadowUncertified`
  (`INV-FA-10`), holding deterministic trial-balance rows keyed by `(entity, account, currency)`
  and the ordered posting register.
- Exact `AfudcResult` (cents rounded `HalfEven`, optional `AfudcRates` omitted when `W == 0`) with
  balanced Dr `107` / Cr `432` / Cr `419.1` `PostEntry` builder.
- Exact `GroupMonthResult` (cents rounded `HalfEven`) with balanced depreciation, retirement
  (no gain/loss), removal-cost, and salvage `PostEntry` builders, plus multi-month schedule fold.
- `LmdiReport` separating continuing multiplicative `factor_effects` (diverting any contract with a
  zero or negative revenue/factor into `additive_fallbacks: Vec<FallbackSplit>`) from additive lines
  and explicitly reporting the reconciliation residual against `R1 - R0`.

## Invariants

- Pure sans-I/O Layer V crate: `#![forbid(unsafe_code)]`, zero filesystem, network, clock, RNG, or
  external crate dependencies; zero `fpline-books`, `fpline-envelope`, `fpline-claim`, or
  `fpline-authz` edges; test-only linkage from `fpline-coupon`.
- `INV-FA-02`: any intent kind outside FA's implemented `PostEntry` catalog subset refuses at write
  time with `FPLINE-REF-511` (`IntentOutsideCatalog`); physical quantities are always rejected.
- `INV-FA-10`: every shadow fold carries `BasisState::ShadowUncertified` and is never authoritative.
- Slot uniqueness and idempotency: two live `Original` entries for the same slot are impossible;
  `gen` advances only through an explicit `Withdrawal` or `Supersession` link. Replaying an
  identical key and body returns `AlreadyPrepared`; reusing a key with different body bytes refuses
  with `FPLINE-REF-560` (`KeyConflict`, exit 6) and sets `alarm = true`.
- Shadow accounting laws: balances per currency unit (USD-only book policy; CAD leg refuses with
  `FPLINE-REF-182` `CurrencyMismatch`) and per legal entity; leaf-only posting; required chart
  dimensions enforced; forbidden dimensions (`fund`, `grant`, `point`, `contract`) rejected;
  `Original` into `Closed` period refused; `Adjusting` into `Closed` period requires at least one
  approval.
- `G-FA-6`: chart rows flagged `verify = true` cannot receive postings unless the posting cites a
  non-empty eCFR paragraph reference. Partition lint rejects any leaf account missing a statement
  section mapping.
- AFUDC boundary laws: `W == 0` returns zero accrual without computing rates; `S >= W > 0` sets
  `A_i = s` and `A_e = 0` without evaluating `D + P + C` (zero long-term capital cannot divide by
  zero); cancelled or stalled CWIP refuses with `FPLINE-REF-517` (`AfudcOnCancelledCwip`).

## Refusals

- `FPLINE-REF-182` `CurrencyMismatch` (exit 3): CAD leg or mismatched currency in a USD-only book,
  or unsupported/physical unit spelling.
- `FPLINE-REF-511` `IntentOutsideCatalog` (exit 8): intent outside FA's implemented `PostEntry`
  catalog subset.
- `FPLINE-REF-517` `AfudcOnCancelledCwip` (exit 8): AFUDC requested on cancelled CWIP or CWIP with
  no construction milestone within the policy cessation window.
- `FPLINE-REF-560` `KeyConflict` (exit 6, `alarm = true`): same idempotency key submitted with a
  different canonical body digest.
- Typed structural refusals for malformed key/gen transition, JSON-number amount, non-civil
  `effective_date` instant, missing/invalid preparer signature, workpaper/predecessor/version
  mismatch, unbalanced entry, non-leaf account, missing/forbidden dimension, closed-period
  `Original`, unapproved closed-period `Adjusting`, and unverified account without eCFR citation.

## Determinism class

`Exact` across `FMT-OUTBOX-1` serialization, BLAKE3 digests, `ShadowFold` trial balance, AFUDC
rates and monthly cent accruals (`Rational` + `RoundingMode::HalfEven`), and composite group
depreciation (`Rational` + `RoundingMode::HalfEven`). `BitwisePortable` for LMDI-I (`KA-FA-04`),
evaluating natural logarithms strictly via `fpline_core::det::ln` (`ADR-SUB-001`) in deterministic
contract-ID order over finite positive inputs with zero raw `as f64` narrowing casts.

## Evidence class of outputs

Unqualified M0 optional shadow computation (`ShadowUncertified`). Outside `GATE-RB-05` and
`GATE-DLV-00`; supplies no M0–M2 release acceptance credit.

## Validity domain

Neutral money-only USD/CAD `FMT-OUTBOX-1` documents targeting imported FERC Part 201 (gas) or Part
352 (oil) charts, with USD-only shadow book folding, annual non-negative rational rates for AFUDC
and group depreciation, and strictly positive finite factors for multiplicative LMDI-I attribution
(zero or negative factors route to the labelled signed additive fallback).

## Oracles

- Unsealed M0 smoke fixture vectors in `fixtures/fa_bridge/ka_fa_smoke_vectors.toml` encoding the
  published `§25.4.1`, `§25.4.2`, and `§25.7` analytical specifications until `BD-303` independent
  oracles are sealed.
- Imported chart files `registries/charts/ferc_part_201.toml` and
  `registries/charts/ferc_part_352.toml`.
- Optional M0 E2E script `tests/e2e/bd090_shadow_ka_fa.sh` (driver in
  `crates/fpline-coupon/tests/e2e_bd_090.rs`), emitting dual-validated `fpline.testlog/1` NDJSON.

## Known gaps

- Independent second-person `BD-303` (`fpl-bd-303-jbrm`) sealed `FMT-ORACLE-1` fixtures and
  tolerance rows remain open; this crate never mints or claims `BD-303` non-author oracle seals.
- Preparer authentication currently uses deterministic BLAKE3 `derive_key` + `keyed_hash` over the
  canonical outbox body digest; hardware/Ed25519 custody signatures and the live subprocess adapter
  belong to M2 (`BD-196`, `INT-FA-PL-001`).
- FERC Part 352 accounts and unverified Part 201 accounts carry `verify = true` pending
  paragraph-level eCFR citations (`OPEN-FA-4`, `G-FA-6`).
- GAAP/tax adjustment layers (`FPLINE-REF-514`), pack parts 3–14, synthetic company v0 books, and
  `KA-FA-03` excess ADIT are out of scope for `BD-090` and belong to M1 (`BD-142`) onward.
