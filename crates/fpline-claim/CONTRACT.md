# Crate Contract: fpline-claim

- Crate: fpline-claim
- Layer: K
- Owners: comprehensive plan §§7–8
- First ship: M0
- Bead: BD-032 (partial implementation; qualification remains open)
- Direct dependencies: fpline-units and fpline-time

## Purpose

Compute local evidence ceilings, six orthogonal ClaimState axes and registered
support transformations. Keep unsupported, unavailable, conflicted, stale,
redacted, provisional and screen-only results explicit at the rendering boundary.
Provide exact source-cell aggregation and a conservative calibration transport
primitive for downstream Claim, query and reporting owners.

This library consumes explicit admission handoffs. It neither persists a Claim
nor manufactures authority, qualification, calibration observations or access.

## Inputs

SourceEvidence identifies measured verification, as-filed FilingFact, scored
calibration vintage or weaker evidence. Purpose and applicability scope are
separate. StateFacts supplies observation and evidence assessments, physical
validity, review deadline, authority sequence, source availability, supersession,
registered-tolerance comparisons and settlement events. QueryCut supplies the
anchor, sequence and instant; ViewDecision is a decision from the visibility
owner, not a permission evaluated here.

ClaimInput binds evidence and validity to the computed state snapshot, support
coverage, typed dimension and basis, world, source temporal resolution and
calibration record. DailyOrCoarser is declared calendar grain; a 23-hour DST day
is still daily evidence. Source metadata and receipt digests need admission by
their owners before production use.

The transform manifest is the six-operator registry already shared with S0.
All six contract fields, identity, specification reference and operator are
mandatory. A separate TransformWitness binds the registry digest, contract
digest, receipt, applicable domain, status, authority cut and availability.
Loading the manifest alone never qualifies a transform.

## Outputs

Private computed Evidence and ClaimState values; normalized interval Support;
Coverage partitioned into measured, separately identified imputed and missing
support; DerivedState retaining its transform, registry, qualification, world,
dimension, validity and query state; typed refusals; and Rendered values.

Rendered::Value includes the anchor, vintage and uncertainty metadata, evidence
ceiling, knowledge, finality and applicable qualification restrictions.
Rendered::State contains no numeric payload. Hidden existence and absent input
both produce NotFound. Current provisional values retain their correction
windows; a signature leaves evidence unchanged.

ExactSeries and additive_union aggregate checked typed quantities by source
cell. ExactAffineMap and CalibrationTransport preserve the original scored
record, sample count, support and scope. AppliedFallback retains the entire
actual DerivedState of the declared qualified fallback and the original refusal.

## Invariants

Evidence ceilings are scoped permissions for use, not a ranking of accuracy.
Reported is Known for its as-filed reporting proposition and Estimated for a
physical proposition. Derived is an operation marker and never a new ceiling.
Conjunction cannot exceed its weakest input; signatures do not raise it.
Failed or pending qualification labels survive composition and rendering for
their applicable purpose.

Observability, knowledge, freshness, conflict, finality and visibility are
computed separately with no public setters. Authority-sequence eligibility and
source availability are separate tests. Supersession affects a source only at
cuts admitting that event. A caller cannot attach a state computed for another
evidence or validity snapshot. Composition refuses mixed worlds, cuts, purposes,
scopes and incompatible bases.

G-EXEC checks hidden existence, visibility, observability, conflict, freshness
and knowledge in that order. Unknown or indeterminate knowledge never becomes
a numeric zero. Finality is retained as an independent axis.

Pointwise uses shared subject/time support. AdditiveUnion counts an identical
source cell once; unequal duplicate values conflict, and partial overlapping
aggregate cells refuse because their distribution within the overlap is unknown.
Integrate retains measured duration and gaps over the requested domain.
SpatialAggregate requires disjoint subjects and additive quantities or an
explicit energy-weighted heating-value mixing rule. IdentityJoin preserves
unmatched members as missing. Pushforward maps coverage and validity using an
explicit qualified map receipt and then intersects the map qualification.
Fraction, absolute pressure and absolute temperature are not additive totals.

No support operation invents observed mass for gaps. Imputed regions retain
separate provenance metadata and cap derived evidence to Uncalibrated.
Aggregation or hourly output does not upgrade daily public evidence.
General composition does not inherit calibrated marginal scores.

Semantic guards distinguish nominated, scheduled, confirmed, allocated and
measured quantities; source proxies and physical claims; recourse and realized
rates; refund-exposed and earned revenue; gas volume and energy; regulatory
rule/edition and BestEstimate; prediction and intervention estimands.
A successful guard states necessary conditions only. It is not the governing
act, witness verification or source admission.

A refused dependency remains refused. A fallback requires its declared refusal,
transform identity, registry digest, qualification receipt and query cut to match
the actual DerivedState returned by composition. Arbitrary source Evidence
cannot be supplied as a fallback output, and state/coverage are not discarded.

Calibration transport supports only exact positive affine re-expression with
unchanged physical support and scope, a single input and a supplied admitted
transform receipt. Uncertain factors, fitted maps, extrapolation and multi-input
dependence require new qualification. It never adds observations. The NL-8 score
uses the original exact cov80 and KS-PIT fractions.

## Refusals

