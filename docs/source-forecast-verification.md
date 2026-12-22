# Verify forecast scores against original oil and gas filings

The daemon can verify registered oil and gas forecasts directly against
retained, source-extracted Forms 6 and 2 and first-quarter Forms 6-Q and 3-Q. The owner installs source
selectors before the outcome exists. `forecast show --verify` then selects the
original issuer vintage, recovers the exact declared observation, checks its
publication witness, verifies the independently witnessed transparency-log
receipt, and recomputes the score and counted disposition.

This path does not require an application to implement `ForecastReadVerifier`.
An explicitly installed custom verifier continues to take precedence.

## Configure a source before publication

For annual observations, owner deployment schema `fpline.filing-deployment/14` retains the
`forecast_filing_sources` array introduced in version 13 and requires an explicit
`observation` in every row. An object selects a typed observation; `null` retains
the legacy cost-of-service policy described below. The array may be empty. A row selects an already
configured reader and freezes the interpretation of a future filing. For example, the following is one row in that array, with synthetic
identities and an illustrative mapping digest:

```json
{
  "reader": "operator-local",
  "question_id": "page700-2027",
  "source_locator": "ferc.ecollection:form6:C999001:p700.line9:FY2027",
  "respondent_id": "C999001",
  "target_start_unix_secs": 1798761600,
  "target_end_unix_secs": 1830297600,
  "parser": {"parser": "ferc-form6", "parser_version": "v1"},
  "mapping_sha256": "1212121212121212121212121212121212121212121212121212121212121212",
  "column": "current-year",
  "member_role": "reported",
  "observation": {
    "measure": "page700_cos",
    "basis": null,
    "dimensions": []
  }
}
```

Use the actual reviewed mapping SHA-256, parser identity and column for the
deployment. The supported annual observations are:

| `observation.measure` and forecast quantity | Filed coordinate | Exact unit | Basis |
|---|---|---|---|
| `page700_cos` | Form 6, Page 700, line 9 | `USD` | `null` |
| `page700_revenue` | Form 6, Page 700, line 10 | `USD` | `null` |
| `page700_barrel_miles` | Form 6, Page 700, line 12 | `bbl-mi` | Declared volume-distance basis ID |
| `page520_fuel` | Form 2, Page 520, line 28 | `Dth` | Declared energy basis ID |
| `page520_filed_lauf` | Form 2, Page 520, line 32 | `Dth` | Declared energy basis ID |

The respondent, exact annual duration, parser, map, column, member role and
dimension set must match the admitted extraction. `member_role` accepts
`reported` or `total`; `member` is accepted only with an explicit, nonempty
dimension selection. A component cannot silently substitute for a different
filed population.

Physical observations select a basis ID from the deployment's `registry`.
The selected row must have the measure's exact quantity kind and unit. The
source policy freezes the entire row, including the physical definition and
source citation, and the admitted observation must retain that same row. An
energy row bound to `MMBtu` cannot supply a `Dth` outcome. The adapter performs
no inferred unit or basis conversion.

An empty `dimensions` array selects only dimensionless XBRL contexts. For a
member observation, declare every dimension using the retained expanded names:

```json
{
  "measure": "page520_fuel",
  "basis": "BTU-IT",
  "dimensions": [
    {
      "axis": {"namespace": "urn:example:filing", "local_name": "SystemAxis"},
      "member": {
        "explicit": {"namespace": "urn:example:filing", "local_name": "NorthSystemMember"}
      }
    }
  ]
}
```

Those names are illustrative; use the exact names from the reviewed mapping and
source context. A typed member uses `{"typed": "<exact retained serialization>"}`
instead of `explicit`. It is matched as the admitted serialized string, without
normalizing or reconstructing its contents. Duplicate axes refuse.

Version 13 remains supported with its original field set and original
cost-of-service source-policy digest. It rejects `observation` rather than
ignoring new authority. Migrating to version 14 creates a new source-policy
identity even for cost of service, because the explicit dimension selection is
part of that policy. To keep existing registrations verifiable while adding new
measures, copy each legacy row into the version-14 bundle with
`"observation": null`. That explicit compatibility form preserves the original
source-policy digest and selection behavior. New typed rows can coexist with
legacy rows for different questions. The deployment migration still requires an
authorization-epoch advance; it does not rewrite any frozen resolution rule.

The configuration accepts no outcome value, fact ID, publication timestamp,
source-result digest or receipt. It grants no source permission. The configured
reader must retain the necessary current rights for the original evidence.

