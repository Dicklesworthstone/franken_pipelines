# Crate Contract: fpline-registry

- Crate: fpline-registry
- Layer: S0
- Owner: Faceplate, Coupon
- First ship: M0
- Bead: BD-017 (fpl-bd-017-1c4), partial qualification
- Target budget: 6 kLOC
- **Earliest consuming bead:** `BD-951` (`fpl-bd-951-dqxx`)

## Purpose

Load the seven bootstrap registry families and BD-032 transform contracts into checked typed records. Produce one
canonical representation with a BLAKE3 digest and explicit schema/epoch so replay
can identify the exact rules it consumed. The library CLI entry point
`fpline_registry::run_cli` inspects a local file through this same library path;
there is no standalone binary under D-32 until the `fpline` CLI lands.

`refusal_rules::render_next_actions` previews templates with unresolved bindings
shown in angle brackets. For an eligible command, `render_bound_action` requires
every binding, preserves the original argument names in the typed map and emits
hyphenated CLI options. Both paths reject colliding option spellings. The caller
checks the verb schema and session permissions before offering a command.

## Inputs

UTF-8 files in the version-1 registry TOML profile documented in SCHEMA.md.
Every document names its registry family, schema_version = 1 and positive epoch.
Exact constants are reduced signed-i128/unsigned-u128 rationals encoded as decimal
strings. Calendar, source and permission evidence is supplied explicitly.
The library reads no filesystem, clock, environment, network or credentials.

## Outputs

Registry exposes its family, epoch, typed Rows, canonical TOML and BLAKE3 digest.
The bootstrap families retain their full validated data: units, bases, gas-day and
business-day calendars, tolerances, source cards with access terms, refusals and
verbs. The empty refusal and verb skeletons validate; nonempty rows use the same
complete schemas. Diagnostics name the input registry, row identity and field.
A business-day lookup requires exact scope, jurisdiction and applicable edition.

## Invariants

Unknown fields, duplicate identities, duplicate set entries and wrong types
refuse. No valid row is overwritten. Canonical rows and declared sets sort by
identity; ordered argv, examples, conditions and fallback actions retain order.
Paths, comments and input key/row order do not affect the canonical digest.
Schema, epoch, source evidence and every retained field do affect it.
Load -> canonical output -> load preserves the complete Registry value.
Both input and canonical output are bounded, so escaping cannot create a
non-replayable admitted document.

Unit kinds and target scales agree with the existing units contract. Gas bases
require positive absolute pressure/temperature and tariff citations. Calendar
rows retain source, scope, jurisdiction, effective interval, declared start and
pinned timezone identity. A NAESB calendar requires 09:00 America/Chicago and
exactly TIM/EVE/ID1/ID2/ID3. Cycle event ordering is checked; deadlines are data.
Business calendars retain explicit observed dates and cannot overlap editions
at one scope/jurisdiction. A missing or inapplicable calendar supplies no date.

Source references resolve to typed AccessTerms rows. Permission grants retain
operation, scope, conditions, expiry and explicit permission/ruling references.
Grant scopes cannot traverse or escape their canonical artifact scope.
Prohibited or manual access cannot acquire an automated-fetch grant, and
authenticated APIs cannot claim keyless access. Loading a catalog is not
authorization to acquire its content.

## Refusals

Missing tolerance lookup is FPLINE-REF-187, ToleranceUnregistered, exit 3.
Unavailable business-day selection is typed
unavailable{missing_business_day_calendar}. Structural errors are RegistryError
values with contextual ErrorKind, not invented product refusal codes.
`fpline_registry::run_cli` returns exit code 2 on malformed input, unsupported
schema, digest mismatch or I/O/usage errors, and emits no accepted canonical
output on failure (no standalone binary is shipped under D-32 until the `fpline`
CLI lands).

## Determinism class

Exact typed records; canonical UTF-8 bytes and BLAKE3 digest are
BitwisePortable candidates. No float parsing, implicit numeric rescaling,
timezone lookup, wall time or unordered iteration is used. Epoch is included in
the hash. Decimal rational syntax is canonical and reduced, including extrema.

## Evidence class of outputs

Registry data, not admitted Claims, source permissions, tariff authority or gate
certificates. A captured source digest or a reviewed calendar label is retained
metadata; independent evidence admission remains the downstream owner's task.
Synthetic origins remain explicit. There is no acquisition or effectful verb
execution in this crate.

## Validity domain

Version 1 supports the seven bootstrap families plus the transforms family and the documented TOML subset:
bare keys, simple array-of-table headers, strings, decimal i64 metadata,
booleans, arrays and inline records. Unsupported grammar refuses. Exact ratios
use strings and preserve the full i128/u128 ranges. Files and canonical output
are at most 4 MiB, nesting at most 16, parser values at most 100,000 and decoded
strings at most 16 KiB. Dates are validated Gregorian 0001..9999 tokens and UTC
timestamps use whole seconds. Calendar arithmetic and zone resolution belong
to fpline-time. The version-1 gas-day schema requires the five known cycle IDs
also for non-NAESB rows; a tariff with a different cycle set needs an explicit
schema revision. No source acquisition or jurisdiction default is introduced.

## Oracles

Seven pinned synthetic fixture families under fixtures/golden/registry have
input, canonical and invalid documents. Refusals and verbs additionally have
complete nonempty fixtures. Expected canonical documents were rendered from
explicit fixture records without running the candidate loader, parsed with
Python tomllib, and hashed with the preexisting std-only testlog BLAKE3 helper.
Their shared source, licence, terms and robots text have exact SHA-256 bindings.
The calendar fixture names the retained IANA 2026c America/Chicago TZif digest;
its tariff and holiday rules remain explicitly synthetic.

The integration corpus covers exact canonical bytes/digests, row-order
invariance, typed values and rational extrema, malformed nested records,
duplicate identities, scope/edition boundaries, source permissions, nonempty
skeletons, parser bounds and the `fpline_registry::run_cli` library entry point
(no standalone binary under D-32 until the `fpline` CLI lands).

The transform family adds six fixed version-1 operators, all six required contract
fields, operator/field consistency checks and a pinned canonical digest. Both the
neutral S0 loader and the K-layer reader consume that manifest; the latter uses a
narrow ASCII profile to preserve the crate dependency boundary. The new Rust
transform tests are written but have not executed through rch. Loading spec
contracts never grants qualification to their inputs or physical maps.

## Known gaps

No BD-017 closure or gate PASS is claimed. Rustfmt parsed all six Rust source
and test files on the pinned toolchain. Rust compilation and the executable
test corpus have not run: the repository requires rch and no worker is
configured in this environment. Cross-ISA qualification, independently
reviewed production registry rows and cited FMT-TESTLOG-1/CAS end-to-end
evidence remain outstanding.

The checker publishes typed data and stable schemas; it does not qualify the
units, tariff, time, source or permission evidence it describes. Populated
production refusal/verb registries belong to BD-018, source acquisition to
BD-049, and verified tariff rows to BD-063. Adapters into the units and time
owners' runtime objects remain with those trust boundaries.