Typed registered codes include 103 SupportMismatch, 105 NonAdditiveAggregate,
180 BasisMismatch, 181 HeatingValueOrEosMismatch, 201 NoClaimInDomain,
202 NotObservable, 203 OutsideValidity, 206 Stale, 207 Conflicted,
208 AvailabilityLookahead, 209 IntradayCap, 223 Laundering, 305 WorldMismatch
and 412 BasisSubstitution. Guards and failures retain the applicable NL rule.
Unknown transforms, wrong qualification digests, pending/failed witnesses and
out-of-cut witnesses fail closed.

Malformed inputs, registry errors with row/field context, empty domains, invalid
probabilities and checked arithmetic overflow remain explicit errors. Unsupported
manifest syntax is rejected instead of silently accepted. No unregistered
refusal number is invented.

## Determinism class

Exact. Numeric boundaries use Rational, checked integers or typed ExactQty.
Canonical support ordering and maps use ordered collections. No ambient clock,
random source, filesystem, network or floating-point operation is used.
Query time and every external identity/digest are supplied.

The bounded ASCII manifest reader is deliberately narrower than general TOML:
single-line unescaped token strings and arrays, canonical decimal integers,
comments and six transform tables. Unknown fields, duplicate fields or roles,
missing fields, unsupported syntax and inconsistent operator rules refuse.
Canonical key and table ordering matches the S0 transform-registry bytes and
digest; the crate introduces no direct K-to-registry dependency.

## Evidence class of outputs

Calculated state, support and exact arithmetic retain the provided source
evidence and never establish the authenticity of the handoff. Transform
registration and qualification remain distinct. A digest is a reference to
evidence, not a substitute for evidence. Source constructors, tolerance and
calibration record constructors validate their local data contract; production
owners must resolve and admit the cited records.

All test measurements, filings, qualification receipts, authorities, tolerance
sources and calibration datasets are synthetic fixtures. None is a production
qualification or a gate result.

## Validity domain

Physical support is a finite union of bounded, half-open Unix-second intervals
grouped by declared subject identity. Constructors normalize touching/overlapping
cells; Coverage requires an in-domain disjoint partition. At most 100,000 input
cells, 256-byte identifiers and 4 MiB transform documents are admitted.

The six current operator contracts are supported. Pointwise implements typed
gas-volume/rate times heating value, spatial nonadditive mixing implements the
registered energy-weighted heat contract, and Pushforward implements exact
integral-second time translation. Arbitrary geometry maps, nonlinear numerical
policies and additional operators require separate work and qualification.
IdentityJoin currently requires common dimensions and bases.

Calibration scores and affine conversion use bounded exact rational arithmetic.
Overflow refuses. AbsoluteTolerance is the exact absolute-tolerance handoff;
relative, statistical and other comparison policies are not implemented here.
Access decisions, admissible witness facts and source resolution are external
inputs.

## Oracles

Support regressions use the plan's stipulated 410,000 + 395,000 = 805,000
disjoint-day total and 2,412,000 six-cell overlapping-series total. Hand-derived
interval fixtures check an 18-hour pointwise intersection, a 23-hour source
gas day retaining daily grain, missing-day coverage and 337/365 annual coverage
with February absent. Negative cases cover basis mismatch, fractional sums,
conflicting overlaps, unmatched join members and mapped validity.

The transform tests compare all six rows and canonical bytes against the
separately landed S0 registry manifest and its pinned BLAKE3 digest. They remove
each of the six fields from every row and reject unregistered or future
qualification.

Evidence regressions cover weaker-input propagation, 100,000 deterministic
bounded DAG nodes with ancestor-leaf ceiling checks, order independence,
signature non-upgrade, scoped gate labels, render precedence, availability,
supersession, provisional/final state, source-validity binding and fallback
receipt binding. Semantic negative cases exercise the distinct propositions
and required acts, bases, heating-value Claims and refund exposure.

Calibration regressions check the exact NL-8 formula, affine round trips and
dimensional score scaling, unchanged sample counts, vintage/support binding,
and refusal for uncertain, fitted, extrapolated, changed-domain or multi-input
transports. Compile-fail doctests protect computed fields and the fallback
source boundary.

## Known gaps

BD-032 remains open. This is a reusable in-memory kernel, not the complete
persisted Claim/query product or production no-laundering qualification.

Authority-store resolution, append-only Claim lineage, canonical Claim wire
formats, production query/CLI integration, survey output, viewer policy
resolution, independent reviewed source packs and calibration scoring campaigns
remain with their downstream owners. The library does not verify signatures,
gate records, admitted acts, visibility decisions, tolerance registries or
calibration datasets. A production caller must perform these handoffs.

Full uncertainty-law propagation and joint distributions, arbitrary monotone
calibration maps, nonlinear CRPS transformation, calibrated derived-evidence
admission, imputation policy execution and transitive persisted support lineage
are not implemented. Ordinary derived outputs conservatively clear calibration.
Exact affine transport is a separate explicit receipt, not an automatic
promotion of the composed Claim. Partial aggregate overlaps require source-cell
refinement upstream; no density within an interval is assumed.

The manifest reader intentionally rejects general TOML outside the documented
profile. This shares canonical registry content without expanding the normative
crate dependency allow-list; changes to that content must update both owners'
contract tests.

Rust compilation, runtime tests, compile-fail doctests, rustfmt and Clippy were
not run in this authoring session: the executor became unavailable and the
required rch execution path could not be used. Source and API usage received
independent static review. Test source is not a passing test result. No
candidate-bound FMT-TESTLOG-1/CAS witness, full BD-032 acceptance, gate pass or
bead closure is claimed.
