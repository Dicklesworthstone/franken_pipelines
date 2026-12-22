# Crate Contract: fpline-claim

- Crate: fpline-claim
- Layer: K
- Owners: comprehensive plan §§7–8
- First ship: M0
- Beads: BD-032, BD-033, BD-035, BD-037 and BD-115 (partial implementation; qualification remains open)
- **Earliest consuming bead:** `BD-034` (`fpl-bd-034-iy7`)
- Direct dependencies: fpline-units, fpline-money and fpline-time

## Purpose

Compute local evidence ceilings, six orthogonal ClaimState axes and registered
support transformations. Keep unsupported, unavailable, conflicted, stale,
redacted, provisional and screen-only results explicit at the rendering boundary.
Provide exact source-cell aggregation and a conservative calibration transport
primitive for downstream Claim, query and reporting owners.

This library consumes explicit admission handoffs. It neither persists a Claim
nor manufactures authority, qualification, calibration observations or access.

The confidentiality slice adds the set-valued Label algebra, monotone sender
taint, current compartment and transitive source-right checks, lazy read/export
projections, self-redacted logs and stable unnamed public aliases. It consumes
admitted policy facts and does not authenticate a principal or issue grants.

The record slice represents exact numeric Claim snapshots and issuer-backed
LegalFacts as immutable, content-addressed values. Pure history projection
selects externally admitted versions at separate effective and knowledge cuts.
Legal status and act handoffs share the charge kernel's types. This library
constructs validated value records; it does not commit them to an authority log.

The FilingFact slice preserves exact reported values, raw tokens, source SHA-256,
issuer vintage, logical cell and parser extraction as an immutable ff_ record.
It binds the actual FilingAct instrument, source provenance, world and publication
clock. Numeric evidence remains Reported; filing never establishes measurement.
Observed civil dates retain their single, ordered-list or inclusive-range shape
and original source token. They supply no inferred timezone or continuous
observation support, and cannot be promoted to a numerical interval total.
An immutable FilingHistory projects explicit issuer-vintage policies at pinned
knowledge cuts. It keeps issuer revisions, parser corrections, public publication
and the original decider's available information distinct.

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

DisclosurePolicy supplies a current world-label map, explicit entitlement rows
and independent source-right grants. ViewerContext binds the resolved principal,
world, purpose and time; DisclosureUse names the actual recipient venue, form,
fields, bytes, reconstruction inputs and condition evidence. RightsManifest
retains every material source and terms reference. Authentication, policy
admission, grant evidence and required durable access audit remain external.

ClaimDescriptor supplies subject, physical/source clocks, provenance, authority
and forecast references. Every material numeric source and additional
Claim/LegalFact provenance input supplies its label and source-right handoff.
Physical observation support and qualification applicability remain separate.
The record binds exact numerical values, support, evidence, query state,
proposition, source vintages, every transform and its final producer.

LegalFactSpec requires a validated RecordedIssuerAct, exact unit/money/rate or
source-reference payload, legal clocks, issuer/instrument, status, jurisdiction,
retroactivity, record-support facets, conditions, provenance and restrictions.
Shadow/Live acts must be ingested; simulated acts remain in their Sim world.
LegalHistory consumes complete immutable records with externally admitted
sequences, decider availability and witness invalidation facts.

FilingHistory consumes one admitted decision scope (world, authority context,
original principal and observation-policy digest), immutable FilingFacts,
sequence/ordinal admission witnesses, cell-scoped issuer revision evidence and
exact recorded inputs of issuer Orders. Historical reconstruction additionally
requires independent publication support bound to the exact source SHA-256.
The owner authenticates the scope, anchors, receipts, original-decider availability
and public proofs; the library does not acquire that authority by construction.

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
record, sample count, support and scope. AppliedFallback retains the actual executed NumericClaim, its final producer,
qualification, pinned cut, mapping parameters and original refusal. Payload and
refusal render together only after the numeric disclosure and semantic guards.

Projected returns Visible, private digest-only Redacted or NotFound. Missing,
hidden and wrong-world records share the suppressed protocol form and timing
class. Public recipients never receive restricted-content fingerprints.
UnnamedView exposes only release-pinned SYS/OPID aliases, not raw identifiers,
table pins, source digests, names, locators or identifying numerical values.
The alias projection makes no claim of anonymity.

Claim and LegalFact identities are clm_/lf_ plus the BLAKE3 of their complete
versioned canonical bodies. Payloads, raw body bytes and value-bearing Debug
output remain private. Current disclosure precedes guarded numerical views,
legal payloads and legal-use diagnostics. Corrections construct new identities
and retain immutable predecessor references and all material restrictions.

LegalView separates operability, refund conditions, review/finality and ordinary
conditions. A selected history view can produce a typed charge-status handoff;
source, act and legal-use admission remain explicit. An ordinary calculation
does not acquire issuer authority. The existing exact charge/refund kernels
retain their own typed calculation results and production prerequisites.

FilingSelection retains the selected record, explicit policy, cut, decision scope,
read mode and consumed evidence witnesses. Its deterministic fingerprint binds
those query inputs and admitted records. HistoricalPublic selections carry an
immutable hindcast marker; require_operational refuses them with 208. Values,
locators, witnesses and selection diagnostics are disclosed together through the
current view policy. An operational selection never includes or fingerprints
unused historical publication-proof metadata.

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

Full typed Claim, LegalFact and FilingFact reads, pinned history selections,
Reported conversions and legal-charge execution/cached views require the actual
`TypedValue` disclosure form. A grant limited to identifiers, logs, receipts,
free text or artifacts cannot release those complete typed payloads by
misdescribing the operation. All these boundaries share the same post-disclosure
form check and refuse 344 on a mismatch; current source rights still apply.
Hidden records and existence-only redactions retain the outer guard's result,
and the public naming refusal keeps precedence. Canonical archive export keeps
its separate derived `Artifact` form and exact-body-byte grant requirements.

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
uses the original exact cov80 and KS-PIT fractions. Piecewise unsigned-fraction
comparison avoids overflowing an intermediate when the final score is exactly
representable.

