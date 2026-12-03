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
The hourly route requires a matching HV Claim for each contiguous 3,600-second
volume observation across the given support. It retains the individual source,
factor and exact term, then rounds the sum once under the named rule.

## Refusals
Typed domain refusals use 103 (temporal comparison), 180 (basis), 181 (HV/EOS),
183 (gauge/absolute), 184 (undeclared input) and 186 (daily boundary), with
exit 3 and a fix. The acceptance harness uses the BD-017 tolerance loader and
exercises 187 on a missing round-trip tolerance. Numeric overflow, unapproved
rounding, lossy reporting scale and malformed wire data have distinct errors.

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

For reversible gas, energy and liquids conversions, the round trip differs by
at most one quantum of the declared source precision. Let `s` be the smaller of
the incoming amount scale and source scale, and `f` the positive exact factor for
the ordered pair, including the given Z factors for an EOS rebase. Use
`2 × f × 10^t ≥ 10^s` for a nearest rule and `f × 10^t ≥ 10^s` for a
directed rule to estimate the target scale `t` in 0–38. Directed rules can
accumulate error in the same direction, so the preflight also checks the
specific amount and rule. Exact rules require a zero remainder. The fixtures cover
Mcf to thousand cubic metres at scale 5 from scale 3, barrel to cubic metre at
scale 3 from scale 2, and equal-scale Btu, GJ and same-unit gas rebases. An
individual amount can pass at a lower scale. The preflight reverses the
physical factors under the same rule and checks that the restored amount lies
within one source quantum. Applying the forward conversion to that restored
amount must reproduce the published target amount. A pair that fails either
check, or requires reciprocal factors outside the reverse API's numeric
representation, returns `LossyReportingScale`.

Deliberate energy quantization uses `convert_basis_for_reporting`. It returns
an `EnergyReport` with a presentation mantissa, scale, basis and unit, plus
the complete one-rounding witness. The receipt carries the `ReportingOnly`
disposition. Quantity arithmetic, basis conversion and FMT-QTY-1 encoding
require an exact quantity.

`Qty<K, f64>::to_exact` decomposes the IEEE 754 value into its exact binary
significand and exponent. It requires declared source and target scales and a
registered rule. The crossing uses the same 256-bit witness limits and refuses
an out-of-range mantissa or unrepresentable exact binary witness.

## Evidence class of outputs
Arithmetic receipts do not certify admitted authority Claims. Exact-definition
receipts retain provenance. Ideal gas output is capped at ModelledUncalibrated.
EOS, heating-value and sediment/water outputs require downstream Claim admission.
A reporting convention stays a labelled supplied Claim, never a built-in heat
content constant.

## Validity domain
Cited, validated in-memory registry rows; supported physical kinds and scales
0–38. Registry construction is BD-017's trust boundary, not tariff qualification.
Daily wire values use `DAY\x01`, a time-basis tag, a little-endian u16 byte
length, the typed reference bytes and a canonical FMT-QTY-1 quantity. The
quantity codec remains intact. A boundary check compares resolved periods with
the governing TimeBasis and refuses 186. A direct temporal comparison uses 103.
Calendar resolution and hourly entitlements remain with their owning modules.
Checked rational operations refuse when the normalized result cannot fit their
representation.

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

The constants roster is pinned in `fixtures/golden/units/constants.toml` and
`constants.sha256`. The BD-014 Cargo integration test runs the same compiled
library probes in isolated subprocesses and emits FMT-TESTLOG-1 log and trace
digests. Its GB-SUB-1 case computes 2,060,000 Dth from the illustrative 1,030
Btu/scf Claim and refuses the mixed-base subtraction with 180.

## Known gaps
Source-backed registry admission, authority Claim admission, CTL/CPL adapters,
full temporal-support integration, CLI dispatch and CAS import have their own
acceptance owners. The arithmetic and refusal probes use illustrative inputs.
BD-021 owns integrated GATE-UNITS-01 and KA-SUB-08 qualification.
