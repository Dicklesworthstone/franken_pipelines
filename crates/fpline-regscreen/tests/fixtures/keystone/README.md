# Keystone published-number excerpts (KA-RB-03)

`keystone-2020-2025-excerpt.csv` contains the original header and every record
for 2020 to 2025 from Canada Energy Regulator's public
`keystone-throughput-and-capacity.csv`: 72 months, each with a `domestic heavy`,
a `domestic light` and a `total` row. The bytes are unchanged: UTF-8 BOM, CRLF
and the long decimal spellings. The JSON sidecar records the full response's
SHA-256 and byte count, the retrieval time, the source URL and each record's
original byte range. Ranges are zero-based and end-exclusive, and the records
are contiguous in the source.

Attribution: Canada Energy Regulator. Source licence reference: Open Government
Licence – Canada, https://open.canada.ca/en/open-government-licence-canada.

`form6-line11.json` records Form 6 Page 700 line 11 (interstate barrels) as
Keystone filed it for each year from 2020 to 2025. 2020 is legacy DBF
respondent 286 ("TransCanada Keystone Pipeline, LP"), row 110, current-year
column. 2021 to 2025 are the `NumberOfBarrelsReceivedAndDeliveredOutInterstate`
fact in the C001060 XBRL filing, filed as "South Bow (USA) LP". The source is
Catalyst Cooperative's public-domain archive of FERC's submissions, Zenodo
record 21965243. The file names each archive and its md5, each filing member
and its SHA-256, and each fact's element, period, unit, decimals and
prior-year column. It was written by a script from those archives, not typed
in.

These files are not an admitted CER snapshot, an admitted Form 6 selection or
evidence of a publication vintage. The retrieval time is a file modification
time. The test that reads them, `tests/keystone_published.rs`, uses a
synthetic source pin. It shows only that this crate's arithmetic reconciles
these published numbers. It is not the KA-RB-03 gate run, which must use
captures the daemon admitted.
