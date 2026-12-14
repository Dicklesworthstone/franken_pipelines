# Crate Contract: fpline-envelope

- Crate: fpline-envelope
- Layer: S0
- Owner: Faceplate
- First ship: M0
- Bead: BD-020 (fpl-bd-020-mnt), partial qualification
- Target budget: 3 kLOC of production Rust
- **Earliest consuming bead:** `BD-042` (`fpl-bd-042-c2s`)

## Purpose

Provide the FMT-ENV-1 response boundary shared by product surfaces: immutable
protected flags, strict typed result/refusal/progress records, action suggestions,
terminal framing and authenticated pagination. Preserve uncertainty after an
abnormal invocation. This library neither executes verbs nor grants operational
authority.

## Inputs

One UTF-8 NDJSON frame at a time, or explicitly constructed typed values.
The caller supplies the pinned anchor, mode, data, typed refusals and trusted
actions. Callable action admission additionally requires the current VerbRow,
independently loaded MCP route, schema version, authenticated world, principal
and interactive entitlement. Pagination requires a service-held secret key and
the expected authorized PageScope.

The library reads no filesystem, process state, environment, wall clock or
network. It has no runtime dependency or standalone binary.

## Outputs

Canonical compact JSON object ordering with one terminating LF. All eleven
FMT-ENV-1 top-level fields are required. Protected flags are always the same ten
false Boolean fields. Decoded actions remain suggestions; only authorize returns
an AuthorizedAction after checking trusted bindings.

TerminalStream returns either a valid terminal envelope or an Unknown outcome.
Unknown writes require replay of the same key and body or an authorized status
read. Page continuation returns the authenticated original cut and sort key, or
a typed restart requirement. Envelope::from_outcome retains an owner's original
typed Refusal instead of wrapping a semantic failure in an ordinary result.

For a single RPC reply, `Envelope::check_rpc_terminal` checks the requested
verb, any pinned result anchor and the paired RPC exit. Only a result can
carry exit 0. Indeterminate refusal 505 and exit 9 must appear together.
A refusal can report the current head when the requested anchor is unknown.
Callers still check transport framing and any verb-specific exit rules.

## Invariants

HardFalse is a zero-sized unit type. No Boolean constructor or flag setter
exists. serde derive supplies field names from the private Flags declaration;
missing, extra, retired, true and non-Boolean fields refuse. Every event and mode
uses this same type. SimAct is gym-only and carries no sealed approver identity.
Actor-visible data and action arguments reject structured sealed audit fields at
every nesting level. Action validation covers arguments in both continuations
and refusal fixes, including nested refusals. Fixed-format maps admit only
their declared fields.

The decoder rejects duplicate object keys, unknown protocol fields, unsupported
versions, invalid UTF-8, malformed escapes, unpaired surrogates, trailing input,
event/refusal disagreement and unterminated NDJSON frames. Numeric tokens retain
their exact decimal spelling; no parsed quantity passes through f64. Caller-built
action arguments and envelope data are checked by a borrowed, bounded object
encoder before any recursive clone for output.

A stream accepts progress followed by exactly one terminal. Client callers use
TerminalStream::for_request to bind the expected verb, mode and optional anchor
before the first response, so a standalone-valid terminal for another request
cannot become this call's outcome. An unresolved anchor may resolve once; a
pinned or resolved anchor cannot change or disappear. new and validate_ndjson
remain standalone stream validators. A rejected frame poisons subsequent admission.
A process exit, including zero, is not evidence of a successful or absent write.

Actions use structured arguments and exclusive key_spec/idempotency_key forms.
Duplicated workflow, episode, decision-point, cursor and anchor bindings must
agree. Wait and terminal dispositions cannot carry a callable route. Registry
binding checks class, mode, schema version, principal, interactive entitlement,
routing, idempotency requirement, key family and world. No route is extracted
from data.untrusted.

A page token authenticates anchor, principal, policy epoch, query fingerprint and
sort key with domain-separated keyed BLAKE3. Authentication precedes parsing.
Any scope change requires restart; a concurrent append cannot change the cut
being continued.

## Refusals