### Guarded numerical execution

NumericClaim binds exact Rational cells to a ClaimInput, typed original Claim or
FilingFact identities, vintages and uncertainty metadata. NumericProposition additionally binds the
admitted Meaning and PropositionBasis. The explicit source constructor checks
that gas-volume and energy meanings agree with their numerical dimensions.
The compatibility constructor binds Other/NotApplicable and permits no implicit
reinterpretation at display.

| Numerical operation | Executed behavior |
| --- | --- |
| additive_union | Count identical source intervals once; refuse unequal or partial overlaps |
| integrate | Multiply declared constant per-second rates by observed interval durations |
| pointwise_heat | Multiply contemporaneous gas and positive heating values with explicit matching water conventions |
| spatial_aggregate | Sum additive totals across distinct subject populations |
| identity_join | Preserve both matched values and retain unmatched domain members as missing |
| pushforward | Translate cells and retain the map receipt and exact shift |

Every operation calls the existing qualified metadata composer. Numeric cells
must exactly partition the admitted measured and imputed support. An interval
total cannot be split by an integration, heating-value or join boundary without
a separate qualified profile. Explicitly constant rates and intensive cells can
be intersected. Gas and heating-value conventions survive the applicable
operators; material imputation cannot be admitted at a measured, reported or
calibrated source ceiling.

render_numeric_total, render_numeric_series and render_numeric_join gate state
and disclosure before use guards, coverage diagnostics and arithmetic. Complete
totals refuse gaps. TotalScope::Covered explicitly requests a subtotal while
retaining the entire declared support. Missing values and observed zeros stay
distinct. NumericClaim and NumericJoin expose no unguarded values, equality
oracle or diagnostic payload.

Rendering takes source meaning, regulatory basis, temporal grain and data origin
from the admitted binding, overriding contradictory request fields. Aggregation
and joins require compatible propositions. Integration and shifts preserve
them; heat conversion changes GasVolume to Energy while preserving stages such
as Scheduled and Measured. A heating-value reference alone cannot render an
unconverted volume as energy. Original source metadata, transform registry and
qualification digests, and time-map parameters remain attached to rendered data.

These scalar operations require values already normalized to the units of
their declared bases. They neither validate source authority nor propagate a
new probability distribution. The existing weighted_mix helper is separate
from NumericClaim's additive spatial execution; a guarded numerical weighted
heat pipeline and heterogeneous-dimension joins remain future work.

Monetary dimensions retain an explicit USD or CAD currency. Typed Money source
admission converts checked minor units to exact major-unit Rational values and
requires every cell to match that currency. Monetary interval totals use the
existing qualified union and spatial-aggregation paths, including support,
evidence, state, scope and current numeric-use checks. Mixed currencies refuse
182; monetary and physical dimensions cannot substitute for one another.
An already rendered monetary total can be extracted as Money only when its
minor-unit amount is exact and in range. This conversion never rounds or
performs FX; those operations retain their existing cited-claim and rounding
requirements in fpline-money. Canonical money dimensions use their own tag,
leaving existing quantity/rate/heating-value encodings unchanged.

Confidentiality is a set of required compartments and purpose caveats. Union
preserves each shipper/operator restriction and the sender's active taint.
The whole label, including the world's inherited label, must be satisfied at
the current viewer cut. A synthetic world calibrated from private inputs stays
private. Public leaderboard, replay and robot-docs paths require public worlds.

The lazy guard checks world and existence eligibility before rights diagnostics
or payload construction. Source-right checks are independent of compartment
access and include every transitive source. No public export relaxes a lane,
and restricted log values remain digest-only even for their authorized author.
M0 CEII ingest, declassification and public real-pipeline naming follow their
explicit refusal paths; constructors never invent tokens or owner decisions.

Canonical record fields have explicit tags and bounded length prefixes, ordered
sets/maps, exact integer/rational encodings and domain/version separation.
No Debug string or floating-point conversion determines content identity.
Changes to clocks, metadata, material provenance or restrictions change identity.

A legal correction replaces the predecessor over the predecessor's effective
extent; a status transition applies over its own effective extent. History
considers those replacement edges even when a successor's payload excludes the
queried instant, preventing old records from silently becoming applicable again.
Earlier knowledge cuts retain their earlier answer. Conditions and refund
exposure survive remand without vacatur; vacatur removes billing operability.
Invalidated witnesses and conflicting operative leaves cannot produce an
eligible legal-use handoff. Current label/rights checks include every record
that affects selection before those diagnostics are exposed.

LegalHistory also resolves a complete half-open effective interval at one pinned
knowledge cut. Its guarded LegalIntervalSelection contains ordered, gap-free
segments, each with the exact LegalView selected throughout that segment, and
a deterministic fingerprint binding the query and its selection evidence.
Adjacent segments with the same selected fact and status witness coalesce.
For a visible history, a gap or unresolved branch refuses the whole interval
with 222; an invalidated material witness refuses with 561. An entirely absent
domain remains NotFound. A restricted segment suppresses the complete
result before segment counts, endpoints or those diagnostics can escape.

Point and interval queries share the same lineage selector. An eligible revision
suppresses its immutable ancestors within its current or replaced extent, so
a multi-step correction cannot conflict with its own ancestor. Original-decider
availability is still applied first: unavailable records do not supply interval
boundaries or external witness metadata merely because the current reader can
access them. A descendant carries ancestor identities, not proof that those
ancestors' separate status witnesses reached the original decider. The expanded
point-query guard fingerprint uses fpline.legal-selection/2; existing canonical
LegalFact and FilingFact bodies and their content identities are unchanged.

