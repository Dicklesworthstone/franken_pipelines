# Filing deployment configuration

The daemon can serve source-extracted `filing.get` reads, source-derived
`tariff.cos` calculations, `ror_interval` return screens and
`cross_schedule_fuel` comparisons and six-year `keystone` reconciliations from retained filing
records when its owner supplies an
explicit current configuration. The configuration selects the deployment world,
physical basis registry, disclosure policy, authenticated readers and previously
admitted Page 700 mappings, complete annual return populations and explicit
cross-schedule and monthly Keystone owner declarations. It also supports
captured RM26-6 workpaper comparisons and annual notice/BLS multiplier replay.

Loading a configuration does not grant a source permission, admit a filing or
mapping, establish publication time, qualify an oracle, or supply calculated
amounts. Supply policy rows and references resolved by their existing owners.
Every request still rechecks current rights at the daemon's current record clock.

## Start a configured daemon

Use a binary built with the `m0` feature:

```sh
fplined --role daemon \
  --data-dir "$DEPLOYMENT_DATA" \
  --socket "$SOCKET_PATH" \
  --filing-config "$OWNER_CONFIG"
```

`OWNER_CONFIG` names one local JSON file. The daemon reads it once before issuing
credentials or accepting requests. The configured world replaces the unconfigured
bootstrap world. The daemon's existing bootstrap principal is `operator-local`;
use that exact reader principal when binding its credential. Other authenticated
principals must be explicitly bound by their service owner.

The configuration file must be a regular file owned by the running service user,
without group or other write permission. A final-component symlink is refused.
Resolved parent directories must be controlled by that user or root; root-owned
sticky temporary directories are supported. Mode `0600` is appropriate for a
configuration carrying private policy metadata. The parser accepts at most 1 MiB
and JSON nesting depth 32. It does not read additional paths or remote resources.

The [deny-all fixture](../crates/fpline-service/tests/fixtures/filing-deployment-deny-all.json)
is a valid starting shape:

```json
{
  "schema": "fpline.filing-deployment/1",
  "world": "shp.fixture",
  "registry": {
    "bases_toml": "registry = \"bases\"\nschema_version = 1\nepoch = 1\nbases = []\n",
    "bindings": []
  },
  "policy": {
    "epoch": 1,
    "worlds": [{"world": "shp.fixture", "label": []}],
    "entitlements": [],
    "rights": []
  },
  "readers": [],
  "page700_mappings": []
}
```

This fixture names a synthetic world and authorizes no filing reader. Replace its
world and add only the owner's actual policy, basis declarations and retained
references. An empty array always stays empty; the daemon supplies no missing
grant or reader.

## Top-level schema

Version 1 requires the six base fields below. Version 2 additionally requires
`return_mappings`. Version 3 also requires `cross_schedule_inputs`. Version 4
additionally requires `keystone_inputs`. Version 5 adds `pct_inputs`, version 6
adds `page520_panels`, version 7 adds `rev_cos_inputs`, version 8 adds
`ceiling_inputs`, version 9 adds `workpaper_inputs`, version 10 adds
`notice_inputs`, version 11 adds `index_known_answers`, version 12 adds
`notice_history_known_answers`, and version 13 adds `forecast_filing_sources`.
Version 14 requires an `observation` in each forecast source row: a typed object
for new measures, or explicit `null` to preserve a legacy COS policy. Each
version retains all earlier required top-level fields. Use an empty array when no declaration or retained
annual population of that kind is selected.
Unknown fields, duplicate JSON object keys and
duplicate identities in sets are errors. Placeholder strings below describe
types; they are not usable authority records.

