"""Which photographs the USGS National Map has: python3 -B scripts/national/photos.py

Past zoom 8 it has none of most of Canada and Mexico, and asking for one that isn't there is an error in the reader's browser.
Its service says which tiles it holds, and holds them in blocks. This writes a bit for each block over North America, a row at a
time from the north, as src/national/photos.ts reads them.
"""
import base64
import json
import math
import os
import sys
import time
import urllib.request
from concurrent.futures import ThreadPoolExecutor

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
SERVICE = "https://basemap.nationalmap.gov/arcgis/rest/services/USGSImageryOnly/MapServer/tilemap"
WEST, EAST, NORTH, SOUTH = -180, -48, 74, 13
ASKED = 128  # tiles across, the most the service tells of at once
ZOOMS = range(9, 17)


def block(z):
    """Tiles across a block."""
    return 32 if z <= 12 else 128


def corner(lon, lat, z):
    """The tile a place lies in."""
    n = 2**z
    return int((lon + 180) / 360 * n), int((1 - math.asinh(math.tan(math.radians(lat))) / math.pi) / 2 * n)


def held(z, x, y):
    """ASKED by ASKED tiles from (x, y): 1 for each the service has."""
    for left in (2, 1, 0):
        try:
            asked = urllib.request.Request(f"{SERVICE}/{z}/{y}/{x}/{ASKED}/{ASKED}?f=json", headers={"User-Agent": "pipeline-map-research/1.0"})
            with urllib.request.urlopen(asked, timeout=60) as f:
                got = json.load(f)
            break
        except OSError:
            if not left:
                raise
            time.sleep(1)
    out = np.zeros((ASKED, ASKED), bool)
    if got.get("error", {}).get("message") == "Tiles not present":
        return out
    at = got["location"]
    part = np.array(got["data"], bool).reshape(at["height"], at["width"])
    down, along = at["top"] - y, at["left"] - x
    out[down : down + at["height"], along : along + at["width"]] = part
    return out


def main(out=f"{HERE}/../../data/national"):
    zooms, last = {}, None
    for z in ZOOMS:
        size = block(z)
        (x0, y0), (x1, y1) = corner(WEST, NORTH, z), corner(EAST, SOUTH, z)
        x0, y0, x1, y1 = x0 // ASKED * ASKED, y0 // ASKED * ASKED, x1 // ASKED * ASKED + ASKED, y1 // ASKED * ASKED + ASKED
        squares = [(x, y) for y in range(y0, y1, ASKED) for x in range(x0, x1, ASKED)]
        if z > 13:
            # It has nothing finer where it has nothing at the zoom before.
            squares = [(x, y) for x, y in squares if last(x // 2, y // 2)]
        grid = np.zeros(((y1 - y0) // size, (x1 - x0) // size), bool)
        with ThreadPoolExecutor(4) as pool:
            for (x, y), tiles in zip(squares, pool.map(lambda s: held(z, *s), squares)):
                k = ASKED // size
                # A block it has only part of counts as held.
                grid[(y - y0) // size : (y - y0) // size + k, (x - x0) // size : (x - x0) // size + k] = tiles.reshape(k, size, k, size).any((1, 3))
        zooms[z] = {"block": size, "x": x0 // size, "y": y0 // size, "wide": grid.shape[1], "held": base64.b64encode(np.packbits(grid).tobytes()).decode()}
        last = lambda x, y, g=grid, s=size, a=x0, b=y0: 0 <= (y - b) // s < g.shape[0] and 0 <= (x - a) // s < g.shape[1] and g[(y - b) // s, (x - a) // s]
        print(f"zoom {z}: asked {len(squares)} times, {int(grid.sum())} of {grid.size} blocks held", flush=True)
    with open(f"{out}/photos.json", "w") as f:
        json.dump(zooms, f, separators=(",", ":"))


if __name__ == "__main__":
    main(*sys.argv[1:])
