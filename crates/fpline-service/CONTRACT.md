# fpline-service (`fplined`)

- **Authoring bead:** `BD-046` (`fpl-bd-046-k82`)
- **Earliest consuming bead:** `BD-047` (`fpl-bd-047-rdx`)

`fpline replay verify --anchor <id>` authenticates an operator session and
checks the committed frame prefix on disk, whole-cut context heads, causal
references and ledger state roots. It replays the scalar filing projection from
verified source CAS. A matched serving cut returns its projection digest.
If the derived index has drifted, doctor gates reads with 541 and supplies the
replay command. Replay restores the configured backend after its reconstructed
digest matches the original seal. A verification failure returns 614. Historical
cuts report `historical_reconstruction` because previous anchor archives contain
ledger roots and omit historical projection seals. Replaying a historical cut
preserves the serving index. Replay verifies the CAS inputs of this projection.

## Purpose

Ship the Layer-H `fplined` service binary with roles `daemon` (local Unix
domain socket, zero TCP listeners, zero outbound network I/O) and `harvester`
(sole outbound fetch role), integrating the Layer-R Trench (`fpline-runtime`,
`fpline-object`, `fpline-ledger`, `fpline-projection`), server-issued session
credentials, durable authorize-before-dedup idempotency, `doctor`, `log verify`,
paged `log show`, lane-scoped `anchor show`, `anchor diff`, reviewed
`repair prepare` / `repair run`, `cert show`, `explain`, `packet prepare`,
F1 Public snapshot export, and (under feature `m0`) wired domain verbs
`tariff ceiling`, `ratebase pct`, `ratebase kahn`, `forecast register` /
`forecast show` / `forecast resolve` (with private `0o600` reveal vault), and
`crosswalk normalize`.

## Inputs

Unix-socket NDJSON requests bearing server-issued `SessionCredential`, peer UID,
audience, verb ID, JSON argument object, and optional canonical idempotency key.

## Outputs

One schema-valid `FMT-ENV-1` terminal `Envelope` + designed exit code (`0` or
`2..=9`, never `1`) per request. `doctor` returns `{id, status, evidence, fix}`
rows including active BuildProfile (`m0` vs `m0-kill-fsql`), projection backend
(`fsqlite` vs `segments-only`), and `OPEN-SUB-13` candidate-only durability.

## Invariants

- **Shared-UID principal isolation (§44.5):** caller-supplied principal fields
  are never trusted; every call authenticates a MAC'd server-issued credential.
  Bumping `policy_epoch` terminates older sessions immediately.
- **Transport identity (§44.5):** Unix requests authenticate against the
  connected process's kernel UID and the fixed `fplined` audience. The optional
  legacy wire UID is ignored. Bootstrap credentials bind the current process's
  effective UID, never the data directory owner. Credential lookup uses the
  already pinned runtime's safe Linux/macOS/BSD adapter and fails closed when
  unavailable; it adds no unstable feature or native dependency.
- **Authorize before dedup (§44.4):** authentication, role checks, and surface
  checks execute strictly before idempotency lookup or replay.
- **Record-time evidence (BD-026/BD-046):** service-owned filing, decision,
  screen, packet and forecast appends observe one trusted record clock before
  CAS or private-vault mutation and reuse that evidence for their published
  anchor. Clock failure or an observation earlier than any retained context
  head refuses before those writes. The default is the system wall clock with
  the shared conservative manual uncertainty; it claims no authenticated clock
  or publisher timing. An injected provider supplies explicit evidence for
  deployments and deterministic execution. A supplied owner-decision date is
  retained separately; its omission uses the same record observation.
  Reviewed repair observes before switching generations and checks the
  approved retained prefix. The resulting anchor reuses that observation;
  existing repair approval and recorded-loss restrictions still apply.
- **No unreviewed repair (§44.6):** `repair run` requires interactive-human
  surface (`309` on MCP/Agent), a matching prepared digest, and unchanged heads
  (`561` exit 6 on drift); old segment generations are retained and replays
  never switch generations twice.
- **F2 damage discipline (§39.11):** proven uncommitted F2(a) torn tails can be
  quarantined with bytes preserved; F2(b) and F2(c) never auto-repair.
- **No listener (`OPEN-SUB-12`):** Unix domain socket only; no TCP socket.
- **Filing evidence and cuts (BD-026):** startup replay, `filing.get`,
  `filing.query`, and `packet.prepare` require an explicit verified CAS root,
  byte equality with the committed payload, and matching fact identity.
  A batch cannot supply two revisions of the same fact. An allowed older-cut
  fallback pins values, vintages, refusals, and retry actions to the actually
  served cut; damage outside an earlier selected cut does not contaminate it.
- **Paged filing evidence (BD-020/026/092):** `filing.query` returns at most
  100 rows (default 100) and limits the encoded row array to 768 KiB per page.
  Each row cites its CELL-FIL sequence and source CAS digest. Supply the same
  filters and aggregate choice with `next_cursor` as the next request's
  `cursor`. The authenticated cursor pins the principal, epoch, world, query,
  anchor and position in amount/ID order. The page size may change. Aggregates
  cover the complete filtered set at that cut. A single oversized row refuses
  with 201. A mismatched cursor refuses with 305.
- **Source-extracted discovery (BD-026/035/051/092):** `filing.query
  --source extracted` selects canonical `ff_` facts from the captured filing
  authority. It requires an exact `parser`, `parser_version`,
  `vintage_policy` (`as-originally-filed` or `latest-as-known-at`) and
  `decided_at_unix_secs`. The decision time cannot exceed the served anchor or
  current owner clock. Company, form, admitted schedule page, expanded XBRL
  concept and reporting-year filters select typed facts without flattening
  quantities, nil, withdrawn, money or text values into scalar amounts.
  The default operational read selects records available to the deciding principal.
  With `read_mode=historical-public`, the served anchor bounds retained evidence
  and the timestamp bounds the independently witnessed public release. A later
  acquisition can qualify only when the owner has admitted a publication
  witness for those exact bytes with its entire time interval inside the
  cutoff. Each reconstruction row includes the source hash, witness digest,
  supported publication interval and `reconstruction_sources`. Operational
  rows carry `decision_sources`. Rows are ordered by content-addressed fact ID; continuations bind the
  original cut, authenticated principal, owner reader scope, current policy,
  registry and selectors. Complete retained-scope permission is required before
  any source archive is opened: a hidden revision cannot revive an obsolete
  visible fact. A withheld scope returns no rows, counts or cursor. Amount
  filters and aggregates remain exclusive to `source=projection` (the default).
- **Forecast recovery (BD-038):** every committed forecast requires exactly one
  matching private opening. Resolution state comes from verified CELL-FCST
  records, with exact outcome bits, receipt variant and proof bytes, disclosure
  evidence, and void reason replayed against the committed digest and scores.
  Cached vault resolution flags are not authority. An indeterminate append
  retains its opening, returns `505`, and blocks fresh writes pending recovery.
- **Forecast review and corrections (BD-038):** `forecast.show` exposes the
  frozen registration, private opening, original resolution and ordered
  correction history only to its author or an authorized repair administrator,
  at the requested anchor. `forecast.resolve --correction` appends an evidenced
  `withheld` or `uncounted` disposition using an explicit same-world canonical
  `fc` key and the current proof digest as a predecessor witness. Every correction
  retains its evidence in CAS, extends the preceding proof, and preserves the
  original score. Restart and historical reads replay the chain; corrections
  cannot grant counted eligibility. Receipt authentication remains unverified.

## Refusals

- `305 WorldMismatch`, `306 RoleNotHeld`, `309 MintSurface` (exit 7)
- `540 ProjectionBehind`, `541 ProjectionRebuilding`, `542 WriterDegraded` (exit 4)
- `560 KeyConflict`, `561 StaleAnchor` (exit 6)
- `307 FlagAssertion`, `608 LateRegistration`, `617 ImproperScoringRule`, `618 BannedWording` (exit 7)

## Determinism class

`Exact` for ledger/projection/digest operations; `BitwisePortable` for framing
and anchor commitments.

## Evidence class of outputs

Service envelopes carry `FMT-ENV-1` hard-false flags and `OPEN-SUB-13`
candidate-only durability declarations pending `BD-109`.

## Validity domain

M0 BuildProfiles `m0` (`projection-fsqlite`) and `m0-kill-fsql`
(`projection-segments`), local Unix socket transport, and M0 contexts.

