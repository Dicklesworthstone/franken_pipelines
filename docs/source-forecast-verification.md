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
