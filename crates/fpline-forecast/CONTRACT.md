# Crate Contract: fpline-forecast

- **Crate:** fpline-forecast
- **Layer:** K
- **Subsystem:** Plumb, Hydrotest
- **kLOC TARGET:** 9.0
- **First-ship milestone:** M0, staged score representations and forecast registration
- **Earliest consuming bead:** BD-039; registered forecast integration remains BD-038

## Purpose

Partial BD-039 delivers the reusable proper-scoring calculation layer: analytic
Gaussian CRPS, finite-distribution CDF integration, central-interval Winkler,
finite weighted quantile scores, Brier and proper log loss. It validates the
representation actually scored and retains its elicited object. These
calculations serve prospective forecasting and gym consumers once their owners
supply admitted registrations and observations.

The ledger, blinded commitments, independent time receipts, source admission and
prospective eligibility belong to BD-038. This crate currently implements none
of those facilities. It exposes no command, service, storage or ranking policy.

## Inputs

Every public number is a named target, scale, probability, positive weight or loss
containing the existing CanonicalF64; public APIs contain no bare floating-point
quantities. CanonicalF64 rejects NaN, infinities and negative zero before report
construction. TargetValue and TargetScale retain an exact declared QuantitySpace
and unit; no implicit conversions or quantity-registry admissions occur.

Gaussian laws require positive scale. Central intervals require ordered endpoints
and alpha strictly between zero and one. Quantile rules require strictly increasing
interior levels and positive weights, while their values may tie but not cross.
Finite laws require strictly increasing support and positive weights. Bernoulli
reports retain the exact event identity. EvaluatedDensity retains a declared
sample space, dominating measure and observation identity. Evaluated masses on
the built-in counting measures cannot exceed one; densities on Lebesgue or
caller-defined measures may exceed one.

Only fpline-core is a production dependency. The existing fpline-registry loader
is a development dependency for typed test tolerance rows. There is no runtime,
clock, RNG, network, filesystem or licensed foundation execution dependency.

## Outputs

Score is an unqualified calculation intermediate, not a Claim or LegalFact. It
retains its immutable scoring contract, representation, elicited object, units,
evaluation method, observation identity, normalized-law support and LossValue.
The future BD-038 adapter must bind these calculations to authenticated inputs
and emit the source-bound Claim projection; no invented provenance or eligibility
flag fills that gap.

LossValue is either a finite canonical value or typed PositiveInfinity for
zero-mass log loss. Log losses can be negative for densities above one. The
Gaussian log scorer evaluates the logarithm directly, avoiding false zero
densities caused by tail underflow.

CoverageDiagnostic is a separate type with no Score conversion. Structural
pairing checks return no numerical decision, threshold comparison, skill ratio
or statistical rank. There is no wire envelope or durable format in this slice.

## Invariants

BD-039 / AM-43 representation boundaries are enforced by private score
construction: finite quantiles and interval endpoints cannot be labelled CRPS.
Full-law score prerequisites accept normalized Gaussian/finite CRPS and proper
log evaluations of known normalized laws; caller-supplied evaluated densities
cannot pass that guard. Passing the representation guard proves no registration,
timing, source or calibration eligibility.

Levels and original weights must match exactly across paired finite-quantile
reports. Coordinate units, interval alpha, event identity, dominating measure
and observation identity cannot silently change. Every effective positive
normalized weight and quantile tail coefficient must survive arithmetic.
Positive weighted contributions that underflow and nonfinite intermediate
arithmetic refuse; there is no epsilon floor or silent atom removal.

INV-CORE-24 separates proper losses from coverage diagnostics. INV-SUB-25 uses
only core::det transcendentals and canonical balanced reductions. Fixed support
order drives finite-law mass trees; prefix and suffix queries avoid 1-CDF tail
cancellation. L-3 forbids unsafe code and feature attributes. This pure kernel
participates in no runtime cancellation, partition, crash or replay protocol;
repeated identical calculations are covered by deterministic replay regressions.

## Refusals

ScoreError maps to FPLINE-REF-617 ImproperScoringRule, exit 7. Conditions include
invalid shapes, probability domains, crossed reports, incompatible coordinates or
contracts, ineffective weights, arithmetic range failures, and unsupported
full-law promotion. Diagnostics contain static reasons, not report values.