Print the source policy coordinates before registering:

```sh
fplined --role daemon --filing-config owner.json --print-filing-forecast-policies
fplined --role daemon --forecast-log-config log-policy.json --print-forecast-log-policies
```

These are separate local configuration reads. With legacy selectors the first prints
`fpline.filing-forecast-policies/1` with each question, respondent, target period,
source locator, forecast quantity, unit and `source_policy` digest. It opens no service state and issues
no credentials. The second prints the independently pinned log policies using
the existing [forecast log configuration](forecast-log-receipts.md).

The registration's `resolution_policy` freezes the source manifest's
`source_locator`, `target_end_unix_secs`, `source_policy`,
`vintage: "first_published"`, and
`first_disclosure_search: "ferc.ecollection.original-publication/1"`. Supply the
registration's information cutoff and the enrolled log's `time_policy` as well.
The registration's question, respondent and target start must match the source
declaration. Source policy identity binds all selectors and the original decision
scope, and version 14 additionally binds the measure, complete basis row and
exact dimension set. Changing any of them cannot reinterpret an earlier frozen
forecast.

For owner integrations, `FilingForecastSource::source_policy_digest()` and
`resolution_rule(information_cutoff, time_policy)` expose the same contract.

## Freeze a first-quarter or annual target

Use `fpline.filing-deployment/15` and add a `target` field to every source.
Set it to `null` to preserve an existing version 13 or 14 policy, keeping its
original `observation` selection. Give scheduled questions their own IDs.
For a scheduled row, keep the typed observation and supply the following
fields in `target`.

| Fields | Owner input |
|---|---|
| `concept`, `page`, `line` | Expanded name with `namespace` and `local_name`, plus the exact page and line strings in the approved mapping |
| `support`, `q1_equivalence_sha256` | `annual` or `direct_quarter` with a null proof, or `q1_ytd` with the SHA-256 of retained evidence for equivalence of this concept and context |
| `law`, `score_rule` | `interval` with `winkler`, or `gaussian`, `mixture` or `discrete` with `crps` |
| `schedule_digest` | Nonzero BLAKE3 hex of the separately reviewed cohort, cadence, forecaster, comparators and fallback schedule |
| `input_anchor`, `information_cutoff_unix_secs` | Retained anchor available by the UTC cutoff, strictly before the measured period |
| `time_policy` | Policy digest from the independently enrolled log for the question |

For 2027 use start `1798761600` and exclusive end `1806537600` for Q1 or
`1830297600` for the year. Form 3-Q uses the same Page 520 measures, lines
and units as Form 2. Form 6-Q uses `operating_revenue` in USD with its own
reviewed mapping. Page 700 observations are annual only.

When scheduled rows are present, the first command prints
`fpline.filing-forecast-policies/2`. Keep this file private. The row's
`target` is the reviewer's calendar card. Owner integrations can obtain the
same object with `FilingForecastSource::calendar_card()`. Its `context` digest identifies
the typed observation, basis and dimensions. The card retains the respondent,
period, form and concept separately. Use the row's question, respondent,
target start, quantity and unit with `fpline forecast register`. Pass
`target.input_anchor` to `--as-of`, `target.law` to `--law-kind` and the
serialized `resolution_policy` object to `--resolution-policy`. Supply the
corresponding law parameters and use `--filing-facts` for retained inputs.

Retain the reviewed schedule and equivalence evidence with the private cards.
Digest checks bind those selections without establishing the contents of
external evidence. A scheduled registration still needs an independent
receipt strictly before both target start and first disclosure. Check the
other applicable release channels, including eLibrary and public mirrors,
before claiming precedence. An annual forecast can remain pending until 2028.

## Freeze a weekly gas storage target

Use `fpline.filing-deployment/17`. Keep every version 16 field and add a
`forecast_wngsr_sources` array, which may be empty. Each row selects one weekly
net change, in Bcf, from EIA's Weekly Natural Gas Storage Report.

| Fields | Owner input |
|---|---|
| `reader`, `question_id`, `source_locator` | Configured reader, the forecast question's ID and the report's source locator |
| `region` | `east`, `midwest`, `mountain`, `pacific`, `south_central`, `south_central_salt`, `south_central_nonsalt` or `lower48` |
| `previous_week_ending`, `week_ending` | The two printed week boundaries as ISO dates, exactly seven days apart |
| `target_start_unix_secs`, `target_end_unix_secs` | UTC target boundaries from the reviewed calendar. A week label is never read as midnight in an assumed time zone |
| `parser` | Fingerprint of a WNGSR parser this build retains |
| `calendar_policy`, `disclosure_policy` | Nonzero digests of the reviewed calendar rule and first-disclosure search |

