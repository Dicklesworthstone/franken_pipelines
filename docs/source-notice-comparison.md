# Captured annual notice comparisons

`KA-RB-02` can reconstruct selected annual FERC oil-index multipliers from
governed notice captures, pinned BLS monthly releases and retained legal history.
It uses the same notice reconstruction that supplies matched published factors
to movement ceilings. This route is an internal, read-only comparison.

## Run a selected year

Use an `m0` daemon with the owner's filing deployment configuration installed:

```sh
fpline ratebase known-answer run KA-RB-02 --index-year 2026
fpline ratebase known-answer run KA-RB-02 --index-year 2026 \
  --oracle "$NOTICE_ID" --as-of "$ANCHOR"
```

`--index-year` is required and accepts 2017 through 2026 inclusive. Without
`--oracle`, the request compares every installed notice declaration for that
year and authenticated reader scope. `--oracle` selects the exact installed
`NoticeSpec.id`; it is not a published multiplier, source hash or replacement
oracle document. `--as-of` selects a retained service anchor.

The request accepts selectors only. Notice values, annual figures, monthly
observations, rounding rules, source rights and legal status come from the
installed declarations and their retained evidence. The service requires
`OperatorRead`, the configured principal/world and internal TypedValue use.
The comparison does not append a screen or register a gate result.

## Prepare the owner declaration

1. Acquire the notice, cited authority material, owner interpretation mapping
   and BLS JSON through the governed capture path. Retain exact material
   permission handoffs for the actual captured SHA-256 identities.
2. Admit the relevant FERC/ICA notice clauses and their dated status evidence
   through the existing legal store. The resolver selects an operative version
   over the declaration's effective interval from that actual history.
3. Build `NoticeSpec` with its configured CELL-FIL decision scope, original
   interpretation cut/admission, instrument, index year, effective interval and
   explicit reporting UTC offset. Its admission witness binds the mapping's
   BLAKE3 content digest. Preserve the original interpretation's time/sequence.
4. For each `LegalFactId`, build `NoticeVersionSpec` with exact source-byte spans
   for the clause, docket, series, signed adjustment, published multiplier and
   rounding authority. The multiplier span must lie inside its admitted clause.
   Select published annual figures or independently supported monthly-mean
   precision explicitly. Pin the two BLS captures for years `y-2` and `y-1`.
5. Build each `NoticeCaptureSpec` with the source hash, release vintage,
   publication support and availability to the original decider. Acquisition
   time does not establish publisher release time. Each selected annual BLS set
   must contain all twelve ordinary months of the named series and release.
6. Construct and encode the complete declaration using the existing owner API:

```rust
let input = NoticeInput::from_captured(
    spec, sender_taint, &mapping_capture, source_captures,
)?;
let canonical = encode_notice_input(&input)?;
let declaration = fpline_envelope::json::parse(&canonical)?;
```

`source_captures` is a `Vec<(NoticeCaptureSpec, &CapturedBytes)>`. Source spans
are UTF-8 byte offsets in the captured bytes: this profile performs no HTML
decoding, Unicode normalization, PDF extraction or OCR. The original clause
text/hash and numeric token boundaries are checked during resolution.

## Install schema version 10

The complete top-level `/10` shape retains every earlier required field. This
empty example authorizes no reader and installs no notice:

```json
{
  "schema": "fpline.filing-deployment/10",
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
  "page700_mappings": [],
  "return_mappings": [],
  "cross_schedule_inputs": [],
  "keystone_inputs": [],
  "pct_inputs": [],
  "page520_panels": [],
  "rev_cos_inputs": [],
  "ceiling_inputs": [],
  "workpaper_inputs": [],
  "notice_inputs": []
}
```

Populate the actual world, registry, policy and readers under the
[deployment contract](filing-deployment-config.md). Insert each `declaration`
from the encoder directly as an object in `notice_inputs`. Each object includes
`schema: "fpline.notice-input/1"`, its checksum and its complete payload.
Do not insert an escaped JSON string, a bare payload or a `{reader, input}` wrapper.

