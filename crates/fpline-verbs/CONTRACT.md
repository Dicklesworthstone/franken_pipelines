# Crate Contract: fpline-verbs

- Crate: fpline-verbs
- Layer: U
- Subsystem: Faceplate
- Target budget: 8 kLOC of production Rust
- First ship: M0
- Bead: BD-044 (fpl-bd-044-osi), partial
- **Earliest consuming bead:** `BD-045` (`fpl-bd-045-q8j`)

## Purpose

Provide the world-first idempotency key and stable submitted-request boundary,
with pure authorization-ordered retry decisions. A successful New decision
contains the predecessor condition the service must commit atomically.
Generate a common input contract, CLI argument parser, robot-docs, MCP tool
definitions and TUI discovery data from admitted registry rows joined to the
consumer's installed handler handles. The surface API is reusable by BD-045/046
without inventing a shipped command catalog.
Generate typed eligible continuations and re-admit decoded actions against the
same catalog, input schemas, key-family rules and current caller policy.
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

`SurfaceCatalog<H>` accepts the existing validated verbs and refusals Registry
types, a CommandBinding for each verb, typed InputContracts, matching object-root
OutputSchemas, and the service's actual handler-handle map. A binding names one
installed handle; its presence does not prove that the handler implementation
or its authority path has been qualified. Output schema documents retain their
declared `$id`; their full interpretation remains with the schema owner.
Descriptions, argument units/bases and registry examples are trusted metadata,
not submitted domain text. Input contracts support strings, finite string enums,
booleans, exact JSON-number tokens, objects and arrays. Nested object/array
semantics and unit normalization remain the domain handler's responsibility.

`ContinuationSpec` supplies domain arguments, an optional pinned anchor, one
typed key binding and applicable origin metadata. `ContinuationContext` supplies
the authenticated world, mode, principal and surface, the schema owner's exact
input-schema identity and version, and the admitted key-family register. These
context fields must come from trusted service state, never from decoded action
JSON. Every generation and resolution call also requires a current-policy
callback over the registered verb and complete resolved invocation. That owner
checks scope, disclosure, filing identity and lifecycle eligibility as applicable.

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

The surface catalog emits deterministic canonical JSON for robot-docs (all,
verb, noun or cluster), grouped MCP tools and a TUI palette. One InputContract
produces the exposed JSON Schema and both CLI/JSON input checking. Help lists
registry examples, argument descriptions with units/bases, and registered refusal
definitions. `ParsedCommand` retains exact input values and resolves its installed
handler only against the same catalog digest. `render_argv` emits a lossless
argument vector without executing a shell. The generated MCP route can be passed
to the envelope owner's action authorization boundary as trusted routing data.
`validate_refusal` resolves only codes declared by that command.

`suggest_action` returns the existing envelope `Action` type, deriving its class,
route and `why` from the catalog. `resolve_action` rechecks a decoded or cached
action and returns a catalog-bound `ContinuationInvocation` with its exact key,
anchor and origin bindings. It does not invoke the handler. Supplied argument
copies of keys or metadata must agree exactly; supported shared options are
materialized before the current-policy callback sees the invocation. Keys retain
either their declared KeySpec or bound form on the wire, with the resolved key in
the command arguments. A refusal fix can use this same typed-action API; expansion
of the registry's dynamic fix-template bindings is still a separate owner task.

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

The surface join refuses missing or extra bindings, absent installed handlers,
missing input/output/refusal metadata, unknown vocabulary, overlapping command
prefixes or prepare family/stage routes, MCP-name collisions and an eighth tool
in a cluster. The plan's known administrative commands retain their class;
the ten reserved record names retain their class and explicit principal binding.
Administrative and reserved records have no MCP tool. Discovery alone grants
no principal entitlement, and TUI entries must still pass current policy.

Continuation resolution validates the action against the installed handler's
actual input contract, the independently selected schema version and the
catalog's MCP route. It checks full family, scope and temporal key syntax and
exact same-lineage g+1 predecessors when supplied. Foreign worlds or unserved
modes refuse with 305; admin, reserved records or wrong reserved principals on
ineligible surfaces refuse with 309. Wait and terminal dispositions never become
invocations. The callback is mandatory on each call and its refusal is preserved
unchanged. Structural checks read only supplied values and immutable registry
metadata; they precede policy and perform no key lookup or object read.

Origin metadata is retained even when it has no matching domain input property.
When a property exists, its argument value must be the same typed binding.
`workflow_ref` is admitted only for a binding that supports the common workflow
option. Decoded `why` text must equal the catalog's trusted description; a
substituted or stale description fails before the policy callback.
Continuation inputs, handoffs and diagnostics omit payloads from Debug output.
These handoffs are not durable grants: the consuming service rechecks current
policy and lifecycle witnesses at execution. Plain `render_argv` covers the
domain/shared options; BD-045 must additionally carry `--as-of` and applicable
transport metadata to construct a complete anchored call.

