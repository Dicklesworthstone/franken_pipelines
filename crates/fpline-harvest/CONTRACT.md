# Crate Contract: fpline-harvest

- **Crate:** fpline-harvest
- **Layer:** V
- **Subsystem:** Survey (sans-I/O harvesters)
- **kLOC TARGET:** 16.0
- **First-ship milestone:** M0, staged source admission
- **Authoring bead:** `BD-049`
- **Earliest consuming bead:** `BD-050` (`fpl-bd-050-laj`)

## Purpose

This partial BD-049 increment implements the reusable source-catalogue and
operation-admission boundary from §§46 and 47. It loads actual BD-017
SourceSchema registry rows, checks policy-document bytes against their recorded
SHA-256 values, intersects explicit exact-operation permissions with current
common disclosure rights, and prepares offline link-check classifications.
It supplies a functional prerequisite for governed collection and downstream
use of acquired data.

There is no network client, credential resolver, scheduler, command, durable
catalogue, CAS admission, policy authority or capability mint in this crate.
A positive result is a necessary pure check over supplied admitted inputs.
It neither records nor proves that a request, reading, owner decision,
rights-holder grant or acquisition actually occurred.

## Inputs

SourceCatalog consumes Registry directly, retaining its actual epoch and digest.
Every original SourceCard and AccessTerms field is bound, including source
identity, template, publisher, parser identities, artifact scope, licence class,
rights holder, attribution, all three recorded hashes, robots evidence, access
method, grant references and owner ruling references. The registry schema is
unchanged. A policy that claims validity or grants with the BD-049 pending
notice as its licence, terms or robots evidence refuses with code 340.

PolicyDocuments computes SHA-256 over the supplied licence, terms and robots
bytes. PolicyCapture names their declared endpoints, fixed client, capture time
and receipt. A TermsReading additionally names the reviewer role, reading time
and witness. Loading checks exact raw hashes, endpoints, client and the recorded
robots capture timestamp. The hashes authenticate byte equality only: capture
origin, receipt authenticity, review authority and source completeness remain
with their owners. Policy prose is not interpreted as an instruction.

SourcePolicy is an immutable, versioned snapshot of already admitted source
states, exact-operation permissions and owner decisions. States retain current
document observations, confidentiality labels, archive/customer-index/EDGAR
classification, observed access controls, cease notices and any service-held
credential or declared contact reference. No secret or contact value is stored.
Missing observations do not become an implicit permission.

OperationPermission binds a real BoundSource, exact operation, actual registry
grant index, evidence record and existing fpline-claim RightsGrant. That common
grant carries world, recipient, purpose, venue, form, fields, byte objects,
reconstruction inputs, conditions and validity. The current DisclosurePolicy
must independently permit the same complete use. SourceRequest supplies the
exact primary material identity, complete transitive RightsManifest and source
bindings, sender label, operation, endpoint target, template parameters and any
explicit requested credential or output licence. Acquisition may bind a
declared artifact identity; this is not an acquired-body hash or a capture
receipt. Undeclared upstream inputs remain an integration error at their owner.

Dependencies are fpline-claim, fpline-core, fpline-registry and fpline-time.
There are no added external, runtime or licensed foundation dependencies.

## Outputs

SourceCatalog::admit returns a disclosure-guarded opaque SourceAdmission or
typed refusal. Its current project method rechecks policy and catalogue pins,
the exact requester/use fingerprint, current rights, original label, terms age
and permission validity. AdmissionView retains all source and policy pins,
check time, endpoint, exact operation, selected permissions, condition evidence,
combined attributions, owner decision references, material bindings and label.

SourceAdmission::replay recomputes the original admitted snapshot and check time,
then returns a distinct HistoricalAdmissionView after a separate current
disclosure check. It reveals historical admission metadata only. It opens no
source bytes, derived values, model state, parameters or seeds. Opening such
material requires a new admit with SourceOperation::ReplayOpen under current
SourcePolicy and DisclosurePolicy. Neither view is a dispatch or replay token.

SourceCatalog::link_check_plan classifies data, terms and robots endpoints as
Attempt or Unattempted with a source refusal. It performs no request. Projecting
a prepared plan rechecks all original Attempt entries at the current time and
returns its original immutable identity; if an originally permitted entry now
refuses, projection returns that refusal. Unattempted entries stay unattempted.
A new attempt set requires preparing a new LinkCheckPlan. This lets an
independently recorded result bind unambiguously to the exact plan it names.

LinkCheckResult computes the hash of an independently supplied response body or
records an independently supplied transport-failure observation. alert_for
checks its original plan, exact endpoint and recorded time, then returns an
optional LinkAlert with a deadline exactly 24 hours after the recorded failure.
HTTP non-success, transport failure and changed terms/robots bytes are distinct.
This creates no durable obligation, does not send an alert, and proves no weekly
coverage. Current policy changes cannot suppress detection of a prior attempted
terms change; current rights and retained confidentiality still guard disclosure.

## Invariants

Admission is lazy behind the existing claim guard. World mismatch, unavailable
state and unreadable labels suppress domain diagnostics. Every material input
contributes its current label and common source rights; sender restrictions and
cached labels are joined monotonically. A label-join limit fails closed.
The same guarded path protects prepared admissions, historical metadata, link
plans and result diagnostics. Current rights denial remains the existing outer
ClaimError refusal 344.

Licence class, confidentiality and operation rights are independent. The seven
operations are Acquire, FitInternal, TransferToModelProvider,
ObservationDelivery, Debrief, ReplayOpen and Publish. A broad legacy registry
operation is an additional upper bound: Fetch for Acquire, Derive or Train for
FitInternal, and Redistribute for the remaining five. An exact-operation
permission and current common rights are always required. One complete
candidate grant must cover a source use; candidate grants cannot be spliced
together to bypass fields, reconstruction restrictions or conditions.

