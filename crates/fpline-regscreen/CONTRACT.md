# fpline-regscreen contract (BD-078/079/081, partial implementation)

- **Authoring beads:** `BD-078`, `BD-079` and `BD-081`
- **Earliest consuming bead:** `BD-082` (`fpl-bd-082-oen`)

## Purpose

Supply exact, inspectable oil-index and regulatory screening calculations. The
implementation includes annual notice multiplier reconstruction, the signed
preliminary percentage-change test (PCT), and a source-bound Page 700
revenue/COS diagnostic with explicit revenue-basis coverage.
The shared ceiling function belongs to `fpline-tariff::ceiling::next`; this crate
does not duplicate that function or select a rounding direction at an exact tie.

## Inputs

### Signed percentage inputs

`pct::evaluate` reexports the shared `fpline-money::pct` implementation and
consumes four distinct optional operands: the prior filed rate,
the proposed rate, earlier filed cost of service and later filed cost of service.
It retains every supplied `Price` and `Money`, including source scale and printed
precision. Every known operand must be USD and both prices must use the same
exact denominator kind and basis. There is no implicit conversion.

### Annual notice multiplier reconstruction

`multiplier::reconstruct` consumes an immutable `NoticeBasis` and two annual
`MonthlySet` snapshots. Each snapshot contains exactly twelve distinct ordinary
calendar months from one named series and one frozen release vintage. It retains
raw decimal tokens, preliminary/final status and every source reference. Missing
months, duplicate months, a wrong year or series and mixed release snapshots
refuse. Monthly import order does not change identity. This profile does not
assemble a year from independently selected releases.

Annual precision is mandatory. Under `PublishedFigures`, the notice's original
annual decimal figures control the formula. The independently calculated monthly
means and signed differences remain visible; they cannot replace those figures.
Under `RoundedMonthlyMean`, each exact twelve-month mean is rounded once under
an explicitly named and source-bound rule. Unstated precision refuses.

### Selected notice and current disclosure

`notice_source::assess_notice` binds a completed reconstruction to an actual
`LegalHistory` interval selection and a separately supplied extraction admission.
The extraction pins both the reconstruction and selected interval fingerprints,
the selected legal-status receipt and the published clause's text-span SHA-256.
Capture receipts, status receipts, raw source SHA-256 and text-span SHA-256 keep
their distinct meanings.

### PCT over selected tariff rates and filed totals

`pct_source::assess_pct` takes an immutable `PctSourceMapping` and four optional
actual selections. The two price inputs are retained `LegalIntervalSelection`s;
the two monetary inputs are retained `FilingSelection`s. The adapter reads the
selected payloads itself. A copied number, cost-of-service component sum, revenue
estimate or asserted upstream pass cannot substitute for a source selection.

### Revenue/COS with source-bound basis coverage

`rev_cos::screen` evaluates the exact dimensionless ratio of filed Page 700
line 10 revenue to filed line 9 COS. `RevenueCosMapping` pins the respondent,
calendar year, explicit reporting offset, original decision scope, anchor/cut,
vintage policy, exact cells, parsers, source snapshots and mapping admission.
Page-line mappings require the stated lines and a common column; XBRL mappings
retain expanded concepts and a common dimensional scope. Inputs are actual
operational `FilingSelection`s. The annual pair must share the same issuer
filing, FilingAct, issuer vintage and raw source bytes. The source owner must
separately establish the interpretation and authenticate its admission.

Each basis row consumes the neutral `RateBasisHandoff`, actual legal interval
selections, and an explicit binding from its clause identifier to the selected
clause locator and text hash. Source identity, exact vintage, witness, issuer,
world, effective interval and cut must agree. Supported kinds require actual
operative legal sources and matching operative handoff facets. Every selected
source and every declared clause must be cited. An absent basis join refuses
272. Explicit unresolved and conflicted dispositions survive as such.

## Outputs

The returned `PctReport` retains both signed percentage changes and the exact
gap `100 * (proposed / prior - later_cos / earlier_cos)`. Missing, unknown or
unmatched source values must enter as absent operands, never zero. An absent
operand or zero denominator yields a typed `Undecidable` reason while preserving
any independently calculable change. A genuine zero numerator remains valid.

`PctReport::display` is a separate materialization under a supplied nearest-half
`RoundingRule`. It retains that rule and the exact rounding witness, displaying
six decimal places. Display overflow cannot alter the original exact disposition.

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

Only a matched published six-decimal multiplier reaches the authorized neutral
view. Its accession/version source reference, selected interval fingerprint,
index year and extraction admission can compose the existing tariff notice
input without creating a dependency from regscreen to tariff. A numerical
mismatch cannot produce this handoff.

