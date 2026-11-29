"""Fetch eCFR sections (versioner API, content date 2026-11-25) into ../downloads and print plain text.

Usage: python3 -I fetch_ecfr.py <downloads_dir>
"""
import re
import sys
import urllib.request
from pathlib import Path

OUT = Path(sys.argv[1])
SPECS = [
    (18, "284", "284.12"), (18, "284", "284.8"), (18, "154", "154.501"), (18, "284", "284.7"),
    (18, "1c", "1c.1"), (49, "192", "192.933"), (49, "195", "195.406"), (49, "192", "192.939"),
    (49, "195", "195.452"), (18, "358", "358.2"), (18, "358", "358.6"),
]
for title, part, sec in SPECS:
    url = f"https://www.ecfr.gov/api/versioner/v1/full/2026-11-25/title-{title}.xml?part={part}&section={sec}"
    req = urllib.request.Request(url, headers={"User-Agent": "Mozilla/5.0 (compatible; regulation-reader)", "Accept": "application/xml, text/xml, */*", "Accept-Encoding": "gzip"})
    try:
        resp = urllib.request.urlopen(req, timeout=60)
        data = resp.read()
        if resp.headers.get("Content-Encoding") == "gzip":
            import gzip
            data = gzip.decompress(data)
    except Exception as e:  # noqa: BLE001
        print(f"FAIL {sec}: {e}")
        continue
    p = OUT / f"ecfr_t{title}_{sec}.xml"
    p.write_bytes(data)
    txt = re.sub(r"<[^>]+>", " ", data.decode("utf-8", "replace"))
    txt = re.sub(r"\s+", " ", txt)
    (OUT / f"ecfr_t{title}_{sec}.txt").write_text(txt)
    print(f"OK {sec}: {len(data)} bytes -> {p.name}")