All original registry conditions and attribution duties have stable identifiers
bound to the complete terms digest. Each must be required by the exact grant
and satisfied by nonzero supplied evidence through the common rights engine.
All input attributions survive. Required output licences must agree with the
one requested licence; L2 publication additionally requires an explicit licence
and L2/L3 publication an exact owner disposition. An owner ruling reference alone
never satisfies the rights-holder permission-reference check.

Acquire requires an internal principal using Artifact form and refuses Sim.
FitInternal requires an internal principal; provider transfer requires an
external venue and principal; Publish requires a public venue. Remaining
operations still obey their exact current recipient/purpose/venue/form grants.
CEII acquisition invokes the existing claim ingest ban even for an entitled
reader. SSI acquisition and L4 sources are refused independently of grants.

An archive owner decision must match world, source key, operator, dataset,
exact endpoint, action and validity. The rule covers fetch, retry, redirect,
probe, bootstrap, link check and manual registration, including terms and
robots endpoints. A customer index has a distinct source scope and conveys no
archive approval. Keyed acquisition defaults off and needs an explicit requested
key, matching current principal/key availability and exact endpoint owner
decision. EDGAR needs a current declared contact and matching owner decision.
None of those decisions creates a rights-holder grant.

Active cease notices, blocked observations, login, CAPTCHA, bot challenges,
private/walled sources, raw robots rules and registry disallow rules are all
enforced. Cross-host terms endpoints need their own source/robots admission.
ManualRegister is an action subject to the same checks, not an access bypass.
The legacy ManualImport access method is deliberately refused: this slice does
not claim complete authorized manual-import support.

## Refusals

SourceRefusal retains the planned codes: 240 NoSourceCard, 340 TermsUnresolved,
341 RobotsDisallowed, 342 AccessControlPresent, 343 RestrictedClass,
344 GrantConditionsExceeded, 347 CeaseActive and 305 WorldMismatch.
The common CEII ingest check retains 382 CeiiAtIngest. Missing or unreadable
inputs may instead produce Projected::NotFound before any of those diagnostics.

TermsUnresolved covers absent, future, stale or changed readings and observations,
unapproved archive/contact routes, invalid automated-access terms, stale cached
pins and unsupported cross-host policy collection. The 90-day window is
inclusive; the following second refuses. A recorded valid Boolean alone is not
a reading. Registry verification date, reading time, current captured policy
time and observed access state must all be current at the supplied check time.

Malformed, ambiguous and oversized structures produce static-field HarvestError
values or the existing registry/claim validation errors. No refusal contains
raw policy prose, secrets or downloaded source data. This API supplies no new
wire format, CLI refusal renderer or gate receipt.

## Determinism class

The pure predicates, canonical identities and exact integer time arithmetic are
intended BitwisePortable. SHA-256 and BLAKE3 use the existing core implementations.
Canonical encodings have bounded, length-prefixed fields, explicit enum tags and
ordered maps/sets. Full admitted terms, every permission/owner observation,
requester/use details and implementation source digests participate in identity.
Source arrival order and permission arrival order do not change a policy pin.

Time is supplied explicitly by ViewContext. There is no ambient clock, RNG,
filesystem, network, process or host locale. Identical original snapshots and
check context must reproduce the complete historical view exactly. Replaying
old terms cannot create a current source-operation permission. No operational
replay or both-lane qualification result is claimed.

## Evidence class of outputs

These are declared-input policy calculations without a Claim evidence class.
The opaque constructors prove structural consistency, actual supplied-byte hash
equality and the predicates evaluated; they do not authenticate grants, reviewers,
owner decisions, publication status, access observations or material manifests.

The authority owners must admit and supply those records and bind their source
and receipt identities. The governed requester must repeat applicable checks
immediately before dispatch and admission, resolve credentials, enforce host
scheduling and redirects, and record real captures and effects. A link result
receipt in this crate is a retained reference supplied by that owner.

## Validity domain

At most 2,048 source cards/terms or source states; 4,096 policy rows/owner
decisions; 64 permission candidates and 64 exact endpoints per source permission;
128 additional material bindings and 32 template parameters. Policy byte input
is at most 4 MiB, robots input 512 KiB, and selected robots records/agents 2,048.
Canonical encodings are capped at 4 MiB. Bounds refuse rather than truncate.

Endpoints use a deliberately strict bounded HTTP(S) DNS profile: canonical
lowercase authority, nondefault canonical ports, no userinfo, fragments, IPv6,
backslashes, encoded separators, double escapes, dot segments or raw star/dollar
characters. Template values are bounded unreserved components and cannot replace
scheme, authority or structure. This is not a general URL library.

The robots profile implements fixed product-token groups, exact-group merging,
wildcard fallback, case-insensitive product matching, normalized percent
encodings, wildcard/terminal-anchor paths, longest normalized rule-path
precedence and allow on ties. The registry disallow set adds restrictions.
Unsupported/malformed syntax refuses. A fixed aggregate matching-work budget
denies on exhaustion. Crawl-delay and related scheduling directives are retained
by the raw hash but not scheduled by this pure predicate; governed scheduling
remains mandatory. This bounded profile is not a claim of full crawler or
arbitrary robots.txt implementation. The public specification used for the
matching cases is RFC 9309, https://www.rfc-editor.org/rfc/rfc9309.html.

## Oracles

