"""The storage tanks that stand beside the plants on the map, as OpenStreetMap's volunteers have drawn them from above.

  python3 -B tanks.py SOURCES [OUT]    writes tanks.bin.gz, by default into data/openstreetmap

SOURCES holds what the Overpass service gave for man_made=storage_tank, each with its tags and the box it lies in. Each tank goes
to the nearest plant within a mile, first of all to one that is there to keep or work oil and gas. It is kept as its distance
from that plant's mark, how wide it is, and how high if anyone has said. A tank known to hold water, sewage or feed isn't the
pipelines', and is left out. The file comes under the Open Database License, as OpenStreetMap does, and stays apart from the rest."""
import collections
import glob
import gzip
import json
import math
import os
import re
import sys

import numpy as np
from scipy.spatial import cKDTree

import build
from network import albers

HERE = os.path.dirname(os.path.abspath(__file__))
NEAR = 1609  # metres, a mile
DEGREE = 111_195  # metres of latitude
# What a pipeline's customer keeps. A tank that says nothing of what is in it may hold any of these, and most are silent.
OURS = re.compile(r"oil|fuel|petrol|gas|diesel|hydrocarbon|crude|kerosene|propane|butane|ethylene|ethane|methane|lpg|lng|ngl|condensate|naphtha|ethanol|asphalt|bitumen|chemical|unknown|^yes$")
# A power plant or a pump station often stands inside a refinery or a tank farm, nearer to its tanks than the owner's mark is.
KEEPERS = {"tanks", "refineries", "lng", "reserve", "crackers", "processing"}
FOREIGN = {"silo", "water_tank", "water_tower", "farm_auxiliary", "farm", "abandoned", "ruins", "construction", "house", "residential", "detached"}


def height(text):
    """A height in metres, from what a volunteer wrote. None if it can't be a tank's."""
    m = re.fullmatch(r"\s*(\d+(?:\.\d+)?)\s*(m|ft|'|)\s*", text or "")
    if not m:
        return None
    v = float(m[1]) * (0.3048 if m[2] in ("ft", "'") else 1)
    return v if 2 <= v <= 60 else None


def read(e):
    """One tank's longitude, latitude, width and height, or why it is left out."""
    t, b = e["tags"], e["bounds"]
    holds = (t.get("content") or t.get("substance") or "").lower()
    if holds and not OURS.search(holds) or t.get("building") in FOREIGN:
        return "holds water, sewage, feed or something else"
    if t.get("location") in ("roof", "underground", "partially_underground") or t.get("generator:source"):
        return "on a roof or underground"
    lat = (b["minlat"] + b["maxlat"]) / 2
    tall, broad = (b["maxlat"] - b["minlat"]) * DEGREE, (b["maxlon"] - b["minlon"]) * DEGREE * math.cos(math.radians(lat))
    if not 3 <= min(tall, broad) or max(tall, broad) > 130:
        return "under 3 m wide or over 130"
    # A round tank's box is as long as it is wide, whichever way it faces.
    if max(tall, broad) > 1.15 * min(tall, broad):
        return "not round"
    return (b["minlon"] + b["maxlon"]) / 2, lat, math.sqrt(tall * broad), height(t.get("height"))


def plants(folder):
    """Every plant on the map whose own place is known, by kind and number, with where its mark is, in metres."""
    with gzip.open(f"{folder}/sites.json.gz") as f:
        # A gas store is miles of rock deep underground, and has no tanks of its own.
        kinds = {kind: k for kind, k in json.load(f)["kinds"].items() if kind != "stores"}
    with open(f"{folder}/facts.json") as f:
        stations = json.load(f)["stations"]
    counts = {kind: k["count"] for kind, k in kinds.items()} | {"compressors": len(stations)}
    marks = [((kind, i), (k["x"][i] * 10, k["y"][i] * 10)) for kind, k in kinds.items() for i in range(k["count"]) if k.get("known", [0] * k["count"])[i] < 2]
    marks += [(("compressors", i), (s["x"] * 10, s["y"] * 10)) for i, s in enumerate(stations)]
    return counts, marks


def beside(tanks, marks):
    """The tanks of each plant: [(plant, [(x, y, width, height)])], widest first, and how many stand by none or were drawn twice."""
    at = np.array([t[:2] for t in tanks])
    far, nearest = np.full(len(at), np.inf), np.zeros(len(at), int)
    for keepers in (True, False):
        some = [i for i, ((kind, _), _) in enumerate(marks) if (kind in KEEPERS) == keepers]
        if some:
            d, n = cKDTree(np.array([marks[i][1] for i in some])).query(at, distance_upper_bound=NEAR)
            new = np.isfinite(d) & ~np.isfinite(far)
            far[new], nearest[new] = d[new], np.array(some)[n[new]]
    twice = set()
    # Two that share their middle are one tank, drawn by two people or with its wall round it. The wider is kept.
    for i, j in sorted(cKDTree(at).query_pairs(1.5)):
        if i not in twice and j not in twice:
            twice.add(i if tanks[i][2] < tanks[j][2] else j)
    out = collections.defaultdict(list)
    for i, (x, y, wide, high) in enumerate(tanks):
        if i not in twice and math.isfinite(far[i]):
            plant, (px, py) = marks[nearest[i]]
            out[plant].append((round((x - px) * 10), round((y - py) * 10), round(wide * 10), round((high or 0) * 10)))
    for v in out.values():
        v.sort(key=lambda t: (-t[2], t))
    lone = sum(not math.isfinite(d) and i not in twice for i, d in enumerate(far))
    return out, lone, len(twice)


def main(sources, out=f"{HERE}/../../data/openstreetmap", folder=f"{HERE}/../../data/national"):
    left, tanks, seen, as_of = collections.Counter(), [], set(), set()
    for path in sorted(glob.glob(f"{sources}/osm-tanks-*.json")):
        with open(path) as f:
            got = json.load(f)
        as_of.add(got["osm3s"]["timestamp_osm_base"][:10])
        for e in got["elements"]:
            if e["id"] in seen:
                continue  # one that lies across the edge between two files
            seen.add(e["id"])
            t = read(e)
            if isinstance(t, str):
                left[t] += 1
            else:
                tanks.append((*albers(*t[:2]), *t[2:]))
    if not tanks:
        raise FileNotFoundError(f"{sources} has no osm-tanks-*.json")
    counts, marks = plants(folder)
    by, left["over a mile from any plant"], left["drawn twice"] = beside(tanks, marks)
    p, kept = build.Packer(), [t for kind in counts for i in range(counts[kind]) for t in by.get((kind, i), [])]
    for name, fmt, column in (("x", "h", 0), ("y", "h", 1), ("wide", "H", 2), ("high", "H", 3)):
        p.add(name, fmt, [t[column] for t in kept])
    head = {"attribution": "© OpenStreetMap contributors", "license": "Open Database License 1.0, https://opendatacommons.org/licenses/odbl/1-0/", "as_of": max(as_of), "listed": len(seen), "left": dict(sorted(left.items())), "count": len(kept), "plants": {kind: [len(by.get((kind, i), [])) for i in range(n)] for kind, n in counts.items()}}
    size = p.write(f"{out}/tanks.bin.gz", head)
    for kind, n in head["plants"].items():
        print(f"{kind:12} {sum(map(bool, n)):5} of {len(n):5} have {sum(n):6} tanks drawn, at most {max(n, default=0)}")
    print({k: v for k, v in head.items() if k != "plants"}, size, "bytes")


if __name__ == "__main__":
    main(*sys.argv[1:])
