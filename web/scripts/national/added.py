"""
Writes the large pipelines that EIA never drew, for `network.drawing` to put with EIA's own: those in Texas's list of the lines it
oversees, Mountain Valley, whose route a county it runs through publishes, and four gas lines in Louisiana, which no public list has and
OpenStreetMap's volunteers have mapped.

OpenStreetMap comes under the Open Database License, which asks for credit and that what is adapted from it stays open under the same terms.
So this file says so, and so does every file that the build makes with its routes. They are used for these four lines and for nothing else here.

    python3 added.py TWIN SOURCES [OUT]

A line is added only if nothing on EIA's map has its name. EIA draws others, such as Gulf Coast Express, kilometres from where they are;
those are EIA's lines still, and `laid.py` finds their size by name.
"""
import glob
import gzip
import json
import os
import re
import sys
from collections import defaultdict
from typing import NamedTuple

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
APART = 100  # metres between two pieces of one published route that are still one pipe
TEXAN = "what Texas lists of it"
VOLUNTEERS = "that OpenStreetMap’s volunteers mapped"


class Route(NamedTuple):
    """A line outside Texas, or not all in it."""
    layer: str
    operator: str  # as EIA would have it, and so the label
    label: str
    since: int  # its first full year
    pieces: tuple  # what its route is made of: a file in SOURCES, the number of a way of OpenStreetMap's, or TEXAN
    start: tuple
    miles: float  # of what is drawn here
    inches: int
    by: str  # whose word that size is, as `facts.LISTS` has it
    route: str  # whose route it is, as the page has it
    begins: tuple  # whom it meets at its start: (the company as EIA has it, how many metres off its lines may be drawn)
    ends: tuple  # and at its end
    apart: float = APART


ELSEWHERE = {
    # FERC's certificate, CP16-10 of 13 October 2017: 303.5 miles of 42-inch pipe from Equitrans at Mobley to Transco's Station 165. It joins
    # Columbia's WB line at mile 77.6, near where the two cross as drawn. Open since 14 June 2024. EIA's drawing ends some years before.
    "Mountain Valley": Route("gas", "Mountain Valley Pipeline", "Interstate", 2025, ("mountain-valley/route.geojson",), (-80.543, 39.5625), 303.5, 42, "FERC",
                             "that Roanoke County, Virginia publishes", (("Equitrans Inc", 2000),), (("Transcontinental Gas PL", 1000),)),
    # Open since 2010, to bring gas in from ships at Sabine Pass, and lately to take it there: 69 miles of 42-inch pipe (FERC's impact
    # statement on its exports, CP14-518, July 2016). Texas lists its first 58 miles. Neither list has the three quarters of a mile under the
    # Sabine River. It ends at Transco, in Starks.
    "Golden Pass": Route("gas", "Golden Pass Pipeline", "Interstate", 2011, (TEXAN, 1191542044), (-93.9166, 29.7585), 69, 42, "FERC",
                         "filed with Texas and, in Louisiana, the one that OpenStreetMap’s volunteers mapped", (), (("Transcontinental Gas PL", 1000),), 1500),
    # FERC's order of 1 June 2021, CP20-68: 134 miles of 42-inch pipe from Enable's Westdale station to one delivery, into Golden Pass near
    # Starks. Open since December 2022.
    "Gulf Run": Route("gas", "Gulf Run Pipeline", "Interstate", 2023, (1199480185, 1199480242), (-93.4837, 32.1991), 135, 42, "FERC",
                      VOLUNTEERS, (("Enable Gas Transmission", 3000),), (("Golden Pass Pipeline", 1000),)),
    # DT Midstream's own: 155 miles of 36-inch pipe from its gathering lines in the Haynesville to Gillis, open since August 2020. At Gillis it
    # feeds Texas Eastern and Transco, and two lines to LNG plants that EIA hasn't drawn either. Its wells' gas comes in at its start.
    "Louisiana Energy Access": Route("gas", "Louisiana Energy Access Pipeline", "Intrastate", 2021, (1200047498, 1200047478, 1200047479, 1200047484, 1200047488, 1200047485, 1200047487),
                                     (-93.9255, 32.1055), 150, 36, "OSM", VOLUNTEERS, (), (("Transcontinental Gas PL", 1000), ("Texas Eastern Trans Co", 2000))),
    # FERC's certificate, CP15-551 of 21 February 2019: 23.4 miles of 42-inch pipe from the Calcasieu Pass plant to lines near Grand Chenier,
    # which bring it all its gas: ANR, Texas Eastern, and Bridgeline. The plant's first cargo left in March 2022. Only the 13 miles from the
    # plant are mapped. Bridgeline's line is half a kilometre from where they stop.
    "TransCameron": Route("gas", "TransCameron Pipeline", "Interstate", 2023, (1077506695,), (-93.33, 29.7751), 13.2, 42, "FERC",
                          "that OpenStreetMap’s volunteers mapped, which has 13 of its 23 miles", (), (("Bridgeline Holdings Pipeline LP", 1000),)),
}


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


