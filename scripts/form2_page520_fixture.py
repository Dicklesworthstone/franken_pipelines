#!/usr/bin/env python3
"""Cut every annual Form 2 down to the facts of its gas account, Page 520.

Input: ferc2-xbrl-2021.zip to ferc2-xbrl-2025.zip from Catalyst Cooperative's
"PUDL Raw FERC Form 2" (public domain), the annual filings as FERC published them.
A whole year is about 200 MB and names the people who signed each filing.

Output: one zip holding, for each filing, its root element, taxonomy reference,
every fact of a Page 520 element (other pages use some of them too), and the
contexts and units those facts use, copied
character for character. filings.csv lists the company, year, publication
second and the SHA-256 of the filed document and of the cut one. Each cut is
parsed again and compared with the original before it is written.

  python3 -I scripts/form2_page520_fixture.py --filings DIR --out FILE.zip

Never uses the network. The contents and their order depend only on the inputs.
"""

import argparse
import csv
import hashlib
import io
import re
import sys
import tomllib
import xml.etree.ElementTree as ET
import zipfile
from pathlib import Path

MAPS = Path(__file__).resolve().parent.parent / "registries/ferc_xbrl_concepts"
XBRLI = "{http://www.xbrl.org/2003/instance}"
NAME = re.compile(r"_form2_Q4_(\d+)\.xbrl$")


def page_520_elements():
    found = set()
    for path in MAPS.glob("form2-p520-*.toml"):
        found |= {row["concept"].split("}")[1] for row in tomllib.loads(path.read_text())["concepts"]}
    return found


def canonical(node):
    """An element without the whitespace between its children."""
    text = node.text if len(node) == 0 else (node.text or "").strip()
    return (node.tag, tuple(sorted(node.attrib.items())), text, tuple(canonical(child) for child in node))


def pieces(root, elements):
    facts = [node for node in root if node.tag.split("}")[1] in elements]
    contexts, units = {f.get("contextRef") for f in facts}, {f.get("unitRef") for f in facts}
    kept = [n for n in root if n.tag == XBRLI + "context" and n.get("id") in contexts]
    kept += [n for n in root if n.tag == XBRLI + "unit" and n.get("id") in units]
    return kept, facts


def cut(raw, elements):
    text = raw.decode("utf-8-sig")
    root = ET.fromstring(raw)
    supporting, facts = pieces(root, elements)
    start = re.search(r"<(?:\w+:)?xbrl\b[^>]*>", text)
    out = ['<?xml version="1.0" encoding="utf-8"?>', start.group(0)]
    out += re.findall(r"<(?:\w+:)?schemaRef\b[^>]*?/>|<(?:\w+:)?schemaRef\b[^>]*>\s*</(?:\w+:)?schemaRef>", text)
    for kind in ("context", "unit"):
        wanted = {n.get("id") for n in supporting if n.tag == XBRLI + kind}
        for block in re.finditer(rf"<((?:\w+:)?{kind})\b[^>]*?\bid=\"([^\"]+)\"[^>]*>.*?</\1>", text, re.S):
            if block.group(2) in wanted:
                out.append(block.group(0))
    for element in re.finditer(r"<((?:\w+:)?(\w+))\b[^>]*?(?:/>|>[^<]*</\1>)", text):
        if element.group(2) in elements:
            out.append(element.group(0))
    out.append("</" + re.match(r"<([\w:]+)", start.group(0)).group(1) + ">")
    small = ("\n".join(out) + "\n").encode()
    again = pieces(ET.fromstring(small), elements)
    if [sorted(map(canonical, part)) for part in again] != [sorted(map(canonical, part)) for part in (supporting, facts)]:
        sys.exit("form2_page520_fixture: a cut filing does not match its original")
    return small, root, len(facts)


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--filings", type=Path, required=True)
    ap.add_argument("--out", type=Path, required=True)
    args = ap.parse_args()

    elements = page_520_elements()
    listing, files, facts = [], {}, 0
    for year in range(2021, 2026):
        with zipfile.ZipFile(args.filings / f"ferc2-xbrl-{year}.zip") as archive:
            for name in sorted(archive.namelist()):
                published = NAME.search(name)
                if not published:
                    continue
                raw = archive.read(name)
                small, root, count = cut(raw, elements)
                companies = {node.text.strip() for node in root.iter(XBRLI + "identifier")}
                if len(companies) != 1:
                    sys.exit(f"form2_page520_fixture: {name} names {len(companies)} companies")
                company, facts = companies.pop(), facts + count
                short = f"{year}/{company}-{published.group(1)}.xbrl"
                if short in files:
                    sys.exit(f"form2_page520_fixture: two filings would be {short}")
                files[short] = small
                digests = [hashlib.sha256(data).hexdigest() for data in (raw, small)]
                listing.append([short, company, year, published.group(1), *digests])

    table = io.StringIO()
    writer = csv.writer(table, lineterminator="\n")
    writer.writerow(["file", "company", "year", "published_unix_secs", "filed_sha256", "sha256"])
    writer.writerows(sorted(listing))
    with zipfile.ZipFile(args.out, "w", zipfile.ZIP_DEFLATED, compresslevel=9) as out:
        for name, data in [("filings.csv", table.getvalue().encode()), *sorted(files.items())]:
            entry = zipfile.ZipInfo(name, (1980, 1, 1, 0, 0, 0))
            entry.compress_type, entry.external_attr = zipfile.ZIP_DEFLATED, 0o644 << 16
            out.writestr(entry, data)
    print(f"{len(files)} filings, {facts} Page 520 facts, {sum(map(len, files.values()))} bytes, {args.out.stat().st_size} zipped")


if __name__ == "__main__":
    main()