| Field | Type and meaning |
|---|---|
| `schema` | Exactly `"fpline.filing-deployment/1"` through `/14` with the same prefix. |
| `world` | Canonical `WorldId` parsed by `fpline-core`. Every nested world must match it. |
| `registry` | Embedded canonical bases TOML and explicit unit bindings. |
| `policy` | Current disclosure policy, including explicit world label, entitlements and source grants. |
| `readers` | At most 1,024 authenticated-principal bindings. |
| `page700_mappings` | At most 1,024 selectors of retained CELL-FIL mapping admissions. |
| `return_mappings` | Versions 2 through 14: at most 64 selectors of complete retained annual return populations. |
| `cross_schedule_inputs` | Versions 3 through 14: at most 64 complete canonical captured-source fuel declarations. |
| `keystone_inputs` | Versions 4 through 14: at most 64 complete `fpline.keystone-input/1` declarations, one per configured reader scope. |
| `pct_inputs` | Versions 5 through 14: at most 256 complete [source-backed PCT declarations](source-pct-screen.md). |
| `page520_panels` | Versions 6 through 14: at most 64 captured Page 520 panels, one per configured reader scope. Each row names its configured `reader` and original `captures`. |
| `rev_cos_inputs` | Versions 7 through 14: at most 256 complete [source-backed revenue/COS declarations](source-revenue-cos-screen.md), unique per reader scope and carrier-year. |
| `ceiling_inputs` | Versions 8 through 14: at most 256 complete [source-backed movement ceiling declarations](source-movement-ceiling.md), unique per reader scope, movement ID and index year; each retains its nested notice/BLS interpretation and captures. |
| `workpaper_inputs` | Versions 9 through 14: at most 128 captured RM26-6 comparisons, one per original reader scope and `nopr` or `final` review. Each row names `reader`, `oracle`, and the fixed `captures` handles. |
| `notice_inputs` | Versions 10 through 14: at most 1,024 complete canonical notice declarations and 64 cases per original reader scope and index year. The exact `(scope, id, index_year)` selector must be unique. |
| `index_known_answers` | Versions 11 through 14: at most 128 independently captured annual index comparison cohorts, one per reader scope and index year. Each row names `reader`, `index_year`, and `captures`. |
| `notice_history_known_answers` | Versions 12 through 14: at most 128 independently captured historical notice rosters. Each row names `reader` and `captures`. |
| `forecast_filing_sources` | Versions 13 and 14: at most 1,024 source-only forecast selectors. Version 13 selects original Page 700 COS; version 14 requires explicit measure, basis and dimensions. See [source forecast verification](source-forecast-verification.md). |

Scope identities use the existing `ScopeId` grammar: bounded canonical ASCII
identities, at most 256 bytes, with alphanumeric endpoints and only letters,
digits, underscores, hyphens or periods. Digest fields use the existing
64-character hexadecimal digest grammar and must be nonzero. Use the exact digest
already supplied by the owning source or record API; do not derive a permission
from a URL or display label.

## Registry

```json
{
  "bases_toml": "<complete bases registry TOML>",
  "bindings": [
    {"basis": "<declared basis id>", "unit": "<exact registered unit symbol>"}
  ]
}
```

`bases_toml` is loaded by the existing strict
[BD-017 registry schema](../crates/fpline-registry/SCHEMA.md). It must declare
`registry = "bases"`, `schema_version = 1` and a positive `epoch`. The row array
is required: an empty registry declares `bases = []`. Populated rows retain their
complete citation, locator, digest algorithm, digest and evidence origin. The
loader validates these fields; it does not verify the cited source or qualify a
tariff basis.

A binding selects one declared basis and its exact quantity unit. Missing bases,
unknown units, duplicate bindings, incompatible definitions and conflicting
kind/basis assignments refuse. A filing whose required basis is not selected
cannot be decoded through this registry. The quantity decoder must not guess a
gas base from a country, a filing's prose or its unit string.

Supported unit symbols are:

| Kind | Symbols |
|---|---|
| Energy | `Dth`, `MMBtu`, `GJ` |
| Gas volume | `Mcf`, `10^3m3` |
| Liquid volume | `bbl`, `m3` |
| Volume-distance | `bbl-mi` |
| Fraction | `fraction` |
| Fraction delta | `fraction_delta` |
| Absolute pressure | `Pa` |
| Absolute temperature | `K` |
| Temperature delta | `delta_K` |
| Duration | `h`, `s` |
| Power | `hp_mechanical`, `W` |
| Length | `mi`, `m` |

The canonical bases schema determines the physical definition and its citation;
the adapter handles every declared basis variant. Binding a unit performs no
conversion or rounding. These read routes install no implicit rounding rules.
An all-money Page 700 or return-screen deployment can use an explicitly empty quantity registry
if none of its retained inputs requires physical quantity decoding.

The registry fingerprint binds both the canonical bases artifact and the
normalized unit assignments. Persisted quantities name kind and basis; changing a
unit assignment can change their interpretation and therefore changes this
fingerprint even if the bases TOML is unchanged.

## Disclosure policy

```json
{
  "epoch": 1,
  "worlds": [{"world": "<deployment world>", "label": []}],
  "entitlements": [],
  "rights": []
}
```

`epoch` is a positive unsigned 64-bit integer. `worlds` contains exactly the
deployment world and its explicit confidentiality label. Each entitlement and
rights grant must name that same world. Entitlement and rights arrays each contain
at most 4,096 rows; duplicate grant identities are refused.

### Labels

A label is an array of distinct restriction objects:

```json
{"kind": "<restriction kind>", "scope": null}
```

The valid forms are:

| `kind` | `scope` |
|---|---|
| `internal` | `null` |
| `non_public_tf` | `null` |
| `ssi` | `null` |
| `shipper` | Shipper compartment identity |
| `operator` | Operator compartment identity |
| `ceii` | Required purpose identity |
| `restricted` | Registered compartment identity |

An explicitly empty label is public. A label is a set of restrictions, not a
clearance level; one restriction does not imply another. At most 1,024 distinct
restrictions are allowed. A scoped restriction with `null`, an unscoped restriction
with a supplied identity, or an unknown kind refuses.

### Entitlement grants

```json
{
  "id": "<entitlement identity>",
  "principal": "<authenticated principal identity>",
  "world": "<deployment world>",
  "compartments": [],
  "purposes": ["<purpose identity>"],
  "access": "content",
  "validity": {
    "start_unix_seconds": 0,
    "end_unix_seconds": 1
  }
}
```

`access` is `content` or `existence`. Purposes must be nonempty and distinct,
with at most 1,024 entries. Compartments use the complete label schema above.
This grant is interpreted by the existing disclosure guard; loading it does not
authenticate the named principal or issue a session.

All validity objects use signed 64-bit Unix-second integers and a half-open
interval: `start <= current_time < end`. The interval must have a positive,
representable duration. Decimal and exponential number tokens are refused.
These example endpoints describe the shape only. Current time is never read
from configuration or RPC arguments, and an old filing anchor does not extend an
expired grant.

### Source rights grants

```json
{
  "id": "<rights grant identity>",
  "source": {
    "source": "<exact source digest>",
    "terms": "<exact terms-version digest>"
  },
  "world": "<deployment world>",
  "recipients": [
    {"kind": "principal", "principal": "<authenticated principal identity>"}
  ],
  "purposes": ["<purpose identity>"],
  "venues": [
    {"kind": "internal", "scope": "<venue identity>"}
  ],
  "forms": ["typed_value"],
  "fields": [],
  "byte_objects": [],
  "reconstruction_inputs": [],
  "required_conditions": [],
  "validity": {
    "start_unix_seconds": 0,
    "end_unix_seconds": 1
  }
}
```

Every collection is required, contains distinct entries, and is bounded by 4,096.
Recipients, purposes, venues and forms must be nonempty. Empty field, byte-object,
reconstruction-input or condition sets are not wildcards.

