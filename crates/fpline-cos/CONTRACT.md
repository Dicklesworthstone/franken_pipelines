# fpline-cos contract (BD-074, partial implementation)

- **Earliest consuming bead:** `BD-079` (`fpl-bd-079-stz`)

## Purpose

Compute the signed Form 6 Page 700 cost-of-service identity from seven actual,
selected FilingFacts. Retain every component, its filing lineage and the signed
difference from the issuer's filed total. Supply one pure calculation path for
the later Ratebase, Tariff and Stamp consumers.

The calculation is an internal, screen-only receipt. It does not authenticate a
mapping, append authority, qualify a cohort or establish that a rate is lawful.

## Inputs

The crate has only its declared normal dependencies, fpline-claim and
fpline-money. It performs no network, filesystem, clock or runtime operation.

Page700Rules::from_admitted consumes a source-owner handoff naming the supported
p700-v1 rules, construction, mapping identity, respondent, calendar year, explicit
reporting UTC offset, original decision scope, anchor and vintage policy.
Exactly seven bindings name the full FilingCell and parser/extraction identity
for lines 1, 2, 3, 4, 7c, 8 and 9. Printed-page bindings must use those exact
Page 700 lines and one column. XBRL bindings use exact expanded concepts,
contexts and a common dimensional scope. Mixed page-line and XBRL mappings
refuse; no cross-representation equivalence is inferred.

The mapping's FilingAdmission supplies sequence, supported availability,
witness, confidentiality and rights. An optional BlankZeroRule separately
names the line, source nil reason, cited rule and its admission. Constructor
validation is structural; authenticating these handoffs remains upstream.

cos consumes the actual FilingSelections, current disclosure policy and sender
taint. A selection's source value, scope, cut or vintage cannot be replaced by
a caller-supplied numeric copy.

CohortDeclaration::from_admitted additionally binds a candidate revision, cohort
registry SHA-256, admission, sender and complete respondent/year population.
Each declared row pins its rules and allowed source SHA-256 set. Rows share one
decision scope, cut and vintage policy. Duplicate row IDs or respondent/years
refuse. This supplied declaration is immutable; durable preregistration and
authentication of its registry remain the authority owner's responsibility.

## Outputs

A successful opaque CostOfService retains all seven source selections, their
source precision and raw tokens, the complete rules, six signed Money components,
filed line 9, computed total, signed residual and a canonical fingerprint.
Source iteration order does not affect the receipt. The current guarded view
preserves which blank instruction, if any, supplied a zero.

Missing observations and unsupported nil values yield an explicit
Incomplete result with every missing line and its reason. A retained source
blank counts as zero only under its exact admitted rule; the source nil and
rule both remain visible in the authorized receipt.

The only qualification state is ScreenOnly. Its production gate and independent
row-oracle states are NotEvaluated. require_assured always refuses; there is no
caller-controlled assured flag or passing-gate constructor.

CohortDeclaration::evaluate applies the same calculator to every declared row.
Its opaque CohortReport retains all inputs and each complete or incomplete
outcome. The guarded view reports total, complete, incomplete, within-one-dollar
and exception counts separately. An omitted row stays incomplete. The inclusive
one-dollar comparison uses exact cents. The target is met when at least 95 percent
of complete rows match; no complete rows yields a distinct NoCompleteRows result.
This threshold is a diagnostic and does not alter ScreenOnly qualification.

## Invariants

- The formula is L1 + L2 + L3 + L4 + L7c + L8; the residual subtracts filed L9.
  Negative inputs retain their signs. A WACC diagnostic cannot replace L7c.
- Every component is USD exact to the currency minor unit. There is no FX,
  binary floating point, absolute-value substitution or rounding.
- All selections share the declared decision scope, anchor, policy, respondent,
  Form 6 and exact annual period. Every cell and extraction matches its binding.
- Actual issuer vintages may differ under one correctly selected policy, as in
  partial amendments. Their original selection and revision witnesses remain
  attached; the calculator never invents an issuer ordering.
- All seven slots are unique. Duplicate input identities, duplicate joins,
  extra inputs and unmatched cells refuse. Missing fields are never zero-filled.
- Mapping and blank admissions must be visible at the original decision time
  and authority sequence. A straddling or unknown availability is not eligible.
- Operational selections are required. A historical public reconstruction is
  not relabelled as an operational information set.
- Full transitive source restrictions, mapping and blank-rule restrictions and
  sender taint are checked together before values or semantic errors are
  materialized. Every derived result also carries the mandatory Internal label.
- Every later view repeats the same current-policy guard. Cached computation
  does not cache entitlement. Public or external receipt release is unsupported.
- Rules and result fingerprints use versioned canonical encodings, retaining
  every supplied coordinate, admission restriction, source selection and amount.
- No mutable setters, value-bearing Debug or unguarded result getters expose
  a cached internal calculation. Authorized views are explicit materializations.
- Cohort input cannot add an undeclared row, duplicate a submitted row or exclude
  a declared failure from either denominator. A changed population requires a
  new declaration fingerprint.