## Oracles

`tests/service_contract.rs` tests doctor checks, reviewed repair prepare/run
(including 309 MCP refusal, 561 stale head refusal, old-generation retention,
and idempotent replay), shared-UID principal isolation and policy-epoch
revocation, durable authorize-before-dedup idempotency (560 conflict + replay),
paged `log.show` cursor pinning under concurrent append + cursor-reuse refusal,
`cert.show` authorization, F1 Public snapshot export, restart projection and
forecast-vault replay, monotonic anchor numbering across restarts, `explain.id`
(including tombstone `381 -> 301`), `packet.prepare` wording enforcement, wired
M0 engines (`ratebase.pct`, `ratebase.kahn`, `forecast.register`/`resolve`,
`crosswalk.normalize`), and real Unix-socket client/server round-trips.

`tests/filing_get_cut.rs` covers missing/corrupt sources, payload and subject
binding, duplicate revisions, and earlier-cut isolation. The unit regression
in `filing_read.rs` installs a replayed older projection to exercise an actual
readiness fallback. `tests/forecast_recovery.rs` covers all supported forecast
laws, both receipt variants, voids, missing/altered/duplicate openings, cached
flag tampering, incomplete resolution evidence, and indeterminate-write reveal
retention. These regressions are not power-loss or external-proof qualification.

`tests/forecast_lifecycle.rs` covers private opening verification, immutable
scores, multiple corrections and historical cuts, current proof materialization
on retries, sidecar loss, revoked reviewer privileges, validation before any
CAS mutation, broken or duplicated correction chains, missing evidence, and
indeterminate-append recovery. CLI parser and discovery regressions cover the
same fields and keep private forecast reads off the F1 Public snapshot path.

`tests/socket_identity.rs` exercises the real Unix transport with a forged wire
UID, a credential bound to another UID, omitted legacy identity metadata,
audience substitution and malformed fields. Denials leave `CELL-FIL` unchanged
and expose no anchor or protected data. Runtime regression
`credential_lookup_preserves_blocking_socket_reads` checks that the adapter
restores blocking mode before the service reads its request. These tests require
execution through the repository's existing remote verification path.

`tests/record_time.rs` covers a single advancing clock observation per write,
preserved source and uncertainty in durable batches and anchors, byte-for-byte
durable state on failed or backward clocks, the cross-context time floor,
restart and idempotent replay with an unavailable clock, independent legal
decision dates, and refusal before a reviewed repair switches generations
when the clock is unavailable or precedes a retained head. These newly authored
Rust tests require remote execution.

## Known gaps

Reference-host SLO-SUB-08 (`<= 5 s`) qualification belongs to `BD-282`; full
multi-process key matrix belongs to `BD-281`; power-loss durability
qualification (`OPEN-SUB-13`) belongs to `BD-109`.

Older filing records without retained CAS evidence and older forecast resolution
records without complete replay operands fail closed; recovery requires the
original evidence. Forecast replay verifies internal consistency, not the
signature or trust chain of an external TSA or transparency-log receipt.

The bootstrap still uses private credential files. Replacing that delivery path
with OrgSpec-issued inherited socket credentials, including same-UID process
isolation, remains outstanding under §44.5; kernel UID verification alone does
not establish that property.

## Durable governed capture (partial BD-050)

Under `m0`, `harvest_store::GovernedCaptureStore` composes actual admitted
`HarvestPlan` requests, the shared host governor, CAS and `CELL-SRC`. It borrows
the authority owner's existing ledger and CAS rather than opening a second
writer. The caller supplies the authenticated owner scope, current source and
disclosure policy snapshots, viewer and explicit record-time evidence, and
serializes policy changes with these operations.

`ServiceNode::with_governed_capture` exposes the shared-store operation to a
Shadow or Live harvester owner. It derives the world and writer binding from
the node, reconciles the supervisor after the operation, and publishes the
current source head even when a subsequent step returns an error. Its anchor
uses the committed source batch's supplied time evidence. The daemon role
cannot use this owner entry point.

`prepare` durably records the spent reservation and governor checkpoints before
returning a transport handoff. `finish_response` and `finish_failure` preserve
the exact observation and publish one authority batch before installing new
in-memory state. Accepted raw bytes retain their SHA-256, CAS identity, request,
source bindings, permissions, labels and retrieval time. Refused, partial,
unchanged and HTTP 304 responses do not create a new raw capture. Indeterminate
publication stops the adapter until the existing stores are reopened.

`recover` scans all capture records, refuses a different owner or governor
configuration, verifies CAS evidence, replays each actual reserve/complete
transition and compares its checkpoint bytes. Pending attempts remain spent;
reopening never returns them as new dispatches. Exact repeated observations
return their committed receipt, and changed observations conflict. Retries and
redirects require the actual completed predecessor and matching endpoint.

`read_raw` selects one exact `RawHandle`, even when several captures share the
same bytes. It requires a fresh `ReplayOpen` admission for the same source
bindings and complete transitive rights manifest. Current Artifact permissions
must cover the actual content digest for every source; retained labels still
apply. Conditional-validator restoration uses the same current replay check
and verifies the original committed capture. `record_policy_fence` durably
prevents rollback to an older or conflicting policy epoch.

`tests/harvest_store.rs` composes real source admission, governor, CAS and ledger
implementations with synthetic source-policy inputs. It exercises accepted and
conditional capture across restart, spent pending reservations, uncertain
responses, retries, idempotent completions, policy fences and current replay
rights, distinct provenance for identical bytes, missing retained objects,
inconsistent confidentiality metadata, failed publication and the existing-node
owner entry point. These tests supply no live transport or native durability
qualification.

This is a storage-owner API, not a live HTTP harvester command. Trusted policy
loading, transport/session integration, publisher-time evidence, FilingAct
construction, complete collection coverage and native durability qualification
remain with their existing owners. Raw capture receipts grant none of those
properties.

### Retained captures, RSS handoff and document work

`read_raw_at` and the eCollection RSS handoffs derive source admission from the
verified original CELL-SRC raw delta, including its ordinal and supported commit
time. HTTP 304 responses retain that original admission. Current replay rights
and the exact retained cut are checked before the parser receives any bytes.

A capture acquired under a prospective artifact identity can use
`SourceRequest::replay_material` with explicit current grants for its actual
SHA-256. `read_material` requires the source and disclosure policy pins in a
retained source event, preserves every original binding and restriction, and
provides the canonical material audit and policy ContextRef for a subsequent
CELL-FIL ingestion. It creates no grant and supplies no publication timestamp.

`select_document_work` groups repeated RSS descriptors by document task,
chooses the earliest retained observation, preserves a committed plan, and
returns its pending, completed or reconciled latest attempt. Reconciled work
retains the termination receipt and requires a new retry ordinal after backoff.
If the retained plan was
omitted, the caller must reload it; a newer poll cannot replace its provenance
or silently redispatch an uncertain request. The synthetic integration cases
exercise real capture, CAS, ledger, parser and restart paths. These APIs do not
supply HTTP transport, automatic scheduling or complete collection coverage.

### Recovery of interrupted acquisition

`reconcile_terminated` completes the budget transition for a retained pending request or uncertain response only after the source owner supplies evidence that the finite transport invocation actually returned, exited or was reaped. A restart, elapsed deadline or missing response alone cannot release the reservation. The handoff binds the exact request, committed reservation, invocation identity, start/deadline/end times and 1–65,536 bytes of retained termination evidence. The invocation window is bounded to one hour; the owner still authenticates the external execution evidence.

Reconciliation appends a separate durable event and preserves the original reservation and any uncertain response. It admits no raw bytes, advances no data coverage and refunds no budget. The actual governor applies deterministic failure backoff and pause rules. Replaying the original request returns `PrepareOutcome::Reconciled`; only the next freshly admitted retry ordinal for the same endpoint can dispatch after the backoff. A reconciled request rejects later transport completions, changed termination evidence conflicts, and one ended invocation cannot settle a second request.

Current source and disclosure permissions are checked before reconciliation diagnostics. Stronger retained labels remain effective on replay and retries. Recovery verifies termination CAS evidence, causal references and before/after checkpoints, then independently reproduces the governor transition. Supplied record-time evidence must follow every retained context head before source mutations write any CAS bytes.