CanonicalF64 rejects invalid binary64 inputs at the shared numeric boundary;
ScoreError::from maps those NumericErrors to 617 for an eventual decoding adapter.
The existing registry loader supplies FPLINE-REF-187 for absent test tolerance
rows. This crate does not invent runtime tolerance admission or certified
numerical decisions.

## Determinism class

BitwisePortable is the intended calculation class, using the pinned portable
libm through core::det, permitted IEEE sqrt, explicit binary64 arithmetic and
balanced fixed-order sums. Scores normalize computed zero to positive zero.

Analytic Gaussian CRPS and finite-CDF integration name their mathematical
formulas; their binary64 evaluations are not exact real arithmetic. No
cross-platform gate result, certified quadrature bound or independent
qualification is implied by this implementation. Rust execution and both-lane
qualification remain unobserved for this newly authored slice.

## Evidence class of outputs

Outputs are declared-input arithmetic intermediates without a Claim evidence
class. They do not authenticate a normalized law's registration, its author,
the observed outcome, prospective timing, common eligible population or fallback
policy. EvaluatedDensity is explicitly weaker: its value does not prove
normalization or even that evaluation at the declared observation was correct.

No target, hypothesis, authority, prospective skill or rank is promoted. A
public Claim projection must wait for the source-bound owner integration.

## Validity domain

Finite canonical binary64 coordinates with no fast math or flush-to-zero;
at most 4,096 quantile levels or discrete atoms; visible-ASCII identities bounded
to 256 bytes. Coordinates with unequal quantity or unit identities do not mix.
Positive scale is required for a Gaussian; a zero-variance law is represented
as a finite point mass.

Finite-law CRPS uses O(n log n) mass queries and O(n) space. No throughput claim
is made. Intermediate overflow or an unrepresentable positive contribution can
refuse even when a higher-precision implementation could produce a finite result.

Supported laws are Gaussian, Bernoulli and finite atomic distributions.
Finite weighted quantiles and central intervals are partial summaries.
A continuous-plus-atomic mixture is not inferred from a finite atomic law.
Generic CDF grids, arbitrary full laws, certified quadrature, and error-bounded
numerical comparison are not exposed by this API.

## Oracles

fixtures/oracles.tsv pins independent 80-decimal-digit analytic evaluations of
the plan's formulas, with SHA-256
62cb345d6331400199955e9e68bf489302ca32977a64e51dcf790ce4493d5710.
This is local mathematical test data, not a BD-041 captured-source receipt.
fixtures/tolerances.toml supplies actual typed registry rows for the requested
closed-form absolute bound and the separate sharpness control.

tests/scores.rs covers Gaussian and worked-example losses, stable log tails,
zero-mass infinity, negative density log loss, typed metadata, coordinate/measure
pairing, flat interval optima, metamorphic scaling/translation and replay.
tests/quantiles_discrete.rs covers median blindness, changed grids and weights,
malformed/ineffective rules, tied quantiles, finite-law integrals, retained small
atoms, point masses and proper expected loss on an analytic discrete truth.
tests/controls.rs integrates the production per-outcome scores in test-only
deterministic quadrature against independent Gaussian expectation references,
checks the 1.25-width sharpness control and constant-climatology tie.

The test quadrature is not a public numerical CRPS certificate. Python rehearsal
of its analytic integration shape is not execution of the Rust implementation.

## Known gaps

This is partial BD-039 and no bead or gate closes. Rust checks, tests, strict
Clippy and UBS have not run in the available environment. Full BD-039 still
requires certified numerical CRPS with joint error propagation, general
continuous/atomic mixed-law cases, source-bound shared-schedule skill,
preregistered infinite-summary handling and the captured golden corpus.

Late registration, leaked-truth and refusal-column controls require their actual
BD-038 / gym owners. No mock of those systems substitutes here. FMT-TESTLOG-1
kernel evidence, the dedicated executable, both determinism lanes and BD-276's
separate shipped CLI/gate replay remain outstanding. OPEN-GYM-STAT-1 and the
rank-review gate remain unchanged; analytic score tests establish no convergence.