Authorized views retain the original mapping, selections, arithmetic, unavailable
reasons and a canonical fingerprint binding the actual adapter/kernel source.
Actual legal statuses and refund conditions remain in the selected records;
the arithmetic never manufactures a docket disposition. This adapter does not
classify the movement's rate basis or authorize charging, filing or release.
Every output remains internal and screen-only.

For positive annual revenue and usable nonnegative determinants, the diagnostic
reports exact confirmed dollars and shares by basis, conflicted dollars/share,
and an explicit unknown remainder. Missing or unresolved revenue never enters
the confirmed numerator; allocated amounts cannot exceed the filed total.
Nonpositive total revenue, negative determinants or no usable determinants make
coverage explicitly unavailable while retaining the independent ratio. A
negative filed COS remains a signed, report-only diagnostic. The
calculation never allocates carrier COS from throughput. Fully supported
non-index revenue coverage yields `ExplainedNonIndexed`; an indexed movement
still requires its own movement screen. Every carrier ratio remains a diagnostic,
with no index, protest, rate-effectiveness or legal finding implied.

## Invariants

The exact gap is compared to ten percentage points before display rounding.
Values below and above the threshold remain distinct, and an exact tie is
undecidable. Negative changes retain their signs. No absolute value or condition
that revenue exceed cost of service participates in the formula.

Every material reconstruction source needs its exact source admission and at
least one explicit rights/terms binding for its raw source SHA-256. Missing
coverage suppresses the entire result as `NotFound`. All capture restrictions,
the extraction restriction, the complete legal selection lineage and the sender's
Internal taint enter one current disclosure decision before values or semantic
errors are materialized. Rights are never inferred from public source labels or
an arithmetic match.

Before reading any payload or returning a domain diagnostic, every declared raw
snapshot needs explicit rights/terms coverage in the mapping admission. This
remains required when a selected cell is absent. The complete legal and filing
lineage, mapping restriction and Internal sender taint then enter the single
`project_regulatory_calculation` boundary. A hidden input in either family
suppresses the whole result before another family's rights or semantic error.
The opaque cached result repeats that guard on every projection.

The complete declared raw-source permission set remains required even when a
cell is missing. Every BLAKE3 citation must match an actual selected LegalFact
body before domain diagnostics, including unresolved or conflicted citations
without an authority. The matching selection's complete restrictions remain
part of the guard; an opaque body digest alone cannot disclose its metadata. Legal, filing and mapping restrictions enter the shared
`project_regulatory_calculation` guard before values or semantic errors are
materialized. Every cached `RevenueCosCalculation::project` repeats that guard.
The opaque cache exposes no unguarded numeric getters, equality or revealing
Debug implementation. Its canonical fingerprint binds the full mapping,
source selections, admitted interpretation, original tags and implementation.
Basis row and legal-source permutation preserve identity.

## Refusals

Currency or denominator incompatibility and unsupported display rules are typed
errors. Missing input, zero denominator and exact threshold equality are typed
undecidable dispositions, not invented refusal registry codes. Checked exact
arithmetic refuses unrepresentable results. Threshold comparison uses sign,
quotient and remainder rather than an overflowing cross product or subtraction.

Arithmetic uses bounded checked rationals. An intermediate sum or diagnostic
may refuse even when a subsequent division would make the mathematical result
representable; this is explicit failure, never truncation or floating point.

## Determinism class

The exact arithmetic follows the `Exact` class (§43.1).

There is no floating point, system clock, network, filesystem or host locale in
the calculation. Explicit values and rules determine every result.

## Evidence class of outputs

### Evidence and authority boundary

The numeric kernel does not establish that a price is filed, proposed or legally
operative, or that a monetary amount is the correct carrier's Page 700 line 9.
Source selection, common movement, annual periods, knowledge cut, vintage,
admission, current disclosure and docket interpretation belong to the source
adapter. A numeric report is not a Claim, LegalFact, docket outcome, persistent
oil-index certificate, production gate receipt or authorization to charge.

The raw kernel exposes numeric outputs to callers that already possess the
inputs; it is not a disclosure boundary for confidential records. Domain
adapters must guard complete source sets before calculation and every cached
read. The source-bearing notice adapter provides that boundary for notice
reconstruction. `pct_source::assess_pct` directly joins actual rate and filing
selections under an admitted source/movement mapping. The separate
`fpline-tariff::pct::screen_pct` entry point consumes a validated movement.
Both routes retain same-carrier annual periods, cuts, original availability and
current rights, and use the shared `fpline-money::pct` numeric implementation.
Its `function_digest` binds the actual shared module bytes; there is no second
PCT formula here.

