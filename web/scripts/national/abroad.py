"""Pipelines in Canada and Mexico, from OpenStreetMap: python3 -B web/scripts/national/abroad.py TWIN SOURCES [OUT]

The federal map stops at the border. Canada's topographic maps have its gas lines (`canvec.py`), but not its oil lines nor its newest pipe, and Mexico
publishes no routes under terms that let them be reused here. OpenStreetMap's are open, and volunteers have drawn far fewer lines than exist, so this layer is a partial one.

It is kept apart from everything else on purpose. OpenStreetMap data comes under the Open Database License, which asks for
credit and for anything adapted from the data to stay open under the same terms. So the layer is one plain GeoJSON file,
gzipped, that says so inside; its lines are not merged with the federal map, and the flow solver doesn't use them.

A line that reaches the border names the federal line it `meets`: the nearest one of the same product, no more than MEET
from a loose end. On 24 December 2026, 32 loose ends found such a line within 500 m, against about 7 by chance; from there
to 750 m it was 5 against 3 or 4, so nothing past 500 m counts. EIA's crude map runs on into Canada, so only an end in the
United States or within BORDER of it can be tied.
"""
import gzip
import json
import math
import os
import random
import sys
from collections import defaultdict

import numpy as np
from scipy.spatial import cKDTree

import facts
from build import thin
from fit import unpack
from names import spoken
from network import CELL, MILE, albers, length, load, lonlat, nearest, segments

# Shorter pieces are nearly all piping inside a plant or a well site.
SHORT = 0.5
TOLERANCE = 40  # metres
MEET = 500  # metres, and less than a CELL
BORDER = 5000  # metres
BESIDE = 500  # metres: Natural Resources Canada's routes and these are the same pipe where they run no farther apart
LAYERS = {"gas": "gas", "natural_gas": "gas", "natural_gasqq": "gas", "oil": "crude", "petroleum": "crude", "hydrocarbons": "crude", "fuel": "products"}


def product(tags):
    """The layer a way belongs to. A fuel line whose own tags name a gas liquid goes with the gas liquids."""
    said = " ".join(str(tags.get(k, "")) for k in ("substance", "name", "description")).lower()
    if any(w in said for w in ("propane", "butane", "ethane", "ngl", "lpg", "condensate")) and tags["substance"] != "gas":
        return "hgl"
    return LAYERS.get(tags["substance"])


def features(path, country):
    with open(path) as f:
        source = json.load(f)
    out = []
    for way in source["elements"]:
        tags = way.get("tags", {})
        points = [(p["lon"], p["lat"]) for p in way.get("geometry", []) if p]
        layer = product(tags)
        if layer is None or len(points) < 2 or length(points) < SHORT or tags.get("disused") == "yes" or tags.get("abandoned") == "yes":
            continue
        shape = [[round(v, 4) for v in lonlat(*p)] for p in thin([albers(*p) for p in points], TOLERANCE)]
        about = {"way": way["id"], "country": country, "layer": layer}
        for key in ("operator", "name", "diameter"):
            if tags.get(key):
                about[key] = tags[key]
        out.append((length(points), {"type": "Feature", "properties": about, "geometry": {"type": "LineString", "coordinates": shape}}))
    return source["osm3s"]["timestamp_osm_base"], out


def meeting(p, lines, grid):
    """The nearest of the lines to p that comes within MEET of it: (metres, line), or None."""
    gx, gy = math.floor(p[0] / CELL), math.floor(p[1] / CELL)
    near = [(nearest(p, lines[j].xy[k], lines[j].xy[k + 1])[0], j) for dx in (-1, 0, 1) for dy in (-1, 0, 1) for j, k in grid.get((gx + dx, gy + dy), ())]
    d, j = min(near, default=(math.inf, -1))
    return (d, lines[j]) if d <= MEET else None


def ends(found):
    """The line ends abroad that no other line shares: (feature, longitude and latitude)."""
    at = defaultdict(list)
    for feature in found:
        shape = feature["geometry"]["coordinates"]
        for p in (shape[0], shape[-1]):
            at[feature["properties"]["layer"], *p].append(feature)
    return [(some[0], key[1:]) for key, some in at.items() if len(some) == 1]


