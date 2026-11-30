# Crate Contract: fpline-verbs

- Crate: fpline-verbs
- Layer: U
- Subsystem: Faceplate
- Target budget: 8 kLOC of production Rust
- First ship: M0
- Bead: BD-044 (fpl-bd-044-osi), partial
- Earliest consumers: BD-045 and BD-046

## Purpose

Provide the world-first idempotency key and stable submitted-request boundary,
with pure authorization-ordered retry decisions. A successful New decision
contains the predecessor condition the service must commit atomically.
This library neither claims a key nor appends authority, dispatches a handler,
authenticates a session, or grants release authority.

## Inputs

Allowed direct dependencies are fpline-registry and fpline-envelope only.
Inputs are an explicit family register, a trusted VerbRow, schema-normalized
arguments, typed submitted bindings, the authenticated active world and current
authorization, an immutable filing identity/slot cut, and an owner-supplied key
snapshot. A second authorization callback covers the original stored outcome
and its status reference under current disclosure policy.

FamilyRule constructors validate supplied rows; they do not authenticate them
or substitute for the production registry. The supplied normalized argument
object must have removed transport-only fields. Reserved origin fields have
one typed home in RequestBindings. A WorkflowOrigin is a resolved handoff from
the workflow owner; constructing it does not resolve or authorize a workflow.

## Outputs

Key retains the original canonical wire identity and a validated temporal
coordinate. CanonicalRequest hashes exact canonical submitted data through the
existing BLAKE3 boundary. RequestDigest cannot be confused with an effect digest.

admit returns New with an explicit expected predecessor, or AlreadyPrepared with
the original typed result and authorized status reference. Replay reports the
registered already_prepared tag and exit 0. Unauthorized, foreign-world,
scope-mismatch, conflicting and stale requests return typed errors without
performing a write. KeyRecord keeps its outcome private until both authorization
stages pass.

These are library interfaces. The CLI, daemon, NDJSON framing and dispatch remain
with BD-045/046; the envelope dependency supplies the common wire types.

## Invariants

The core WorldId parser remains the sole world grammar. Keys round-trip without
case folding, padding, alias resolution, implicit generation or date repair.
Seven temporal forms validate civil dates, leap years, month/quarter ranges and
ordered windows. No calendar or business-day interpretation is implied.

Every family is explicitly registered. Packet and forecast scopes accept a
canonical SYS slot or respondent identity; the pinned FilingRoster then enforces
exactly one current scope per respondent. A SYS filer cannot create another key
through a respondent fallback or alias. Absent or rebound identities fail before
key lookup. Namespace and original vintage are bound in the request.

Request identity binds world, verb, class, input schema, exact arguments, explicit
anchor, recipient, workflow origin, episode, decision point, cursor, filing
identity/vintage and named predecessor. Keys and server-selected anchors are
excluded. JSON object ordering and insignificant wire whitespace normalize;
numeric token equivalence and domain units remain the registered schema's job.
No decimal token passes through floating point.

Authorization precedes snapshot lookup and world/identity diagnostics.
Admin requires an interactive human. Reserved records refuse agents and MCP;
authorized services such as the gate runner and harvester remain eligible.
The authz owner validates the exact reserved principal and surface entitlement.
Current outcome/status authorization precedes comparison and replay, so revoked
disclosure rights cannot reveal either cached bytes or a changed-request conflict.
An unchanged authorized replay returns its original outcome after head movement.
A new successor must name the exact current predecessor and advance by one.

No fresh repair/reconcile probe is admitted from key ancestry alone: target
delivery and previous-probe eligibility require the effect lifecycle owner.
Existing unchanged authorized probe replays remain available. All Rust forbids
unsafe code. This pure slice has no runtime cancellation/crash/partition protocol;
the durable owner must test those failures and atomic predecessor transitions.

## Refusals

FPLINE-REF-201 NoClaimInDomain (exit 3): missing or rebound filing identity,
missing identity cut, or a noncanonical alternate scope for the respondent.
FPLINE-REF-305 WorldMismatch (exit 7): request/key/active world or served mode
disagrees. FPLINE-REF-309 MintSurface (exit 7): an interactive-only write arrives
from MCP, an agent or a noninteractive caller; reserved service records are
eligible only with the exact principal authorization. FPLINE-REF-560 KeyConflict
(exit 6): an authorized existing key has a different canonical request.
FPLINE-REF-561 StaleAnchor (exit 6): a fresh key lacks the required current
predecessor, skips a generation, or tries to recreate an existing lineage root.

Current authorization refusals are preserved as supplied by the owning authz
and confidentiality layers. Syntax, unregistered family, invalid normalized
request and missing lifecycle admission are typed usage diagnostics (exit 2),
not invented refusal codes. A mismatched stored key is a foundation diagnostic
(exit 5). Lookup failures preserve the owner's error. An error does not prove that a prior
write failed to commit.

## Determinism class

Exact. Canonical request object ordering, domain-separated BLAKE3 identity and
key decisions depend only on the explicit supplied values. There is no clock,
random seed, environment, filesystem or network input. Family and filing rows
use ordered collections; duplicate rows/scopes are rejected.

## Evidence class of outputs

Validated value contracts and candidate admission decisions, not Claims,
LegalFacts, issuer acts, authentication, qualified gates, durable receipts or
authorization tokens. A typed constructor never makes a supplied source trusted.
No output changes any hard-false flag or converts a planned capability into
operational authority.

## Validity domain

The current core world grammar, seven section 44.4 temporal coordinate forms,
registered family rules and explicit identity cuts. FERC respondent IDs use
C plus six decimal digits; PHMSA OPIDs are nonzero canonical decimal u32 values;
SEC CIKs retain ten digits with an explicit namespace. The identity owner must
resolve these syntactic identifiers and supply the admitted roster.

Key text is bounded by the envelope's 2048-byte limit. Components are at most
256 bytes. Canonical JSON respects the envelope byte/depth limits.
The key parser is more restrictive than the wire envelope: structurally valid
wire keys still need family, date and current identity admission here.

## Oracles

tests/key_admission.rs exercises actual library calls: all world/time forms,
invalid/leap dates, packet and FA scopes, alternate/rebound forecast identities,
canonical ordering and exact decimals, explicit-anchor/recipient/vintage/origin
conflicts, current disclosure revocation, authorize-before-lookup, original
outcome replay after head movement, exact predecessor comparison, forbidden
surfaces and fresh repair withholding. Fixtures are synthetic pure-library
inputs and are never represented as production authority or transport evidence.

Rust tests require the repository's rch execution path. No native test,
formatting, clippy or qualification result is asserted by this contract.

## Known gaps

BD-044 remains open. The production verbs/key-family catalogs, complete surface
generator, CLI parser/help, robot-docs, MCP definitions, TUI palette, typed
registry-generated continuations, handler/schema/example coverage and their
goldens/e2e evidence are not supplied by this slice. A row with synthetic
examples in a library test does not represent a shipped command.

The durable table, atomic compare-and-append, authenticated sessions and
dispatch belong to BD-046. The original outcome authorization callback must use
current policy; an unconditional approval outside a controlled test would not
satisfy the service contract. Effect lifecycle eligibility for fresh repair
probes, release, withdrawal and approval belongs to its owner. The pure key
decision never replaces those checks.

BD-281 owns shipped-binary replay evidence; BD-102 owns executed CLI examples.
Native validation and the registered cross-target qualification cut remain
outstanding. World examples in downstream prose do not override the core value
owner's parser.
