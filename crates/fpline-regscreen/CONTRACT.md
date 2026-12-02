# fpline-regscreen contract (BD-078/079, partial implementation)

## Purpose

Supply exact, inspectable oil-index and regulatory screening calculations. The
implementation includes annual notice multiplier reconstruction and the signed
preliminary percentage-change test (PCT).
The shared ceiling function belongs to `fpline-tariff::ceiling::next`; this crate
does not duplicate that function or select a rounding direction at an exact tie.

## Signed percentage inputs and outputs

`pct::evaluate` reexports the shared `fpline-money::pct` implementation and
consumes four distinct optional operands: the prior filed rate,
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
read. The source-bearing notice adapter below provides that boundary for notice
reconstruction. `fpline-tariff::pct::screen_pct` provides the PCT source adapter
over actual selected legal and filing records, retaining the same carrier,
annual periods, scope, cut, original-decider availability and current rights.
Both PCT entry points use the same numeric implementation. Its `function_digest`
binds the shared money module bytes; no second PCT formula is maintained here.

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

## Annual notice multiplier reconstruction

`multiplier::reconstruct` consumes an immutable `NoticeBasis` and two annual
`MonthlySet` snapshots. Each snapshot contains exactly twelve distinct ordinary
calendar months from one named series and one frozen release vintage. It retains
raw decimal tokens, preliminary/final status and every source reference. Missing
months, duplicate months, a wrong year or series and mixed release snapshots
refuse. Monthly import order does not change identity. This profile does not
assemble a year from independently selected releases.

The notice binds the exact two snapshot fingerprints, the world, original
knowledge cut, accession, version, docket, source, explicit July index-year
calendar and selection/history evidence. Publication time, supported original
availability and sequence are checked independently against the supplied cut.
Unknown availability refuses with 221; later evidence refuses with 208; a
different world refuses with 305. Source pins are structurally validated owner
handoffs, not authenticated capture receipts or selected LegalFacts.

Annual precision is mandatory. Under `PublishedFigures`, the notice's original
annual decimal figures control the formula. The independently calculated monthly
means and signed differences remain visible; they cannot replace those figures.
Under `RoundedMonthlyMean`, each exact twelve-month mean is rounded once under
an explicitly named and source-bound rule. Unstated precision refuses.

The exact formula is `recent_annual / prior_annual + signed_adjustment`. The
adjustment is checked against its retained `PPI-FG +/- decimal%` source token
(including Unicode minus); an offset is derived by negation, never added again.
Final six-place rounding uses a separately pinned rule. The published six-place
multiplier is an independent comparator, never an operand in reconstruction.
A mismatch remains inspectable but `matched_published_millionths` refuses it.
Consumers must separately establish the notice's applicable source and authority.

The reconstruction retains every influential source, including selection and
history, adjustment, annual precision, final rounding, published comparator,
monthly snapshots and all twenty-four observations. Canonical fingerprints bind
those inputs and the exact arithmetic. History citations are sorted as an
evidence set; their order never establishes legal precedence. No acquisition,
BLS parser, order precedence resolver or automatic preliminary/final selection
policy is supplied.

Arithmetic uses bounded checked rationals. An intermediate sum or diagnostic
may refuse even when a subsequent division would make the mathematical result
representable; this is explicit failure, never truncation or floating point.

Twenty-two authored synthetic regressions cover published annual versus raw
monthly inputs, annual rounding after averaging, sign and source-token checks,
six-place comparator mismatch, exact final ties, month/series/release/source
substitution, cut boundaries, history permutation, status preservation, complete
material source enumeration, malformed tokens, bounds and checked overflow.
The arithmetic example uses the published 2026 notice's annual figures but its
monthly test inputs are synthetic. These tests do not establish the sealed
fourteen-notice oracle, authenticated authority or production gate qualification.

## Selected notice and current disclosure

`notice_source::assess_notice` binds a completed reconstruction to an actual
`LegalHistory` interval selection and a separately supplied extraction admission.
The extraction pins both the reconstruction and selected interval fingerprints,
the selected legal-status receipt and the published clause's text-span SHA-256.
Capture receipts, status receipts, raw source SHA-256 and text-span SHA-256 keep
their distinct meanings.

Every material reconstruction source needs its exact source admission and at
least one explicit rights/terms binding for its raw source SHA-256. Missing
coverage suppresses the entire result as `NotFound`. All capture restrictions,
the extraction restriction, the complete legal selection lineage and the sender's
Internal taint enter one current disclosure decision before values or semantic
errors are materialized. Rights are never inferred from public source labels or
an arithmetic match.

Inside that boundary, the adapter checks the exact world and knowledge cut,
requested effective interval, selected LegalFact identity, actual operative FERC
Notice status, accession, version and instrument locator. It checks the real
status receipt, raw source membership, supported publication time, source vintage,
published-clause locator and text-span hash. An effective movement slice may be
shorter than the source notice's legal interval; both remain visible separately.
A slice spanning different notice facts refuses. No precedence is guessed.

Only a matched published six-decimal multiplier reaches the authorized neutral
view. Its accession/version source reference, selected interval fingerprint,
index year and extraction admission can compose the existing tariff notice
input without creating a dependency from regscreen to tariff. A numerical
mismatch cannot produce this handoff.

The opaque `AdmittedNoticeReconstruction` retains all inputs and repeats the full
current guard for every cached projection. Its Debug output exposes neither
values nor private identities. Every view remains internal and screen-only.
Constructors do not authenticate external capture or issuer acts, parse the
notice's numeric token, or prove docket/attachment meaning absent from the legal
record schema. Those remain explicit source-owner admission responsibilities.

Sixteen authored integration tests use real `LegalFact` and `LegalHistory`
construction with synthetic source admissions. They cover the neutral handoff,
effective slices, actual versus claimed status, capture/status receipt separation,
raw and clause source binding, cut and version substitutions, absent grants,
current rights/entitlement revocation, hidden diagnostics, numeric mismatch and
canonical admission ordering. Independent source review and Rust syntax parsing
completed; remote Rust execution and official-source qualification remain pending.