The opaque `AdmittedNoticeReconstruction` retains all inputs and repeats the full
current guard for every cached projection. Its Debug output exposes neither
values nor private identities. Every view remains internal and screen-only.
Constructors do not authenticate external capture or issuer acts, parse the
notice's numeric token, or prove docket/attachment meaning absent from the legal
record schema. Those remain explicit source-owner admission responsibilities.

A basis citation alone establishes no revenue coverage. A row may separately
bind an actual same-filing revenue determinant at exactly its movement interval.
The mapping cannot reuse the carrier total, COS or another determinant cell.
Potentially overlapping movement/customer scopes refuse. Different tariff items
on the same endpoints remain separate, and adjacent mid-year basis intervals
can carry their respective sourced revenue. Same-scope attribution is a trusted
source-owner interpretation; source acquisition and independent qualification
remain prerequisites outside this library.

## Validity domain

The numeric kernel accepts signed exact USD amounts and prices within the
existing money/unit libraries' bounded representations. Source admissibility
is a separate obligation; allowing signed arithmetic does not qualify a source.

The notice binds the exact two snapshot fingerprints, the world, original
knowledge cut, accession, version, docket, source, explicit July index-year
calendar and selection/history evidence. Publication time, supported original
availability and sequence are checked independently against the supplied cut.
Unknown availability refuses with 221; later evidence refuses with 208; a
different world refuses with 305. Source pins are structurally validated owner
handoffs, not authenticated capture receipts or selected LegalFacts.

Inside that boundary, the adapter checks the exact world and knowledge cut,
requested effective interval, selected LegalFact identity, actual operative FERC
Notice status, accession, version and instrument locator. It checks the real
status receipt, raw source membership, supported publication time, source vintage,
published-clause locator and text-span hash. An effective movement slice may be
shorter than the source notice's legal interval; both remain visible separately.
A slice spanning different notice facts refuses. No precedence is guessed.

The admitted mapping fixes the world, decision scope and cut, filing vintage
policy, carrier and full movement grain, explicit index-year offset, both price
roles and their selection fingerprints, and the exact two annual line 9 mappings.
It retains parser identities and allowed raw source sets, including influential
revision, ordering and publication evidence. Exactly the preceding two calendar
years are supported. Page-line mappings require Form 6 page 700 line 9; XBRL
mappings retain full expanded concepts and contexts and share a dimensional
scope. No cross-representation equivalence is inferred.

Tariff selections must match their exact binding, cut, issuer, schedule, component
and physical interval. The prior source must already have been effective before
the current movement change; a newly effective proposal cannot serve as its own
prior rate. A filed proposal may supply a diagnostic proposed rate, while the
prior rate must actually be operative. A rate change inside a selected interval
requires a split instead of an arbitrary winner. Prices must be nonnegative USD
with identical full liquid-barrel basis rows, not merely matching basis names.

Each filing selection must be operational and match the declared scope, cut,
vintage policy, respondent, exact cell and parser. All influential raw source
hashes must fall within its declared snapshot set. The adapter uses the original
filed line 9 amount with its source precision. Signed COS values are retained.
Absent, reported nil, withdrawn and unknown XBRL accuracy inputs remain distinct
unavailable reasons; none becomes a zero. In particular, `precision="0"` retains
its original source selection but supplies no numeric COS or gap and leaves PCT
undecidable. Known incompatible currencies still refuse. Genuine zero numerators
with usable source accuracy participate in arithmetic.

The selected dollar amounts retain their printed precision and exact signs.
Missing, reported nil, withdrawn and unknown XBRL accuracy have distinct typed
unavailable reasons. A zero COS denominator is undecidable. A genuine zero
revenue produces a zero ratio, and negative filed values remain signed. There
is no rounding or implicit currency conversion; incompatible units and
currencies refuse. The original selections remain available in authorized views.

## Oracles

Sixteen authored synthetic regression tests cover threshold-adjacent values
that display identically, exact ties, negative changes, missing and zero inputs,
currency and basis mismatches, decimal re-expression through scale 38, retained
price/COS roles, full-width cancellation, display overflow and all five nearest
half modes. These synthetic tests are not the independent BD-079 oil-index oracle.
No production qualification or bead closure is claimed. Rust checks and tests
must execute on the repository's required remote runner or central CI.