def tie(found, federal, bordering, seed=20261224):
    """Names on each line abroad the federal line it meets at the border. Returns how many ends met one, and how many the
    same ends find when each is moved a few kilometres in a random direction, which is what chance alone gives."""
    grids = {layer: segments(lines) for layer, lines in federal.items()}
    loose = ends(found)
    some = [e for e, near in zip(loose, bordering([p for _, p in loose])) if near]
    rng, real, chance = random.Random(seed), 0, 0
    for feature, p in some:
        layer, (x, y) = feature["properties"]["layer"], albers(*p)
        if hit := meeting((x, y), federal[layer], grids[layer]):
            real += 1
            feature["properties"].setdefault("meets", []).append({"company": spoken(hit[1].operator) or "a company not named on the map", "metres": round(hit[0]), "at": list(p)})
        for _ in range(20):
            turn, far = rng.random() * math.tau, rng.uniform(3000, 8000)
            chance += meeting((x + far * math.cos(turn), y + far * math.sin(turn)), federal[layer], grids[layer]) is not None
    return {"ends": len(some), "met": real, "by_chance": round(chance / 20, 1)}


def near_us(states):
    """Whether each point lies in the United States or within BORDER of it."""
    ring = [(0.0, 0.0)] + [(BORDER * math.cos(t), BORDER * math.sin(t)) for t in (k * math.tau / 16 for k in range(16))]

    def ask(points):
        moved = [lonlat(x + dx, y + dy) for x, y in (albers(*p) for p in points) for dx, dy in ring]
        inside = states.of(moved) != ""
        return inside.reshape(len(points), len(ring)).any(axis=1)

    return ask


def twins(path, data):
    """Marks the gas lines in Canada that the national map has too, since join.py put them there: the page draws those with their gas in them, and not
    twice. A line is one where most of its length lies within `BESIDE` of a gas line of ours. Returns how many, and their miles."""
    head, a = unpack(f"{data}/lines.bin.gz")[:2]
    nodes, inner, unit = a["nodes"].reshape(-1, 2), a["inner"].reshape(-1, 2), head["unit"]
    spots = np.vstack([dense(np.vstack([nodes[a["a"][i]], inner[a["istart"][i] : a["istart"][i + 1]], nodes[a["b"][i]]]) * float(unit)) for i in range(*head["north"])])
    tree = cKDTree(spots)
    with gzip.open(path) as f:
        made = json.load(f)
    marked, miles = 0, 0.0
    for feature in made["features"]:
        about = feature["properties"]
        about.pop("twin", None)
        if about["country"] != "CA" or about["layer"] != "gas":
            continue
        shape = dense(np.array([albers(*p) for p in feature["geometry"]["coordinates"]]))
        if np.mean(tree.query(shape)[0] <= BESIDE) > 0.5:
            about["twin"] = 1
            marked, miles = marked + 1, miles + length(feature["geometry"]["coordinates"])
    with open(path, "wb") as f:
        f.write(gzip.compress(json.dumps(made, separators=(",", ":"), ensure_ascii=False).encode(), 9, mtime=0))
    return marked, round(miles)


def dense(points, every=250.0):
    """Points along a line on the map, none farther than this many metres from the next."""
    out = [points[:1]]
    for p, q in zip(points, points[1:]):
        n = max(1, math.ceil(math.dist(p, q) / every))
        out.append(p + (q - p) * np.arange(1, n + 1)[:, None] / n)
    return np.vstack(out)


def main(twin, sources, out):
    miles, found, asof = defaultdict(float), [], None
    for country in ("CA", "MX"):
        asof, some = features(f"{sources}/osm-{country}.json", country)
        for far, feature in some:
            miles[country, feature["properties"]["layer"]] += far
            found.append(feature)
    ties = tie(found, load(f"{twin}/Geography.sqlite"), near_us(facts.States(twin)))
    made = {
        "type": "FeatureCollection",
        "attribution": "© OpenStreetMap contributors",
        "license": "Open Database License 1.0, https://opendatacommons.org/licenses/odbl/1-0/",
        "source": "https://www.openstreetmap.org",
        "asof": asof,
        "changes": f"Ways tagged as oil or gas pipelines in Canada and Mexico, {SHORT} miles and longer, thinned to {TOLERANCE} m. Those that reach the border name the line on EIA's map that they meet, within {MEET} m. Adapted by franken-pipelines.com and offered under the same license.",
        "ties": ties,
        "miles": {f"{c} {l}": round(m) for (c, l), m in sorted(miles.items())},
        "features": found,
    }
    os.makedirs(out, exist_ok=True)
    with open(f"{out}/canada-mexico.geojson.gz", "wb") as f:
        f.write(gzip.compress(json.dumps(made, separators=(",", ":"), ensure_ascii=False).encode(), 9, mtime=0))
    print(json.dumps({"features": len(found), "bytes": os.path.getsize(f"{out}/canada-mexico.geojson.gz"), "ties": ties, "miles": made["miles"]}, indent=1))


if __name__ == "__main__":
    here = os.path.dirname(os.path.abspath(__file__))
    main(sys.argv[1], sys.argv[2], sys.argv[3] if len(sys.argv) > 3 else os.path.join(here, "../../data/openstreetmap"))