`tests/harvest_recovery.rs` supplies seven synthetic integration cases using the real governor, CAS and ledger for crash/restart recovery, malformed responses, spent-token retention, retry backoff, invocation reuse, current rights and retained labels, evidence conflict/corruption and global record-time preflight. These authored tests do not establish live HTTP behavior or an executed Rust/gate result.

## Durable extracted filings (partial BD-026/035/051/055)

Under `m0`, `ServiceNode::admit_extracted_filing` connects an actual
`AdmittedExtraction` and its `FilingAct` to CAS and `CELL-FIL`. It requires the
authenticated Harvester owner, FilingWrite capability, exact decider scope,
current trusted disclosure context, original successful raw capture, and a
separately retained availability witness. The raw SHA-256, source receipt,
extractor provenance, immutable fact and act identities, and explicit issuer
or parser predecessors must agree before any write. A captured response never
supplies a missing publication or decider-availability time.

The owner retains canonical fact and act archives plus a `filing.admitted`
authority event with exact causal references and authenticated whole-record
disclosure headers. Current permissions for both captures and both intrinsic
records are checked before CAS reads; restored records must match their
headers. Complete archive persistence additionally requires Artifact rights.
Fresh writes observe the trusted record clock once after authorization,
validation and idempotency lookup. Exact retries reuse the retained receipt
and can succeed with an unavailable new clock. Projection and anchor
reconciliation use actual committed evidence.

`ServiceNode::read_admitted_filing` resolves a retained anchor itself and
reconstructs the typed `FilingHistory` from verified authority and CAS evidence.
Operational eligibility requires the entire supported record-time interval
and every transitive causal dependency to precede or equal the decision cut.
An uncertain predecessor therefore cannot become knowable through a more
precisely timed successor. Issuer amendments and parser re-extractions remain
separate chains. HistoricalPublic is explicitly labelled reconstruction;
unknown availability, unordered amendments, missing vintage policy and
AsUsedBy without an admitted Order input manifest remain refusals.

Legacy `filing.fact` rows retain their existing behavior and never become
typed filing evidence. These methods are owner APIs; loading trusted policy,
qualifying external issuer/publication evidence and adding a live transport
command remain separate work. Current recovery conservatively requires rights
to every typed record in the requested decision scope and cut, so an unrelated
restricted record can hide another cell in that scope.

`tests/filing_store.rs` exercises the real XBRL decoder, extraction mapper,
governed source capture, CAS, ledger and typed selection across restart. It
covers old cuts, issuer amendments, parser corrections, absent publication
proof, denied scopes and sources, exact retries, unavailable fresh clocks,
private archive diagnostics and transitive clock uncertainty. Source policies
and issuer acts are synthetic fixtures; the tests require execution through
the repository's prescribed Rust runner.

### Typed filing RPCs and operational forecast inputs

The owner installs `FilingReadConfig` with the unit registry, current disclosure
policy, and a `FilingReader` for each permitted principal. Each reader names the
original `FilingDecisionScope`, purpose and internal typed-value use. RPC
arguments cannot appoint that decider, policy or source grant. Configuration
must be installed again after reopening; an installed policy cannot roll back
or change content within its epoch. Every read observes the current owner
clock independently of its historical knowledge cut.

`filing.get` resolves canonical content-addressed `ff_` identities from the
existing `filing.admitted` authority. It preserves exact values, raw tokens,
accuracy declarations, nil/text/date variants, issuer vintage, storage sequence,
physical source coordinates and mapping provenance. Fact, act, admission, raw
capture and availability-witness CAS identities are explicit. An exact archived
read does not claim that the record was the operationally selected vintage.
Missing, hidden and wrong-vintage targets cannot disclose sensitive CAS
diagnostics. Oversized views refuse as a whole. Legacy scalar ingestion reserves
the canonical extracted-ID namespace and retains its separate row format.

Source-backed `forecast.register` inputs additionally pass the actual
`FilingHistory` operational selection at the original input anchor, using
`LatestAsKnownAt` and the requested immutable identity. Unknown availability,
future admissions and superseded inputs cannot become operational inputs by
advancing the current disclosure clock. The commitment includes the selected
archives, raw and availability evidence, selection digest and material source
and revision commitments. These digests include proof identities as well as
CAS roots; they are not all object addresses.

Registration replay, `forecast.show`, `explain.id`, resolution and correction
recheck that complete selection under current source rights before exposing
private history or cached outcomes. An older forecast cut where the commitment
did not exist returns absence before inspecting its later inputs. Existing
conservative full-scope history disclosure remains in force. The synthetic RPC
integration tests cover restart, frozen cuts, revision selection, availability
uncertainty and current revocation; external timestamp authentication and
independent source qualification remain separate requirements.

### Atomic captured-instance admission

`ServiceNode::admit_captured_xbrl` requires the authenticated Harvester and
FilingWrite capabilities, Harvester process, original decider scope, opaque
retained `CapturedBytes`, pinned taxonomy and concept map, actual FilingAct and
explicit `FilingAvailabilityEvidence`. It parses and validates every observed
mapping cell before writing, then appends one canonical CELL-FIL sequence with
the existing admitted-filing rows and a bounded `filing.admitted.batch`
manifest. History admissions use their actual distinct delta ordinals. Blank
and nil observations and absent/uncollected coverage remain explicit.

Current permissions for the actual raw SHA-256 can enter only through the
retained source-owner material handoff and policy fence. Original captures,
availability witnesses and all inherited restrictions remain bound. Fresh
permission audits preserve semantic request identity while their complete
audit evidence stays in the durable record. A changed source, interpretation
or observed set conflicts with the existing whole-batch key. Exact retries
return the original receipts across restart.

The complete manifest, restored archives, history update and encoded ledger
frame are validated before CAS publication. Recovery verifies the complete
atomic bundle before rebuilding history. Existing single-fact record bytes
and selection semantics remain compatible; bulk ingestion supplies neither
publication qualification nor a claim of complete form coverage. The synthetic
batch tests cover restart, exact values and missing states, partial-failure
refusal, material-policy replay, authentication and backwards record time.

### Source-derived Page 700 computation

The authenticated `tariff.cos` compute handler consumes an owner-installed
`Page700InputSet` from the current filing read configuration. The owner supplies
the admitted seven-cell rules and exact canonical filing identifiers; RPC
callers select CID, year, rules version and a retained cut, with an explicit
`latest-at-cut` vintage policy. Input rows are pinned to that exact anchor,
CELL-FIL sequence and decision time. The service does not rebase a mapping or
accept caller-supplied amounts, filing records or source permissions.

One current owner-clock observation and disclosure context cover the complete
read. Mapping, blank-rule and internal restrictions precede source reads and
semantic diagnostics. Each configured identifier must yield the actual winning
operational filing selection at the frozen cut. Hidden or unavailable inputs
produce a generic refusal; a genuinely omitted component reaches the existing
COS engine's typed incomplete result only after disclosure succeeds.

The handler uses the shared `fpline_cos::cos` implementation and returns all
seven underlying filing views, exact signed USD components and residual, and
the full source and rule commitments. Results stay screen-only with no implied
production or row-oracle qualification. Computation performs no CAS or ledger
writes and creates no durable COS authority. Current owner configuration must
be installed again after restart, so an archived calculation cannot restore a
revoked permission.

### Filing material permissions after acquisition

`ServiceNode::admit_captured_filing` additionally accepts a `FilingMaterial`
containing opaque governed source and witness captures. Each capture must name
the exact raw handle and original completion in the write. When acquisition
used a prospective artifact identity, the owner must first use `read_material`
under explicit permission for the actual response SHA-256. The version-two
filing event retains both material audits, their original and actual source
restrictions, and the exact durable policy references alongside dispatch and
completion references. Current disclosure rights are checked independently
before any CAS diagnostic. Structural source verification streams and hashes
the raw object without collecting another complete payload.

The event cannot be recorded before its material permission check. Fresh
filing writes also reject a clock before the trusted current viewer time and
recheck rights at the actual record observation before creating CAS objects.
An expired grant therefore cannot authorize a write merely because validation
began earlier. These checks leave exact replay free of a new clock observation.

Version-one events preserve their original canonical bytes, input identities
and replay behavior. The material-aware API does not relabel an old admission
or upgrade its idempotency key in place. Added regressions cover unknown
response bytes, material-policy causal references, restart, hidden corrupt
policy evidence, mismatched source handoffs, legacy-key conflicts and grant
expiry between validation and the record clock. Source-owner qualification of
publication and delivery evidence remains separate from byte-specific rights.