Every prepare, record and admin input gets exactly one required `key` field.
Workflow input appears only when the owning prepare/record binding supports it;
supersede and structured review answers appear only for effect-producing
prepares. Owners cannot shadow these common fields. The parser rejects duplicate
and unknown options, wrong types, absent required inputs, malformed wire keys,
wrong key families and foreign-world predecessor syntax. Authenticated world,
full temporal/family grammar, origin resolution and predecessor lifecycle
eligibility are still checked by their existing owners before admission.
Optional positional inputs require a contiguous supplied prefix; generated
schemas express that same rule through `dependentRequired`.

CLI options have one spelling, converting property underscores to hyphens.
Boolean options support a bare flag or explicit `=true`/`=false`. `--` ends
option interpretation. Number tokens never pass through floating point, including
large integers and significant trailing zeros. Generated argv uses equals for
named options and a delimiter before positional data. NUL-containing CLI argv
and JSON strings that cannot be represented as an OS argument refuse instead of
producing an unusable command. Parsed-command Debug and diagnostics omit payloads.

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

SurfaceError is a separate typed usage-diagnostic family (exit 2), not new
FPLINE refusal codes. Parser rejection is not an authorization decision or an
assertion about any earlier write's outcome.

`ContinuationError` preserves an owning policy's typed refusal or the existing
world/surface/key errors. Its local binding and non-callable diagnostics introduce
no refusal code. Debug and Display do not expose refusal evidence, fixes or
explanatory text; the owning refusal renderer still receives the original value.

## Determinism class

Exact. Canonical request object ordering, domain-separated BLAKE3 identity and
key decisions depend only on the explicit supplied values. There is no clock,
random seed, environment, filesystem or network input. Family and filing rows
use ordered collections; duplicate rows/scopes are rejected.

Surface generation binds the canonical verb/refusal registry digests, exact
generated contracts, output schemas, handler identifiers and routing metadata.
Argument and enum declaration order normalize before generation. Function
addresses and runtime session state are excluded: the digest identifies the
surface contract, not the candidate binary or authenticity of its registrations.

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

Surface catalogs contain at most 512 commands and output schemas, with at most
64 input properties including common options and 256 enum members per property.
Generated artifacts and JSON inputs use the envelope's 1 MiB/32-depth bounds.
CLI parsing additionally bounds argv to 256 entries and 1 MiB of argument text.
These APIs cover registered noun/subnoun/verb commands only. They do not resolve
opaque JSON Schema references or implement a general-purpose schema interpreter.

## Oracles

tests/key_admission.rs exercises actual library calls: all world/time forms,
invalid/leap dates, packet and FA scopes, alternate/rebound forecast identities,
canonical ordering and exact decimals, explicit-anchor/recipient/vintage/origin
conflicts, current disclosure revocation, authorize-before-lookup, original
outcome replay after head movement, exact predecessor comparison, forbidden
surfaces and fresh repair withholding. Fixtures are synthetic pure-library
inputs and are never represented as production authority or transport evidence.

`tests/surface_catalog.rs` exercises the actual generator and parser: a manually
written input-schema golden across all discovery surfaces; required keys for all
write classes; shared-option ownership; reserved names and MCP exclusion;
exact-decimal and nested-JSON preservation; CLI/JSON type parity; positional and
shell-looking argument round trips; missing registry/handler/schema bindings;
route/tool/cluster negatives; registry refusal lookup; help/filter behavior;
1,000 deterministic registry/binding permutations; catalog-change rejection; and
bounded diagnostics that omit a private canary. Synthetic handlers only inspect
their parsed arguments, with no fake authority or transport result.

`tests/action_continuations.rs` exercises generation, wire decoding and current
catalog resolution for reads, prepares, ordinary records and privileged actions.
It covers exact argument/key/origin binding, schema and route substitution, full
key-family and temporal validation, exact successors, foreign worlds, current
policy revocation and unchanged typed refusals, owner-checked filing scopes,
reserved surfaces, wait/terminal rejection, exact numeric tokens, catalog
changes, deterministic generation and payload-free diagnostics. The policy
fixtures exercise the supplied-policy handoff; they do not authenticate a real
principal or qualify a transport.

Rust tests require the repository's rch execution path. No native test,
formatting, clippy or qualification result is asserted by this contract.

## Known gaps

BD-044 remains open. This slice supplies the common surface-generator library;
the production verbs/key-family catalogs, standalone CLI/global framing flags,
top-level bare `fpline`/`explain`/`doctor`/`robot-docs` routing, transport binding,
registered dynamic fix-template expansion, handler/schema/example execution
coverage and complete goldens/e2e evidence remain open. The generated help retains
the registry's descriptive/staged example argv; it does not claim those examples
have been expanded and executed against the joined input contract. Shipped
example validation remains with BD-102/183. Fix templates are not emitted as
callable commands without current eligibility. A synthetic row in a library
test does not represent a shipped command or production principal grant.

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
