# Crate Contract: fpline-forecast

- **Crate:** fpline-forecast
- **Layer:** K
- **Subsystem:** Plumb, Hydrotest
- **kLOC TARGET:** 9.0
- **First-ship milestone:** M0, staged score representations and forecast registration
- **Authoring beads:** `BD-038`, `BD-039`
- **Earliest consuming bead:** `BD-030` (`fpl-bd-030-mv9`)

## Purpose

Partial BD-039 delivers the reusable proper-scoring calculation layer: analytic
Gaussian and Gaussian/atomic-mixture CRPS, finite-distribution CDF integration, central-interval Winkler,
finite weighted quantile scores, Brier and proper log loss. It validates the
representation actually scored and retains its elicited object. These
calculations serve prospective forecasting and gym consumers once their owners
supply admitted registrations and observations.

The `ledger` module delivers the pure sans-I/O BD-038 kernel: frozen
`ForecastRegistration` (`fc_...`) records, high-entropy 256-bit `BlindingNonce`
validation, `BlindedCommitment` commit and reveal verification, and structural
`IndependentTimeReceipt` binding for RFC 3161 and transparency-log envelopes. It provides append-only `ForecastResolution` (`Counted`,
`Nowcast`, `Void`), and `FPLINE-REF-608` (`LateRegistration`, exit 7) paired
with BD-039 proper scores. Service transport, `0o600` reveal-vault storage, and
TSA/network fetching belong to `fpline-service` and `fplined-harvester`.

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
reports retain the exact event identity. GaussianMixture combines positive-weight
Gaussian laws and explicit atoms in one coordinate; repeated atoms add to the
same probability mass. EvaluatedDensity retains a declared
sample space, dominating measure and observation identity. Evaluated masses on
the built-in counting measures cannot exceed one; densities on Lebesgue or
caller-defined measures may exceed one.

Production calculations use `fpline-core`. Signature verification uses the pinned
`ed25519-dalek` crate. The `fpline-registry` development dependency supplies
typed test tolerance rows.

### Witnessed transparency-log receipts

Before a family's first registration, the operator independently pins the log ID,
its Ed25519 key, a distinct witness key, an initial tree size and SHA-256 root,
and the time the pin became trusted. `PinnedLog::policy_digest()` binds these
fields. Record that digest in the frozen resolution rule and as the receipt's
trust anchor. An empty tree uses SHA-256 of the empty byte string.

Submit the 32-byte blinded commitment as the leaf. For each receipt, the log
signs the bytes from `LogReceiptProof::checkpoint_signing_bytes`. The independent
witness signs `witness_signing_bytes` after attesting the receipt's issuance
within its claimed UTC interval. Encode both signatures and the RFC 9162
inclusion and consistency paths with `LogReceiptProof::encode`. The outer
`checkpoint_index` field is the new tree size. The proof must locate the leaf
beyond the pinned tree and demonstrate that the pinned prefix still has the
same root. `PinnedLog::verify_proof` reconstructs the receipt and verifies both
signatures and paths before returning the earliest and latest supported times.
A reviewer uses the latest supported time for prospective deadlines. Forecast
qualification additionally requires independent verification of the outcome
and its earliest public disclosure.

## Outputs

Score is an unqualified calculation intermediate, not a Claim or LegalFact. It
retains its immutable scoring contract, representation, elicited object, units,
evaluation method, observation identity, normalized-law support and LossValue.
The future BD-038 adapter must bind these calculations to authenticated inputs
and emit the source-bound Claim projection; no invented provenance or eligibility
flag fills that gap.

LossValue is either a finite canonical value or typed PositiveInfinity for
zero-mass log loss. Log losses can be negative for densities above one. The
Gaussian log scorer evaluates the logarithm directly. Mixture log scoring uses
log-sum-exp, so raw Gaussian density underflow does not create false infinite loss.
The common mixed dominating measure is Lebesgue plus one unit Dirac measure at
each explicitly declared, strictly ordered atom. It must dominate every report,
including atoms away from the observation. At a declared atom only probability
mass contributes; continuous density contributes only off all declared atoms.
An absent atom has typed infinite loss even when a Gaussian is centered there.
Exact atom support and coordinate units are part of measure equality.

CoverageDiagnostic is a separate type with no Score conversion. Structural
pairing checks return no numerical decision, threshold comparison, skill ratio
or statistical rank. There is no wire envelope or durable format in this slice.

## Invariants

BD-039 / AM-43 representation boundaries are enforced by private score
construction: finite quantiles and interval endpoints cannot be labelled CRPS.
Full-law score prerequisites accept normalized Gaussian/mixture/finite CRPS and proper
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
cancellation. Mixture CRPS uses nonnegative component-pair integrals rather than
subtracting two whole moment sums. Exact atom and repeated-Gaussian cases avoid
unnecessary subtraction; centered unequal Gaussian scales use a rationalized
formula. Weighting dimensional kernels before the second probability factor
retains rare-component losses at large scales. L-3 forbids unsafe code and feature attributes. This pure kernel
participates in no runtime cancellation, partition, crash or replay protocol;
repeated identical calculations are covered by deterministic replay regressions.