Operational filing recovery also honors an earlier explicit `LatestAsKnownAt`
policy time inside a later query cut. Neither later record admissions nor their
CAS diagnostics enter that earlier information set, even when their declared
source availability predates it. A retained-cut/restart regression covers this
separate clock boundary.

## Durable weekly natural-gas storage history

Under `m0`, `ServiceNode::admit_wngsr` parses the exact accepted governed
`eia.bulk` capture from `https://ir.eia.gov/ngs/wngsr.csv` and commits a bounded
`eia.wngsr.admitted` event in CELL-FIL. It requires the authenticated Harvester
service, FilingWrite capability and original decider scope. The owner separately
supplies retained publication, issuer-order and delivery witnesses for those
exact bytes. The service supplies the actual sequence, record-time evidence and
whole anchor; callers cannot substitute parsed values or authority coordinates.

All four inputs preserve their original captures, actual-byte material audits,
current restrictions and causal policy references. Current typed and FreeText
permissions precede source, parser and CAS diagnostics. Fresh writes recheck
rights at the actual record clock. A failed or earlier clock causes no admitted
write; exact replay needs no new clock. Raw evidence remains retained when a
schema change refuses the candidate as a whole.

`read_wngsr_at` resolves a real retained anchor and rebuilds exact snapshots
from their source bytes. It supports `FirstRetained` and `LatestAsKnownAt`,
retains older weeks across rolling reports, preserves explicitly unavailable
values and refuses conflicting bytes at the same issuer order. The eligible
information set includes every supported causal record interval, the source
publication and original-decider delivery evidence. A newer anchor cannot
backdate a later admission. Retrieval, the CSV's civil release display and
service clocks never supply missing publication or delivery evidence.

`read_wngsr_changes_at` uses the same authenticated retained-anchor recovery
to return the publisher's explicit current-week net changes as a separate
guarded quantity. It preserves corrections to the original report, both
printed week boundaries, source locators, admission and first-retained evidence.
Rolling previous-week stocks and implied flow cannot substitute for a reported
change. Missing and annotated latest changes remain visible as such. The read
rechecks current material and text rights, retains every original causal bound,
and replays from the same durable captures after restart. It supplies the source
handoff for BD-324, not a prospective forecast or authenticated disclosure proof.

The existing 1 MiB source, 64 MiB history and 4,096-capture bounds apply before
admission. Recovery checks exact parser/snapshot identities and bounded event
CAS size. Fourteen synthetic integration regressions exercise the real parser,
source admission, CAS, ledger, restart, revisions, frozen cuts, clock uncertainty,
material permission revocation, schema drift, authentication and the separate
weekly-change handoff. They are
written but have not been executed in this environment. Source-owner evidence
qualification, automatic collection and freshness gates remain separate work.

## Durable source-bound Page 700 calculations

Under `m0`, `admit_page700_mapping` freezes seven Page 700 roles against an
actual governed ConceptMap capture and immutable admitted filing seeds. The
service verifies each seed's retained extraction rule, mapping SHA-256,
monetary column, physical concept/context and reporting convention. Seeds
supply identities and cells; subsequent calculations select actual values
from the retained filing authority. No request supplies a copied amount or
an invented admission sequence. Both single-fact and whole-instance atomic
filing admissions are supported.

`compute_page700_cos` resolves a retained anchor and explicit vintage policy,
checks every source and policy dependency at the effective knowledge time,
then uses the existing typed COS calculation. Its view preserves signed
components, exact USD minor units, the filed total, residual, source facts and
selection commitments. An earlier `LatestAsKnownAt` time also limits record
and capture eligibility. Missing or nil components remain structured 270
refusals; this profile has no blank-to-zero rule.

`record_page700_cos` requires exact Artifact permission for the complete
computed archive from every inherited source. Its authenticated owner writes
a bounded canonical archive and `cos.page700.result` receipt to CELL-SCR with
all material references. Fresh writes recheck grants at the actual record
clock. `read_page700_cos` and same-key replay reconstruct the original frozen
input cut and verify the entire archive after restart; later amendments cannot
rewrite a retained result. Guards for the full filing scope, mapping, original
captures and material handoffs precede CAS diagnostics.

The result remains internal and screen-only with production and row-oracle
qualification explicitly unevaluated. Retained legal RateBasis authority for
RevCOS is still required separately. These owner methods complement the
existing `tariff.cos` RPC; this change does not invent a deployment policy
loader or a source qualification. Ten synthetic integration regressions cover
signed totals, revisions, atomic extraction, missing values, mapping-role and
column mismatches, old cuts, uncertainty, exact archive grants, restart,
authentication and revocation. Rust execution is pending the required runner.

## Finite governed HTTPS execution

Under `m0`, `run_harvest_attempt` connects an authenticated Shadow or Live
harvester service owner to the existing source admissions and durable request
governor. It accepts only admitted public keyless GET requests within an
owner-approved HTTPS origin and client profile. A trusted policy resolver holds
its update lock across the current policy check, durable budget reservation and
actual dispatch. The service observes and supplies the record clocks.

The Linux transport pins a supported canonical curl executable by SHA-256,
BLAKE3, exact version and invocation profile. It retains the opened executable
inode through probing and execution so path replacement cannot substitute a
different executable. The probe exercises the actual options without a URL and
occurs before a fresh reservation. Commands clear ambient environment and
configuration, disable redirects and retries, request identity encoding, and
use explicit connection, overall, body and header bounds. The owner retains
every spawned process until its actual exit and bounded pipes are observed;
timeout alone never proves termination or refunds a spent request.

After a confirmed exit, a bounded `harvest.transport.execution` CELL-SRC record
binds the reservation, request and profile digests, real process identity and
termination, record clocks, output counts and hashes, transfer status, and known
cooldown. It retains no response body or raw headers. Response admission then
uses the existing capture store, including conditional 304 handling. Current
policy is resolved again at completion. Revocation still allows the owner to
account for its real attempt while hiding the resulting receipt and data.

Repeated or restarted attempts never launch another client, including a
version probe. A retained terminal execution can reconcile a spent pending
reservation only after a completely parsed response establishes its cooldown.
Malformed, truncated or overflowing headers leave termination accounting
conservative and the reservation pending. A clock outage after a known exit
keeps the same owned result for a later completion attempt. Original capture
labels and source grants across the complete recovered history are checked
from bounded ledger metadata before any source, event or execution CAS read.

The regression suite uses real curl subprocesses and bounded local HTTP
servers in test builds to exercise framing, limits, conditional requests,
restart, crash recovery, revocation, clocks and process ownership. It is not a
live-source or TLS qualification, and it has not been run in this environment.
This owner API supplies no deployment policy loader, automatic scheduler,
credentialed transport, native dependency attestation or publication evidence.

### Durable Page 700 mappings through tariff.cos

A service host that installs current filing policy can install `Page700MappingSelector` entries with `FilingReadConfig::with_page700_mappings`. Each entry names an actual mapping admission in `CELL-FIL`, its original decision scope, company, year and sender taint. It carries no monetary operand or replacement filing identity. Configuration rejects duplicate routing keys and overlap with the existing cut-specific `Page700InputSet` profile.

`tariff.cos` keeps its existing company/year/rules/anchor/vintage arguments. For a durable selector it calls the same verified source-bound preparation as `compute_page700_cos`, using the retained anchor's actual head and recorded decision time. The captured ConceptMap and admitted extraction provenance establish respondent and year; routing coordinates cannot relabel another company's result or expose its incomplete-component diagnostic. Later issuer amendments are selected at the new cut without installing new fact IDs. Old cuts remain reproducible.

The current reader, disclosure policy and owner clock are resolved once for the entire request. Mapping/source grants and sender taint protect values and missing-component diagnostics. Revocation applies to old cuts and after restart; the owner must reinstall current configuration when reopening. Advancing disclosure time cannot backdate a mapping whose supported record-time interval extends beyond the selected cut.

Successful replies retain exact component/source views and add `mapping_admission` (context, sequence and batch digest), `calculation_id`, `calculation_archive_digest`, and `result_recorded: false`. The archive digest matches the canonical body commitment returned by the durable owner API. This read performs no result append or CAS write; a digest is not a persisted receipt or an Artifact grant. Output stays internal and screen-only, with no production or row-oracle qualification. Wire arguments cannot supply mappings, source rights, amounts, sender taint or fact-ID overrides. The stock binary still requires an owner integration to install current filing policy and selectors; this path does not load them automatically from disk or trust request JSON.