An interval result is a legal-basis selection, not a bill or permission to
recognize revenue. Consumers must explicitly price each legal segment, or
require one selected fact to cover their entire requested period. The existing
point status witness does not acquire whole-period authority through this API.

The reservation schedule kernel consumes a bounded complete partition of admitted
rate and contractual MDQ inputs. It checks each segment's original cut, world,
governing basis, legal status, effective coverage and full-span exposure before
arithmetic. Gaps, overlaps, duplicate spans and conflicting bodies for one legal
identity refuse the complete calculation. Rate and capacity changes must occur
at UTC civil boundaries within the source-bearing accounting period; an intraday
change does not imply a proration convention. Every segment uses the same currency
and energy denominator. Exact daily products are summed before one final rounding,
and the chronological interval-to-operand bindings, conditions and exposures remain
attached to the result. This pure kernel still requires external source admission
and disclosure checks; it does not manufacture a bill or a numerical Claim.

### Guarded legal selection to charge

An actual LegalIntervalSelection can now execute a reservation or usage charge
through guarded projection. A source-owner interpretation binds each exact fact,
instrument version, charge role, governing rule/edition, world, cut, support and
admission witness. It supplies no replacement numeric operand. The selected
LegalFact provides the rate or the complete typed contractual MDQ. A point status
witness never becomes authority for a period; the initial reservation/usage bridge
requires one selected fact across its complete requested interval.

Interval selections retain every consumed record's real admission sequence,
ordinal, original-decider availability and status witness, including influential
ancestors. Calculations recheck those admissions and require all retained refund
and remand exposure to cover the complete interval. Usage consumes an already
admitted measurement receipt at exactly the same world, cut and total support;
it does not distribute a receipt total across a changing rate.

The pinned unit registry must match the actual complete quantity-basis row and
resolve a sourced rounding rule. Every consumed basis, rounding and accounting
calendar source requires an explicit restriction handoff, including public
sources. Selection, interpretation, exposure, measurement and calculation-source
floors are joined before shape or arithmetic diagnostics. The opaque result has
no value-bearing Debug or unguarded payload getter. Its projection rechecks
current rights and naming policy, so a cached calculation does not cache a grant.
The disclosed receipt binds the selections, interpretations, original clocks,
source restrictions, actual amount, rounding and source identities into a
deterministic fingerprint. It remains a calculation, not an issuer act, Claim
record, billing authorization or authority-store admission.

A separate guarded reservation-schedule projection accepts independent complete
rate and MDQ histories. It requires exactly one admitted role interpretation for
each selected fact, qualifies every original selected span, and merges the two
timelines at all their boundaries. The resulting chronological intersections
carry unchanged source operands into the exact reservation schedule kernel.
It cannot use the first rate for later days, clip an exposure to hide missing
coverage, fill a legal gap, or borrow a mapping from another fact or cut. All
original selections and restriction floors remain material, including an input
that applies to only part of the period. The final amount rounds once after
the full exact sum. Individual usage totals remain indivisible.
Schedule fingerprints use fpline.legal-charge-schedule/1 and explicitly bind
each chronological interval to its selected rate and MDQ identities. Existing
single-span calculation fingerprint bytes retain their original domain.

The guarded usage-schedule projection pairs a complete partition of measured
receipt totals with the actual usage-rate history. Each whole receipt must fit
one selected legal span; neither elapsed time nor equal adjacent prices can
justify splitting it across a change in legal identity or conditions. Different
receipts may subdivide a legal span, including intraday boundaries. Missing,
overlapping, duplicate or outside intervals refuse the whole calculation.
The current one-total receipt handoff requires distinct immutable Claim
identities; a shared source document is allowed, but a typed series must be
refined into independently admitted cell Claims upstream. The kernel never
counts one receipt Claim twice under different support.

Usage schedules retain every receipt's original world, cut, sequence,
availability, source identity, quantity basis and restrictions, plus all
influential legal history, role mappings, exposures and calculation-source
restrictions. Full selected-span exposure and availability checks precede
arithmetic. Exact products are summed before the invoice line's single rounding;
currencies and complete physical basis rows cannot mix implicitly. The opaque
result rechecks current disclosure on every read. Its disclosed chronological
segments retain their actual rates and measurement vintages, while
`usage_receipts()` retains the complete original admissions. Fingerprints use
`fpline.legal-usage-schedule/1`, bind the interval-to-rate-to-receipt associations
and all receipt fields, and are independent of receipt input order. Existing
single-span and reservation-schedule fingerprint bytes remain unchanged.

Synthetic `usage_schedule` regressions cover changing rates, four whole receipt
totals, intraday partitions, single final rounding, input-order independence,
receipt-identity and admission binding, missing/overlapping/straddling support,
duplicate measurements, foreign worlds and cuts, unavailable sources,
currency/basis mismatches, segment-scoped refund and remand exposure, current
rights revocation, narrow disclosure forms, hidden inputs, naming policy and
reusing a selected rate outside its admitted span. Native execution requires the
repository's rch verification path and is not claimed by this source increment.

Bridge-derived legal inputs also retain a private selection-support bound. Their
original LegalTime remains unchanged, but cloning an input from a calculation
and passing it to any bare charge kernel cannot extend the selected status over
a superseded interval or a gap between selected spans. Narrower requests within
a selected span remain valid. The legacy from_admitted constructor is still an
explicit trusted-owner admission boundary; this support bound does not claim to
authenticate a newly supplied handoff.

The local transition-shape check enforces the explicit section 8.4 edges only.
It does not replace fpline-automata's registered per-kind automaton, statutory
clock proof, issuer authentication or authority admission.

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

