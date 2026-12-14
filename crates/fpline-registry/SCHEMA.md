# Registry schema version 1

Every file begins with these root keys:

```toml
registry = "units"
schema_version = 1
epoch = 1
```

The supported registry names and required row arrays are:

| registry | row arrays | identity |
|---|---|---|
| units | units | id |
| bases | bases | id |
| gas_day_calendars | calendars, business_days | id |
| tolerances | tolerances | id |
| source_schema | sources, access_terms | source_key; id |
| refusals | refusals | numeric code |
| verbs | verbs | id |
| transforms | transforms | id |

Each row array is required; empty arrays are written explicitly, for example
`refusals = []`. Nonempty arrays can use `[[units]]` sections or inline
records. Nested data uses inline records and arrays. Bare keys, single-line
basic/literal strings, decimal i64 metadata, booleans and arrays are supported.
Quoted/dotted keys, ordinary table headers, multiline strings, floats, datetime
literals, alternate-base integers and digit separators are outside this profile
and refuse. This is an explicit registry interchange profile, not a claim to
implement every TOML feature.

All fields listed below are required unless marked optional. Unknown fields
at any depth refuse. The structs and enums in model.rs are the public typed
handoff; consumers never need to inspect parser values.

## Shared records

- An exact ratio is `{ numerator = "52752792631", denominator = "50" }`.
  Both are canonical decimal strings, without leading zeroes or plus signs.
  The numerator fits i128; denominator is a positive u128. Ratios must be
  reduced; zero is represented as 0/1. There is no float conversion.
- A citation is `{ reference, locator, digest, origin }`. The digest record
  has `algorithm` (sha256 or blake3) and 64 lowercase hexadecimal `hex`.
  Origin is synthetic, specification or captured. Retaining a captured digest
  does not verify its evidence.
- An effective interval is `{ from = "2026-01-01", to = "2031-01-01" }`,
  nonempty and half-open. Date tokens are validated Gregorian dates.
- Local time is an HH:MM string. UTC evidence times are canonical
  YYYY-MM-DDTHH:MM:SSZ strings, without silently invented clock precision.

## Units and bases

A unit has `id, kind, exact_si, representation, target_scale, rounding, source`.
Representation is scaled_decimal; rounding is a ROUND- identity. Version 1
recognizes the existing Dth, MMBtu, GJ, Mcf, 10^3m3, bbl, m3, bbl-mi, fraction,
fraction_delta, Pa, K and delta_K kinds/scales. Definitions and source authority
are still subject to the units owner's admission.

A basis has `id, kind, source`, plus exactly these kind-specific fields:

| kind | additional fields |
|---|---|
| gas | pressure_pa, temperature_k (positive ratios); water (dry, saturated, as_delivered) |
| energy | btu (IT, 59F, 60F, thermochemical); joules_per_btu (positive ratio) |
| si_energy | none; id must be SI |
| liquid, volume_distance | liquid_basis (gsv_60f, nsv_60f, gsv_15c, nsv_15c, observed) |
| dimensionless, absolute_pressure, absolute_temperature, temperature_delta | none |

Energy identities use BTU-; all other non-SI identities use BASE-. Gas source
references use TRF-. These records preserve inputs for domain-owned adapters;
they do not silently turn a syntax check into tariff qualification.

## Calendar rows

A gas-day row has `id, scope, jurisdiction, effective, zone, start, naesb,
qualification, tz_release, tz_digest, cycles, source`.
Qualification is synthetic, unverified or reviewed. Synthetic and reviewed
labels must respectively retain synthetic or captured source origins.
The zone is a canonical IANA name. `tz_digest` pins the raw TZif bytes for that
zone. Verify those bytes with `ZoneFile::new`, then verify the separate
release-and-zone manifest digest with `ZoneDatabase::from_files`. Pass its
verified snapshot to `GasDayCalendar::new`. The 2026c Chicago fixture pins raw
TZif `c297c8c60400f9a5c0051faad0b44086318366dfd490d09753c7712627929f05`
and uses snapshot `484a148e6f79f6a40aaba0029ae622447b3ac9dfce8820db66a766714c2abe50`.
NAESB rows start at 09:00 America/Chicago.
`Registry::gas_day_calendar` selects by exact scope, jurisdiction and civil
date in the half-open effective interval. An invalid date or missing edition
returns `None`. Selection preserves the row's qualification and source.

