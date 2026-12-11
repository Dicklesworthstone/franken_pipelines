# Verify forecast scores against original Page 700 filings

The daemon can verify a registered Page 700 cost-of-service forecast directly
against retained, source-extracted Form 6 filings. The owner installs source
selectors before the outcome exists. `forecast show --verify` then selects the
original issuer vintage, recovers the actual monetary observation, checks its
publication witness, verifies the independently witnessed transparency-log
receipt, and recomputes the score and counted disposition.

This path does not require an application to implement `ForecastReadVerifier`.
An explicitly installed custom verifier continues to take precedence.

## Configure a source before publication

Use owner deployment schema `fpline.filing-deployment/13`. It retains every field
from version 12 and requires `forecast_filing_sources`, which may be empty. A row
selects an already configured reader and freezes the interpretation of a future
filing. For example, the following is one row in that array, with synthetic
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
  "member_role": "reported"
}
```

Use the actual reviewed mapping SHA-256, parser identity and column for the
deployment. `member_role` accepts `reported` or `total`; individual component
members cannot replace the filed total. The supported target is the USD monetary
value at Form 6, Page 700, line 9, with quantity `page700_cos`. The respondent,
exact duration, parser, map, column and role must match the admitted extraction.

The configuration accepts no outcome value, fact ID, publication timestamp,
source-result digest or receipt. It grants no source permission. The configured
reader must retain the necessary current rights for the original evidence.

Print the source policy coordinates before registering:

```sh
fplined --role daemon --filing-config owner.json --print-filing-forecast-policies
fplined --role daemon --forecast-log-config log-policy.json --print-forecast-log-policies
```

These are separate local configuration reads. The first prints
`fpline.filing-forecast-policies/1` with each question, respondent, target period,
source locator and `source_policy` digest. It opens no service state and issues
no credentials. The second prints the independently pinned log policies using
the existing [forecast log configuration](forecast-log-receipts.md).

The registration's `resolution_policy` freezes the source manifest's
`source_locator`, `target_end_unix_secs`, `source_policy`,
`vintage: "first_published"`, and
`first_disclosure_search: "ferc.ecollection.original-publication/1"`. Supply the
registration's information cutoff and the enrolled log's `time_policy` as well.
The registration's question, respondent and target start must match the source
declaration. Source policy identity binds all selectors and the original decision
scope; changing any of them cannot reinterpret an earlier frozen forecast.

For owner integrations, `FilingForecastSource::source_policy_digest()` and
`resolution_rule(information_cutoff, time_policy)` expose the same contract.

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
its complete verified time window, and derives the monetary outcome, source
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
   the outcome.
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

The built-in adapter currently supports original Form 6 Page 700 line 9 USD
observations with XBRL extraction provenance and an enrolled, independently
witnessed transparency log. It does not supply a fallback TSA verifier or accept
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
publication evidence, and selector rebinding. They establish behavior when
executed; synthetic evidence does not qualify an official source, a live forecast
family or a gate.