| Field | Members |
|---|---|
| `recipients` | `{"kind":"principal","principal":"<id>"}` or `{"kind":"public","principal":null}`. |
| `purposes` | Scope identities. |
| `venues` | `{"kind":"internal\|external\|public","scope":"<venue id>"}`, with one exact kind. |
| `forms` | Exact form strings listed below. |
| `fields` | Permitted field identities. |
| `byte_objects` | Permitted material digests. |
| `reconstruction_inputs` | Permitted digests of inputs that can reconstruct restricted material. |
| `required_conditions` | Condition identities that the operation's source use must satisfy. |

The supported forms are `typed_value`, `free_text`, `artifact`, `identifier`,
`job_metadata`, `receipt`, `log`, `world_challenge`, `public_leaderboard`,
`public_replay`, `robot_docs` and `unnamed_publication`. These are policy dimensions;
a grant listing a form does not expose a new service route.

A reader's actual recipient, purpose, venue, form, current time and complete
transitive source uses must be permitted. Confidentiality entitlement and source
rights are separate checks. A public confidentiality label does not override
missing source rights.

## Authenticated readers

```json
{
  "principal": "<authenticated service principal>",
  "scope": {
    "world": "<deployment world>",
    "context": "CELL-FIL",
    "principal": "<original filing decider>",
    "observation_policy": "<frozen observation-policy digest>"
  },
  "purpose": "<current disclosure purpose>",
  "usage": {
    "venue": {"kind": "internal", "scope": "<venue identity>"},
    "form": "typed_value",
    "sources": []
  }
}
```

The outer `principal` selects the authenticated session principal. The nested
`scope.principal` selects the original decider whose retained filing history is
eligible. These are independent authority coordinates, and both are bound by the
persisted configuration fingerprint. Unknown sessions receive no reader binding.

The context must be `CELL-FIL` and the observation policy must be a nonzero,
owner-resolved digest. The current purpose and complete use are explicit.
Filing reads require an internal venue and `typed_value` form; external/public
venues or other forms refuse at configuration load.

Each member of `usage.sources` has this complete shape:

```json
{
  "source": {
    "source": "<exact source digest>",
    "terms": "<exact terms-version digest>"
  },
  "fields": ["<used field identity>"],
  "byte_objects": ["<used material digest>"],
  "reconstruction_inputs": ["<used reconstruction-input digest>"],
  "conditions": {
    "<condition identity>": "<nonzero independently checked evidence digest>"
  }
}
```

Source pairs must be distinct. Source count and each nested collection are bounded
by 4,096. Conditions identify the owner's independently checked duty evidence,
such as attribution or notice satisfaction; an arbitrary digest in this file is
not evidence verification. Exact uses must satisfy the applicable grant. Include
every transitive source needed by the retained facts, their source records and
the selected mapping; omitted dependencies are not silently authorized.

## Durable Page 700 mapping selectors

```json
{
  "reader": "<configured outer reader principal>",
  "company_id": "<canonical C followed by six digits>",
  "calendar_year": 2025,
  "mapping": {
    "context": "CELL-FIL",
    "seq": 1,
    "digest": "<exact mapping admission batch digest>"
  },
  "sender_taint": []
}
```

Each selector names a configured reader, whose complete original-decider scope
is used. The year must be between 1 and 9998. The CELL-FIL sequence is a positive
unsigned 64-bit integer. Copy the actual `ContextRef` from the successful
`Page700MappingCommit.receipt.committed` owner handoff, including its exact digest.
The illustrative year and sequence above are shape examples, not known records.

The mapping must already have been admitted from captured ConceptMap bytes
through the existing owner API. The selector does not create it. At each
`tariff.cos` request the service resolves the retained mapping and its actual
filing cells at the requested retained anchor, verifies routing company/year and
checks current disclosure rights. A mapping beyond the cut or an incompatible
record cannot be used. Duplicate selections for the same scope, company and year
refuse. `sender_taint` uses the complete label schema and may add restrictions.