Structural failures are EnvelopeError values, not invented product refusals.
World mismatch retains FPLINE-REF-305. ExitCode represents exactly designed exits
0 and 2 through 9. for_refusal implements the registered family table, with 507
distinguishing a warning from a freshness-required gate failure; registered_exit
accepts the explicit typed registry row for usage and foundation classifications.
Refusal code, title, evidence, fixes, retry delay and additional failures are
retained. PageError distinguishes invalid tokens from scoped restart conditions.

Key/body persistence and conflict detection (560), authorized status recovery,
and execution of typed fixes belong to their owning services; this library does
not claim to provide those effects.

## Determinism class

Exact protocol values and stable UTF-8 object ordering. Number lexical precision,
ordered arrays, mode, anchor and every binding are preserved. Page MACs are
deterministic for the same service key and canonical body. No random key,
implicit anchor, implicit principal or ambient policy epoch is supplied.

## Evidence class of outputs

Wire representations and checked continuation metadata, not evidence admission,
Claims, issuer acts, gate witnesses or operational authorization. A syntactically
valid certificate identifier is not proof that its certificate is eligible.
Quoted untrusted text stays data. SimAct is a separate simulated release record.

## Validity domain

FMT-ENV-1 version 1. Frames are at most 1 MiB including their terminating LF;
generic JSON nesting is at most 32. Batch stream validation is bounded at 32 MiB;
incremental framing retains no progress history. Page tokens are at most 16 KiB.
Identifier and routing limits are explicit and fail closed. Time intervals,
quantity kinds, bases and currency semantics stay with the owning S0 libraries.

Optional action bindings are omitted on canonical output; nullable inputs are
accepted where the contract permits absence. Refusal retry_after is null or
nonnegative integer seconds. Object keys are sorted; array order and exact number
tokens are retained.

## Oracles

The schema and golden FMT-ENV-1 records are under
fixtures/golden/envelope/v1 and are authored independently of this encoder.
The e2e harness evaluates the supported Draft 2020-12 vocabulary of the pinned
schema against every committed frame, checks both fixture digests, and runs the
compiled Rust round-trip and mutation probes. The fixed-seed 10,000-case smoke
records its population and both rejection counts. The real CLI's offline
`stack.show` reply is compared to the same snapshot read over an in-process
test transport. The continuation integration test goes through the trusted
surface catalog and policy callback with and without a quote.

The protocol integration tests exercise each protected field by mutation, all
modes, typed failure preservation, malformed JSON, exact large-number tokens,
terminal and abnormal outcomes, trusted action admission and every pagination
binding. The compiler-negative HardFalse example rejects construction from true.

The known semantic cases and exit expectations come from BD-020 and plan sections
6.5 and 44.2. The ExactQty and Money golden retains quantity kind, basis,
declared/source scale and currency. At the BD-020 boundary, `from_outcome`
preserves the adapter's original typed refusal through FMT-ENV-1. BD-021 owns
the upstream malformed-payload vectors through the BD-014 and BD-015 production
adapters.

## Known gaps

This is partial BD-020 implementation and qualification, not a closed bead or a
GATE-CORE-02 PASS. The implementation and regression tests require execution on
the pinned toolchain through the repository's rch/CI verification workflow.
No local Rust compilation or test execution is claimed for this authoring session.

The bootstrap VerbRow does not yet contain mcp_tool or complete input validators.
The owning surface must supply independent trusted routing and schema metadata;
from_registry builds a suggestion, and dispatch must still call authorize.
Full generated bindings belong to BD-044. Principal/role resolution, visibility
policy, permission changes, query evaluation, coverage reporting and actual
effect dispatch remain their owners' responsibilities.

The harness writes a distinct class-`pass` `GATE-CORE-02/M0/golden` receipt
with the candidate revision identity, schema/profile/rule digests and validated
log and trace digests. It retains the cited bytes by digest for BD-024 CAS import.
The run profile is `library-contract`, with a separate library verdict.
The shipped golden stage remains `NOT-RUN` and ineligible. While M0 profiles
are NOT-ACTIVE, they cannot have a shipped golden witness. Once active, they
need their own pinned profile execution and BD-097 admission. Companion
`M0/static` (BD-007) and `M0/export_fuzz` (BD-101, 10^6 cases) are independently
qualified on the same eligible cut. The wording lint is BD-019.