`tests/filing_cos.rs` exercises the real decoder, governed material captures, mapping admission and RPC boundary on synthetic sources: exact signed arithmetic/provenance and archive agreement, partial amendments, old-cut/restart behavior, current denial before damaged evidence, routing mismatches with real nil components, authentication/configuration restrictions, supported-clock cuts and missing parser interpretations. Rust execution remains subject to the prescribed runner.

### Bounded, authorized anchor.diff pages

`anchor.diff` requires `PublicRead` or `OperatorRead`, a canonical retained `from`, and accepts an optional `to` (default `latest`), exact `subject`/`kind` filters, `limit` from 1 through 100 (default 100), and an opaque `cursor`. An omitted or latest target resolves once; a continuation keeps that exact target. Both cuts must still resolve to retained ledger heads in forward publication and context-head order. Stale or reversed cuts return refusal 561/exit 6 with an eligible refresh action.

The response echoes `from_anchor`/`to_anchor` and lane-scoped `from_cut`/`to_cut`. All ten context heads are keyed opaque commitments, including genesis commitments for absent contexts. Delta rows expose context, subject, kind and a keyed `record_ref` over the complete retained batch and delta ordinal. Raw sequence numbers and batch IDs are not returned. Epoch rows expose `registry_epoch`, `schema_epoch` or `policy_epoch` as their subject, `epoch` as their kind, and the recorded old/new epochs.

Entries are ordered by context, batch and delta, followed by recorded epoch transitions in publication order. Combining adjacent intervals requires canonical normalization of these identities and ordering, rather than raw concatenation of page arrays. `delta_count` counts the current page; `seen_delta_count` and `counts` are cumulative visible-only values and become complete totals only at `complete: true`. Hidden records cannot consume a visible page limit or produce an empty incomplete page. A screen or packet subject is included only when the caller can read the original artifact under current permissions.

Each page is bounded to 100 rows, 512 KiB of encoded entries, a 64 KiB cumulative count dictionary, and a 900 KiB complete envelope. Oversized rows or summaries refuse with code 201 instead of truncating. Continuations bind the exact cuts and digests, world, principal, role set, policy epoch, filters and ordering. Page size may change. The daemon retains at most 256 non-consuming continuation positions; restart, eviction or a changed scope returns refusal 305 and requires a fresh query. Typed continuation actions carry the actual ops route and exact cursor binding.

The implementation reads the authoritative suffix without rebuilding projections. Without a lane index, scanning hidden records can exceed a fixed-work budget; response-size limits do not establish a latency SLO or GATE-DIFF qualification. No bead closure or runtime test result is implied by this implementation.

## Owner filing deployment startup (BD-046 / BD-017 / BD-074)

The standalone `m0` daemon accepts `--filing-config <owner-json>`. It loads a
bounded, explicitly versioned owner bundle before opening service state, then
installs it under the ledger's process lock before issuing credentials or serving
the Unix socket. The bundle chooses the deployment world, canonical physical
bases and explicit unit assignments, complete current disclosure policy,
authenticated reader bindings, and references to admitted Page 700 mappings.
Version 2 additionally requires `return_mappings` for durable complete annual
return-population selectors; version 1 retains its existing fields and exact
authorization fingerprint. Both versions use the same owner-file startup path.
The full schema and a deny-all starting fixture are documented in
[`docs/filing-deployment-config.md`](../../docs/filing-deployment-config.md).

Configuration is owner input, not a wire authority claim. Unknown fields,
duplicate identities, foreign worlds, zero evidence digests, invalid intervals,
ambiguous unit bindings and incompatible selectors refuse. There are no defaults
for grants or readers and no caller-supplied clock. Grant expiry and revocation
remain current even when a filing read or calculation uses a retained old cut.
Loading a bundle admits no source, filing, mapping, calculated amount or
qualification evidence. The harvester role does not accept this read-only
deployment flag.

The owner file must be a bounded regular file owned by the service user without
group/other write access. Final symlinks refuse. Resolved directory ancestry must
be owner/root-controlled; root-owned sticky temporary directories are allowed.
The loader verifies the opened inode and a stable metadata snapshot across the
bounded read, and errors never echo configuration content.

A private durable owner fence binds the world, policy epoch and typed policy
digest, complete reader/selector authorization fingerprint, bases epoch and
canonical bases digest, and explicit-unit registry fingerprint. Policy and
registry floors advance independently. At the same policy epoch, changes to
readers or selectors refuse even when the typed disclosure policy is unchanged;
at the same bases epoch, changes to unit assignments refuse even when the bases
artifact is unchanged. The configured policy epoch is installed into session
issuance in constant time before any credential exists. Prior credentials cannot
reappear after a policy advance when the same deployment secret is reused.

Every configured restart requires its explicit bundle. A corrupt or unreadable
fence, a missing fence in an existing configuration directory, a rollback or
same-epoch change refuses before any credential or socket is created. Identical
retries re-establish file and directory flushes. A failed initial installation
that leaves an incomplete fence requires reviewed owner recovery; it is never
interpreted as permission to forget policy history.

Regression coverage is defined in `tests/filing_config.rs` and
`tests/filing_config_io.rs`: complete policy and basis decoding, real retained
filing reads under expiry/revocation, authorization fingerprints, secure file
loading, independent restart floors, incomplete fence recovery refusal, fixed-
secret credential invalidation, and actual binary startup/restart boundaries.
These fixtures are synthetic and carry no source or persistence qualification.

## Source-derived gas cross-schedule screens (BD-084 / BD-092)

`ratebase.screen` and `ratebase.screen.register` route
`cross-schedule-fuel` / `cross_schedule_fuel` to the shared typed fuel engine.
The request names a CID, year, retained anchor and explicit `latest-at-cut`
vintage. The owner installs `CrossScheduleInput` through
`FilingReadConfig::with_cross_schedule_inputs`; mapping and tolerance documents
and any additional explanatory evidence must be genuine retained captures.
Every declared operand is an unresolved filing selector. Actual operational
selections are reconstructed from the retained filing authority at each read.

The route supports station fuel against Page 520, annual values against direct
or compatible YTD-derived quarters, and the Page 518 reported peak diagnostic.
It preserves raw and adjusted sums, cited subtotals, exact rationals, selected
fact IDs, extraction provenance and comparison-level dispositions. An annual
remainder used as Q4 remains unsupported as independent evidence. The peak
diagnostic retains its fixed 365-day divisor and unsupported physical-capacity
inference. A case with governed CER gas captures can compare its three-year
reported daily energy panel with the filing receipts. A case without a matched
series returns `no_matched_series`.

To check freshness for a decision, install the SourceCard registry TOML with
`FuelCerInput::with_decision_catalog` or the CER declaration's
`decision_catalog` string. At the requested anchor the service verifies the
registry against the last applicable CELL-SRC capture or policy fence. The
selected vintage must contain one reported energy value per day across all three
calendar years. The publisher time for the last material complete vintage drives
the SourceCard latency check. Stale data refuses 241 and a different registry
refuses 247. Successful screens and packets expose the historical catalog pin,
publication interval, latency and complete day count in
`cer_comparison.provenance.decision_slice`. Earlier declarations retain their
historical evidence format and carry no decision freshness result. No physical-cause or gate
qualification follows from reported arithmetic.

All captured material and complete filing-scope authorization precede source
reads. Missing required inputs refuse 270 with the available comparison
diagnostics. Hidden input scopes disclose no source details. Screen registration
and packet preparation reproject the original declaration and cut under current
rights and separately require whole-body Artifact permission. A changed owner
declaration cannot rewrite a recorded screen. Packet evidence retains every
declared system and comparison, with exact source-derived facts and dispositions.
New gas fuel and Keystone registrations retain their canonical owner declaration
in the same CELL-SCR batch. Packet and screen reads recover that declaration
at the original cut and recheck current reader and artifact permissions. Older
registrations require the matching declaration in the installed configuration. Standalone deployment
file schemas `/1` and `/2` do not yet carry these declarations.

## Source-derived return intervals and evidence packets (BD-085)

`ratebase.screen` with `recipe = ror_interval` resolves a trusted
`ReturnPopulationInput` from `FilingReadConfig::with_return_populations` for the
authenticated reader, CID, reporting year and exact retained anchor. It recovers
actual source-extracted FilingSelections at that cut and delegates to
`fpline_regscreen::ror_interval`; it no longer accepts caller-supplied monetary
operands or comparison medians. The caller must explicitly select
`vintage = latest-at-cut`. No mapping, construction card, concept-check receipt,
fact identity, current time or source permission is accepted as RPC authority.