Confidentiality adds the existing exit-7 identities: 344 GrantConditionsExceeded
for an out-of-grant operation, 346 RealPipelineNamed for unavailable scoped
public naming authority, 380 LaneDowngrade for a lower-lane export,
382 CeiiAtIngest for CEII-marked input, 384 DeclassifyWithoutToken for every M0
declassification request, and 602 AccessClassViolation at the internal
WorldChallenge publication boundary. Hidden read results suppress content and
existence without leaking their underlying rights or label diagnostics.

RecordError preserves 108 EditNotSupersede for attempted in-place authority
edits, 222 LegalStatusInsufficient for an unavailable/conflicted/nonoperative
legal basis, 305 WorldMismatch and 561 StaleAnchor for invalidated history
witnesses. Shape and encoding errors are separate typed diagnostics. A
computed-only value cannot pass a constructor requiring a RecordedIssuerAct.

FilingFact supports typed exact quantities and money, explicit source nil and
explicit withdrawal. XBRL locators bind expanded namespaces, contexts and sorted
dimensions; page/line/column locators remain distinct. Parser re-extraction keeps
the same issuer vintage, source bytes, raw token and FilingAct and appends a new
identity. It cannot manufacture a withdrawal or remove inherited source rights.
Values and identifying locators are available only through current guarded views.

Source-declared XBRL accuracy is a separate typed value: signed `decimals`,
nonnegative significant-digit `precision`, `INF`, and unknown precision zero
remain distinct from lexical scale. `FilingAccuracy` retains the original
decoded attribute spelling, with a 256-byte bound and checked `i32`/`u32` ranges.
It neither rounds nor rescales the exact quantity or currency amount. Inferred
decimal places use integer digit counting; positive precision on zero is
infinite and precision zero remains unknown. Money inference uses currency
minor units, independently of the source's printed scale.

`FilingValue::with_xbrl_accuracy` binds a declaration to an exact quantity or
money value. Guarded `ReportedQuantity` and `ReportedMoney` views expose the
source declaration alongside the exact amount without an unsigned reporting
scale that could misrepresent negative decimals. These values use a versioned
`fpline.filing-fact/2` body. Existing constructors retain byte-identical v1
encoding; restoration accepts both versions with constructor revalidation.

### Pinned filing selection

A query must choose AsOriginallyFiled, LatestAsKnownAt(t) or AsUsedBy(order);
missing policy returns 221 even when the cell does not exist. A query cannot
claim a decision time later than its anchor. Supported availability whose upper
bound exceeds the decision time is excluded; forcing an unavailable identity
returns 208. Retrieval time and numeric vintage labels never establish revision
order. Eligible issuer vintages require explicit revision evidence; incomparable
or cyclic order returns 207.

Issuer ordering precedes the pinned parser choice. A newer issuer value or
withdrawal without the requested parser extraction returns 201 rather than
resurrecting an older issuer value. Supported revision evidence can order eligible
vintages through an admitted intermediate whose payload is unavailable. Partial
amendments replace only their explicit logical cells. Nil and withdrawal remain
explicit nonnumeric states. AsUsedBy selects the exact recorded fact, including
its parser identity, from the specified actual Order's input manifest.

Parser corrections retain the issuer root and cannot become resubmissions.
Multiple independent roots or same-parser forks remain conflicts without
supported lineage. An append must use a strictly later authority sequence;
later ordinals cannot change a published sequence. Earlier anchors therefore
retain their selected record and selection fingerprint after later appends.
Constructing a new in-memory history is not an authority-store write or proof
that its supplied log prefix is authentic.

Current disclosure and rights apply to every consumed fact, admission, revision
and order witness. Historical public availability does not grant present access,
and a current reader's permissions do not change the original decider's
information set. Recovered public bytes require independent publication evidence
and remain marked as reconstruction, never operational forecast admission.

### Selected filing to Reported Claim

A guarded operational FilingSelection can produce an opaque NumericClaim or an
immutable Claim. The source value, currency or complete unit-basis row, physical
period, issuer vintage, parser identity, AsFiled purpose and exact reporting scope
come from the selected FilingFact. The bridge accepts duration totals in Money,
Energy, GasVolume, LiquidVolume and VolumeDistance. A duration and additive unit
alone do not establish a total: the source owner must supply an interval-total
interpretation admission bound to the exact selected ff_ identity. Its witness,
authority sequence and supported availability must be eligible at the original
cut. This handoff does not authenticate a concept map or qualify a new transform.

The caller separately supplies collection and record clocks, knowledge validity
and an optional review deadline. Physical support comes from the source period;
neither publication nor retrieval time substitutes for a missing clock. The
derived availability cannot precede either the selected filing admission or its
interpretation evidence. Real filings retain the public-data resolution cap;
a private label does not establish nonpublic measurement provenance.

Current disclosure joins the complete selection and interpretation restrictions
before identity, value, timing or unsupported-semantics diagnostics. Nil and
withdrawal remain explicit refusals. Instant observations are not stretched into
invented intervals, and intensive quantities are not summed. HistoricalPublic
selections refuse operational conversion with 208. Full stored BasisRow equality
with the pinned registry is required, including its physical definition and
source citation. Money uses exact currency minor units independently of source
wire precision; quantities remain in the declared basis unit.
An explicit XBRL precision of zero refuses numeric projection with
`NotObservable`; it remains available as a source observation. Supported source
accuracy is carried in the Reported Claim's uncertainty metadata and bound by
the exact FilingFact identity. A source declaration does not establish a
measurement uncertainty distribution or qualify calculation-linkbase rounding.

NumericSourceId distinguishes Claim from FilingFact. FilingSourceRef retains the
selection digest, original decision scope and cut, vintage policy, admissions,
material filing/legal/source references and evidence witnesses. Every numerical
operation carries the typed source map. Claim construction automatically joins
the immutable source floors with any caller restrictions, so an empty or weaker
map cannot erase filing rights. Evidence witnesses are not fabricated human acts.
Filing-bearing canonical Claims use fpline.claim-record/2 with typed source
encoding; Claim-only v1 bodies and LegalFact/FilingFact v1 bodies are unchanged.