The integration fixtures load actual registry rows and use the actual existing
DisclosurePolicy/RightsGrant engine. All endpoints use .invalid, all policy
bytes and authority records are explicitly synthetic, and no fixture is live
source qualification.

tests/source_admission.rs covers computed raw-policy hash bindings, 90-day and
permission-expiry boundaries, changed/unread/future terms, access controls,
CEII/SSI, archive action and owner scope, customer-index separation, keyed and
contact defaults, every exact operation, recipient/venue constraints, current
rights revocation, conditions, full transitive attribution and incompatible
licences, hidden diagnostics, cached pins and historical metadata replay.

tests/source_links.rs covers all three targets, unattempted policy probes,
cross-host terms, stable plan identity after revalidation, current expiry,
actual response hashes, terms/robots changes, transport/HTTP failures, exact
24-hour deadlines, wrong-plan/time/endpoint refusal and current-rights denial.
robots/tests.rs and url/tests.rs cover group selection, wildcard/anchor
precedence, encoded literal specials, normalization, ambiguity, template
injection, bounds and denial on work-budget exhaustion.

These regression sources were authored and statically syntax-checked.
Native Rust compilation and execution were unavailable in this environment;
static parsing is not a passing Rust test run.

## Finding the source behind a number

`fpline survey source list --feeds crosswalk.identity` selects the PHMSA OpID
workbook, the public NPMS county mileage file and the EIA NGQS company data
entry. Add `--family phmsa.files` to restrict the result to the two PHMSA cards.
Family names match a complete key or a dotted prefix. Feed, tag, licence class
and access filters are exact and all supplied filters must match.

`fpline survey source list --family ferc.data_api --feeds ferc.552 --access keyed`
returns the API parent and the separate purchases and sales (0) and index
reporting (1) cards. Form 549B uses dataset 34 and Form 6 Page 700 uses 45.
Form 1 datasets 42, 43, 44 and 46 are catalogue entries only.
For a plan without network traffic, run
`fpline survey source check ferc.data_api.45 --link-check`. The plan
classifies the dataset, terms and robots URLs separately. An unattempted
endpoint has a refusal code and no admission fingerprint. An ordinary
`survey source check ferc.data_api.45` returns 342 with ranked alternatives
under the OPEN-008 key default. The EIA API key is a separate requirement.

Use `fpline survey source show phmsa.files.opid_list` and
`fpline survey terms show phmsa.files.opid_list` to resolve the same
`terms_digest` and `catalog_digest` as the list entry. The OpID URL identifies
the manual upload directory. The NGQS page requires a specific company release
before import. None of these pending cards grants permission to download.

## Known gaps

BD-049 remains partial and no bead or gate closes. The full real §46 catalogue,
verified current source readings, rights-holder evidence, appointed owner
decisions, capture packs, public zero-secret review and GATE-DATA-01 catalogue
receipt are not supplied or fabricated. The existing schema's thirteen runtime
fields are consumed directly; planned broader catalogue and persisted policy
formats still need their owning integration.

BD-050's governed requester, robots/terms bootstrap capture, scheduling,
redirect/network behavior, durable alerts, CAS, source admission log, weekly
coverage and FMT-TESTLOG-1 execution receipts remain outstanding. No fake
in-memory ledger, network stub or licensed runtime replacement stands in for
them. This crate exposes the pure decision boundary those owners can consume.
Strict Clippy, native tests, UBS and both determinism lanes remain unverified
until the authorized build environment executes them.

## CER gas parsing and immutable history (partial BD-058)

`cer` adds an exact pure reader for already acquired CER gas captures. The named
`published_gas_v1` profile binds the actual fourteen-column header for Mainline,
Foothills and Alliance. A source-backed custom profile must declare its entire
header list. BOM, LF/CRLF, escaped quotes and embedded quoted CRLF are supported;
unknown/malformed headers, invalid records and unrepresentable decimals refuse
atomically. Each row retains full exact series identity, source fields, raw CSV
lexemes, byte spans, source SHA-256 and a data-record locator. Optional capacity
energy, commodity and product columns remain typed when explicitly declared.
Blank observations differ from numeric zero; signed decimal/scientific values
use checked Rational arithmetic and no floating conversion. Duplicates remain
visible as duplicates. GJ/d stays the reported daily statistic and is never
multiplied by gas-day seconds. This increment adds the existing fpline-units
workspace dependency and no external or runtime dependency.

`check_heat` explains an explicitly admitted fixed or daily convention. It
preserves the fixed basis at zero volume, reports the exact fixed residual and
inclusive 0.01 GJ tolerance, and never overwrites reported energy. Exceptions
must name the exact raw SHA, series, date, record and evidence; no broad Monchy
year rule is inferred. A caller owns the convention and exception admission.

`CerGasHistory` is an immutable collection of whole CSV replacement vintages.
The source owner supplies authenticated issuer revision order, publication
interval/evidence, acquisition time, decision scope and original admission.
Operational selection requires publication's latest possible time, retrieval,
admission availability and sequence all to fit the explicit QueryCut. Higher
issuer revision wins; retrieval time never orders revisions. Different payloads
at one issuer revision return 207 after current disclosure. Identical payloads
with different receipts retain all provenance. Missing rows in a replacement
are withdrawals; older values never fill holes. `last_available` reports the
latest retained calendar row even when blank, and refuses duplicate latest-day
observations. First-public metadata means the earliest admitted issuer revision
among retained eligible captures containing that series/day. Publication-time
uncertainty never reorders issuer vintages. This is not proof that no earlier
public capture existed.