The shared typed engine enforces the strict C1 rate-base floor above USD 50
million, required C1/C2/C3 construction rules, the minimum construction count,
documented optional constructions, exact signed rational arithmetic, and the
complete declared cohort. Missing members remain visible as unavailable
population coverage under authorized diagnostics. A rank request uses population
medians and tie ranges; an unavailable or inclusive median-spanning rank refuses
271 while retaining its authorized interval and construction evidence. The
response carries source facts and extraction provenance, concept receipts,
construction coefficients and effective periods, mapping/calculation/recipe
digests, eligibility, population counts and per-construction medians. Output
remains `screen-only`, with no concept or staff-comparability qualification
claimed by the service.

Current mapping, card, independent-check and filing source restrictions are
checked before filing CAS recovery and before incomplete-input diagnostics.
A recorded ROR screen or ratebase packet additionally requires explicit
`Artifact` permission for the exact complete body. The immutable body excludes
volatile current-policy metadata. A stored result, packet replay or packet
existence lookup reprojects the original retained calculation under current
rights before accessing its archived bytes. Source-backed packets retain the
actual whole-population filing evidence, including other respondents that
determine medians; legacy scalar filing rows cannot fill the evidence chain.

The existing independent write witness is checked before CAS publication. Key
scope and request/cut conflicts preserve 560/561 behavior; successful replay
does not append again. The new tests cover a newly assembled packet from an old
registered screen after a later issuer amendment and service restart, including
the exact old fact set and complete original typed values.

`tests/filing_ror.rs` exercises real synthetic captures, XBRL extraction and
filing admissions, strict floor and construction eligibility, declared-cohort
rank behavior, hidden damaged CAS, exact-body archive permissions, revocation,
replay, amendment, restart and key/head conflicts. General service persistence
tests use the existing PCT recipe rather than unsupported caller-amount ROR
fixtures. CLI/MCP discovery exposes the required selectors and no longer
advertises a caller comparison median.

### Durable return population admissions

`ror_store::encode_return_population` serializes the exact owner declaration as
a bounded canonical archive with its mapping fingerprint and payload checksum.
Every original scope, cut, card, coefficient, source pin, admission and concept
receipt survives decoding; typed constructors validate the restored declaration.
Missing or mismatched concept receipts remain unqualified inputs.

`ServiceNode::admit_return_population` accepts the actual governed capture of
that archive and captured evidence for every declared filing, card and
independent-review source. It verifies seed cells against retained filing
authority, guards the complete source set before opening any protected CAS
object, and appends one durable CELL-FIL event with its exact causal references.
The archive capture can follow its original seed filing cut. Duplicate keys
reconcile the original admission across restart; changed inputs refuse 560.

`FilingReadConfig::with_return_mappings` selects one complete admitted population
per original-decider scope and year. Each screen recovers that admission at its
retained cut; all dependencies and the actual admission must be available there.
The bound mapping uses actual committed admission evidence and conservative
availability while preserving original declarations as separate provenance.
Rebinding never changes card formulas, concept receipts or filing-source pins.
Later amendments outside the admitted pins require another declaration.

Durable results cite `mapping_admission`, the original declaration, archive and
card digests, original declaration cut, and effective mapping/calculation digests.
Their source references become dependencies of recorded screens and packets.
Archive replay resolves the originally committed population and its sender taint
under current rights even when the owner's current selector has changed.

The standalone `fpline.filing-deployment/2` JSON bundle requires a bounded
`return_mappings` array. Each selector binds a configured reader, reporting year,
exact admission `ContextRef` and sender taint. The daemon restores source-backed
return screens after restart with that bundle and retained authority; it needs
no in-memory population handoff. Schema migration and selector changes require
a policy epoch advance under the existing durable configuration fence.

`tests/filing_ror/deployment.rs` covers actual Daemon-role reopen and installation
before credentials, the complete three-filer cohort and exact original evidence,
repeat restart without domain writes, same-epoch selector substitution, policy
advance, old-credential invalidation and current source revocation. Configuration
tests cover strict selector shapes and preserved version-1 fingerprints.

Missing authority refuses 270. This implementation does not manufacture official
source mappings or claim completion of independent source, oracle or
comparability gates.

## Captured RM26-6 workpaper comparisons (BD-076 / BD-092)

`ratebase.known_answer` with `ka_id = KA-RB-01` and `oracle = nopr` or `final`
resolves five governed source captures installed for the authenticated reader's
original decision scope: workbook, coordinate map, extracted report, tolerance
and independently authored expectations. The request accepts only the review
and retained-anchor selectors. It cannot supply calculation operands, new pins,
source rights or a replacement original cut.

The resolver guards the entire source set under current typed-value and
free-text permissions before opening protected archives. It verifies source
hashes and actual capture/material references against both the original and
served anchors. The original cut's sequence identifies its CELL-SRC head;
the configured reader remains in CELL-FIL. Workpaper and oracle identity pins
are frozen outside the captured oracle bytes to avoid an anchor hash cycle,
and are never recomputed from the requested serving cut.

The existing ratebase engine checks exact CID populations, retained membership,
base-year weights and endpoint operands before numerical comparison. Complete
responses preserve located raw cells, exact rational ratios, type-7 percentiles,
the full-cohort median, annualization, unrounded residuals, display rounding,
captured-answer replay and percentile-population evidence. A failed authorized
comparison returns 270 with its diagnostics; missing or hidden evidence returns
no source diagnostics. Responses are bounded to 768 KiB before envelope metadata.

Embedded owners use `WorkpaperKnownAnswer` and
`FilingReadConfig::with_workpaper_inputs`. Standalone deployments serialize
`capture_handles()` in the `/9` configuration's `workpaper_inputs` rows.
The durable authorization fence includes all handles, both pins and the
original cut. Restart and later-anchor reads preserve the fixed identity while
rechecking current permissions. Successful replay writes no ledger or CAS data.

`conforms` describes the selected extracted-report comparison. Both
`known_answer_qualified` and `physical_workbook_verified` remain false. Physical
XLSX extraction verification, independent filing lineage, a BLS-vintage
cross-check and gate receipts require separate evidence. The complete owner
workflow and response fields are in
[`docs/source-workpaper-replay.md`](../../docs/source-workpaper-replay.md).

`tests/filing_workpaper.rs` defines real governed-capture integration regressions
with independently authored synthetic 196/156 and 195/155 panels. It covers
exact arithmetic and structural failures, rounded-display false positives,
percentile populations, historical replay, restart and current source denial.
These fixtures are not official workbook captures or qualification evidence.

## Captured annual notice multiplier comparisons (BD-078 / BD-092)

`ratebase.known_answer` with `ka_id = KA-RB-02` and omitted `stage` or
`stage = multipliers` requires `index_year` in
2017–2026. It compares owner-installed `NoticeInput` declarations for the
authenticated reader's original scope; optional `oracle` selects an exact
declaration ID. The request accepts retained-anchor selectors and no numeric,
legal-status, source-permission or precision overrides.

The service preflights the entire selected notice roster before any member
opens CAS. A hidden or unavailable required grant suppresses every case,
including counts and other cases' comparisons. Authorized reconstruction
failures remain typed rows; published-multiplier mismatches report computed
and published millionths without weakening the existing matched-factor
admission used by ceiling calculations.

Successful cases preserve all twelve months for each of the prior and recent
calendar years, exact monthly means, applied annual precision, source-owned
signed adjustment and derived offset, unrounded ratios and six-decimal
comparison. They retain selected legal facts, status witnesses, publisher
vintages, source hashes and distinct served CELL-FIL/CELL-REG/CELL-SRC cuts.
The original interpretation cut is explicitly owner-declared. Raw notice
clauses are returned through the envelope's top-level `untrusted` channel.

The July 2026 benchmark additionally checks WPUFD49207, adjustment `-11/2000`,
published one-decimal annual values `257.7` and `262.8`, and multiplier
`1.014290`. The B5 value `1.014222` remains a failed historical comparator.
Other supported years compare their selected captured notice basis.

The response's `comparison_scope` is `selected_notice_multipliers`. Selected
agreement does not establish the complete fourteen-version historical panel
or independently compared movement/PCT stage; roster completeness and all
stage/known-answer qualification flags remain false. Successful reads do not
append records or publish CAS objects. Responses are bounded to 768 KiB before
envelope metadata; a caller may select one declaration to reduce the case set.