There are no fields for component amounts, a computed total, substitute fact IDs,
publication times, an assurance flag, or a qualification claim. Complete Page 700
inputs use the shared signed monetary calculation. Missing inputs remain
incomplete, and output stays `screen-only` under the existing qualification guard.

## Durable return population selectors

The version-2 `return_mappings` array contains selectors with this shape:

```json
{
  "reader": "<configured outer reader principal>",
  "calendar_year": 2025,
  "mapping": {
    "context": "CELL-FIL",
    "seq": 1,
    "digest": "<exact population admission batch digest>"
  },
  "sender_taint": []
}
```

Use the actual `ReturnPopulationCommit.receipt.committed` returned by
`ServiceNode::admit_return_population`. The positive sequence and nonzero digest
must identify that retained CELL-FIL admission. The illustrative sequence above
is a shape example. The reporting year must be from 1900 through 9998.

`reader` selects a configured authenticated principal and its complete original
filing-decider scope. Each scope and year has at most one complete population.
Duplicate selectors refuse even when two authenticated reader names point to the
same original-decider scope. There is no company subset: the admitted cohort is
preserved, including incomplete members needed for honest population coverage.

At a screen request, the service recovers the captured declaration, validates
its real admission and source dependencies at the requested retained cut, and
selects the actual filing operands. Every original construction and independent
concept-check source must retain current permission. `sender_taint` uses the
label schema and can add restrictions. Permission and availability are checked
before source bytes or protected diagnostics are exposed.

The configuration does not contain construction cards, filing IDs, amounts,
medians, cohort membership, availability timestamps or passing qualification
flags. It selects an existing admission. See
[source-return-screening.md](source-return-screening.md) for the captured-source
admission procedure, provenance fields, retained cuts and packet replay.

## Cross-schedule fuel declarations

Deployment versions 3 through 14 load complete `fpline.cross-schedule-input/1`,
`/2` or `/3` declaration objects in `cross_schedule_inputs`. Inner version `/2`
adds a nonempty matched CER capture/receipts declaration. Inner version `/3`
retains cited documentary explanations for exact station-fuel or annual-quarter
comparisons. Inputs without explanations keep their exact `/1` or `/2` identity.
The owner constructs each `CrossScheduleInput` from
actual `CapturedBytes` mapping, tolerance and supporting evidence, with unresolved
filing selectors, and serializes it using
`fuel_inputs::encode_cross_schedule_input`. Embed the parsed JSON object itself;
the field accepts neither a filename nor a JSON-encoded string. The canonical
codec preserves the original cut, source pins, exact basis definitions, quarter
construction rules, station roles, sender taint and private retained capture
handles. Its payload checksum and complete declaration fingerprint must agree.

The declaration's original-decider scope must match a configured reader.
Declarations for the same scope, company and year are ambiguous and refused;
put that company's systems in one declaration. Missing or unknown fields,
preselected filing values and tampered or noncanonical declarations refuse
startup. The complete owner bundle remains limited to 1 MiB.

Use `FilingDeploymentConfig::quantity_registry()` when constructing the input's
energy basis and quarter-contract bases. Clone the exact declared `BasisRow`,
including its source citation. Equal basis names and conversion ratios do not
make different source interpretations interchangeable. A bundle with an empty
`cross_schedule_inputs` array can be parsed to obtain these registry rows before
the complete declaration is added.

Loading this declaration establishes the owner's interpretation only. It creates
no filing admission, independently reviewed roster or source permission. Every
screen still verifies actual retained captures and the complete filing scope
under current rights before reading source bytes, then resolves actual filing
operands at the requested cut. See
[source-derived fuel screening](source-fuel-screening.md) for commands, result
dispositions and retained packet behavior. The
[documentary explanation guide](source-cross-schedule-explanations.md) describes
the allowed causes, exact comparison pins, retained source handoffs and current
permission checks. Documentary evidence never supplies replacement operands.

## Captured Keystone declarations