def end_to_end(pieces, start, apart=APART):
    """A route's pieces as one line from `start`: the longest, and at each end of it whatever goes on from there within `apart` metres, the
    longest first. The rest, such as the short pipes into a station, are left out."""
    pieces = sorted(map(np.asarray, pieces), key=finer.miles, reverse=True)
    line, rest = pieces[0], pieces[1:]
    grown = True
    while grown:
        grown = False
        for i, p in enumerate(rest):
            for a, b in ((line, p), (line, p[::-1]), (p, line), (p[::-1], line)):
                if np.hypot(*(a[-1] - b[0])) <= apart:
                    line, grown = np.concatenate([a, b]), True
                    break
            if grown:
                del rest[i]
                break
    return line if np.hypot(*(line[0] - start)) < np.hypot(*(line[-1] - start)) else line[::-1]


def published(sources, path):
    """The pieces of a route in a file of SOURCES, in metres."""
    with open(f"{sources}/{path}") as f:
        shapes = [g for one in json.load(f)["features"] if (g := one["geometry"])]
    return [np.array([network.albers(*p[:2]) for p in part]) for g in shapes for part in ([g["coordinates"]] if g["type"] == "LineString" else g["coordinates"])]


def volunteers(sources, wanted):
    """OpenStreetMap's ways of these numbers, in metres: {number: points}."""
    found = {}
    for path in sorted(glob.glob(f"{sources}/osm-pipelines-us/*.json.gz")):
        with gzip.open(path) as f:
            for way in json.load(f)["elements"]:
                if way["id"] in wanted:
                    found[way["id"]] = np.array([network.albers(p["lon"], p["lat"]) for p in way["geometry"] if p])
    return found


def elsewhere(sources, filed):
    """The lines outside Texas, as the file has them, and the places where they meet others. `filed` has Texas's own pieces of them, by name."""
    lines, meets = [], []
    ways = volunteers(sources, {p for r in ELSEWHERE.values() for p in r.pieces if isinstance(p, int)})
    for system, r in ELSEWHERE.items():
        if missing := [p for p in r.pieces if isinstance(p, int) and p not in ways]:
            raise SystemExit(f"OpenStreetMap has no way {missing} any more, which was part of {system}")
        found = [p for one in r.pieces for p in (filed[system] if one == TEXAN else [ways[one]] if isinstance(one, int) else published(sources, one))]
        whole = end_to_end(finer.joined(found), network.albers(*r.start), r.apart)
        if abs(finer.miles(whole) - r.miles) > 3:
            raise SystemExit(f"{r.pieces} have {finer.miles(whole):.1f} miles of {system}, which is {r.miles}")
        points = [[round(v, 6) for v in network.lonlat(*p)] for p in finer.thin(whole, CORNER)]
        lines.append({"system": system, "layer": r.layer, "operator": r.operator, "label": r.label, "since": r.since, "inches": r.inches, "by": r.by, "route": r.route, "points": points})
        meets += [{"at": at, "company": company, "within": within} for at, others in ((points[0], r.begins), (points[-1], r.ends)) for company, within in others]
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
    texan = {system for system, r in ELSEWHERE.items() if TEXAN in r.pieces}
    others, meets = elsewhere(sources, {system: [p for row, mine in found.items() if row[1] == system and finer.is_open(row) for p in finer.joined(mine)] for system in texan})
    lines += others
    with open(out, "wb") as f, gzip.GzipFile(fileobj=f, mode="wb", mtime=0, filename="") as z:
        z.write(json.dumps({"source": "Railroad Commission of Texas, pipelines in service. Roanoke County, Virginia: Mountain Valley Pipeline, April 2021. OpenStreetMap: lines in Louisiana, 27 December 2026", **network.CREDIT, "retrieved": "2026-12-26", "lines": lines, "meets": meets}, separators=(",", ":")).encode())


if __name__ == "__main__":
    main(sys.argv[1], sys.argv[2], sys.argv[3] if len(sys.argv) > 3 else network.ADDED)
