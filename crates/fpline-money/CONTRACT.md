# Crate Contract: fpline-money

- Crate: fpline-money
- Layer: S0
- Owner: §38, Ledger
- First ship: M0
- Bead: BD-015 (fpl-bd-015-xhz), partial qualification
- **Earliest consuming bead:** `BD-021` (`fpl-bd-021-uvv`)

## Purpose

Provide checked exact USD/CAD boundary amounts, filed prices, explicit FX Claim
conversion, signed conserving allocations and shared exact percentage comparisons.
Accounting balances remain in FA.
Currency comes from a tariff or contract; geography supplies no default.

## Inputs

Signed i128 amounts, canonical currency codes, neutral FMT-QTY-1 parts,
registry-checked ExactQty values, named ROUND rules with source citations,
explicit FX Claims and canonical recipient IDs with nonnegative u128 weights.
No clock, network, authoritative account, signing key or platform float is read.

## Outputs

Money, typed currency wrappers, invoice lines, FX conversions, allocation
receipts, FA amount mappings and typed MoneyError values. Outputs are Exact.
The receipts retain exact operands and the named rounding law. They are neutral
calculation records, not authority receipts or FMT-TESTLOG-1 evidence.

## Invariants

Money stores cents in minor:i128, with private encoding metadata retaining the
original wire mantissa, wire scale, source scale and reporting scale. Imports
must describe an exact number of cents; sub-cent data requires an explicit
round_decimal call. No adapter silently rounds, rescales away source precision
or converts through f64. Checked arithmetic creates new amounts at minor-unit
precision; original operand records retain their filed precision.

Static currency wrappers cannot add USD to CAD. Dynamic operations check
currency before arithmetic. A Price checks both quantity kind and basis. Price
scale is never normalized away. Invoice and FX products use shared exact wide
arithmetic and round once at the final minor unit, including cases where the
unrounded product cannot fit a bounded Rational numerator.

The nine scalar rounding modes map explicitly to the captured FA law IDs.
HalfUp ties toward positive infinity and differs from HalfAwayFromZero.
Witnesses retain the unsigned wide truncation remainder, its denominator and
sign, alongside exact operand expressions and the rounded value.

FX requires a positive rational rate, a nonidentical oriented currency pair,
provenance, vintage and a valid Gregorian civil date. Conversion checks the
exact applicable date and pair and retains the cited Claim. No implicit
inverse, identity fallback, stale-rate fallback or market-rate lookup exists.

LargestRemainder allocates the magnitude then restores the total's sign.
Remainders rank descending, with canonical recipient bytes ascending on ties.
Input arrival order is irrelevant. Zero-weight shares receive zero; duplicate
recipients, an empty allocation, all-zero weights and weight-sum overflow refuse.
Every admitted allocation conserves the signed total, including i128::MIN.

FA Amount is exactly unit:u32 plus mantissa:i128 (20 little-endian bytes).
The supported comparison snapshot maps USD to unit 0 and CAD to unit 5,
both version 0 at scale 2. Source precision travels in an explicit mapping
envelope; a bare FA Amount has no invented precision fields.

## Refusals

FPLINE-REF-182 (exit 3) covers dynamic currency mismatch, price denominator
mismatch, missing FX Claim, wrong FX date/orientation and invalid FX Claim
content. Overflow, precision loss, unsupported currency/FA unit, malformed
wire data and invalid allocation inputs are distinct typed errors; none
returns an accepted amount. Page 700 refusal 270 belongs to its separate owner.

## Determinism class

Exact. Integer arithmetic, explicit scalar rounding, sorted tie allocation and
little-endian codecs are deterministic. No unordered iteration, implicit FX,
float cast, fast-math operation, random source or platform transcendental is used.
Named rules are supplied through the units registry-owner boundary; syntactic
construction alone does not establish registry or evidence admission.

## Evidence class of outputs

Neutral monetary boundary values. Successful arithmetic does not qualify a
tariff, admit a source Claim, create a balance, authorize an FA posting or prove
Page 700 accuracy. Dependent cost-of-service results retain their separate
screen-only restrictions and gate requirements.

## Validity domain

USD and CAD at two minor-unit decimals. Imported amount/source/reporting scales
are independently bounded to 0..38 and preserve exact wire round trips.
Two i128 decimal factors use wide intermediates through the units arithmetic
boundary; genuine final i128 overflow refuses. FX uses the same checked boundary.
Allocations allow at most 100,000 canonical ASCII recipients, each up to 256
bytes, with a positive checked u128 total weight. Gregorian dates are 0001–9999.

## Oracles

The unchanged FA unit and rounding registries under fixtures are pinned by
SHA-256 in provenance.toml and by independently computed BLAKE3 constants in
tests. Unit IDs, scales and all nine law IDs are checked against those bytes.
Their source is the explicitly named immutable comparison revision
e60659d632b92307f7bec163d1999747f9ada9c2, with the original license retained.

Expected invoice, FX and split values come from BD-015's stated arithmetic
examples and independent integer divmod calculations. Tests exercise both i128
extremes, retained precision, malformed adapters, every scalar tie direction,
wrong currencies/bases/dates/pairs, full-width products, zero weights, canonical
tie order and seeded signed conservation. A compile-fail example rejects
typed USD+CAD.

## Shared percentage-comparison arithmetic

`pct::evaluate` is the single numeric implementation used by the regulatory
screening API and the source-bound tariff adapter. It retains four distinct
optional Price/Money operand roles, original scales and reporting precision,
exact signed percentage changes, the signed gap and a preliminary comparison
with ten percentage points. Missing operands and zero denominators remain
explicit, and an exact threshold tie is undecidable. Currency and exact price
denominator compatibility are checked before arithmetic.

The numeric report does not establish that an operand is filed, applicable,
same-carrier, Page 700 line 9, or authorized for disclosure. Those checks belong
to the source adapter. Optional six-place display requires a named nearest-half
rounding rule and retains exact witnesses. Display failure cannot rewrite the
kernel's already computed exact disposition. `function_digest` binds the actual
shared module source; it is an implementation identity, not an oracle or build
attestation. `fpline-regscreen::pct` reexports this same API so existing callers
continue using the shared implementation without a new crate dependency edge.

The existing sixteen numeric regressions in `fpline-regscreen/tests/pct.rs`
continue to exercise the reexported kernel. The tariff adapter separately tests
actual filing/legal source joins and current disclosure. Neither suite supplies
an official source oracle or production qualification by its existence.

## Known gaps

Partial BD-015. The required historical FA revision b91345bc5 could not be
retrieved. The retained current comparison snapshot is not substituted silently:
KA-SUB-08 qualification against the bead-pinned FA table is not claimed.
Cross-lane evidence, the complete FA tie-oracle qualification, the million-split
KA-SUB-13 campaign and the full FMT-TESTLOG-1 end-to-end gate script remain
outstanding. Registry loading/epoch admission, Claim admission, cost of service
and the FA outbox remain with their owning beads. No gate or bead is closed.
