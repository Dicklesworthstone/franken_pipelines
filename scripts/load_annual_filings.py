#!/usr/bin/env python3
"""Load whole archives of annual Form 2 and Form 6 filings into a running daemon.

Input: zip archives of the XBRL filings as FERC published them, such as
ferc2-xbrl-2025.zip and ferc6-xbrl-2025.zip from Catalyst Cooperative's "PUDL Raw
FERC Form 2" and "Form 6" (public domain). Quarterly filings are passed over.

For each annual filing this puts the document in ops/filings under the daemon's
data directory, named by its SHA-256, runs `fpline filing ingest` on it, and takes
its own copy away again. The daemon keeps the document. Filings go in by
publication time, so where a company filed twice the later one is stored last,
which is the one the page700 and page520 screens count. The company and the year
come from the filing. Running it again changes nothing: the key is the document's hash.

  FPLINE_SOCKET=... FPLINE_CREDENTIAL_FILE=... \\
    python3 scripts/load_annual_filings.py --data-dir DIR --world sho.local.1 ARCHIVE.zip...

The daemon needs FERC's taxonomy for each form and year; see "Annual filings from
FERC's own files" in crates/fpline-service/CONTRACT.md. A refused filing is listed
with the reason, the rest still go in, and the exit status is then 1.
--list shows what would be loaded and needs neither a daemon nor a data directory.
"""

import argparse
import collections
import hashlib
import json
import os
import re
import subprocess
import sys
import xml.etree.ElementTree as ET
import zipfile
from pathlib import Path

XBRLI = "{http://www.xbrl.org/2003/instance}"
ANNUAL = re.compile(r"_form(2|6)_Q4_(\d+)\.xbrl$")
# fpline stops waiting after ten seconds and says "Indeterminate". Asking again with the
# same key gives the first request's answer, so a slow filing is never stored twice.
ASKS = 30
Filing = collections.namedtuple("Filing", "published archive name form company year")


def company_and_year(raw, name):
    """The one company a filing names, and the last calendar year it reports on."""
    root = ET.fromstring(raw)
    companies = {node.text.strip() for node in root.iter(XBRLI + "identifier")}
    years = set()
    for period in root.iter(XBRLI + "period"):
        start, end = (period.findtext(XBRLI + part, "").strip() for part in ("startDate", "endDate"))
        if start[4:] == "-01-01" and end == start[:4] + "-12-31":
            years.add(int(start[:4]))
    if len(companies) != 1 or not years:
        sys.exit(f"load_annual_filings: {name} names {len(companies)} companies and {len(years)} calendar years")
    return companies.pop(), max(years)


def annual_filings(archives):
    found = []
    for path in archives:
        with zipfile.ZipFile(path) as archive:
            for name in archive.namelist():
                match = ANNUAL.search(name)
                if match:
                    company, year = company_and_year(archive.read(name), name)
                    found.append(Filing(int(match.group(2)), path, name, match.group(1), company, year))
    return sorted(found)


def staging_folder(data_dir):
    if not data_dir.is_dir():
        sys.exit(f"load_annual_filings: {data_dir} is not a folder")
    folder = data_dir
    for part in ("ops", "filings"):
        folder = folder / part
        folder.mkdir(mode=0o700, exist_ok=True)
    return folder


def ingest(fpline, world, folder, filing, raw):
    """Load one filing. Returns None, or why the daemon refused it."""
    digest = hashlib.sha256(raw).hexdigest()
    staged = folder / f"{digest}.xbrl"
    with open(os.open(staged, os.O_WRONLY | os.O_CREAT | os.O_TRUNC, 0o600), "wb") as out:
        out.write(raw)
    argv = [fpline, "--json", "filing", "ingest", "--record-kind", "xbrl_instance",
            "--staged-xbrl-sha256", digest, "--cid", filing.company, "--report-year", str(filing.year),
            "--key", f"fpline1:{world}:raw:annual:{digest}:NT:g0"]
    try:
        for _ in range(ASKS):
            run = subprocess.run(argv, capture_output=True, text=True, check=False)
            if run.returncode == 0:
                return None
            try:
                refusal = json.loads(run.stdout)["refusal"]
                title, why = refusal["title"], refusal["why"]
            except (ValueError, KeyError, TypeError):
                return f"exit {run.returncode}: {(run.stderr or run.stdout).strip()[:300]}"
            if title != "Indeterminate":
                break
        return f"{title}: {why}"
    finally:
        staged.unlink()


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("archives", type=Path, nargs="+", metavar="ARCHIVE.zip")
    ap.add_argument("--data-dir", type=Path, help="the daemon's data directory")
    ap.add_argument("--world", help="the daemon's world, such as sho.local.1")
    ap.add_argument("--fpline", default="fpline", help="the fpline program (default: the one on PATH)")
    ap.add_argument("--list", action="store_true", help="show the filings and stop")
    args = ap.parse_args()

    filings = annual_filings(args.archives)
    if args.list:
        for filing in filings:
            print(f"Form {filing.form} {filing.year} {filing.company} {filing.published} {filing.name}")
        return 0
    if not (args.data_dir and args.world):
        ap.error("loading needs --data-dir and --world")
    folder, refused = staging_folder(args.data_dir), []
    for filing in filings:
        with zipfile.ZipFile(filing.archive) as archive:
            why = ingest(args.fpline, args.world, folder, filing, archive.read(filing.name))
        if why:
            refused.append(filing)
            print(f"refused Form {filing.form} {filing.year} {filing.company}: {why}", file=sys.stderr)
    print(f"{len(filings) - len(refused)} of {len(filings)} annual filings loaded, {len(refused)} refused")
    return 1 if refused else 0


if __name__ == "__main__":
    sys.exit(main())