Every history/selected-series projection rechecks the common current rights
engine, joined labels and all material source hashes. Zero source/terms rights
metadata fails closed. Returning source text
requires both TypedValue and FreeText, and the exact `cer.gas.series` field on
every source use. Public naming keeps the existing M0 refusal; hidden inputs
suppress diagnostics. All old vintages used for first-public/withdrawal evidence
remain material, including their restrictions, witnesses, maximum admission
sequence and availability. Opaque Debug output never emits stored source text.
Parser getters inspect caller-owned bytes; an earlier authorized selection is
not a continuing disclosure grant. Downstream calculations must recheck the
full lineage under current rights before exposing any output.

Bounds are 64 MiB per CSV, 500,000 rows, 128 columns, 16 KiB per raw field,
4,096 vintages and 1,000,000 total history rows. Decimal lexemes are at most 128
ASCII bytes and decimal/exponent scale is bounded by exact i128/u128 capacity.
Bounds refuse rather than truncate. Schema, raw bytes, capture clocks, scope,
admission and source evidence participate in deterministic fingerprints.

`tests/cer_gas.rs` exercises actual-byte excerpts (with capture hashes/ranges in
fixture sidecars), exact decimals/units, quoted newlines, malformed atomic
refusals, duplicates and source-specific heat exceptions. `tests/cer_history.rs`
exercises correction/withdrawal, immutable cuts, publication uncertainty,
independent time/sequence coordinates, revision conflict, latest blank rows,
source-lineage rights, text-field permissions, revocation and hidden diagnostics.
All authority/rights/vintage fixtures are synthetic; the actual-byte excerpts
are explicitly incomplete and do not supply historical public evidence.

BD-058 remains open: qualified Keystone oil and CER apportionment source captures,
durable EIA source-history admission,
whole-source quarterly capture/archive and governed requester integration,
publication-proof admission, independent complete-data oracles, source review
and GATE-02 receipts remain with their owning work. This increment neither
performs acquisition nor authenticates supplied admissions. BoundaryCoverage
uses a separately admitted mapping and calendar; this parser does not qualify a
physical receipt, a calculation Claim, or an operational inflow.

### Monthly oil and apportionment readers (partial BD-058)

`CerOilSnapshot` and `CerApportionmentSnapshot` parse already acquired monthly
CSV bytes under a source-owner-pinned complete exact header. These schemas have
no implicit published profile: their owner supplies the schema evidence and
declares `MonthStart` or `MonthEnd`. The original date and checked calendar
`Month` are retained. An incompatible day or a conflicting redundant day,
month or year field refuses; daily rows are never silently aggregated.

Oil retains reported throughput and available, nameplate, committed and
uncommitted capacities in exact `1000 m3/d`. A monthly row's daily-rate
statistic is not converted to a monthly total. Apportionment retains original
and accepted nominations, optional available capacity, and the published
`Apportionment Percentage` column as the unit fraction CER reports (`0.085` is
8.5%, `CerQuantityUnit::Fraction`), never as percentage points. Blank accepted
nominations stay missing even when the original nomination and apportionment
fraction are present. Signed and
out-of-range source values remain inspectable reported values; parsing does
not certify physical plausibility, allocations or a filed proration rule.

Both readers preserve company, pipeline, key point and every declared optional
direction, trade type, commodity, product and service dimension without
normalization. Oil requires a nonempty product. Direction and trade type keep
their exact token, so the published Keystone file's monthly `total` row, which
leaves both blank, is a series of its own. The
full exact series/month key must be unique: identical and conflicting
duplicate rows refuse with 207. Different products, directions and declared
service scopes remain separate observations. Unknown additional columns stay
in the original field map; they do not become inferred quantity fields.

The shared bounded CSV and decimal readers preserve quotes, escaped quotes,
BOM, LF/CRLF, embedded quoted newlines, source lexemes and original byte spans.
Each row has a data-record number and byte-range locator. Byte SHA-256, exact
headers, numeric validity, row uniqueness and calendar grain all validate
before any snapshot is returned. The existing 64 MiB/500,000-row/128-column/
16 KiB-field bounds apply. Snapshot identities bind the source bytes, schema,
date convention, source key, issuer revision evidence, publication evidence,
retrieval time, decision scope and admission. Debug output withholds source
text; parser getters inspect caller-owned data and confer no disclosure grant.

`tests/cer_monthly.rs` pins the pre-existing BD-232 synthetic Keystone and
apportionment fixture hashes and hand-authored values. It also covers missing
versus zero quantities, exact scientific decimals, capacity columns, original
quoted byte ranges, product/direction separation, duplicate rejection,
month-end leap years, schema and calendar drift, malformed later rows,
independent capture clocks and deterministic replay. Every fixture and its
authority metadata is explicitly synthetic. These regressions do not establish
an official CER schema, live capture, a complete dataset, historical public
availability, governed ingestion, or an executed Rust/gate result. Whole-source
monthly vintage history and its current-rights projections remain separate
work. No BD-058 closure or source qualification is claimed.


### BD-052 eCollection inventory parser increment

The eCollection decoder consumes exact caller-owned RSS bytes and explicit capture,
decision and admission metadata. It verifies the source SHA-256 and rights binding
before using the bounded XML substrate. The official FERC namespace and structured
filing/file elements supply identity; HTML descriptions and the generic item link
supply no download authority. Original item text, byte spans, file descriptors,
publisher timestamps and local retrieval coordinates remain distinct.
The neutral decoder comes from fpline-formats, shared with XBRL without a
dependency between the two Survey source adapters.

