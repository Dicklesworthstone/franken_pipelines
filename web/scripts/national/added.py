"""
Writes the large pipelines that EIA never drew, for `network.drawing` to put with EIA's own: those in Texas's list of the lines it
oversees, and Mountain Valley, whose route a county it runs through publishes.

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

import numpy as np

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
    "Wink to Webster": ("crude", "Wink to Webster Pipeline", "Wink to Webster", 2022),  # ExxonMobil and others: the last part in early 2022
    "Arbuckle II": ("hgl", "ONEOK", "Arbuckle II", 2021),  # ONEOK: 2020
}
# The same for lines outside Texas, and then: the route's file in SOURCES, where it starts, its miles and its size as approved, whose route it
# is, as the page has it, and whom it meets at its start and at its end: (the company as EIA has it, how many metres off its lines may be drawn).
# FERC's certificate for Mountain Valley, CP16-10 of 13 October 2017: 303.5 miles of 42-inch pipe from Equitrans at Mobley to Transco's Station
# 165. It joins Columbia's WB line at mile 77.6, near where the two cross as drawn. Open since 14 June 2024. EIA's drawing ends some years before.
ELSEWHERE = {
    "Mountain Valley": ("gas", "Mountain Valley Pipeline", "Interstate", 2025, "mountain-valley/route.geojson", (-80.543, 39.5625), 303.5, 42, "that Roanoke County, Virginia publishes",
                        [("Equitrans Inc", 2000), ("Transcontinental Gas PL", 1000)]),
}
APART = 100  # metres between two pieces of one published route that are still one pipe


def namesakes(lines):
    """Lines of EIA's that have the name of one to be added: there should be none."""
    return sorted({(system, l.operator, l.label) for system, (layer, *_) in {**LINES, **ELSEWHERE}.items() for l in lines[layer] if re.search(rf"\b{system}\b", f"{l.operator} {l.label}", re.I)})


def paths(found):
    """The filed routes of the lines to add, by name: {system: [points in metres]}, each size on its own and end to end."""
    out = defaultdict(list)
    for row, lines in found.items():
        if row[1] in LINES and finer.PRODUCTS[row[2]] == LINES[row[1]][0] and finer.is_open(row):
            out[row[1]] += finer.joined(lines)
    return dict(out)


def end_to_end(pieces, start):
    """A route's pieces as one line from `start`: the longest, and at each end of it whatever goes on from there, the longest first. The
    rest, such as the short pipes into a station, are left out."""
    pieces = sorted(map(np.asarray, pieces), key=finer.miles, reverse=True)
    line, rest = pieces[0], pieces[1:]
    grown = True
    while grown:
        grown = False
        for i, p in enumerate(rest):
            for a, b in ((line, p), (line, p[::-1]), (p, line), (p[::-1], line)):
                if np.hypot(*(a[-1] - b[0])) <= APART:
                    line, grown = np.concatenate([a, b]), True
                    break
            if grown:
                del rest[i]
                break
    return line if np.hypot(*(line[0] - start)) < np.hypot(*(line[-1] - start)) else line[::-1]


def elsewhere(sources):
    """The lines outside Texas, as the file has them, and the places where they meet others."""
    lines, meets = [], []
    for system, (layer, operator, label, since, path, start, miles, inches, route, ends) in ELSEWHERE.items():
        with open(f"{sources}/{path}") as f:
            shapes = [g for one in json.load(f)["features"] if (g := one["geometry"])]
        found = [np.array([network.albers(*p[:2]) for p in part]) for g in shapes for part in ([g["coordinates"]] if g["type"] == "LineString" else g["coordinates"])]
        whole = end_to_end(finer.joined(found), network.albers(*start))
        if abs(finer.miles(whole) - miles) > 3:
            raise SystemExit(f"{path} has {finer.miles(whole):.1f} miles of {system}, which is {miles}")
        points = [[round(v, 6) for v in network.lonlat(*p)] for p in finer.thin(whole, CORNER)]
        lines.append({"system": system, "layer": layer, "operator": operator, "label": label, "since": since, "inches": inches, "route": route, "points": points})
        meets += [{"at": at, "company": company, "within": within} for at, (company, within) in zip((points[0], points[-1]), ends)]
        print(f"{system}: {finer.miles(whole):.1f} miles")
    return lines, meets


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
            lines.append({"system": system, "layer": layer, "operator": operator, "label": label, "since": since, "route": "filed with Texas", "points": points})
        print(f"{system}: {sum(map(finer.miles, routes[system])):.1f} miles in {len(routes[system])} pieces")
    others, meets = elsewhere(sources)
    lines += others
    with open(out, "wb") as f, gzip.GzipFile(fileobj=f, mode="wb", mtime=0, filename="") as z:
        z.write(json.dumps({"source": "Railroad Commission of Texas, pipelines in service. Roanoke County, Virginia: Mountain Valley Pipeline, April 2021", "retrieved": "2026-12-26", "lines": lines, "meets": meets}, separators=(",", ":")).encode())


if __name__ == "__main__":
    main(sys.argv[1], sys.argv[2], sys.argv[3] if len(sys.argv) > 3 else network.ADDED)