Version 4 loads complete `fpline.keystone-input/1` objects in `keystone_inputs`.
Construct each with `KeystoneInput::from_captured` and serialize it with
`keystone_inputs::encode_keystone_input`; embed the parsed canonical object.
The declaration binds actual CER captures, schema and mapping evidence, exact
published heavy/light series, original owner scope, calendar and complete filed
barrel basis, and unresolved filing selectors for all six years 2020–2025.

Each configured reader scope has at most one Keystone declaration. Source
selection is unambiguous, and missing annual inputs stay explicit instead of
shrinking the panel. Current `cer.oil.series` typed and free-text permissions,
capture/material audits and actual filing authority are verified at every read.
Loading the declaration grants no source permission or known-answer status.
See [captured Keystone reconciliation](source-keystone-reconciliation.md) for
the command, six-year result, monthly provenance and retained packet behavior.

## Captured RM26-6 workpapers

Version 9 loads `workpaper_inputs` for `ratebase known-answer run KA-RB-01`.
Construct the fixed declaration with `WorkpaperKnownAnswer::from_captured`
and embed `capture_handles()` under the row's `captures` key. The row's `reader`
must name a configured principal; `oracle` must be exactly `nopr` or `final`.
Two authenticated principals sharing an original scope cannot install duplicate
inputs for the same review. The declaration carries five actual retained source
handles, the original CELL-SRC cut, and separate owner-reviewed workpaper and
oracle identity pins. It contains no replacement calculation operands.

The [workpaper replay guide](source-workpaper-replay.md) describes the source
documents, owner binding, command and exact output. Current typed-value and
free-text rights are required for the complete source set before any protected
archive is opened. Historical reads preserve the installed original identity;
they do not move its cut to the requested anchor or restore expired rights.

## Captured annual notice comparisons

Version 10 loads complete `encode_notice_input` objects in `notice_inputs`.
Use the existing `NoticeInput::from_captured` API to bind the source-owner
interpretation, actual mapping and notice/BLS captures, precise text spans,
publisher vintages and retained legal-fact versions. Embed the parsed canonical
JSON object; filenames and JSON-encoded strings are not accepted.

Every declaration must match a configured original reader scope and select an
index year from 2017 through 2026. There may be several declarations for one
scope and year, but their IDs must differ. An optional `--oracle` selects one
exact installed declaration ID; without it, the command compares all installed
cases for that reader and year. The complete selected roster must pass current
source and legal permissions before any member opens protected source bytes.

See [captured notice multiplier comparisons](source-notice-comparison.md) for
`ratebase known-answer run KA-RB-02`, exact reconstruction output, the July 2026
controls and the distinction between selected comparisons and complete
historical/movement qualification. Installation creates no legal fact,
publication witness, calculated multiplier or source grant.

## Captured annual index comparisons

Version 11 adds `index_known_answers` for
`ratebase known-answer run KA-RB-02 --stage movements`.
Construct an `IndexKnownAnswer` with `from_captured(scope, index_year, oracle)`
and put its `capture_handles()` value under `captures`. Each row also names the
configured `reader` and an `index_year` in 1995 through 2100. The complete
ceiling and PCT declaration cohort for that scope and year must match the
independently captured oracle's IDs and fingerprints before numeric comparison.

The [annual index comparison guide](source-index-comparison.md) describes the
oracle format, source setup, command and result boundary. Source captures must
be available at the requested anchor and remain permitted by current grants.
An annual comparison does not establish the fourteen-version historical suite
or a qualified KA-RB-02 gate result.

## Captured historical notice comparisons

Version 12 adds `notice_history_known_answers` for
`ratebase known-answer run KA-RB-02 --stage historical`. Each row names its
configured `reader` and the `captures` returned by
`NoticeHistoryKnownAnswer::capture_handles()`. The retained oracle binds the
fourteen-version historical roster and its exact replay cuts. A selected annual
comparison does not substitute for that complete historical cohort.

## Original-filing forecast observations