The result is Reported, not Measured, and has Computed authority. Separate filing
cells keep their separate reporting scopes; this bridge supplies no cross-cell
semantic mapping, requalification, official extraction or authority-store write.

### Guarded filing calculations

project_filing_calculation rechecks all retained FilingSelection restrictions
together before a domain calculation or diagnostic materializes. The union
includes the complete selection lineage, every separately admitted mapping or
blank-value rule, and the author's supplied taint. A hidden input or foreign
world suppresses the whole result; the guard does not expose a partial total,
missing-field list or the identity of the protected row.

Named calculations use the existing naming guard and TypedValue disclosure
only. Artifact, raw-body and public publication surfaces require their owning
guards and are not authorized here. Downstream kernels retain their selections
and interpretation admissions and apply this same check on every projection.
This helper does not change a filing's reporting scope, authenticate a source,
admit a mapping, qualify a transform or authorize a write.

FilingAdmission::fingerprint binds its sequence, ordinal, supported availability,
witness and complete source restrictions through the existing canonical codec.
It is an identity of a supplied handoff, not a receipt of durable admission.
The selection's material_source_sha256s includes influential revision and order
sources, so snapshot admission can cover more than the winning filing's bytes.
Regressions cover whole-result suppression, revoked permissions, interpretation
rules, sender taint, naming, export forms and canonical admission identity.

### Guarded legal calculations

project_legal_calculation rechecks complete LegalIntervalSelection query
restrictions before a domain calculation or diagnostic materializes. Eligible
ancestors and nonwinning replacement evidence remain material even when the
selected payload is public. The guard joins these restrictions with every
separately admitted interpretation source and the supplied author's taint.
A foreign world, hidden source or exceeded combined input bound suppresses the
whole result before invoking the domain callback. Missing-input diagnostics
with no selections still require their interpretation and sender restrictions.

This boundary reuses the named TypedValue calculation guard. It supplies no
artifact permission, result identity, legal-use admission or authorization
cache. Domain owners retain the original selections and interpretation evidence,
repeat the guard for every cached projection, and check compatible knowledge
cuts, effective coverage, operability and interpretation inside the callback.

Authored regressions use actual LegalHistory interval selections, including a
public winner whose applicability depends on a separate restricted correction.
They cover ancestor and revision restrictions, revoked entitlement and source
grants, additional interpretation rights, lazy semantic errors, foreign worlds,
combined bounds, missing inputs and disallowed disclosure surfaces. Native
execution of these regressions remains pending.

`project_regulatory_calculation` extends the same current-disclosure boundary to
mixed legal and filing calculations. It joins complete retained legal-query
restrictions, complete filing-selection restrictions, interpretation admissions
and sender taint before running any semantic check or arithmetic. Foreign worlds
or aggregate bound exhaustion suppress the complete result. Knowledge cuts,
reporting scopes, periods, mappings and applicability remain the consuming domain's
responsibility. Cached mixed results reapply this guard with their original
selections; an earlier authorized read supplies no continuing grant.

### Canonical archive and restoration

Claim, LegalFact and FilingFact expose project_archive through the same current world,
content-entitlement and naming guard as their views. Archive delivery uses
Artifact rights. The guard derives the exact record digest as a byte-object use
for every transitive source; caller-supplied empty uses or field-only grants
cannot release a complete body. Original public audiences remain public when
the form changes. RecordArchive has opaque Debug and exposes bytes only after
this guarded materialization. A previously disclosed archive is not a continuing
entitlement or a durability acknowledgement.

Claim archives additionally require the existing numerical G-EXEC and intended-use
guards. Only a Rendered::Value can carry an archive; State and NotFound contain no
body bytes. Historical hidden-existence state is suppressed before redaction or
naming diagnostics, as in ordinary Claim projection. A successful archive retains
the numerical view's anchor, evidence ceiling, knowledge, finality and qualification
restrictions. Current source permission alone cannot release a blocked payload.

Restoration requires the canonical body plus an independently expected content
identity, world and pinned unit registry. FilingFact additionally requires its
actual FilingAct and, for re-extraction, its exact previous record. Legal
corrections and transitions require their immediate immutable predecessor; its
history must match the complete encoded prefix. The decoder rebuilds through
the same checked constructors and accepts only byte-identical reconstruction.

Claim::restore_replayed requires an actual NumericClaim supplied by the replay
owner. It does not deserialize computed state, source admissions or qualification
results into trusted numerical values. The supplied object's complete canonical
numerical payload must match the archived payload byte for byte, including values,
support, original cut, evidence, source metadata, transforms and final producer.
The reader decodes only the record descriptor and trailer, then rebuilds through
the checked Claim constructor and requires complete body and identity equality.
Corrections require their exact immediate predecessor. Both Claim-only v1 and
filing-bearing v2 bodies retain their existing identities; version selection follows
the actual replayed source graph. The caller must authenticate expected identities,
source admissions and replay inputs; byte equality alone proves none of those.

The reader bounds total bytes, fields and collection lengths before allocation,
checks UTF-8 and exact enum/Boolean tags, rejects trailing bytes and unknown
body versions, and refuses duplicate or noncanonical set/map ordering. Quantity
payloads reuse the existing exact codecs and compare the entire embedded basis
row to the supplied registry, including physical definitions and source
citations. Rate bodies retain their existing kind/basis identity; the owner
must independently pin the denominator registry because those v1 bodies do not
embed a complete rate-basis row.

Restoring bytes does not authenticate issuer acts, source SHA-256 references,
receipts, log membership or observation policies. Those admissions remain
external. Current disclosure is re-evaluated on each restored record. These readers
supply no automatic version migration, standalone reconstruction of a numerical
computation from bytes, durable storage engine or permission to read an arbitrary archive.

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

