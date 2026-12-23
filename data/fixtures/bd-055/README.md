# Form 6 and Form 2 fixtures

## Form 6

`form6-2025-04-01/` is FERC's Form 6 taxonomy form-6-2025-04-01, all 156 files, with the seven XBRL International
schemas it imports. Folders repeat each document's web address. The bytes are as published.

- FERC's files: `form-6-2025-04-01.zip` inside `ferc6-xbrl-taxonomies.zip`, Catalyst Cooperative, "PUDL Raw FERC
  Form 6", https://zenodo.org/records/21965243 (public domain; md5 405f57133de268e2ddfd99004942f479).
- `www.xbrl.org/`: https://www.xbrl.org/2003/, /2005/ and /dtr/type/. Copyright XBRL International; see the notice
  in each file and https://www.xbrl.org/legal.

`kpl-northern-states-2025.xbrl` is KPL Northern States, LLC's Form 6 for 2025, a public filing, from
`ferc6-xbrl-2025.zip` in the same record (md5 8bc90b2b18b900bc52bd347df643ee6d). The filed document has SHA-256
8ebe20ef2327eafe17b1db2a146cc17aa0fa481e51d189acb5f38b8730c6738c. This copy leaves out 18 facts that name
people or give their addresses, telephone numbers and signatures. Nothing else is changed, so it is not the filed
document and its own SHA-256 differs.

## Form 2

`form2/form-2-*.zip` are FERC's four Form 2 taxonomies, each zip as published, from `ferc2-xbrl-taxonomies.zip` in
Catalyst Cooperative's "PUDL Raw FERC Form 2", https://zenodo.org/records/23296841 (public domain).

`form2/standards/` holds the two imported schemas that the Form 6 folder above does not have:

- `www.xbrl.org/2006/ref-2006-02-27.xsd`, copyright XBRL International, as above.
- `xbrl.fasb.org/srt/2019/elts/srt-types-2019-01-31.xsd`, unchanged from http://xbrl.fasb.org/srt/2019/elts/. FASB's
  Authorized Uses notice is in `xbrl.fasb.org/NOTICE.txt`.

`form2/page520-filings.zip` has all 553 annual Form 2 filings for 2021 to 2025 in the same Zenodo record, cut down by
`scripts/form2_page520_fixture.py`. Each keeps its company, taxonomy reference and every fact of a Page 520 element,
with the contexts and units those facts use. Other pages use some of the same elements, and those facts are kept too.
Facts that name people are gone with the rest. `filings.csv` inside gives the company, year, publication time, and the
SHA-256 of the filed document and of the cut one. These are not the filed documents.