Gas and electric Form 3-Q are separate types. Only pipeline forms yield eligible
instance/rendition descriptors, and each eventual request still requires fresh
exact-endpoint source admission. Accepted status is preserved without inventing
original, amended or migrated classification. Unknown or malformed item fields
become explicit source-bearing gaps; malformed whole XML or changed outer schema
refuses the snapshot. Repeated pages and item permutations do not change the
semantic inventory digest. The exact capture fingerprint retains source order via
the source hash, capture/admission coordinates and parser implementation identity.

The checked-in real first-item excerpt documents its source and extraction. The
surrounding permission fixtures and malformed fuzz seeds are synthetic. The live
RSS decoder and its real fuzz driver have ordinary regression coverage; governed
fuzz counts remain zero. The original 2026-11-27 full-snapshot oracle, complete
source-backed cohort qualification, network dispatch, authenticated publication
evidence, CAS admission and operational CLI integration remain unfinished. This
is partial BD-052 functionality and claims no KA-DATA-03 or bead closure.


### BD-050 shared governor increment

The governor is a pure state machine with injected time, explicit host-class
backoff parameters and a recorded jitter seed. Its integer credit representation
implements the exact five planned rate/burst pairs. Schemes, ports, paths and
workers share one canonical DNS-host bucket. One request may remain pending per
feed; repeated request ids never spend or authorize another attempt. Approved EBB
inputs additionally consume a shared per-pipeline, explicitly bound gas-day
counter capped at sixty, including across hosts and recovery.

Every refusal leaves state unchanged. Reservations spend before dispatch and are
never refunded by a response or an uncertain outcome. Failed responses increase
seeded exponential backoff; Retry-After delta-seconds and all three HTTP date forms
supply an independent lower bound. Six consecutive failures pause the host for
24 hours and return an alert indication. A successful concurrent response cannot
erase another response's retry deadline. Transport success and HTTP 304 provide
no dataset-coverage assertion.

The production admission adapter calls the existing source catalogue under the
current viewer, rights and source policy before reserving any budget. It retains
the opaque original admission for another current check before body admission.
Redirects, retries and instance downloads need fresh exact requests. The future
service must serialize these checks and actual dispatch/CAS admission with its
source-epoch lock; a budget record is not a capability or a network receipt.

Canonical bounded checkpoints preserve configuration identity, tokens, injected
clock, failures, cooldowns, pauses, pending attempts, completed ids and daily
counts. Restoration rejects corruption, noncanonical encodings, invalid counts,
unknown hosts and configuration swaps. The checksum is not authentication: only
the authority owner's committed checkpoint may restore budget state. This codec
does not create a durable state store, a source-policy authority or a safe retry
of an unresolved network operation.

The regression suite exercises shared-worker budget bounds, atomic failures,
restarts, once-only completion, publisher retry dates, failure pauses, EBB daily
limits and current-policy revocation through the real source-admission engine.
Network dispatch, persisted HarvestRun/RawObject records, bootstrap fencing and
the complete GATE-DATA-03 replay remain unfinished. This increment is partial
BD-050 functionality and records no gate PASS or operational harvester claim.


### BD-052 rolling history and month reconciliation increment

Immutable feed history retains each submission, status and distinct evidence row
across repeated captures and tail eviction. Semantic inventory is independent of
page order and repeated rows; exact fingerprints retain every original capture,
admission witness and locator. Equivalent rows on different pages retain their
own source hash and item byte range. A source timestamp never substitutes for
retrieval, admission sequence or available-to-decider evidence.

Current windows advance continuity only when their strictly ordered identities
have exact suffix/prefix overlap. Missing overlap, malformed rows, tied publisher
clocks, contradictory source order and empty windows expose explicit gaps. A
bounded gap records both captures and publisher-time brackets. Unparseable or
empty boundaries remain unbounded; their unknown interval cannot be closed by
an arbitrary partial list of months. Publisher-local and UTC month possibilities,
including both RSS and Atom clocks, remain visible at offset boundaries.

A requested cohort is complete only after every requested month has a
month-qualified feed and an independently admitted complete official roster.
Exact submission identity, status, CID, form, reporting year, period and source
class must reconcile in both directions. Previously observed current-window
filings cannot vanish merely because both recovery rosters omit them. Partial
official rosters may confirm a complete roster but may not expand or contradict
it. Migrated filings never fill missing originals; an unclassified RSS status
cannot satisfy conflicting official classes. All affected months of an
intersecting bounded gap must reconcile before that gap closes.

The official inventory constructor is an explicit source-owner handoff of
already admitted rows and a complete-month assertion. It validates provenance
and shape; it does not authenticate a portal, parse an undocumented response or
mint evidence. Historical selection requires the original retrieval, admission
sequence and availability to fit the requested cut. Later recovery remains
unavailable to an earlier decision.

Inventory and cohort projection check current rights and labels for every
material source before diagnostics or source text. TypedValue, FreeText and the
exact ecollection.inventory field are required; retained authorized views must
be projected again under current policy. Implementation bytes participate in
history and reconciliation fingerprints. Bounds refuse rather than truncate.

The regressions cover valid rollover, repeated polls, holes, malformed and empty
windows, publication ambiguity, exact month reconciliation, original/migrated
conflicts, disappearing known rows, partial-roster conflicts, later recovery,
source-capture locator ownership and current-rights revocation. Operational
acquisition, durable source admission, real complete historical panels and the
full qualification receipts remain unfinished; BD-052 remains open.

### BD-050 finite harvest plans

HarvestPlan prepares an immutable, finite schedule from exact SourceRequests,
the existing source catalogue and current policy. One primary source, world,
material manifest, sender and credential scope covers its complete allowlist.
Only canonical HTTPS Data endpoints are accepted. The fixed client must match
the admitted policy capture. Cadence, window, dataset, generation, conditional
request policy and governor configuration participate in the plan fingerprint.

