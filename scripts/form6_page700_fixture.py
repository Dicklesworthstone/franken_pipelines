#!/usr/bin/env python3
"""Cut one company's annual Form 6 filings down to the facts of Page 700.

Input: ferc6-xbrl-<year>.zip from Catalyst Cooperative's "PUDL Raw FERC Form 6"
(public domain), the annual filings as FERC published them. They name the people
who signed them.

Output: <prefix>-<year>.xbrl for each year, cut by form2_page520_fixture.py:
the root element, the taxonomy reference, every fact of a Page 700 element, and
the contexts and units those facts use, character for character. A company that
filed a year twice is refused, so that no filing is picked silently.

  python3 scripts/form6_page700_fixture.py --filings DIR --company C000069 \\
    --years 2024 2025 --out DIR --prefix nustar

Never uses the network. The files depend only on the inputs.
"""

import argparse
import hashlib
import re
import sys
import tomllib
import zipfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from form2_page520_fixture import MAPS, cut  # noqa: E402


def page_700_elements():
    found = set()
    for path in MAPS.glob("form6-p700-*.toml"):
        found |= {row["concept"].split("}")[1] for row in tomllib.loads(path.read_text())["concepts"]}
    return found


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--filings", type=Path, required=True)
    ap.add_argument("--company", required=True)
    ap.add_argument("--years", type=int, nargs="+", required=True)
    ap.add_argument("--out", type=Path, required=True)
    ap.add_argument("--prefix", required=True)
    args = ap.parse_args()

    company = re.compile(rb"<(?:\w+:)?identifier\b[^>]*>\s*" + re.escape(args.company.encode()) + rb"\s*<")
    for year in args.years:
        with zipfile.ZipFile(args.filings / f"ferc6-xbrl-{year}.zip") as archive:
            annual = [name for name in archive.namelist() if re.search(r"_form6_Q4_\d+\.xbrl$", name)]
            found = [(name, raw) for name in annual if company.search(raw := archive.read(name))]
        if len(found) != 1:
            sys.exit(f"form6_page700_fixture: {len(found)} annual filings by {args.company} for {year}")
        name, raw = found[0]
        small, _, facts = cut(raw, page_700_elements())
        path = args.out / f"{args.prefix}-{year}.xbrl"
        with path.open("xb") as out:
            out.write(small)
        print(f"{path.name}: {facts} facts, {len(small)} of {len(raw)} bytes, from {name}")
        print(f"  filed {hashlib.sha256(raw).hexdigest()}\n  cut   {hashlib.sha256(small).hexdigest()}")


if __name__ == "__main__":
    main()
