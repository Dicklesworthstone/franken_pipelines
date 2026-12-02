# fpline-regscreen contract (BD-078/079, partial implementation)

## Purpose

Supply exact, inspectable oil-index and regulatory screening calculations. The
initial implementation is the signed preliminary percentage-change test (PCT).
The shared ceiling function belongs to `fpline-tariff::ceiling::next`; this crate
does not duplicate that function or select a rounding direction at an exact tie.

## Inputs and outputs

`pct::evaluate` consumes four distinct optional operands: the prior filed rate,
the proposed rate, earlier filed cost of service and later filed cost of service.
It retains every supplied `Price` and `Money`, including source scale and printed
precision. Every known operand must be USD and both prices must use the same
exact denominator kind and basis. There is no implicit conversion.

The returned `PctReport` retains both signed percentage changes and the exact
gap `100 * (proposed / prior - later_cos / earlier_cos)`. Missing, unknown or
unmatched source values must enter as absent operands, never zero. An absent
operand or zero denominator yields a typed `Undecidable` reason while preserving
any independently calculable change. A genuine zero numerator remains valid.

The exact gap is compared to ten percentage points before display rounding.
Values below and above the threshold remain distinct, and an exact tie is
undecidable. Negative changes retain their signs. No absolute value or condition
that revenue exceed cost of service participates in the formula.

`PctReport::display` is a separate materialization under a supplied nearest-half
`RoundingRule`. It retains that rule and the exact rounding witness, displaying
six decimal places. Display overflow cannot alter the original exact disposition.

## Evidence and authority boundary

The numeric kernel does not establish that a price is filed, proposed or legally
operative, or that a monetary amount is the correct carrier's Page 700 line 9.
Source selection, common movement, annual periods, knowledge cut, vintage,
admission, current disclosure and docket interpretation belong to the source
adapter. A numeric report is not a Claim, LegalFact, docket outcome, persistent
oil-index certificate, production gate receipt or authorization to charge.

The raw kernel exposes numeric outputs to callers that already possess the
inputs; it is not a disclosure boundary for confidential records. Domain
adapters must guard complete source sets before calculation and every cached
read. The source-bearing adapter is not part of this initial increment.

## Refusals and determinism

Currency or denominator incompatibility and unsupported display rules are typed
errors. Missing input, zero denominator and exact threshold equality are typed
undecidable dispositions, not invented refusal registry codes. Checked exact
arithmetic refuses unrepresentable results. Threshold comparison uses sign,
quotient and remainder rather than an overflowing cross product or subtraction.

There is no floating point, system clock, network, filesystem or host locale in
the calculation. Explicit values and rules determine every result.

## Validity domain and verification

The numeric kernel accepts signed exact USD amounts and prices within the
existing money/unit libraries' bounded representations. Source admissibility
is a separate obligation; allowing signed arithmetic does not qualify a source.

Sixteen authored synthetic regression tests cover threshold-adjacent values
that display identically, exact ties, negative changes, missing and zero inputs,
currency and basis mismatches, decimal re-expression through scale 38, retained
price/COS roles, full-width cancellation, display overflow and all five nearest
half modes. These synthetic tests are not the independent BD-079 oil-index oracle.
No production qualification or bead closure is claimed. Rust checks and tests
must execute on the repository's required remote runner or central CI.