`typed_record_disclosure.rs` specifies delivery-form isolation using actual
Identifier/Log-only source grants across raw records, legal point/interval
histories, filing selections and the Reported bridge. Positive TypedValue reads,
hidden and wrong-world absence, existence-only redaction and public naming
precedence are retained. `legal_charge_bridge.rs` extends this regression to
reservation, usage and schedule execution plus cached charge views. These
synthetic regression sources have not been executed in this authoring environment:
the required `rch` runner and Rust toolchain are unavailable. No runtime PASS or
BD-037 closure is claimed.

Legal interval regressions specify complete status timelines, expanded and
narrowed corrections, true forks, incomplete coverage and half-open boundaries.
They compare explicit expected partitions and point queries, preserve old
fingerprints after later invalidation and unavailable appends, and require whole
result suppression when any influential segment is hidden. Synthetic source
acts exercise the real library; authored tests are not execution evidence.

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

Numerical regression groups exercise the 805,000 and 2,412,000 totals, observed
rate integration, eighteen-hour gas/heat intersection, partial and empty support,
physical conventions, paired identity joins, hidden overflow, calibration color,
immutable propositions and source-unit consistency. They include explicit forged
display meaning and regulatory-basis cases.

Calibration regressions include a 10,201-point independent integer oracle,
large-denominator boundaries, analytical PIT and interval-hit preservation, and
independently recomputed affine CRPS. They also check affine round trips and
dimensional score scaling, unchanged sample counts, vintage/support binding,
and refusal for uncertain, fitted, extrapolated, changed-domain or multi-input
transports. Compile-fail doctests protect computed fields and the fallback
source boundary.

Confidentiality regressions exercise multi-shipper joins, CEII purpose
intersection, sender and synthetic-world taint, current entitlement revocation,
transitive rights, lazy payload suppression, private redaction versus absence,
log self-redaction, pinned alias stability, forbidden naming/declassification,
and the internal WorldChallenge boundary. These are synthetic library fixtures;
they do not qualify a production audience, licence, naming decision or export.

Record tests compare content identities after meaningful changes, canonical
input ordering, immutable supersession, producer/mix-rule retention, full
provenance restrictions, physical time versus applicability and disclosure
before numerical errors. Legal tests cover mandatory issuer acts, shared
charge types, the transition table, two knowledge cuts, future availability,
operative remand/refund exposure, vacatur, conflicts, invalidated witnesses,
narrowed corrections and future-effective transitions. Eight record and
thirteen legal integration tests are authored, with native execution pending.

Reservation schedule regressions cover simultaneous rate/capacity changes, one
final rounding across sub-cent components, permutation invariance, exact full
coverage, intraday refusal, every segment's status/cut/availability, invalidation
precedence, currency and identity conflicts, retained conditions/exposure,
single-span parity and the bounded segment count. These are synthetic arithmetic
and admission-handoff tests, not tariff qualification or a production billing gate.

Sixteen legal-charge bridge regressions cover stored operands and original clocks,
refund exposure and receipt vintages, point-only exposure refusal, role/source/cut
binding, indivisible receipt support, changing-rate refusal, complete basis rows,
one final rounding, source-right revocation, hidden operands and diagnostics,
complete source manifests, review/remand/vacatur, public naming, fingerprint
binding and consumed-ancestor invalidation. Native execution remains pending.

Additional reservation bridge tests cover independently changing rate/MDQ
timelines, complete-total rounding, exact per-fact interpretation maps, original
selected-span qualification, period-scoped refund exposure, cut/period/intraday
refusals, noninitial source-right revocation and deterministic partition-bound
fingerprints. Reuse regressions keep a superseded source's original dates while
refusing to widen its selected legal status through the bare charge kernels.

Fifteen FilingFact record tests cover generated identity stability, exact printed
scales, every material field, XBRL dimension ordering, source/issuer/world binding,
immutable parser correction, explicit nil/withdrawal, monotone restrictions and
current disclosure. The source fixture is explicitly synthetic and SHA-256 pinned;
these tests do not qualify real filing extraction or a production gate.

Accuracy regressions cover source spelling, signed bounds, significant digits,
zero and unknown precision, exact quantity/money views, v2 archive round trips,
malformed or noncanonical bodies, unchanged legacy v1 bytes and parser-correction
ancestry. Reported projection regressions retain exact amounts and source
accuracy metadata while refusing unknown precision. Native execution remains
pending.

Filing-history regressions cover explicit policy selection, uncertain availability,
late admission, immutable old-anchor replay, issuer ordering before parser choice,
transitive revision evidence, partial amendment, nil/withdrawal and exact recorded
Order inputs. They also exercise wrong-source proofs, current disclosure and
restricted evidence, policy-input ordering independence and refusal of edits to
an existing sequence. Synthetic Northwest-shaped cells and RM26-shaped order
inputs exercise the mechanisms without claiming real source extraction.

The filingfact_vintages integration scenario and tests/e2e/filingfact_vintages
adapter use a precompiled integration-test executable. FMT-TESTLOG-1 output is
written only by actual execution, records source/fixture/query identities and
refusals, and leaves gate null. The scenario checks equality of full selections,
selected raw-token bytes and fingerprints at the old anchor; it does not claim
a production persistence/transport byte-replay test. Native execution remains
pending; authored scenarios are not PASS evidence.

## Source-bound untrusted text (BD-115)

`UntrustedText` is an opaque retained source-text boundary. It has no raw-text,
quarantine or source-identity getter outside current disclosure and no
content-bearing `Debug` or equality implementation. Its structural
`require_instruction_argument` guard always refuses 483 `ToolRoutingInData`,
including when no detector matched. It provides no conversion into a command,
action argument, `why`, `fix` or MCP description. There is no model classifier.