When weekly rows are present, the first command prints
`fpline.forecast-source-policies/1`, or `/2` when scheduled filing rows are present
too. Filing-only deployments keep the manifest names above. Scoring needs a
retained original-publication witness for the week. The CSV header and the fetch
time cannot stand in for it.

## Compare a 2026 T-1 nowcast

Preview one card without submitting a forecast. The preview is read-only.

```sh
fpline forecast real-lane evaluate --cards-file cards.json --baseline-file baseline.json
```

To commit the same comparison, add both file options and `--nowcast` to
`fpline forecast register`. Supply the same `--as-of` anchor, question,
respondent, unit and quantity as the card and a full forecast law scored
by CRPS (Gaussian, discrete or Gaussian mixture). Use the first-published
resolution policy with the same information cutoff and a target ending
at 2027-01-01 UTC. The period starts on 2026-01-01 for annual targets or
2026-10-01 for Q4. T-1 remains ineligible for prospective credit even
with a verified receipt. Scheduled prospective questions retain their
pre-period cutoff requirement.

Enroll the question's witnessed log before its first registration. The
time policy in the resolution rule must identify that log. Use a filing
key for the card, for example
`--key fpline1:shp.fixture:fc:C001060:p700.line9:FY2026:g0` for an
unslotted annual cost-of-service question in the synthetic Shadow world.
Use the canonical SYS slot instead of the CID when the retained slot
decisions assign one. Always supply the original CID in the card and
`--respondent-id`. The filing line follows the measure (Page 700 lines
9, 10 or 12 and Page 520 lines 28 or 32). Exact fourth-quarter targets
use `Q2026Q4`. Annual targets, including YTD-conditioned totals, use
`FY2026`.

Keep the entire request, including its input anchor, for retries.
Within the issuing principal's namespace a retry returns the same
`registration_id`, commitment, request digest and commit sequence. If a
receipt was recorded, the service authenticates it again and returns
the original proof digest, time bounds and CAS reference. Identity
changes refuse 201, other changes at the same key refuse 560, and a
stale head witness on a fresh write refuses 561. Use `--expect-anchor`
for the forecast head and `--as-of` for the frozen input view.

The cards file is an array containing one real-lane card. Include
`card_key`, `kind`, `internal_cid`, `internal_respondent_name`, `unit`,
`year` (2026), `anchor_id`, `cutoff_unix_secs`, `resolution_policy`
(`first_published`), `is_t1_nowcast` (true), `is_annual_labelled`,
`ytd_vintage_present` and `horizon_kind`. The last two flags and any
additional fields depend on the horizon.

| Horizon | Prior support and current operands |
|---|---|
| `annual_unconditioned` | Use `annual` history and no YTD vintage. COS and barrel-miles require this shape and an explicit annual label. |
| `q4_exact` | Pin the current YTD vintage with `ytd_q3_fact_id` and `ytd_q3_digest`. Use `q4` history or a matched `annual` and `jan_sep` pair per year. |
| `ytd_conditioned` | Use the same Q4 history and pin `ytd_quarter` (3), `ytd_fact_id`, `ytd_digest` and `ytd_value_minor`. Only the historical remainder is indexed. |

The baseline file is one object with the following fields. Use integer
Unix seconds and lowercase 64-hex digests. Encode amounts in minor units
as signed decimal strings. Keep the files private.

| Fields | Values |
|---|---|
| `schema`, `card_key`, `recipe_id` | `fpline.t1-comparators/1`, the card key and a fixed recipe identifier |
| `persistence_rule`, `climatology_window_years`, `min_clim_history_years` | `annual` or `q4` according to prior support, 5 and 3 |
| `manifest_digest`, `series_digest`, `registry_epoch`, `minor_scale` | Pinned inputs, positive registry epoch and number of decimal places |
| `series_available_at`, `ytd_available_at` | Availability by the cutoff. Use null for YTD on annual unconditioned cards. |
| `index_ref`, `index_multiplier_millionths` | One of the references below and a positive integer. A null factor records a missing declared index. |
| `history` | Array of 2021–2025 rows with `year`, `support`, `respondent_id`, `kind`, `unit`, `value_minor`, `fact_id`, `fact_digest`, `published_at_unix_secs` and `vintage` (`as_of_cutoff`). Provide the latest eligible vintage per support. |