Dispatch rechecks current source and disclosure permissions before spending the
shared governor budget. Original confidentiality remains attached to diagnostics.
Only the initial request may use attempt zero; an allowlisted retry or redirect
requires the preceding attempt's recorded completion. Attempts bind the declared
idempotency key, slot and ordinal, so rebuilding a plan or changing its settings
cannot spend the same work twice. New work requires a new generation. Exact
endpoint and permission checks also apply to every retry and redirect.

The plan provides deterministic due times and request metadata; it does not run
a timer, perform a request, resolve credentials or admit response bytes. The
service must own the source-epoch lock and persist governor state. Tests exercise
real source-policy guards, shared budgets, checkpoint restoration, repeated
intent, changed epochs, off-plan endpoints and retained confidentiality.

### BD-050 governed response completion and raw-byte handoff

PreparedRequest binds one real planned governor reservation to a GET with an
empty request body, a fixed client, identity content encoding and optional
validators from an accepted prior representation. Validator reuse requires the exact world, source, material,
credential, client and endpoint scope. Original source labels are retained and
joined through conditional requests; a later less restrictive policy cannot
release old private validators or candidate bytes.

ReceivedResponse contains transport-decoded, otherwise unmodified caller-owned
bytes. Complete nonempty HTTP 200 responses need a bounded body, matching
Content-Length when supplied, identity encoding and an explicitly supported
media type for the registered source format. Partial, wrong-endpoint, malformed,
oversized and incompatible responses yield no candidate or replacement
validators. HTTP 401 and 403 retain AccessControlPresent 342. Only allowlisted
response metadata survives; cookies and credential headers are discarded.

Successful capture computes SHA-256 over the exact bytes and retains local
retrieval, endpoint, safe headers, original request method/body SHA-256, plan and
source label.
RawCandidate rechecks current admission and retained restrictions before exposing
those bytes to the parser or object owner. A conditional 304 or byte-identical
200 retains the original raw identity and retrieval time while recording a
separate transport observation. Neither is a new coverage assertion, publisher
timestamp or available-to-decider event.

Every accounted terminal response or transport failure completes its already
spent reservation exactly once. Content refusal never refunds a request. Valid
Retry-After survives other invalid metadata; malformed or ambiguous retry timing
leaves the reservation pending. All fallible completion and observation work is
performed on a copied governor before atomic replacement. Observations bind the
plan, attempt, safe metadata, content/admission disposition and before/after
governor checkpoint hashes. Late processing may retain the actual earlier
retrieval time without reversing the governor's monotone processing clock.

These are in-memory handoffs. The transport owns framing validation and disables
automatic redirects, retries and decompression. The service must keep accepted
bytes available and durably publish them before persisting their validator
state, then commit the governor, RawObject and HarvestRun through their owning
runtime and storage protocols. This module supplies no durable witness, live
HTTP client, publication proof or dataset qualification.
Tests compose the real plan, governor, source guards and RSS parser, with exact
hash known answers and adversarial content, validators, clocks and revocation.

The `response::storage` hook exports guarded representation snapshots and
restores validators only for the matching freshly admitted dispatch and
retained restrictions. A storage owner must first verify the committed raw
bytes and provenance. A separate guarded `ReplayOpen` derivation preserves the
acquisition's complete source inputs; acquisition permission alone cannot
authorize reading retained content or validators. The `fpline-service`
`GovernedCaptureStore` adapter implements that durable owner handoff and
checkpoint replay over its existing CAS and `CELL-SRC` owners.

Observed redirects can be followed only through an explicit Redirect request
whose exact allowlisted endpoint matches the resolved Location and original
plan. Each hop rechecks current rights and policy, retains the response's source
restrictions and spends the next contiguous attempt. A failed target check or
label join leaves the governor unchanged. Cross-source or unplanned targets do
not inherit the original request's permission.

Governor recovery accommodates every admitted bounded state, including all
4,096 pending requests with maximum-length endpoints, feed identifiers and
pipeline-day bindings. The 32 MiB codec cap covers the compile-time calculated
worst case; the recovery regression exceeds the former 16 MiB cap and completes
an original reservation exactly once after restoration.

### BD-051 CER dataset completeness over admitted vintages

CER coverage queries consume the actual parsed replacement history. They name
the full exact series key, a half-open civil-day range, required volume/energy
or capacity quantities and the expected schema fingerprint. LatestAtCut selects
the latest eligible whole issuer vintage. ExactAtCut binds a revision and raw
SHA-256 for an explicitly labelled historical admitted-vintage read. Publication,
retrieval, admission availability and authority sequence must fit the cut in
both modes. A known exact capture forced across a cut boundary refuses 208 after
current disclosure checks; an unknown capture is not invented as lookahead.

Every requested date is Complete, Missing, Withdrawn, Duplicate or missing named
required quantities. Zero and signed values remain present data. Exact parsed
units are checked, schema mismatch refuses 242, and contiguous gaps are listed
as explicit missing windows. Any gap makes require_complete refuse 201. The
current result never takes rows from an older replacement to fill its holes.

A separate last_complete witness records the original capture and admission of
the most recent contiguous complete state for the same series, dates, quantities
and schema. Repeated captures, decimal spelling changes, row order changes and
unrelated-series changes cannot refresh that witness. A real intervening change,
withdrawal, blank or duplicate breaks the sequence; a subsequent reinstatement
has its own issuer vintage and original coordinates. The old witness remains
separate from the current result and supplies no fallback values.