Owners use `FilingReadConfig::with_notice_inputs` or embed canonical
`encode_notice_input` objects in standalone deployment schema `/10`. The full
authorization fingerprint binds these declarations across restart and requires
a policy epoch advance for changed selections. Earlier schema fingerprints
remain unchanged. The owner workflow and response fields are documented in
[`docs/source-notice-comparison.md`](../../docs/source-notice-comparison.md).

## Captured annual index comparisons (BD-078 / BD-079 / BD-092)

`ratebase.known_answer` with `ka_id = KA-RB-02`, `stage = movements` and an explicit `index_year`
compares the complete configured ceiling/PCT cohort for the authenticated
reader's scope and year with an independently retained oracle. Requests may
select its expected SHA-256 and a retained anchor; they cannot replace expected
values, source declarations or current source rights.

`IndexKnownAnswer::from_captured` binds the source handle, scope and year.
`FilingReadConfig::with_index_known_answers` requires one comparison per scope
and year. Standalone deployments use `/11`, retaining `/10` notice declarations, with `index_known_answers` rows
containing `reader`, `index_year` and `captures`. The durable authorization
fingerprint includes the complete handles and routing coordinates.

Current permissions for the oracle and all configured constituents are checked
before protected source data is opened. Exact declaration IDs and fingerprints
must match the captured roster before numeric comparison. The existing source
resolvers recover the actual selected notice and six-place factor, distinct
price roles, ceiling rounding bounds and signed exact PCT gap. Missing sources
or operands cannot shrink the cohort. A hidden input suppresses the whole
source-dependent response; an authorized numeric mismatch remains inspectable.

The response's `comparison_scope` is `declared_annual_cohort`. A correctly
reproduced breach or fully sourced tie can match independently expected results
without becoming a compliance decision. `known_answer_qualified` and
`full_historical_suite_verified` remain false. Reads do not write ledger or CAS
data. The owner workflow and oracle fields are documented in
[`docs/source-index-comparison.md`](../../docs/source-index-comparison.md).


## Clause-backed annual fuel capture (BD-124)

`tariff.capture.show` is a read-only, source-backed annual Dth attribution.
It accepts `term` (`fuel-lauf` or a returned term ID), optional `company_id`
and `year`, a retained `as_of` anchor and the same manifest-pinned paging
selectors as `prover.fuel.show`. RPC callers cannot supply prices, retention
rates, amounts, a mechanism, legal status or an owner share. OperatorRead is
checked before anchor lookup. Reads retain current disclosure policy even at
an older cut and never write authority or advance time.

With no installed clause interpretation, the exact reported retention surplus
remains entirely in the system column. A missing reported operand remains
absent. Negative LAUF stays signed, and `measurement_dominated` and
`physical_savings_claimed = false` remain explicit at row level for every class.
`capture_complete` describes the availability of the conserving value split;
it does not assert that a legal mechanism is known or qualified.

Owners install captured interpretation documents through
`FuelCaptureInput::from_captured` and `with_fuel_capture_inputs`, or deployment
schema `fpline.filing-deployment/15` with bounded `fuel_capture_inputs` rows
containing `reader` and `capture`. Existing deployment schemas remain supported.
The captured document schema is `fpline.fuel-capture/1`; each `terms` row pins
`term`, `filing_source_sha256`, `instrument`, `legal_fact`, `mechanism`,
`settlement_unix_secs` and a `rate` selector. The rate selector names
`source_sha256`, `clause_start`, `clause_end`, `start`, `end`, `unit`
(`fraction` or `percent`) and `determinant` (`receipts_16` or `deliveries_30`).
Those are byte ranges in an original captured legal source, not calculated
amounts. All interpretation and legal material rights must allow the explicit
`fuel_capture.clause` field, TypedValue and FreeText. Grants for unrelated
sources are not widened to FreeText.

For version-one and version-two documents, the selected operative Clause must cover the complete reporting year, match
its original source digest and clause text digest, and be known by the retained
cut. The resolver extracts an exact bounded decimal rate from that source and
multiplies it by the actual Page 520 determinant. It separately exposes the
reported surplus and tariff-derived surplus in `capture_basis`. The inherited
`derived` tariff fields describe that same calculation; an annual tracker
delta is not asserted to be an account balance without opening and posted
true-up evidence. Both fuel views compute one shared retention ledger, including
its captured/classified annual population counts. `filing_cut_unix_secs` pins
the original filing cohort; `cut_unix_secs` is the later decision cut at which
the clause and any tracker account were available. The later decision never
reselects the frozen Page 520 cohort.

`fpline.fuel-capture/2` keeps those seven term fields and adds `tracker` to each
row. It is null for fixed retention and may be null for a tracker without
account evidence. An account object has exactly `opening` and `settled_credits`.
Each is either null or a selector with `fact_id`, `source_sha256` and
`system_axis` (the two-element `[namespace, local_name]` QName). Selectors carry
no amounts. They refer to original, independently admitted FilingFacts in the
same reader's governed filing scope. The deployment schema and API handle do
not change, and version-one interpretation documents remain readable.

The opening fact must be an instant exactly at the selected annual period's
start; the aggregate separately settled credit must cover exactly that annual
duration. Each must match the CID, the single canonical system member, the
declared system axis, original source hash and complete energy BasisRow.
Station, service, zone and partial-year scopes do not stand in for the annual
account. An XBRL date-only opening instant such as `2024-12-31` normalizes to
`2025-01-01` under the retained filing's period convention. No account operand
may reuse another Page 520 or retention operand.

Each operand must win both the historical-public and operational FilingHistory
queries at the retained decision cut, with its exact parser and fact identity.
A public document which was unavailable to the original decider is insufficient.
`tracker_sources` retains the original fact, filing, source, issuer vintage,
period, byte coordinate, basis, parser, both selection digests and admission
witness. This evidence enters the tariff witness and capture identity.

The shared ledger computes `B_close = B_open + retained - actual - credits`,
where a positive balance is over-recovery owed to shippers. Signed opening
balances and settlement reversals are preserved. An absent selector stays
absent; a selected nil fact keeps its source evidence with an absent amount;
an independently filed zero remains zero. Either missing amount withholds the
closing balance without discarding the current-period comparison. An explicitly
negative percentage in an operative tracker clause represents an in-kind
credit; fixed-retention declarations cannot use it. No percentage is inferred
from an observed account balance.

`fpline.fuel-capture/3` resolves rate changes and explicitly declared tariff
zones from original source-selected quantities. Each term has exactly `term`,
`filing_source_sha256`, `instrument`, `mechanism`, `settlement_unix_secs`,
`tracker` and `slices`. The account selector keeps the version-two shape. A
nonempty `slices` array contains at most 1,024 entries across at most 256 zones;
each entry has exactly `id`, `start_unix_secs`, `end_unix_secs`, `legal_fact`,
`rate`, `determinant` and `zone`. Its rate selector keeps the original source
hash, clause and numeric byte ranges and unit, without the annual determinant
name. Its determinant is null or a selector with `fact_id`, `source_sha256`
and `system_axis`. Its zone is null for the whole system, or an object with
`axis` and `member` expanded QNames (`[namespace, local_name]`).

The retained declaration supplies the complete disjoint zone roster represented
by the annual sum; `coverage_basis = source_owner_declared_scope` makes this
boundary explicit. Whole-system and zonal quantities cannot be mixed, and
zonal entries must share one axis distinct from the system axis. Every declared
zone must cover the annual period exactly once, with no gaps or overlaps. Each
slice must lie inside one selected operative legal segment, pin that segment's
fact and original clause bytes, and match a directly filed duration quantity
for the exact CID, system and optional zone. Both public and operational
histories must select the pinned fact at the retained decision cut. A fact
cannot be consumed by multiple slices. A null determinant remains absent;
a selected nil keeps its provenance and absent amount. Annual throughput is
never prorated or substituted for an unavailable slice quantity.

Both fuel endpoints sum exact rate-times-quantity values across these slices.
Annual fuel and signed LAUF remain aggregate observed operands. The result's
`tariff_evidence.slices` records every original rate span, quantity coordinate,
parser, energy basis, source hash, admission witness and selection digest,
including the declared zone roster. Singular `legal_fact` and `source_sha256`
fields are null for this composite evidence. The full schedule and tracker
operands enter the version-three tariff witness and capture identity. Composite
capture uses `fpline.capture.attribution.v2`, retaining all clause citations in
`clause_coverage`; it does not present a first clause as annual authority.
Incomplete quantities preserve the classified clause and reported comparison
but withhold tariff totals and capture attribution.