The canonical payload contains `profile`, `id`, `scope`, `cut`, `admission`,
`instrument`, `index_year`, `effective`, `reporting_utc_offset_seconds`,
`versions`, `sender_taint`, `mapping_capture` and `sources`. The encoder retains
the complete capture handles and material audits and fixes their canonical
spelling. Generate it from the typed declaration instead of assembling hashes
or copying a numeric result into configuration.

The loader accepts at most 1,024 installed declarations and at most 64 for one
reader scope/year. The `(scope, id, index_year)` selector must be unique. The
in-process equivalent is `FilingReadConfig::with_notice_inputs(Vec<NoticeInput>)`.
Reload the current owner configuration when reopening the daemon.

## Authorization and cuts

Every selected declaration passes a metadata-only batch preflight before any
case opens source, legal-fact or permission-policy CAS. BLS observations require
current TypedValue rights. Notice/mapping/authority text also requires the
`notice.source.text` field and current FreeText rights. Retained capture,
material permission and legal authority evidence are verified separately.

If any selected member is hidden, denied or unavailable during preflight, the
whole comparison is unavailable: another member's amounts, counts or failure
diagnostics are not returned. Replaying an old anchor never restores expired or
revoked current permissions. Source bytes remain untrusted data; raw notice
terms appear in top-level `data.untrusted` with source reference, text SHA-256
and disclosure lane.

Each resolved case exposes `served_filing_cut`, `served_legal_cut` and
`served_source_cut`, preserving native CELL-FIL, CELL-REG and CELL-SRC sequences
at the served anchor. `owner_declared_interpretation_cut` is the original owner
declaration; its time/sequence and causal mapping evidence are checked by the
existing adapter, while its anchor identifier is not independently looked up.
Notice authority is selected at the served cut, including historical replay.

## Read the result

Top-level `comparison_scope` is `selected_notice_multipliers`. `cases` are in
deterministic year/ID order, with selected, resolved, matched and distinct-version
counts. `conforms` requires every selected case to match; an empty selection
cannot pass. Successful cases include exact rational means, applied annual
figures, all monthly tokens, precision/rounding authority, signed adjustment,
derived offset, exact unrounded factor and computed/published six-decimal values.

For 2026 the additional D-11 controls require unadjusted `WPUFD49207`, signed
adjustment `-11/2000`, published one-decimal figures `257.7` and `262.8`, and
published multiplier `1.014290`. The reconstruction is `262.8/257.7 - 0.0055`.
Raw monthly means remain diagnostics when the notice's published figures govern.
B5's `1.014222` is shown as the failed historical comparator, 68 millionths below
the required published value; it never replaces an input or comparator.

Invalid selectors return 201. Every other refusal here carries its code's
registered name, and its reason starts with the case. Missing or denied evidence
returns 270 `FilingIncomplete`, case `IndependentReceiptRequired`. After
successful batch preflight, an authorized numeric mismatch or incomplete
reconstruction returns 270, case `NoticeComparisonMismatch`, with bounded case
diagnostics. A mismatched factor never becomes an admitted ceiling factor. The
case `NoticeViewTooLarge` means the bounded
response exceeds 768 KiB; select one installed notice ID with `--oracle`.

`known_answer_qualified`, `multiplier_stage_qualified`,
`movement_stage_qualified` and `full_multiplier_roster_complete` remain false in
`data`, while the `FMT-ENV-1` envelope's structural `flags` block keeps all ten
D-02 hard-false flags (including `tariff_effectiveness_claim`) false. The required full historical roster is
14 versions, including superseded/reinstated regimes; installed or matched row
counts do not establish that coverage. `movement_comparison.state` remains
`not_compared`: the sealed movement/PCT comparator and both eligible stage
records on one cut are still required for complete KA-RB-02 qualification.