## Refusals

ScoreError maps to FPLINE-REF-617 ImproperScoringRule, exit 7. Conditions include
invalid shapes, probability domains, crossed reports, incompatible coordinates or
contracts, ineffective weights, arithmetic range failures, and unsupported
full-law promotion. Diagnostics contain static reasons, not report values.
LedgerForecastError maps late registrations (receipt timestamp at or after
earliest public disclosure) to FPLINE-REF-608 LateRegistration, exit 7, and
invalid scoring/outcome representations to FPLINE-REF-617, exit 7.

CanonicalF64 rejects invalid binary64 inputs at the shared numeric boundary;
ScoreError::from maps those NumericErrors to 617 for an eventual decoding adapter.
The existing registry loader supplies FPLINE-REF-187 for absent test tolerance
rows. This crate does not invent runtime tolerance admission or certified
numerical decisions.

## Determinism class

BitwisePortable is the intended calculation class, using the pinned portable
libm through core::det, permitted IEEE sqrt, explicit binary64 arithmetic and
balanced fixed-order sums. Scores normalize computed zero to positive zero.

Analytic Gaussian and mixture CRPS and finite-CDF integration name their mathematical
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
at most 4,096 quantile levels, discrete atoms or shared mixed-measure atoms;
at most 128 mixture components; visible-ASCII identities bounded
to 256 bytes. Coordinates with unequal quantity or unit identities do not mix.
Positive scale is required for a Gaussian; a zero-variance law is represented
as an explicit point mass.

Finite-law CRPS uses O(n log n) mass queries and O(n) space. No throughput claim
is made. Mixture CRPS uses O(n²) pair evaluations and O(n²) temporary space;
mixture log scoring uses O(n²) complementary mass sums and O(n) temporary space.
Intermediate overflow or an unrepresentable positive contribution can
refuse even when a higher-precision implementation could produce a finite result.

Supported laws are Gaussian, Bernoulli, finite atomic distributions and finite
mixtures of Gaussians and atoms. These mixtures model zero-inflated and multimodal
real-valued outcomes; Gaussian components retain their full real-line support,
so this is not a nonnegative-support or truncated-Gaussian model.
Finite weighted quantiles and central intervals are partial summaries.
Mixed laws are explicitly constructed, never inferred from a finite atomic law.
Generic CDF grids, arbitrary full laws, certified quadrature, and error-bounded
numerical comparison are not exposed by this API.

Generic mixture cross moments use Gaussian positive-part tails. A positive
erfc/exponential tail that underflows, a positive relative log-sum-exp contribution
that underflows, and cancellation within the conservative binary64 support
margin refuse. The margin is an arithmetic support guard, not a certified error
bound, a registered scoring tolerance or an epsilon floor. Some mathematically
finite extreme-scale, separated-tail or nearly coincident cases therefore refuse;
no lost contribution is relabelled zero mass or a valid zero cross moment.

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
fixtures/mixture_oracles.tsv adds independent 100-decimal-digit mpmath evaluations
of the whole absolute-moment identity and mixed log densities, cross-checked on
ordinary cases against separate 120/140-digit fixed-point evaluations. Its SHA-256
is d812ce6629d9893546836fc0a56933726da0c3fb4cc428cc72c6f71b2b86bf12;
its closed-form tolerance row binds this fixture explicitly.
tests/mixture.rs covers zero-inflated and multimodal laws, pure-law reductions,
atomic density semantics, complete shared-measure domination, score compatibility,
rare-component preservation, scale/range failures, affine transformations and replay.
Expected-loss regressions evaluate the production scorer against independent
mixed-law expectations and show higher losses after mass or width distortion.
tests/controls.rs integrates the production per-outcome scores in test-only
deterministic quadrature against independent Gaussian expectation references,
checks the 1.25-width sharpness control and constant-climatology tie.

tests/forecast_ledger.rs covers BD-038 frozen registration digests, weak-nonce
rejection, blinded commitment reveal and tamper failure, RFC 3161 TSA and
transparency-log receipt validation, FPLINE-REF-608 late-registration refusal
(exit 7), Counted / Nowcast / Void dispositions, and outcome/void digest binding.

The test quadrature is not a public numerical CRPS certificate. Python rehearsal
of its analytic integration shape is not execution of the Rust implementation.

## Schedule timing and prospective eligibility (BD-965)

`ScheduleVerdict::timing_candidate()` reports only whether the supplied
schedule meets the pre-period rules. It replaces the ambiguous
`ScheduleVerdict.counted_eligible` field. The entire authenticated receipt
window must follow the policy pin and information cutoff. M0 registration and
review require its upper bound to precede every applicable publication and
the February 26 limit. An M0 registration remains a nowcast.

## Known gaps

No bead or gate closes from crate-local tests alone. Full BD-039 still
requires certified numerical CRPS with joint error propagation, general
mixed-law families beyond Gaussian/atomic mixtures, source-bound shared-schedule skill,
preregistered infinite-summary handling and the captured golden corpus.
Full BD-038 network TSA/transparency-log fetch verification and gym rank-review
qualification (OPEN-GYM-STAT-1) remain outside this pure Layer-K crate.
