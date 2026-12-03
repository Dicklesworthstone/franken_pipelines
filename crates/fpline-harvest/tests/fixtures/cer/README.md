# CER gas parser regression excerpts

These files contain original header and complete record bytes extracted from
Canada Energy Regulator public gas throughput CSVs. Quoted CRLF, UTF-8 BOM,
trailing decimal zeros and long decimal spellings remain unchanged. Each JSON
sidecar records the full response SHA-256, response byte count, retrieval time,
source URL, original record byte ranges and the excerpt SHA-256. Ranges are
zero-based and end-exclusive. The excerpt concatenates those exact ranges in
source order; its own parser locators refer to the excerpt, not the full source.

Attribution: Canada Energy Regulator. Source licence reference: Open Government
Licence – Canada, https://open.canada.ca/en/open-government-licence-canada.

These small excerpts are not complete official snapshots or evidence of a
historical publication vintage. Retrieval times and HTTP Last-Modified are not
independent publication evidence. Tests use explicitly synthetic schema,
revision, admission, licence-grant and publication records. They prove only
parsing/arithmetic/selection behavior for the supplied bytes. They do not
qualify live collection, source rights, a complete series, or any release gate.