Twenty-two authored synthetic regressions cover published annual versus raw
monthly inputs, annual rounding after averaging, sign and source-token checks,
six-place comparator mismatch, exact final ties, month/series/release/source
substitution, cut boundaries, history permutation, status preservation, complete
material source enumeration, malformed tokens, bounds and checked overflow.
The arithmetic example uses the published 2026 notice's annual figures but its
monthly test inputs are synthetic. These tests do not establish the sealed
fourteen-notice oracle, authenticated authority or production gate qualification.

Sixteen authored integration tests use real `LegalFact` and `LegalHistory`
construction with synthetic source admissions. They cover the neutral handoff,
effective slices, actual versus claimed status, capture/status receipt separation,
raw and clause source binding, cut and version substitutions, absent grants,
current rights/entitlement revocation, hidden diagnostics, numeric mismatch and
canonical admission ordering. Independent source review and Rust syntax parsing
completed; remote Rust execution and official-source qualification remain pending.

Twenty-two authored source-adapter regressions exercise real legal and filing histories,
source substitution, annual and movement scope, selected price roles, numeric
threshold behavior, missing/nil/withdrawn and zero values, current grants and
cached revocation, and mixed-family hidden-source suppression. No external
receipt authentication, production gate or independent oracle pass is claimed.

The authored regression suite exercises real filing and legal histories,
negotiated controls, partial/mixed/conflicted coverage, mid-year changes,
double counting, source substitution, independent filing identity, decimal
re-expression, full-width arithmetic, unavailable inputs and current disclosure
revocation. Synthetic ratios resembling planning examples are specification
examples, not a replay of Keystone's official filings or tariff clauses.

## Known gaps

### Revenue/COS remaining scope

This is a typed, internal, `screen-only` library increment. It deliberately has
no prose renderer, CLI recipe, durable `rsc_` record or public/named export path.
BD-019's unified wording integration, the independently pinned Keystone and
mixed-basis fixtures, production BD-128 classification, broader revenue
determinant families, source authentication, full BD-042 execution evidence and
the real-binary BD-081 acceptance run remain outstanding. Partial amendments
that combine different issuer filing vintages require an additional explicit
reconciliation contract and are refused by this same-filing profile. No BD-081
closure, native Rust execution, independent oracle pass or product qualification
is claimed by the presence of these sources.

## Gas cross-schedule fuel and annual-quarter comparisons

`cross_schedule_fuel` evaluates an explicitly declared Form 2/2A CID, year and
system roster at one operational decision cut. It reads actual selected filing
values and the shared Claim-layer BD-057 quarter owner. Every declared source,
absent slot, ignored nonfuel row and selected revision lineage contributes to
the disclosure guard before diagnostic errors are materialized. The guard
rechecks current rights on each projection; all outputs are internal screens.

Comparison A retains the complete declared Page 508 roster and compares its
fuel with the same filing's Page 520 fuel. It reports raw and adjusted residuals.
Numeric equality can identify a possible subtotal but cannot authorize removing
a station: exclusion requires a cited, admitted subtotal interpretation.
Ambiguous or inconsistent subtotals and negative fuel remain unsupported.
Missing, nil, withdrawn and unknown-accuracy observations remain missing (270).

Comparison B checks annual Page 520 lines against actual source-bearing quarters
with exact calendar, coordinate, vintage, basis and knowledge-cut compatibility.
Direct quarters and compatible YTD differences use the single quarter owner.
An annual-minus-Q3 remainder must use the exact compared annual operand and is
reported as `Unsupported(ConstructionIdentity)`, never independent consistency
evidence. Signed LAUF remains signed. No second fuel subtraction is introduced.

The Page 518 diagnostic compares annual deliveries including fuel divided by
the specified fixed 365 with the reported peak day. It always marks physical
capacity inference unsupported. Meter bias, LAUF behavior and physical-capacity
requests refuse 104. Comparison tolerances are fixed at
`max(1 Dth, abs(reference) / 1,000,000)`, with a pinned source identity; callers
cannot widen them. XBRL requires exact system and station dimensions. Legacy
system membership is an admitted exact-cell interpretation, and cross-case
reuse is refused.

Comparison C accepts the original source-bearing `BoundaryCoverageRequest`
through `project_with_cer`, and reuses the shared BD-059 owner for exact annual
and quarterly ratios. It retains all fifteen required coverage windows and
reports the selected case's annual window plus all four quarters, including
refusals. It does not derive a new calendar, sum a second CER series, or replace
missing/duplicate days. CID, system, calendar, decision scope, knowledge cut,
policy, basis, filing family and actual annual filing identity must agree with
the screen. When comparison B also carries receipts, B and C must use the same
actual annual and quarterly source slots and selections.