- Every influential source SHA-256 is pinned, including issuer revision, order
  and publication evidence. Pinning only the winning FilingFact's source fails
  when additional selection evidence influenced that value.
- The complete cohort is guarded before any row error, count or exception is
  inspected. Cached reports repeat this guard even when all rows are missing.

## Refusals

Missing or unsupported blank components use 270 FilingIncomplete.
Duplicate or ambiguous joins use 207 Conflicted. Unknown mapped cells or
extractions use 242 SchemaDrift. Incompatible common support uses 103
SupportMismatch. Currency mismatch is 182; a non-money value is 184
UndeclaredUnit. Unavailable interpretation evidence is 208
AvailabilityLookahead. External use of the internal receipt is 380 LaneDowngrade.

The shared core guard preserves current authorization and source-right
refusals. Hidden, absent and wrong-world source sets remain NotFound without
values, missing-line counts or private fingerprints.

Invalid handoff structure and unsupported rules versions are typed usage
errors. Exact arithmetic overflow and fractional-minor-unit inputs refuse.
ScreenOnly is a typed unqualified disposition, not an invented registry number.

A cohort source outside its declared snapshot set is 247 ReparseMismatch.
Duplicate submitted rows are 207 Conflicted; undeclared rows are a typed usage
failure. A future or unsupported cohort admission is 208 AvailabilityLookahead.
These run-level errors do not become an apparently successful partial report.

## Determinism class

Exact. All inputs, the annual offset, decision time and mapping evidence are
explicit. Integer monetary operations are checked. Sign-directed summation
allows cancellation throughout i128's representable range without accidental
intermediate overflow. A genuinely unrepresentable total or residual refuses.

Canonical line order and sorted mapping rows make fingerprints independent of
input iteration order. No host locale, platform float or system timezone enters
the calculation.

Cohort declarations sort row IDs and source sets; reports sort their retained
selection identities. Declaration and report fingerprints bind the supplied
candidate, registry, admissions, rules and inputs using versioned canonical
bytes. The threshold comparison uses bounded integer multiplication, and the
absolute residual uses unsigned magnitude without an i128 minimum-value trap.

## Evidence class of outputs

Reported filing arithmetic with its original source lineage. Computed agreement
does not turn reported values into measured facts, legal authority or an assured
cost-of-service construction. The result is an in-memory calculation receipt;
recording a cos_ authority object or derived Claim remains downstream.

Blank interpretation and rule admission are explicit trusted-owner handoffs.
The constructors do not authenticate their witnesses or independently establish
what the form instructions mean.

## Validity domain

Annual Form 6 Page 700 under p700-v1, with seven uniquely mapped USD cells.
Calendar years are 1 through 9998; the explicit fixed reporting offset is in
whole minutes within plus or minus fourteen hours. Jan 1 endpoints use the
existing Gregorian civil-date library, including leap years.

Only one printed column or one XBRL dimensional scope is supported per row.
Mappings bound text to 4096 bytes per field and 256 dimensions per XBRL cell;
there are exactly seven bindings and at most one blank rule per line.

The arithmetic consumes exact cents and retains the original source precision.
A source accuracy declaration is not a scale factor or a reason to round a
filed amount.

Cohorts contain 1 through 4096 distinct respondent/year rows, at most 65536
declared source pins in total, and at most 100000 supplied selections. The
shared disclosure boundary also enforces its aggregate record and rights bounds.
Every row's source set is nonempty, including rows with no usable supplied facts.

## Oracles

The authored synthetic regression suite exercises actual FilingFact construction,
FilingHistory selection, Page 700 calculation and guarded reprojection. It covers
the independently stated 10+20+3-2+30+4-66=-1 USD example, original source retention,
pair permutations, all missing slots, duplicate joins, cited and uncited blanks,
wrong currencies/value kinds/forms/years, changed cuts and policies, future
interpretation evidence, partial-amendment lineage, exact XBRL mapping, source accuracy, i128 cancellation
and true overflow, leap years and offsets, revoked entitlement, mapping/sender
restrictions, external/public release refusal and canonical identity changes.

Nine cohort regressions cover retained omitted rows, exact positive and negative
one-dollar boundaries, a 19-of-20 complete-row target with a separate missing
filer, empty completeness, ordering invariance, duplicate and injected rows,
snapshot mismatch, future admissions, revocation and protected diagnostics.
A real FilingHistory amendment gives revision evidence its own source SHA-256:
pinning only the winning facts refuses, while pinning the full material source
set permits the same calculation.

These synthetic admitted handoffs are not official BD-285 or KA-RB-05 fixtures.
No native Rust test, rch run, official cohort result or qualification is asserted
by the presence of this test source.

## Known gaps

Official per-vintage Page 700 maps, the independently pinned BD-285 inputs,
the declared official production cohort and the KA-RB-05 row oracle (or its
preregistered official fallback) remain external prerequisites.

Authenticated source admission, durable cos_ and Claim recording, CLI/service
dispatch, the BD-042 CAS-backed real-binary testlog, BD-091's renderer/guard
witness, independent cross-target execution and production qualification remain
outstanding. No BD-074 closure, GATE-TRF-COS PASS or CosShadow assurance is claimed.
