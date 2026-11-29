# Repro commands, audit batch B6-authority-safety (auditor-A6), run 20261127T235105Z, executed 2026-11-28 UTC

B=planning/mor/.mor/run-20261127T235105Z/repro/B6-authority-safety   (under /Users/jemanuel/projects/franken_pipelines)

## eCFR currency (titles 18 and 49 up to date as of 2026-11-25)
curl -s -A generic-research-client https://www.ecfr.gov/api/versioner/v1/titles.json -o $B/downloads/titles.json

## Section text (independent re-retrieval; same versioner endpoint family as E121/E099)
for s in 49:192:192.3 49:192:192.631 49:192:192.801 49:192:192.803 49:192:192.805 49:192:192.619 \
         49:192:192.624 49:192:192.933 49:192:192.553 49:192:192.712 49:192:192.18 49:192:192.607 \
         49:195:195.2 49:195:195.446 49:195:195.406 49:195:195.452 \
         18:358:358.1 18:358:358.2 18:358:358.3 18:358:358.4 18:358:358.5 18:358:358.6 18:358:358.7 \
         18:388:388.113 18:284:284.13; do
  curl -s --compressed -A generic-research-client \
    "https://www.ecfr.gov/api/versioner/v1/full/2026-11-25/title-$t.xml?part=$p&section=$sec" -o $B/downloads/ecfr/sec_$sec.xml
done
curl ... "https://www.ecfr.gov/api/versioner/v1/full/2026-11-25/title-18.xml?part=1c" -o $B/downloads/ecfr/part_1c.xml
python3 -I $B/scripts/xml2txt.py $B/downloads/ecfr/*.xml

## Amendment histories (latest content version per section)
curl ... "https://www.ecfr.gov/api/versioner/v1/versions/title-49.json?part=192|195"  -> downloads/ecfr/versions_49_*.json
curl ... "https://www.ecfr.gov/api/versioner/v1/versions/title-18.json?part=358|388"  -> downloads/ecfr/versions_18_*.json
Result: 192.3 2026-03-16; 192.553 2016-12-19; 192.619 2022-10-05; 192.624 2026-08-03; 192.631 2017-03-24;
192.712 2023-05-24; 192.801/803 2016-12-19; 192.805 2023-05-24; 192.933 2026-03-16; 195.2 2025-05-20;
195.406 2026-03-16; 195.446 2017-05-31; 195.452 2023-08-01; 358.* and 388.113 unchanged within the versioner window
(earliest 2017-01-03 / 2020-02-25).

## Pending rulemaking found during bounded defeater check
curl ... "https://www.federalregister.gov/api/v1/documents/2026-13805.json?..." -> downloads/fr_2026-13805.json
  Proposed Rule, 91 FR 42272, 2026-07-08, Docket PHMSA-2025-0019, comments closed 2026-09-08 (NPRM, not in force).
curl ... "https://www.federalregister.gov/documents/full_text/text/2026/07/08/2026-13805.txt" -> downloads/fr_2026-13805.txt
  Amendatory items: "8. Revise Sec. 192.712", "10. Revise Sec. 192.714", "12. Revise Sec. 192.933" (to a one-sentence
  pointer to 192.712 and 192.714), "24. Add Sec. 195.453", among others. Inline python3 -I searches recorded in the
  audit records.
curl ... "https://www.federalregister.gov/api/v1/documents/2026-08060.json?..."
  Rule, 91 FR 21973, 2026-04-24: PHMSA interpretation requests are posted publicly with comment (49 CFR 190).

## NBPL boundary-share recomputation (C124)
curl -s -A generic-research-client https://www.cer-rec.gc.ca/open/energy/throughput-capacity/foothills-throughput-and-capacity.csv -o $B/downloads/cer/foothills.csv
  (Last-Modified 2026-11-18; data end 2026-09-30)
curl -s -A generic-research-client https://s3.us-west-2.amazonaws.com/pudl.catalyst.coop/nightly/ferc2_xbrl.sqlite.zip -o $B/downloads/pudl/ferc2_xbrl.sqlite.zip; unzip
python3 -I $B/scripts/nbpl_boundary_share.py $B/downloads/cer/foothills.csv $B/downloads/pudl/ferc2_xbrl.sqlite > nbpl_boundary_share_out.txt
  Monchy / NBPL (C000626) p.520 total receipts: 2021 20.4%, 2022 22.2%, 2023 13.9%, 2024 13.0%, 2025 13.8%.
  Monchy mean 0.40 Bcf/d over 2026-01-01..2026-09-30 (273 days).
Inline: Kingsgate / GTN (C000516) p.520 receipts 2021-2025: 81.5%, 82.5%, 80.3%, 78.4%, 79.3%.

## Web checks
WebSearch x2 for PHMSA CRM FAQ / interpretations on automated or AI controllers: none found.
WebFetch of the PHMSA 2018 CRM FAQ PDF: HTTP 403 (phmsa.dot.gov blocks scripts, E049); Wayback not fetchable.