Ratios at or below one describe partial boundary coverage. Ratios above one but
at or below `1 + adverse_heat_fraction` are within the independently admitted
heat bound; larger ratios are issuer discrepancies unless an exactly cited
calendar/entity interpretation or dated Monchy 2020 exception applies. Fixed
heat without an independent bound remains explained/unbounded; daily heat
without a bound remains undecidable. These classes neither infer meter bias
nor assert a physical system balance. An explanation binds the complete
coverage fingerprint and one window. Monchy evidence must identify actual
matching source/date/locator rows in that window; a broad year flag is refused.

All CER, filing-lineage, mapping, heat-bound and explanation sources enter the
aggregate guard before any case diagnostics. Retained CER text requires current
TypedValue and FreeText permission for `cer.gas.series`; explanation text
requires both forms for `cer.comparison.explanation`. A denied input suppresses
the whole screen, including unrelated comparisons. The input API accepts
original requests, not a previously projected ratio as continuing authority.
An absent mapping is reported separately as `NoMatchedSeries`.

This strict Dth library profile does not qualify raw extraction, full external
census coverage or heterogeneous taxonomy and unit aliases.
BD-300's independent exception roster, KA-MEAS-05 execution, reader verbs,
rendered packets and stage gates remain outstanding. The regression sources
exercise real filing/quarter owners using labelled synthetic admissions; they
are not independent official fixtures or evidence of native test execution.
BD-084 remains open.

## Total-capital return intervals and population ranks

`ror_interval` evaluates source-admitted construction cards over actual selected
Form 2 money observations. Its output is labelled `ReturnOnRateBase`,
"total-capital ROR screen", and `screen-only`. It cannot supply an
`EarnedEquityReturn`, staff-comparable return, assured result or public export.
Income is divided by the applicable rate base using exact rational USD minor
units; no FX, display rounding or inferred tax treatment is performed.

The declared population and annual reporting period are fixed by the mapping.
Cards declare ending or average opening/closing balances, NOI definition,
capital and debt bases, tax regime, effective period, weighted terms and an
immutable source identity. Their effective periods must cover the whole year.
C1 is net utility plant less ADIT, C2 adds working capital and regulatory assets
less liabilities, and C4 adds CWIP to C1. C3 requires an explicit source-owned
501-G worksheet interpretation; no official line map is invented. A C5
no-allowance variant cannot retain ADIT or an income-tax allowance. Construction
digests and all used FilingFact identities accompany the resulting exact ratios.

C1 must exceed USD 50 million. At least three valid construction families are
required for an interval. Nonpositive bases remain explicit unavailable
constructions. Fewer than three valid bases produce either missing-input refusal
270 or `UndecidableConstructionsBelowThree`; neither yields an interval. Optional
C4/C5 values participate in the same min/max and cannot narrow an existing
interval. Negative or zero filed income retains its actual sign and value.

Every non-C1 operand requires an explicit independent concept-check receipt
bound to its exact role, account, cell, parser and complete material source set.
A receipt citing the operand's own source as its independent check refuses.
Missing, nil, withdrawn, unknown-accuracy, foreign-currency or untyped values
remain unavailable, never numerical zero. All operands used by one construction
must share the issuer filing, FilingAct and vintage, as well as the exact
operational scope, cut and policy. These checks validate supplied admissions;
they do not authenticate a source owner or establish a BD-285 gate pass.

Per-construction medians use exact midpoint arithmetic for even populations.
An interval touching or spanning any construction's median refuses rank with
271. Otherwise ranks retain each construction's position and explicit tie span,
with no blended ordering. Missing declared members are retained in the output.
Incomplete cohort coverage withholds ranks rather than silently shrinking their
denominator; diagnostic medians always include their own population counts.

All expected source and receipt pins, even for missing operands, and every
actual selected material source must be covered by the mapping's rights.
Card permissions and retained source restrictions are guarded before domain
diagnostics; cached calculations recheck current rights on every projection.
Canonical population/card/cell ordering and implementation-bound fingerprints
make exact replay independent of caller input order.

This is a typed library increment, not the BD-092 reader verb or a durable
`rsc_` artifact. Official concept contracts, authenticated independent BD-285
receipts, frozen production construction cards, a complete source population,
native acceptance execution and downstream KA-RB-GAS/T-4 qualifications remain
outstanding. The synthetic test cards exercise arithmetic and actual filing
owners without claiming official 501-G mappings or real-source qualification.
No COS adjustment is synthesized or copied into this profile; a card needing
such an adjustment requires the existing COS owner's explicit supported path.
BD-085 remains open.
