# FERC eCollection parser fixture

The XML fixture preserves the observed first item and channel prefix from the public
https://ecollection.ferc.gov/api/rssfeed response inspected on 2026-12-02 US Eastern
(2026-12-03 UTC). Only the two closing tags were appended to make the excerpt a
standalone XML document. The original response was HTTP 200, content type
application/atom+xml; charset=utf-8, 1,126,828 bytes, with source SHA-256
`d0d061966db7da81baab3ff8861c7eed2bebe47736c19bbcc06d1c2db3482d16`.

The retained source prefix occupies bytes 0 through 1940 (exclusive).
The fixture is an excerpt, not the full response, and its digest is distinct from
that original response digest. It is not the 2026-11-27 known-answer inventory,
a production HarvestRun, a permission grant, or independent publication evidence.
The feed-reported pubDate and Atom updated fields are source assertions retained
for parser tests; neither is replaced by an inspection or retrieval time.

The official structured ferc:xbrlFiling fields and its ferc:xbrlFile children,
not HTML in description or the generic item link, identify the submission and
its public download descriptors. FERC is the publisher. This fixture alone grants
no download, source-operation, filing admission or complete-cohort authority.