`from_utf8_source` accepts actual captured bytes, a UTF-8 byte span and an
explicit source-owner admission. It computes SHA-256 over the complete capture
and checks the admitted capture digest, validates that the selected span is a
whole UTF-8 slice, and separately computes SHA-256 over exactly the carried text.
The admission pins the world, original knowledge cut, source reference, parser
and version, original locator/language, sequence, availability, witness and
complete rights. The raw capture requires an explicit source-rights row even
when its confidentiality label is public. Hash equality verifies byte
consistency; authentication, publication authority and source truth still belong
to the source owner.

`FilingSelection::project_untrusted_text` is a real integration entry point for
admitted textual filing values. It passes the actual selection through
`project_filing_calculation` before any text-kind diagnostic, preserves its
complete material restrictions and requires rights for every consumed raw source.
The opaque value retains the immutable selection. Its authorized provenance
includes the exact `ff_`, selection digest, original filing cell and language,
parser/version, filing vintage and policy, decision scope/cut, admission,
influential filing/legal IDs, source hashes, witnesses, availability and sequence.
Historical-public selections remain explicitly marked as reconstruction.
Non-text values refuse 184 rather than becoming instructions or invented text.
The decoded text hash is distinct from the raw capture hash; this adapter does
not claim to re-decode or authenticate the original capture bytes.

`InjectionPatterns::load` consumes the existing schema-1
`registries/injection_patterns.toml` profile, rejecting duplicate/unknown fields,
invalid separators, unsupported syntax, empty pattern families and malformed
hosts. Its version is the BLAKE3 digest of the exact registry bytes, including
comments. All five pattern classes are represented: reader imperatives, fpline
commands, tool routing, unregistered URLs and long encoded blobs. The existing
schema now also explicitly recognizes the bead's `call packet_prepare` example.
Pattern and matcher implementation identities remain attached to every result.

The bounded deterministic matcher applies ASCII case folding and whitespace
collapse only to phrase matching. Match spans refer to original UTF-8 byte
coordinates; the actual text is never normalized or rewritten. URL host checks
reject misleading suffixes, userinfo, percent-encoded authorities and invalid
ports. Registered hostnames and their exact subdomains are permitted by this
registry profile. These heuristics are quarantine signals, not a proof that
unmatched text is safe to execute. Exhausting the text, pattern or match budget
refuses the entire operation instead of silently truncating data or findings.

`project` rechecks the full label, world, current rights, named-record policy,
TypedValue and independent FreeText permission every time. The authorized
`UntrustedTextData` encoder returns only the envelope data object containing
`untrusted[]`, with exactly its existing `source_ref`, `sha256`, `lane` and `text`
fields. JSON metacharacters stay escaped inside the text value. A public label
uses `public`; other lanes use `label.<canonical-label-digest>`, while the same
view retains the full typed `Label` and `RightsManifest`. These strings do not
grant or reconstruct permissions. Quarantine and provenance are separate typed
data on the authorized view, never caller-facing instruction prose. This is not
an artifact export grant or a complete CLI/envelope renderer.

`replay` accepts only a registry already pinned to the immutable value and
recomputes its findings under the pinned matcher. Replacing the live registry
cannot silently reinterpret historical text. `rescan` explicitly adds a new
registry snapshot and unions findings; removing a pattern later cannot remove
its earlier quarantine. Source restrictions do not change during either action.
`UntrustedTextTaint` joins the retained citations, source rights and labels
commutatively and idempotently, rejects cross-world joins and requires current
text disclosure even for its citation/quarantine metadata. It is a downstream
handoff, not an effect record, authority grant or durable session implementation.

Bounds are 1 MiB per carried text, 4 MiB per verified capture, 256 KiB per pattern
registry, 128 rows per pattern array, 4,096 retained findings, 32 pattern versions,
and 256 cited text sources with a 16 MiB combined text limit. Canonical identity
binds the complete origin, original cut/admission, computed text hash,
restrictions, pinned registries, matcher and quarantine history. SHA-256 is now
one shared S0 implementation in `fpline-core::hash`; the prior XBRL API delegates
to it and its original published and padding-boundary vectors remain in core.

Seventeen authored regression tests cover source-byte/hash and UTF-8-span
failures, all pattern families, deceptive URLs, original Unicode offsets, JSON
escaping, unmatched text's structural refusal, malformed registries, historical
replay, monotone rescanning, hidden-source diagnostic suppression, source-right
and FreeText revocation, sender taint, world/form restrictions, deterministic
citation joins, resource limits, actual filing selections, language and
influential parser-correction ancestors. The source fixtures are synthetic
admissions exercising the real history and disclosure APIs, not authenticated
production parser oracles. Rust and compile-fail tests have not been executed
in this session; native rch verification remains outstanding.

Production parser-exit coverage (BD-313), the complete daemon/envelope route,
effect and Gym citation recording, durable quarantine/taint replay, independent
source admission, and the real-ingest security campaign (BD-182) remain with
their owners. This library increment does not close BD-115 or claim any gate.

## Known gaps

### Source-bound gas BoundaryCoverage (BD-059)

`boundary_coverage` owns the shared checked gas calculation. A source owner
supplies the mapped system/CID, exact CER key, fixed reporting offset, latest
complete filing year, actual operational `FilingSelection` operands, and the
same decision scope, query cut, vintage policy and IT energy basis. The public
neutral request is an admitted calculation handoff, not proof that arbitrary
caller-supplied daily amounts were parsed from the cited bytes. Raw-byte parsing
and matching to an opaque source selection remain source-adapter responsibilities.