Current and retained projections apply the existing CER full-lineage rights,
field/form and confidentiality checks before returning data or diagnostics.
The view exposes the complete joined restrictions, source hashes, admission
witnesses, material sequence and availability for downstream guarded use.
Implementation, schema, request, exact selected snapshot, cut and outcomes are
bound in its deterministic identity. Requests are limited to 4,096 civil days
and retain the existing bounded history limits.

This is a completeness calculation over supplied admitted source evidence. It
does not authenticate that evidence, admit a new schema fingerprint, publish a
coverage receipt or infer publication from transport. Decision-facing CER slices
apply a pinned SourceCard as described below. The generic quarantine registry,
durable projections and the official Northwest qualification remain unfinished.
The parser-backed tests exercise latest and exact reads, gaps, quantities,
duplicates, withdrawals, amendments, repeated captures, schema pins, cut fences
and current or retained disclosure restrictions.

### BD-051 guarded CER vintage differences

The vintage-diff read compares two explicitly named issuer revisions and raw
SHA-256 identities, each at its own operational QueryCut. The request pins one
exact series key, a half-open civil-day range, required quantities and one schema
fingerprint. Both complete source histories are guarded together before either
side can disclose a missing-target, conflict, schema or lookahead diagnostic.
Known fenced endpoints refuse 208, unresolved same-revision payloads refuse 207,
and incompatible schemas refuse 242. A missing capture is never evidence that
the source reported an absent day.

Every day retains both source states and all requested exact decimal values,
raw tokens and original record locators. The result distinguishes added and
withdrawn days, populated or blank quantities, numeric changes and changes in
provenance. Equivalent decimal spellings do not become numeric amendments.
Duplicate records remain visible as duplicate evidence; no row-order choice
resolves them, and require_unambiguous refuses 207. A whole vintage that really
lacks the exact series can be compared with one that introduces it.

The view retains both original capture witnesses, the joined material sources,
restrictions and admission witnesses, and both distinct cuts. Retained views
reapply current rights and sender labels. Its deterministic identity binds the
implementation, exact inputs and requested comparison. lineage_changed compares
actual retained evidence, so moving a query clock without new eligible evidence
does not itself count as a lineage change. The range is bounded to 4,096 days.

This read describes evidence changes; it does not admit an amendment, declare
freshness, establish complete decision coverage, reconstruct historical public
availability from later retrieval, or publish a durable receipt. The library
operation is available to consumers; service-backed CLI routing remains open.

## EIA weekly storage and bulk manifest readers (partial BD-058)

`eia::WngsrReport::parse` consumes SHA-256-pinned caller-owned bytes in the published WNGSR report layout: release metadata, three header records and eight regional rows. It preserves current and previous week working-gas stocks, reported net change, implied flow, historical comparison stocks and percentages as distinct typed exact values. Grouped decimal lexemes, printed scale, missing markers, companion annotations, full records and original byte locations remain available. Salt and nonsalt stay components of South Central; the Lower 48 total remains a separate reported aggregate. A diagnostic printed-stock difference never replaces the published net change or implied flow.

The parser requires the complete unique region roster and matching column meanings. Schema changes, shifted columns, unsupported dates or numbers, duplicate regions and truncated or malformed input refuse atomically. BOM, LF/CRLF and quoted multiline fields are supported. The displayed release clock stays a civil timestamp labelled `eastern time`; no ambient timezone, fixed UTC offset, Thursday assumption, retrieval timestamp or current wall clock supplies publication evidence. Two-digit report dates resolve against the explicitly printed reporting year, including century boundaries. The five-year comparison window is retained as declared by the publisher.

`eia::BulkManifest::parse` reads the actual JSON `dataset` object through the existing bounded duplicate-rejecting source JSON decoder. It retains every supplied dataset's metadata and source locator, validates identifiers against their keys, and checks archive URLs against the HTTPS EIA bulk endpoint profile. NG, PET, STEO and EBA additionally require their exact archive filenames. Both source update clocks retain their original text and checked explicit offset. Unknown-offset `-00:00`, malformed timestamps and out-of-domain civil conversions refuse. `m0_archives` requires all four planned datasets; a partial catalogue cannot silently become a complete archive plan. Descriptor comparison does not prove unchanged ZIP bytes or grant dispatch permission.

These are pure source readers with no network, filesystem or authority effects. Bounds are 1 MiB per document, 64 CSV records, 32 columns, 16 KiB per CSV field and 512 manifest datasets. Source SHA-256 and parser identity participate in deterministic fingerprints. Parser getters inspect caller-owned bytes; source rights, first disclosure, as-of history and decision admission remain the owning paths' responsibilities.

The two Rust regression suites use explicitly synthetic observations shaped from the public source formats. They cover exact arithmetic, source locators, missing values, annotations, holiday and century boundaries, row permutations, schema mutation, malformed CSV/JSON, duplicate keys, archive substitution and timestamp offsets. No captured official oracle, live acquisition, fuzz qualification, production dispatcher, durable EIA history or gate closure is supplied. Native Rust execution remains pending the genuine authorized build environment.

## EIA weekly storage history (partial BD-058/BD-051)

`eia::WngsrSnapshot` binds an exact parsed report to the source owner's explicit issuer order, publication evidence, retrieval clock, decision scope and admission receipt. `WngsrHistory::project_region` selects region-by-week observations at a sequence-and-time cut. Publication and decider-availability intervals must be wholly available at the cut, and retrieval must have occurred. The owner remains responsible for authenticating the supplied witnesses and resolving the cut against retained authority.