The service resolves homogeneous `fixed_retention` and `tracker_with_true_up`
declarations, including source-selected time slices and zones. Mixed mechanisms
require separate source attribution. A tracker needs a declared settlement time;
for a composite schedule it cannot precede the end of the annual period;
its principal is allocated to holders, while monetary timing interest is not
evaluated by this Dth endpoint. Next-period forecasts, filed true-up preparation,
physical savings attribution and billing
authorization require separate source and effect paths. The pure tariff kernel also supports COS, contract and
pass-through classes; these require separate source adapters before use here.
`mechanism_qualified`, `tariff_recovery_verified` and
`timing_interest_evaluated` remain false.

## Retained-versus-used candidate (BD-121 / BD-131)

Both `prover.fuel.show` and `tariff.capture.show` expose a separate `retained_used`
report with schema `fpline.retained-used-candidate/1`. It derives cases from the
complete admitted filing population, independently of the broad retention sum,
exception list and sign of receipts. CID, year, exact-term selection and paging
limit displayed cases without changing the complete or annual denominators.

Comparison form is a separate admitted input. `fpline.fuel-capture/4` terms have
exactly eight fields: `term`, `filing_source_sha256`, `instrument`, `mechanism`,
`settlement_unix_secs`, `tracker`, `comparison_form` and `basis`. The form is
`"combined"` or null; other forms are not currently supported. An annual basis
has exactly `kind: "annual"`, `legal_fact` and `rate`, using the existing annual
rate selector. A sliced basis has exactly `kind: "slices"` and `slices`, using
the version-three schedule. An explicit form enters the retained tariff witness
and capture identity, and appears in the source evidence. Earlier manifests
keep their existing capture behavior but do not supply a comparison form.

For an explicitly admitted combined clause, the filed identity is
`retained_for_fuel - (fuel_used + signed LAUF)`. It never adds the retained-LAUF
element or substitutes that element for retained-for-fuel. Missing or nil
required operands withhold the identity. Retention filed under the other element
has its own unsupported cause and separately labelled reported diagnostic.
A missing clause or non-in-kind clause has an unresolved component and its
typed unsupported cause; an absent or unsupported comparison form remains
unclassified, without a numerical identity.

Exact equality is `accounted{foots}`. A feasible fixed-retention case with a
missing tariff determinant is `accounted{fixed_retention}` while its separate
tariff-consistency leg is `unsupported{missing_basis}`. When that leg has its
operands, it exposes both the signed and absolute difference between filed
retention and the rate-times-quantity total, without guessing a registered
tolerance. A nonzero tracker case is `accounted{tracker_item}` only with the
original filed true-up coverage described below. A posted credit or settlement
date does not establish that coverage. Cases lacking it remain feasible and
covered while classification is pending.

Population counts distinguish feasibility from classification:
`complete = covered + unsupported + unresolved_form`, and on this implemented
path `covered = accounted + pending_classification`. `unclassified` includes
both pending classifications and unresolved forms; `filed_comparison_feasible`
equals covered. Filers are distinct CIDs, while complete counts source-scope
cases. Source operands, original fact identities, locators and the complete
tariff evidence remain attached to each displayed case. The original broad
fuel ledger and E104 calculation keep their separate definitions.

This is the candidate calculation, not the independent BD-792 census or a
KA-MEAS-05 stage result. `independent_census` is null, `stage_witness` is withheld,
and `known_answer_qualified` and `physical_attribution` remain false. Separate
fuel/LAUF percentages, registered tariff-consistency tolerances,
documentary exception causes and independent census reconciliation
require their own source-backed inputs. No missing prerequisite is turned into
a cleaning hazard, issuer discrepancy or qualified pass.

## Source-backed tracker projections and filed true-up coverage

`fpline.fuel-capture/5` extends the version-four term with exactly two mandatory
nullable fields: `tracker_projection` and `true_up_coverage` (ten fields total).
Both nonnull extensions require `tracker_with_true_up`. They are independent:
a forecast projection does not establish an original filing, and a filed true-up
does not settle a balance or supply a forecast. Versions one through four retain
their existing shapes and interpretation. New output fields appear only when
their corresponding source input is present.

A `tracker_projection` has exactly eight fields: `start_unix_secs`,
`end_unix_secs`, `forecast_cost`, `forecast_determinant`, `policy`, `clause`,
`floor` and `cap`. The supported policy is
`"full_liquidation_without_interest"`: the complete prior closing balance is
liquidated in the immediately following annual period, without lag, smoothing,
interest or separately forecast settlement credits. The retained source owner
must explicitly interpret that rule from the original clause.

Each forecast is null or the existing three-field original FilingFact selector
(`fact_id`, `source_sha256`, `system_axis`). Both historical-public and
operational histories must select that pinned original at the actual decision
cut, with the exact CID, system, next-period support and admitted Dth basis.
Original publication must be no later than the projected period's start.
The next annual period preserves the original census's whole-minute civil offset
within its supported ±14-hour range; an implicit UTC calendar never replaces it.
A later reconstruction is labelled `prospective_at_decision: false`.

The projection `clause` has exactly `instrument`, `legal_fact`,
`source_sha256`, `clause_start` and `clause_end`. Its selected operative legal
record must cover the entire projected period. Original clause bytes must hash
to the admitted legal payload. A floor or cap is null or exactly `start`,
`end` and `unit` (`"fraction"` or `"percent"`) within those same original
bytes. Whole-token exact decimal parsing preserves signed values and source
precision. Bounds have no implicit ±100% limit; fixed-retention percentages
retain their separate existing fraction validation. Unknown policy variants,
supplied amounts and malformed or mismatched selectors refuse.

The resolver authenticates forecast and policy evidence before constructing
the annual ledger. The tariff witness commits those original selections.
After the ledger computes `tracker_balance_dth`, the service passes that
assessed closing balance once as the next opening to `fpline_tariff::tracker`.
The returned `tracker_projection` retains raw/applied rates, projected recovery,
residual carry, complete source selections and an immutable input-sensitive
digest. Missing opening or absent/nil forecast facts remain typed incomplete.
Rendering reads no further source material and introduces no digest cycle.
This calculation creates no filed percentage, issued true-up or billing effect.

A `true_up_coverage` has exactly eleven fields: `legal_fact`, `instrument`,
`service`, `period`, `covered_start_unix_secs`, `covered_end_unix_secs`,
`effective_start_unix_secs`, `effective_end_unix_secs`, `source_sha256`,
`clause_start` and `clause_end`. The service must match the current tariff
instrument, and the covered account interval must equal the complete admitted
annual census period. The separate legal-effective interval selects the original
true-up instrument; it never substitutes for the account dates. The declared
period token must match the legal record's actual `Retroactivity::TrueUp`.

The original true-up must be a `FilingAct` or `TariffRecord` issued by the case's
transporter, with a clause payload and a cut-bound status witness. `Filed` is
sufficient documentary filing evidence. Operative statuses, including remand
without vacatur, retain all review and refund conditions; vacated, suspended,
rejected, withdrawn, superseded or expired records do not establish coverage.
Original retained source bytes and the exact clause range must agree with both
the source digest and legal payload hash. Source-owner interpretation explicitly
owns the service relationship and covered dates.

Both read endpoints expose this evidence at
`tariff_evidence.true_up_coverage`, identically on ledger and candidate rows.
A valid proof changes a feasible nonzero combined tracker case to
`accounted{tracker_item}`. Exact equality remains `accounted{foots}`; missing
form or filed operands keep their existing dispositions. Coverage does not
change any reported amount, tracker balance, owner/holder attribution or
settlement state. Complete-population counts still precede all display filters.

All new sources remain inside the existing aggregate filing/legal disclosure
preflight. Current rights are rechecked before CAS access, including after
restart and when the request uses an older retained snapshot. The source-backed
regressions exercise original selections, malformed scope and timing, caps and
floors, missing evidence, refusal, repeatability and source-right revocation.
They require the prescribed Rust runner; their presence is not a runtime PASS,
independent census qualification or completion of the real prepare/effect,
BillingIssuer or TrackerFiler lifecycle.