The cycles array contains exactly the five distinct IDs TIM/EVE/ID1/ID2/ID3,
including on non-NAESB rows in this schema version. A tariff with another cycle
set requires a schema revision; it is not coerced into these five IDs.
Each cycle has `id, nominations, confirmations, scheduled, flow, bumping`.
A time coordinate is `{ day_offset = -1, time = "13:00" }`; offsets are -1/0/1
relative to the gas-day's civil date. Bumping is none, allowed, with_epsq or
forbidden. Event ordering is nominations < confirmations < scheduled <= flow.

A business-day row has `id, scope, jurisdiction, governing_rule, effective,
zone, weekend, observance, holidays, roll, source`. Weekend is a set of
mon/tue/wed/thu/fri/sat/sun values; at least one possible business weekday remains.
Observance is explicit_dates or none. Each holiday has `date, observed, source`.
Observed dates must fall in the row's effective interval. None forbids shifting
the date. Roll is following, preceding or unadjusted. Selection requires exact
scope/jurisdiction and applicable edition, and returns typed unavailable when
none exists. Overlapping editions at the same scope/jurisdiction refuse.

## Tolerances

Fields are `id, qoi, kind, value, class, source, owner`.
The identity begins TOL-. Kind is abs, rel or ulp; value is an exact nonnegative
ratio and is integral for ulp. Class is Exact, BitwisePortable, WithinTol or
ThreadVariant; Exact requires zero tolerance. Lookup of an absent identity
returns FPLINE-REF-187 with exit 3. This API performs lookup, not a scientific
comparison or gate decision.

## Source schema

SourceCard fields are `source_key, publisher, url_template, content, granularity,
latency, format, access, feeds, tag, last_verified, access_terms, parser_ids`.
The dotted source key is lowercase. Latency has expected_seconds and
tolerance_seconds. Access is public_keyless, keyed, private or walled. The
access_terms identity must resolve to a row in the same registry. URL templates
are HTTPS with an explicit, credential-free host.

AccessTerms fields are `id, licence_class, artifact_scope, rights_holder,
licence_sha256, attribution, robots, terms_url, terms_sha256, access_method,
automated_access, key_requirement, grants, permission_refs, owner_ruling_refs,
valid`. Licence class is L0 through L4. Robots contains fetched_at, sha256,
agent and a disallow set. Access methods are http_get, public_download,
manual_import and authenticated_api. Automated access is permitted, silent,
prohibited or unknown. Key requirement is none, optional or required.

Each grant has `operation, scope, conditions, expires_at, permission_ref`.
Operations are fetch, parse, retain, derive, redistribute or train. The scope
is equal to or a descendant of artifact_scope. Both use canonical nonempty
slash-separated ASCII alphanumeric/dot/dash/underscore segments; traversal
segments, empty segments, backslashes and percent escapes refuse.
Grant permission references must appear explicitly in permission_refs or
owner_ruling_refs. Fetch cannot contradict prohibited or manual access.
Authenticated APIs require keys, so public_keyless sources cannot cite them.
Conditions and expiry are retained, not evaluated using an ambient clock.
Nothing in this loader authorizes an actual acquisition.

## Refusals and verbs

A refusal row has `code, family, exit, title, why, disposition, fix, retryable,
docs`. Codes are integers 1..999; exit is a nonzero u8. Registry membership and
specific code/exit mappings belong to the populated BD-018 registry.
Fix is a nonempty ordered array of actions. Each has a dotted verb and arguments.
Arguments have a unique name and kind:
literal additionally requires value; binding additionally requires binding and
schema. These are data templates, never shell strings executed by this crate.