Each report repeats two weeks, so the next release can revise its previous-week stock without withdrawing older weeks that have rolled out of the report. Reads explicitly choose `FirstRetained` or `LatestAsKnownAt`. FirstRetained names only the earliest eligible issuer version present in this history; it does not establish that the original public release was captured. Equal issuer revisions with different source bytes refuse as conflicted. Missing values and annotations in a selected revision never fall back to an older numeric value. Regional components and the reported total remain distinct series.

Private immutable views retain selected source tokens and byte locations, the first retained publication evidence, every material source and admission witness, and the combined operational availability bound. Current source rights, declared series-field permission, text permission, world and sender taint are checked before any result or conflict diagnosis. Retained views must be projected again for later disclosure. History construction is bounded to 4,096 captures and 64 MiB of source bytes; parsing bounds remain unchanged. Deterministic fingerprints include the implementation, exact captures, policy, cut and retained restrictions.

`tests/eia_history.rs` adds fifteen synthetic regression cases for rolling releases, revisions, immutable earlier cuts, ingest permutations, all availability coordinates, conflicting issuer evidence, missing/annotated values, exact raw locators, repeated receipts, current-grant revocation, per-capture provenance rights, hidden diagnostics and scope mismatches. No network request, durable EIA admission, original-publication certification or executed Rust/gate result is claimed by this layer.

`WngsrHistory::project_region_changes` supplies the publisher-reported weekly
net-change series needed by BD-324. Each selected row comes from the explicit
`net_change` field of a report's current week and preserves both printed week
boundaries. A later report's previous-week stock cannot revise an earlier
change, and neither stock subtraction nor implied flow supplies missing values.
Corrections to the same current-week report follow the declared issuer-vintage
policy. Latest unavailable and annotated changes remain selected.

`WngsrSelectedChange` and `WngsrChangeSeriesView` are separate sealed types with
a separate quantity fingerprint. They retain the original decimal field,
annotations, byte locator, capture, selected and first-retained publication
evidence, cut, joined rights, sources, witnesses and all material clocks. Stock
and change selection share the same bounded history, provenance coverage,
revision-conflict and current disclosure checks. Retained change views require
reprojection before further disclosure. Nine synthetic change-history tests
cover cross-vintage stock differences, explicit corrections, old cuts, missing
and annotated releases, source field identity, revision order, repeated receipts,
clock uncertainty, regional quantities and disclosure denial. This source
handoff produces no forecast, prospective commitment or first-publication proof.

BD-052's `FeedSnapshot::prepare_document` turns a selected RSS record and file
ordinal into an admitted one-shot plan with fetch and retry requests for the
durable capture owner. It retains the RSS snapshot, descriptor locator, source
rights and label. Only public XBRL and HTML descriptors from the five in-scope
forms qualify. Each concrete URL needs its own current acquisition permission
under the eCollection card. Dispatch shares the existing host governor and
rechecks access to the RSS fields and text. Replay retains the document URL,
and response completion checks the selected document's media type. The service
still owns transport, raw-byte retention and the cohort coverage decision.

### Complete CER slices for decisions and historical replay (BD-051 / BD-058)

`CerGasHistory::project_validated_slice` returns the requested exact quantities,
units, source tokens and record locators for each civil day in a complete
series slice. It uses the same guarded selection as the coverage report.
Decision mode requires `LatestAtCut` and the decision owner's pinned SourceCard
catalogue. It checks the source's expected publication window and tolerance
against the original publication of the most recent material complete state.
Freshness must hold over its entire evidenced publication interval. At exactly
the allowed age the slice is still usable. One second later it refuses 241.
A recapture, later private admission or unchanged replacement cannot extend
the window. A recent incomplete replacement has no usable values (201).
A complete version reinstated after a withdrawal has its own material vintage.

Historical mode requires an explicit revision and source SHA and returns a
labelled historical slice. It preserves the original operational cut fences
and completeness checks. The coverage report remains available to inspect
withdrawals and gaps. Reprojection checks current source rights and retains
the original decision cut. A later decision needs a fresh selection. Loading
a catalogue verifies its contents. Its admission to the decision cut remains
the registry owner's responsibility.

The focused regression uses the captured two-day Emerson I excerpt and its
pinned SHA, with synthetic publication, catalogue, admission and rights inputs.
It also covers reinstatement, uncertain publication, delayed acquisition,
source-card substitution, historical selection and revoked rights.

## Quarterly posted customer indexes (BD-326)

The only entry to an `ebb.ioc` fetch plan is `ebb_ioc::Posting::plan`.
Its operator, CID, quarter, exact endpoints and layout are bound into the
plan coordinate. Admission checks the currently visible policy for the
concrete action and endpoint. The same rules apply at dispatch, on response
and at manual registration. A login wall, script-only landing page or schema
change cannot become an admitted index. The route never authorizes a D-13
archive, a probe or a keyed dataset. An unresolved host has no effect on
another host's plan.

`parse` decodes a bounded UTF-8 capture without I/O. The standard tab
layout follows the H/D/A/P/F record tables in the [May 2022 FERC filing
manual](https://www.ferc.gov/sites/default/files/2022-05/Electronic%20Filing%20Instruction%20Manual_0.pdf).
Flat exports use a pinned map of field names and delimiter. Each record
retains the physical source span and index, including repeated contracts
and individual point rows. An absent value is unknown. The parser neither
sums path quantities nor interprets expiry as renewal.

`Index::report` requires a supplied admitted filing act and cut. The service
owns source identity and CAS verification. Projecting canonical rows requires
current typed-value and free-text rights. The two wp15 index fixtures are
synthetic schema examples. They do not authorize collection or establish
the contents of any publisher's download.
