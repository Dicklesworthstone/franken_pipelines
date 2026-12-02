# fpline-units contract (BD-014)

- **Earliest consuming bead:** `BD-015` (`fpl-bd-015-xhz`)

## Purpose
Provide typed quantities, checked bases, exact constants and explicit,
source-bearing conversions for the units spine. No fs-qty, runtime or platform
math is required.

## Inputs
Filed decimals retain amount, source and reporting scales. The in-memory registry
takes cited basis and ROUND rows from its owner. Claim-dependent operations take
explicit Claim references, values, meter/period support and sources; no tariff
base, heating value, EOS, atmosphere or daily profile is guessed.

## Outputs
ExactQty values and canonical FMT-QTY-1 adapters preserve checked decimal metadata.
Conversion receipts contain factors, source references/digests, named rounding
law, discarded remainder and target scale. Money callers can round complete
decimal or integer/rational products without forcing their product into i128.

## Invariants
Kinds remain distinct at compile time. Addition requires identical cited basis
rows and checks each i128 intermediate. Absolute temperatures do not add.
Fraction and fraction-delta, liquid volume and barrel-mile remain separate.
Both engine and exact quantities enforce finite canonical values and kind domains.
Gas/HV conversions check base, water, meter and period as applicable. Peng–Robinson
Z is refused. Unknown or incompatible registry and wire rows fail explicitly.

## Refusals
Typed domain refusals use 180 (basis), 181 (HV/EOS), 183 (gauge/absolute),
184 (undeclared input) and 186 (daily boundary), with exit 3 and a fix.
187 is defined for the future registered tolerance integration. Numeric overflow,
precision loss and malformed wire data remain distinct typed errors; this crate
does not invent an unregistered numeric refusal code.

## Determinism class
Exact for rational arithmetic, filed decimals and conversion receipts. Rational
numerators are i128 and denominators u128. Private 256-bit workspaces avoid false
overflow before cancellation, scaling or product rounding. Product witness limbs
are little-endian base 2^64. Remainders describe truncation before rounding, with
sign carried separately. Physical conversions cancel the amount, decimal scales
and all factors globally before multiplying, then round only the complete result.
Their normalized aggregate numerator and denominator must each fit 256 bits;
exceeding that explicit workspace bound is a typed overflow even if a larger
arbitrary-precision representation could ultimately produce a fitting result.
Conversion receipts retain the complete ProductRounding witness. HalfUp ties toward positive infinity; HalfDown toward
negative infinity; HalfAwayFromZero and HalfTowardZero are separate laws.

## Evidence class of outputs
Arithmetic receipts do not certify admitted authority Claims. Exact-definition
receipts retain provenance. Ideal gas output is capped at ModelledUncalibrated.
EOS, heating-value and sediment/water outputs require downstream Claim admission.
A reporting convention stays a labelled supplied Claim, never a built-in heat
content constant.

## Validity domain
Cited, validated in-memory registry rows; supported physical kinds and scales
0–38. Registry construction is BD-017's trust boundary, not tariff qualification.
Calendar-day totals retain their declared TimeBasis; calendar resolution and
hourly entitlements remain with their owning modules. Checked rational operations
refuse when the normalized result cannot fit their representation.

Physical filing quantities include elapsed duration (`h`, `s`), power
(`hp_mechanical`, `W`) and length (`mi`, `m`). An hour is exactly 3600 seconds;
the international mile is exactly 201168/125 metres. Mechanical horsepower is
550 international foot-pound-force per second, exactly
37284993579113511/50000000000000 watts, using the exact foot, pound and standard
gravity definitions in §38.2. The definition is distinguished from other kinds
of horsepower in [NIST SP 811 Appendix B.9](https://www.nist.gov/pml/special-publication-811/nist-guide-si-appendix-b-conversion-factors/nist-guide-si-appendix-b9).
Plain `hp`, calendar hours and survey miles are not inferred. Each conversion
requires explicit cited basis rows and a named rounding rule; `SI` is reserved
for seconds, watts and metres in these three kinds. Scalar addition preserves
the full cited row identity. These kinds do not establish a period-total
statistic, convert certificated horsepower into available power, or assign
reported station hours to a calendar or gas-day entitlement.

## Oracles
An independent agent computed 14 stipulated closed forms with Python Fraction,
without reading or executing candidate Rust. The exact oracle JSON SHA-256 is
af44c0130f399668c6ffc5fe9918be20e9cd36aced242efeaaa69f2a5860bcdb.
Tests compare constants, rebase, pressure, temperatures, heating value, liquids
and calendar totals to these illustrative inputs. They are not measured tariff
or site qualification. Signed rounding tests use the observed FA law semantics;
the historical BD-015 qualification pin has not been reproduced.

## Known gaps
Registered file loading, tolerance lookup, Claim admission, float-to-exact engine
conversion, hourly HV aggregation, CTL/CPL adapters, full temporal support
integration, CLI and cited FMT-TESTLOG-1/CAS end-to-end evidence remain unqualified.
These local tests do not close BD-014, GATE-UNITS-01 or KA-SUB-08.