A verb row has `id, class, effect, modes, input_schema, output_schema, refusals,
idempotency, examples, mcp_cluster, tui_view`, and optional key_family and
required_principal. IDs are dotted lowercase command words. Class and effect
are separate axes. Canonical combinations are read/none, compute/none,
prepare/record, prepare/effect, record/record and admin/admin. Prepare can
construct an internal record or a draft world effect; its class remains prepare.
The legacy derived/draft/authority/administrative effect aliases are rejected.

Read and compute require idempotency = none and no key family. Prepare, record
and admin require idempotency = required and a key family. Admin requires an
explicit principal and no MCP cluster or TUI view. Reserved record verbs have
no MCP cluster. Modes are the set G/S/L. Refusals are a set of integer codes.

At least two distinct examples are required; each has description and argv.
Argv starts with fpline followed by this verb's command words. Ordered
arguments are preserved exactly; the loader does not execute examples.

## Transform contracts (BD-032)

Version 1 has exactly six distinct `transform.<operator>` identities. Each row
requires `id`, `operator`, `spec_ref = "spec:BD-032"` and all six contract fields:
`support_mapping`, `required_input_roles`, `coverage_rule`, `validity_rule`,
`dimensional_contract`, and `uncertainty_dependence`. A missing field, unknown
rule, duplicate role or rule copied from a different operator refuses. The
input-role array is a set, normalized before validation.

| operator | support mapping | coverage rule | dimensions |
|---|---|---|---|
| pointwise | intersection | shared_support | volume_times_heating_value |
| additive_union | union | overlap_once | same_additive_kind_and_basis |
| integrate | interval | measured_duration | rate_times_duration |
| spatial_aggregate | disjoint_union | populations_preserve_gaps | additive_or_energy_weighted_heat |
| identity_join | matching_identities | unmatched_are_missing | preserve_operand_kinds |
| pushforward | declared_map | mapped_coverage | map_preserves_kind_and_basis |

All validity rules are `intersection` except pushforward's `qualified_map`.
Dependence is `qualified_joint_law` for pointwise and spatial aggregation,
`qualified_map` for pushforward and `dependence_retained` for the other three.
The manifest `registries/transforms.toml` supplies the exact required role sets.
No `qualified = true` escape hatch exists. Loading a contract registers its
rule and bytes; it does not qualify its inputs, a physical map or a prediction.
Those witnesses remain with the support and evidence owners in `fpline-claim`.

The K-layer transform reader accepts a narrower bounded ASCII interchange
profile than this general S0 loader: single-line unescaped token strings,
single-line role arrays and `[[transforms]]` tables. Canonical output for the six
contracts belongs to both profiles and has the same BLAKE3 digest. No dependency
from S0 to K, or unlisted `fpline-claim` to `fpline-registry` edge, is introduced.

## Canonical output and checker

Top-level scalar keys and table groups sort lexically. Rows sort by identity.
Declared sets (modes, weekend, feeds, parser_ids, robots disallow, permission and
owner-ruling references, required input roles, refusals, cycles, holidays, action arguments and grants)
sort and refuse duplicates. Examples, argv, conditions and fallback-action order
remain meaningful. Strings escape controls; all metadata integers use decimal
notation. Epoch, schema, registry family and every data field are in the hash.

```text
registry-check fixtures/golden/registry/units/input.toml
registry-check fixtures/golden/registry/tolerances/input.toml --tolerance TOL-KA-SUB-01 --expect-digest <registry-blake3> --expect-epoch 1 --expect-rule <canonical-row-blake3>
registry-check registry.toml --digest --expect-digest <blake3>
```

Default output is canonical TOML with a nonhashed digest comment. --digest
prints only the digest. Loading this default output yields the same canonical
bytes and digest because comments are not semantic data. Input and canonical
output each have the same 4 MiB bound. The output bound includes the digest
comment. If the comment would exceed the bound, canonical output refuses
before writing any bytes. Digest-only inspection remains available.

Raw `Registry::tolerance` lookup inspects loaded data. The comparison entry
point requires a trusted canonical registry digest and epoch. A resolved rule
also has to match its trusted canonical row digest, which includes its QoI,
kind, value, class, source and owner. An absent rule in a pinned catalog returns
FPLINE-REF-187 with exit 3.
