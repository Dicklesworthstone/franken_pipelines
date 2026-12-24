"""Pipelines in Canada and Mexico, from OpenStreetMap: python3 -B web/scripts/national/abroad.py SOURCES [OUT]

The federal map stops at the border, and neither neighbour publishes its routes under terms that let them be reused here.
OpenStreetMap's are open, and volunteers have drawn far fewer lines than exist, so this layer is a partial one.

It is kept apart from everything else on purpose. OpenStreetMap data comes under the Open Database License, which asks for
credit and for anything adapted from the data to stay open under the same terms. So the layer is one plain GeoJSON file,
gzipped, that says so inside; nothing in it is merged with the federal map, and the flow solver doesn't use it.
"""
import gzip
import json
import os
import sys
from collections import defaultdict

from build import thin
from network import MILE, albers, length, lonlat

# Shorter pieces are nearly all piping inside a plant or a well site.
SHORT = 0.5
TOLERANCE = 40  # metres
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


def main(sources, out):
    miles, found, asof = defaultdict(float), [], None
    for country in ("CA", "MX"):
        asof, some = features(f"{sources}/osm-{country}.json", country)
        for far, feature in some:
            miles[country, feature["properties"]["layer"]] += far
            found.append(feature)
    made = {
        "type": "FeatureCollection",
        "attribution": "© OpenStreetMap contributors",
        "license": "Open Database License 1.0, https://opendatacommons.org/licenses/odbl/1-0/",
        "source": "https://www.openstreetmap.org",
        "asof": asof,
        "changes": f"Ways tagged as oil or gas pipelines in Canada and Mexico, {SHORT} miles and longer, thinned to {TOLERANCE} m. Adapted by franken-pipelines.com and offered under the same license.",
        "miles": {f"{c} {l}": round(m) for (c, l), m in sorted(miles.items())},
        "features": found,
    }
    os.makedirs(out, exist_ok=True)
    with open(f"{out}/canada-mexico.geojson.gz", "wb") as f:
        f.write(gzip.compress(json.dumps(made, separators=(",", ":"), ensure_ascii=False).encode(), 9, mtime=0))
    print(json.dumps({"features": len(found), "bytes": os.path.getsize(f"{out}/canada-mexico.geojson.gz"), "miles": made["miles"]}, indent=1))


if __name__ == "__main__":
    here = os.path.dirname(os.path.abspath(__file__))
    main(sys.argv[1], sys.argv[2] if len(sys.argv) > 2 else os.path.join(here, "../../data/openstreetmap"))