The result always contains three annual and twelve quarterly slots. It sums
reported daily GJ and converts through the units owner's exact IT Dth constant,
retaining `CONST-BTU-IT-J` and the basis row. The denominator is total p.520
receipts (legacy line 16 or `QuantityOfNaturalGasReceivedByUtility` with the
exact admitted system dimension), never transport-only receipts. Checked
`filing_quarters` supplies direct/YTD/annual-remainder arithmetic; an annual
remainder retains its dependence on the actual annual source. Missing filings,
missing/duplicate dates, null or negative energy, arithmetic faults and
nonpositive receipt denominators remain explicit refused windows. A reported
zero stays zero. Daily rates are consumed once per declared civil day without
an elapsed-second multiplier or imputation.

Any invalid window or point share below 0.80 fails the panel. Otherwise an
independent adverse heat bound is necessary: annual lower shares must be at
least 0.80 and all twelve quarterly lower shares must be strictly above 0.80.
Absent bounds or lower-bound failures leave the result provisional. Fixed
conversion metadata and daily heat variation supply no independent bound.
The independent bound names the exact CER selection digest, heat basis and
reporting offset as well as series key and period; it cannot follow a changed
source vintage, posted factor or calendar without a new source-owner handoff.
These bindings are included in the version 2 canonical coverage identity.
The fixed-factor break-even diagnostic is retained separately for each window
and for the minimum-quarter margin. Numerical `require_qualified` refuses 254
below qualified; this helper cannot register or promote a SYS slot.

Every projection joins declared and actual filing-lineage restrictions, CER
history restrictions, mapping restrictions and independent heat evidence before
calculating a window. Retained CER text additionally requires current TypedValue
and FreeText rights and the explicit `cer.gas.series` field use. Composite
consumers check the request's declared source rights and authorize its retained
payload before their aggregate guard. Unsupported source/cut/basis substitution never
becomes a visible successful subset of the panel. The opaque output's versioned
`bcv_` content identity binds canonical input rows (including duplicates),
missing source-slot bindings, actual selection digests, complete material
admissions, constants and implementation bytes. Reordering equal inputs leaves
the identity unchanged; equal amounts with different provenance do not alias.

`tests/boundary_coverage.rs` exercises real synthetic filing-history selections,
the full window roster, all-window missing/duplicate injection, leap-day gaps,
state thresholds, independent annual lower-bound failure, exact conversion,
break-even arithmetic, XBRL system binding, quarter construction provenance,
source substitution and current disclosure. These synthetic tests do not supply
the official historical CER/FERC panel, GATE-DATA-08 replay/log evidence, a
candidate/registry lock, an independent real-system heat bound, or the separately
authorized BD-087 slot receipt. Those acceptance inputs remain outstanding.

### Checked filing-quarter arithmetic (BD-057)

`filing_quarters` is the shared checked interval-total calculation path, also
exposed by `fpline-filing::quarters`. It retains actual operational filing
selections, exact expected cells and parsers, all material raw-source pins, one
decision/cut/policy/vintage, admitted coordinates and dimensions, and the exact
quantity basis. Direct Q1-Q3 use quarterly forms; independent Q4 uses the annual
form with a Q4 duration. Compatible Q2/Q3 cumulative windows may subtract.
Annual-minus-Q3 retains both selections and is structurally dependent on the
annual operand; it cannot supply independent annual-reconciliation evidence.

Every declared and actual raw source must have explicit rights, and each
projection repeats current disclosure before semantic diagnostics. Missing,
nil, withdrawn and unknown-accuracy values remain unavailable (270); type or
basis mismatch is 184, source mismatch 247 and lookahead 208. This profile covers
gas energy/standard-volume and oil liquid-volume totals. Stocks, ratios,
intensities and annual-only schedules acquire no quarterly interpretation.

Fourteen authored regressions cover exact direct/YTD/remainder arithmetic,
source substitution, reporting calendars, nonadditive inputs, unavailable cells,
source rights and hidden diagnostics. Rust execution remains unobserved. The
full quarterly information-set roster, historical-public backfill, nowcast,
authenticated source admission and independent qualification remain outstanding;
this calculation increment does not close BD-057.

BD-032, BD-033, BD-035 and BD-037 remain open. This is a reusable in-memory kernel, not the complete
persisted Claim/query product or production no-laundering qualification.

Authority-store resolution, durable append/replay of record lineage, numeric Claim
record decoding, storage transport, production query/CLI integration, survey
output, authenticated viewer-policy resolution, independent reviewed source
packs and calibration scoring campaigns remain with their downstream owners. The library does not verify signatures,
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
candidate-bound FMT-TESTLOG-1/CAS witness, full bead acceptance, gate pass or
bead closure is claimed.

Confidentiality integration into all product renderers, indexes, cursors, caches,
logs and transport remains open. The caller must pass the complete source
manifest and admitted current policy; these value constructors cannot establish
its authenticity. BD-034 owns sessions/principals, BD-149 owns SoC walls and
tokens, BD-040 owns the export proof, and BD-042 owns validated log storage.
Protocol timing classes are not a constant-time transport guarantee. No scoped
owner naming decision or declassification token has been fabricated.

The canonical Claim record currently covers the closed exact NumericClaim
series. Ensemble/distribution/category representations, complete validity
domain cards, all calculated-charge/refund-to-Claim adapters and the complete
show/explain/exposure product models remain open. Public named record views are
withheld under the existing naming default. Per-kind registered automata and
the durable authority log are not supplied by an in-memory LegalHistory.
LegalFact restores its existing v1 body; FilingFact restores legacy v1 and
source-accuracy v2 bodies with exact identity and constructor revalidation.
Numerical Claims restore only against a supplied
matching replay; standalone computation reconstruction and an N-1 migration
guarantee remain open. Published identities bind their explicit body version.

## Captured text spans (BD-326)

`TextCapture` borrows the immutable source bytes and computes SHA-256 once
per capture. Each call to `admit` still checks the supplied source digest,
the exact UTF-8 span, admission, label join and matcher. It returns the same
`UntrustedText` as the single-use `from_utf8_source` constructor. Neither
constructor attests who published the source. The consumer must guard each
projection, including any structured data derived from the text.
