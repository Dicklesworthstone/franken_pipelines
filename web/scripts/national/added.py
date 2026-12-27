"""
Writes the large pipelines that EIA never drew, from Texas's list of the lines it oversees, for `network.drawing` to put with EIA's own.

    python3 added.py TWIN SOURCES [OUT]

A line is added only if nothing on EIA's map has its name. EIA draws others, such as Gulf Coast Express, kilometres from where they are;
those are EIA's lines still, and `laid.py` finds their size by name.
"""
import gzip
import json
import os
import re
import sys
from collections import defaultdict

import finer
import network

HERE = os.path.dirname(os.path.abspath(__file__))
CORNER = 10  # metres a line may leave its filed route by

# {what `finer.SYSTEMS` calls it: (product, operator and label as EIA would have them, its first full year)}. A line that opens during a year
# carries little of that year's gas, and the solver knows only whole years.
LINES = {
    "Permian Highway": ("gas", "Permian Highway Pipeline", "Intrastate", 2021),  # Kinder Morgan: open since 1 January 2021
    "Whistler": ("gas", "Whistler Pipeline", "Intrastate", 2022),  # MPLX and WhiteWater: July 2021
    "Matterhorn Express": ("gas", "Matterhorn Express Pipeline", "Intrastate", 2025),  # WhiteWater: 1 October 2024
    "Wink to Webster": ("crude", "WINK TO WEBSTER PIPELINE", "Wink to Webster", 2022),  # ExxonMobil and others: the last part in early 2022
    "Arbuckle II": ("hgl", "ONEOK", "Arbuckle II", 2021),  # ONEOK: 2020
}


def namesakes(lines):
    """Lines of EIA's that have the name of one to be added: there should be none."""
    return sorted({(system, l.operator, l.label) for system, (layer, *_) in LINES.items() for l in lines[layer] if re.search(rf"\b{system}\b", f"{l.operator} {l.label}", re.I)})


def paths(found):
    """The filed routes of the lines to add, by name: {system: [points in metres]}, each size on its own and end to end."""
    out = defaultdict(list)
    for row, lines in found.items():
        if row[1] in LINES and finer.PRODUCTS[row[2]] == LINES[row[1]][0] and finer.is_open(row):
            out[row[1]] += finer.joined(lines)
    return dict(out)


def main(twin, sources, out):
    if there := namesakes(network.load(f"{twin}/Geography.sqlite")):
        raise SystemExit(f"EIA has drawn {there} by now. Take them out of LINES")
    finer.fetch(sources)
    found, _ = finer.records(sources, "texas-pipelines", finer.texan)
    routes, lines = paths(found), []
    if missing := LINES.keys() - routes.keys():
        raise SystemExit(f"Texas's list has no {missing}")
    for system, (layer, operator, label, since) in LINES.items():
        for line in routes[system]:
            points = [[round(v, 6) for v in network.lonlat(*p)] for p in finer.thin(line, CORNER)]
            lines.append({"system": system, "layer": layer, "operator": operator, "label": label, "since": since, "points": points})
        print(f"{system}: {sum(map(finer.miles, routes[system])):.1f} miles in {len(routes[system])} pieces")
    with open(out, "wb") as f, gzip.GzipFile(fileobj=f, mode="wb", mtime=0, filename="") as z:
        z.write(json.dumps({"source": "Railroad Commission of Texas, pipelines in service", "retrieved": "2026-12-26", "lines": lines}, separators=(",", ":")).encode())


if __name__ == "__main__":
    main(sys.argv[1], sys.argv[2], sys.argv[3] if len(sys.argv) > 3 else network.ADDED)
