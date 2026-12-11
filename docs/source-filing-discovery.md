# Discover captured filing facts

`filing query --source extracted` lists the source-extracted facts that previously
required an already-known content-addressed `ff_` identifier. It uses the same
captured filing authority and current disclosure policy as the typed readers.
The daemon must have an owner-installed `FilingReadConfig`, or the corresponding
`--filing-config` deployment file, for the authenticated principal.

Select the exact admitted parser and version and an explicit decision cutoff:

```sh
fpline filing query \
  --source extracted \
  --parser ADMITTED_PARSER --parser-version ADMITTED_VERSION \
  --vintage-policy latest-as-known-at \
  --decided-at-unix-secs DECISION_UNIX_SECONDS \
  --company-id C000118 --form-kind FORM-2 --schedule 520 \
  --report-year-min 2025 --report-year-max 2025 \
  --as-of INPUT_ANCHOR --limit 20
```

Substitute the parser identifiers used by the actual extraction, the retained
anchor and the original decision time in signed Unix seconds. The decision
cutoff must be no later than the anchor's observed record time or the current
owner clock. Use `--vintage-policy as-originally-filed` to select the original
issuer version. Neither policy grants hindsight into information that was
unavailable to the original decider.

`--concept '{namespace}local-name'` matches an exact expanded XBRL concept.
`--schedule` matches the admitted extraction's page. Form names include
`FORM-2`, `FORM-2A`, `FORM-3Q`, `FORM-6` and `FORM-6Q`.
Reporting-year filters require duration boundaries aligned to midnight in a
retained fixed-offset reporting convention. An instant, an unaligned duration
or a period without that convention refuses instead of guessing its reporting
year. Omit the year filters to inspect those records and their exact periods.

Each row preserves its typed value, raw token, accuracy, period, locator,
issuer vintage, captured source SHA-256, CAS identities and extraction mapping.
Its `selection` object adds the operational selection digest, vintage policy,
admission witness, revision witnesses and material source hashes. These are
source-backed selections, not scalar projection rows.

Rows are sorted by canonical `ff_` ID. Repeat the same selectors and filters
with the returned `next_cursor` as `--cursor`; `--limit` may change. The cursor
retains the first page's anchor even if the ledger advances. Changing the
principal, owner scope, disclosure policy, registry or selection arguments
invalidates it. A null cursor ends the result. Pages contain at most 100 rows
and at most 768 KiB of encoded rows; an individually oversized row refuses.

Every page rechecks current source rights across the complete retained filing
scope before opening source archives. If a source in that scope is withheld,
the query refuses without rows or a continuation. This conservative rule keeps
a hidden amendment from making a superseded value appear current. It also
means an unrelated withheld source in the same configured scope can prevent
discovery; narrower per-cell authorization is not implemented by this route.

Omitting `--source`, or specifying `--source projection`, preserves the existing
scalar projection query. Exact amount bounds and `--aggregate` apply only to
that mode. Extracted-only selectors supplied to the projection mode refuse
instead of being silently ignored. `filing query --schema` and `--help` describe
both modes.