Page 700 revenue uses `oil_index_multiplier`. COS uses
`ppi_fg_ratio:WPUFD49207:2025/2024`. For either USD series, prefix the
reference with `captured:` to require the installed 2026 KA-RB-02
declaration. Use its `declaration_digest` for `series_digest` and the
retained anchor's latest supported second for `series_available_at`.
The service reconstructs the selected notice under the reader's current
rights and checks the supplied factor. COS uses the published annual
figures without the oil adjustment, rounded half-even to six places.
Missing or inaccessible evidence blocks the captured comparison, including
replay. Physical quantities (Dth and bbl-mi) use
`identity:physical_quantity` and 1000000.

The private `forecast show` opening includes `comparator_bundle` and the
commit time bounds. Its v3 registration commits the bundle digest before
the nowcast flag. Other registrations retain v2. The bundle distinguishes
captured series from declared ones. Historical observations, the manifest
and YTD operands are caller declarations. Their digests bind what was
supplied. Independent filing verification and review of the full card
population are separate steps.

### Review the retained T-1 receipts

An independent reviewer with public read, operator read, repair admin
and the necessary filing access can inspect a retained Shadow cut.
Keep the opening packet private.

```sh
fpline gate run GATE-CORE-12/M0/internal --cut-anchor-id "$cut" --items-file openings.json
```

Use one JSON array entry per comparator registration visible at that
cut. Include `registration_id`, `registration_key`, `request_digest`,
`input_anchor`, `cut_anchor_id`, `commitment_digest`, `receipt_cas_blake3`,
`receipt_policy_digest` and `receipt_proof_digest`. The input anchor is
the registration's original anchor. Obtain the receipt CAS digest from
`recorded_receipt.cas_blake3` in the private `forecast show` response
with `--verify-receipt --as-of "$cut"`.

The reviewer checks every opening, the retained roster, enrollment,
receipt and time window. A receipt window must start at or after the
latest supported commit time and end before 2027-02-26 00:00 UTC.
The read returns the manifest digest and verified count with zero skill
credit and `qualification=withheld`. Full M0 qualification also requires
independent first-disclosure evidence and coverage of the other families.
A public mirror can move a filing deadline earlier. A later fetch cannot
extend it.

### July 2027 evidence

For the batch `gate run GATE-CORE-12` path with `--policies-file` and
`--items-file`, supply the pinned policy, original keyed opening and
verified external receipt for each July target. Use the following item
fields in addition to the receipt and model inputs.

| Field | Meaning |
| --- | --- |
| `extra_cutoff_unix_secs` | Earliest supported BLS release of December 2026 PPI-FG |
| `index_order_unix_secs` | Earliest supported Commission order time |
| `earliest_verifiable_disclosure_unix_secs` | Earliest matching public disclosure |
| `cut_anchor_id` | Current retained review anchor |
| `stage` | `GATE-CORE-12/M0/internal` for the multiplier or `KA-RB-02/M0/ceiling-nowcast` for the ceilings |

The receipt must precede all three bounds and the M0 deadline. These
inputs require independently sourced clocks. The daemon checks their
ordering and the retained opening. It does not fetch release calendars.
An admitted ceiling also requires the original SYS-LIQ-2 key and
membership at the input cut. A successful audit with such rows returns
a separate `ceiling_nowcast` record with its own digest, review cut,
commitments, receipt digests and clock bounds. This record covers
mechanics and reproduction accuracy only. It carries zero skill credit.

## Resolve and independently verify

Start the daemon with both owner configurations:

```sh
fplined --role daemon --filing-config owner.json --forecast-log-config log-policy.json
```

Enroll the independent log before the family's forecast registrations. Register
and obtain the receipt before the target and first-disclosure cutoffs required
for counted eligibility. Source ingestion then uses the existing governed
capture and filing-admission APIs, including an admitted original-publication
witness. A retrieval time is insufficient publication evidence.

Attach the independent log receipt before resolving. After the original filing
has been admitted, let the service recover the observation and disclosure
evidence from the retained source:

```sh
fpline forecast receipt record fc_example --log-proof-hex "$LOG_PROOF_HEX" \
  --key "fpline1:sho.local.1:fc:C999001:page700-2027-receipt:FY2027:g0"
fpline forecast resolve fc_example --from-source \
  --key "fpline1:sho.local.1:fc:C999001:page700-2027-resolve:FY2027:g0"
fpline forecast show fc_example --verify
```

Use the actual returned registration ID and the receipt returned by the enrolled
independent log. Both writes require explicit, distinct canonical `fc` keys;
replace the illustrative world, respondent and question coordinates with the
deployment's values, and retain each key for retries of the same request.
`--from-source` requires that attached receipt. It selects the
original filing under the frozen source policy, authenticates the receipt and
its complete verified time window, and derives the declared outcome, source
digest and first-disclosure evidence. Caller-supplied outcome, disclosure,
receipt and correction fields are refused in this mode.

An optional `--as-of <anchor>` selects a retained source cut; otherwise the
current retained anchor is used. Both the receipt and the filing must be present
at that cut. An optional `--expect-anchor <anchor>` checks the current
`CELL-FCST` head before a fresh write. The stored resolution binds the selected
source anchor and its digest, and carries a native causal reference to the
source `CELL-FIL` head. Reuse the original idempotency key when retrying the
command. A matching retry rechecks current source permissions and independently
verifies the retained history before returning the existing result; it creates
no new resolution or anchor.

Receipt timing uses the verified uncertainty window. For an ordinary forecast,
a window that crosses the target start is refused instead of recording a
counted result from the receipt's nominal timestamp. The entire receipt window
must precede the source's earliest supported disclosure time. Explicit nowcasts
remain subject to their existing uncounted classification.

The source-derived write reports independently authenticated receipt evidence;
counted eligibility is reported only after the independent `show --verify`
read. The existing manual `forecast resolve` path remains available for submitted
resolution fields. The verifier checks those fields against the retained filing
and recomputes the outcome and score; an altered supplied outcome or source
digest cannot become verified evidence.

Each verification:

1. Resolves the requested retained anchor and the frozen registration policy.
2. Applies the authenticated reader's current disclosure policy to filing
   authority and source headers before source CAS reads.
3. Selects exactly one matching `AsOriginallyFiled` observation at the operational
   cut. Ambiguous, missing, later-admitted or wrong-selector data cannot supply
   the outcome. Nil facts, unknown precision and withdrawn observations refuse.
   Signed filed LAUF remains signed; no absolute-value or balancing rewrite is
   applied. Decimal mantissa and scale survive source selection and are converted
   once at the forecast scorer's canonical floating-point boundary.
4. Checks the retained raw source's BLAKE3 and SHA-256 identities and the actual
   publication-witness bytes. It uses the earliest supported public timestamp
   for the strict-precedence comparison and requires the complete publication
   interval to be available by the verification cut.
5. Verifies the enrolled log receipt and replays the retained resolution and
   correction history through the existing forecast score verifier.

Reads append no forecast record. Reopening the daemon requires current owner
configuration again; a retained policy snapshot does not restore revoked rights.
Changing source selectors changes the source policy digest. Deployment schema,
reader bindings and full source declarations also participate in the existing
authorization-epoch restart fence.

## Scope and evidence

The built-in adapter supports the five annual observations and three Q1 observations with
XBRL extraction provenance and an enrolled, independently witnessed transparency
log. It does not derive a fourth quarter, difference year-to-date values, infer a
missing member total, or convert an undeclared physical basis. It does not supply a fallback TSA verifier or accept
a local clock as independent timing. Other sources can continue to use an
explicitly installed verifier.

The disclosure-search policy is specifically the source owner's admitted
original-publication evidence for the exact observation. It is not a claim that
an arbitrary fetch timestamp proves first disclosure or that every external
publication channel was searched.

Paired `forecast.skill` can reuse this source-verification path when its separate
`SkillEvidenceOwner` is installed. Installing source selectors alone does not
provide the common eligible schedule, fallbacks or prospective-skill evidence.

The regression cases use synthetic governed XBRL captures, actual filing
admissions and signed independent-log fixtures. They cover source-derived writes,
causal source references, idempotent replay and restart, current source revocation,
earlier cuts, conflicting caller fields, missing receipts, receipt windows
crossing the target start, altered outcomes and source digests, missing
publication evidence, selector rebinding, physical basis mismatches, exact
dimension selection and signed filed LAUF. They establish behavior when executed;
synthetic evidence does not qualify an official source, a live forecast family
or a gate.