Version 13 adds `forecast_filing_sources` for original Page 700 cost-of-service
verification. Version 14 keeps the same top-level fields and requires every
source row to declare an `observation` containing `measure`, `basis` and
`dimensions`, or explicit `null` to retain a legacy COS source policy. It adds
Page 700 revenue and barrel-miles, plus Page 520 fuel and
filed LAUF. Monetary measures require a null basis; physical measures select an
exact declared registry row with the required kind and unit. XBRL dimensions
match the complete declared set.

The [source forecast guide](source-forecast-verification.md) lists the supported
coordinates, JSON shape, policy-printing command and resolution workflow.
Source selectors contain no outcome or caller-supplied publication time. The
source-policy digest freezes the full observation interpretation before
registration. Existing version-13 declarations retain their legacy policy
identity and reject the new field. A version-14 row with `observation: null`
keeps that identity so old registrations remain verifiable alongside new
measures; migrating a declaration does not reinterpret a registered forecast.

## Epochs, restarts and changes

The daemon persists an owner-controlled fence under
`$DEPLOYMENT_DATA/ops/filing-config/current.json` while holding the existing
ledger process lock. It installs the configuration before issuing credentials;
credentials carry the configured policy epoch.

| Change | Required update |
|---|---|
| Policy labels, entitlements, grants or their validity | Advance `policy.epoch`. |
| Reader principal, original-decider scope, purpose or source use | Advance `policy.epoch`. |
| Page 700 mapping selection, company/year routing or sender taint | Advance `policy.epoch`. |
| Return-population selection, reporting year or sender taint | Advance `policy.epoch`. |
| Cross-schedule declaration, source selector, interpretation or sender taint | Advance `policy.epoch`. |
| Keystone declaration, monthly series, source selector, interpretation or sender taint | Advance `policy.epoch`. |
| RM26-6 review, capture handle, original cut, workpaper pin or oracle pin | Advance `policy.epoch`. |
| Annual notice declaration, ID, year, source span, legal version or BLS interpretation | Advance `policy.epoch`. |
| Annual index comparison year, reader or oracle capture handle | Advance `policy.epoch`. |
| Historical notice roster, reader, capture handle or retained replay cut | Advance `policy.epoch`. |
| Forecast source, question, selector, measure, basis ID or dimensions | Advance `policy.epoch`. |
| Migration between deployment schema versions | Advance `policy.epoch`. |
| Basis declaration, citation or selected unit assignment | Advance the embedded bases registry `epoch`. |
| Both authority and bases | Advance both epochs. |
| Whitespace or JSON object-key order only | No epoch change. |
| Order of authority arrays | Advance `policy.epoch`; arrays are explicit in the authorization fingerprint. |

Neither policy nor bases epoch may decrease. At an unchanged policy epoch, both
the typed policy digest and complete authorization fingerprint must match the
persisted fence. The authorization fingerprint includes schema, world, policy,
readers, mapping selectors and all source declarations required by the selected
schema, including workpaper pins and original cuts, canonical notice declarations,
annual and historical comparison captures, and forecast source declarations.
Versions 1 through 13 retain their existing fingerprints. At an unchanged bases epoch, the canonical bases
digest and unit-binding fingerprint must match. Bases changes are independent of
the authorization fingerprint.

A configured deployment must supply `--filing-config` on every daemon restart.
An unreadable or malformed fence, a missing fence file in an already-created
fence directory, a foreign world, or an epoch conflict refuses startup. Do not
delete the fence to resolve a conflict: preserve it and correct the configuration
or use an explicitly reviewed owner recovery procedure. An interrupted first
installation that leaves an incomplete fence also refuses rather than guessing
whether earlier configuration history existed.

Restart with the updated owner bundle to change startup configuration; there is
no RPC that installs grants, selects a different authenticated reader, or supplies
a historical current time. Retained source records remain subject to the new
current policy even when the caller requests an older filing anchor.
