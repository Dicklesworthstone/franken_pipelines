"""Which photographs the USGS National Map has: python3 -B scripts/national/photos.py SOURCES

Past zoom 8 it has none of most of Canada and Mexico, and asking for one that isn't there is an error in the reader's browser.
Its service says which tiles it holds. It holds them in blocks of 16 by 16, and at zoom 16 it holds just what lies under
those of zoom 15. This writes a bit for each block over North America from zoom 9 to 15, a row at a time from the north, as
src/national/photos.ts reads them. What the service said is kept in SOURCES/usgs-photos, and is not asked for again.
"""
import base64
import json
import math
import os
import sys
import time
import urllib.error
import urllib.request
from concurrent.futures import ThreadPoolExecutor

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
SERVICE = "https://basemap.nationalmap.gov/arcgis/rest/services/USGSImageryOnly/MapServer"
WEST, EAST, NORTH, SOUTH = -180, -48, 74, 13
ASKED = 128  # tiles across, the most the service tells of at once
BLOCK = 16
FIRST, LAST = 9, 16  # zooms
AGENT = {"User-Agent": "pipeline-map-research/1.0"}


def corner(lon, lat, z):
    """The tile a place lies in."""
    n = 2**z
    return int((lon + 180) / 360 * n), int((1 - math.asinh(math.tan(math.radians(lat))) / math.pi) / 2 * n)


def held(z, x, y):
    """ASKED by ASKED tiles from (x, y): 1 for each the service has."""
    for left in (2, 1, 0):
        try:
            asked = urllib.request.Request(f"{SERVICE}/tilemap/{z}/{y}/{x}/{ASKED}/{ASKED}?f=json", headers=AGENT)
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


def answers(z, over, folder):
    """The squares of a zoom that hold any tile, {(x, y): tiles}. `over` are those of the zoom before."""
    path = f"{folder}/{z}.npz"
    if not os.path.exists(path):
        (x0, y0), (x1, y1) = corner(WEST, NORTH, z), corner(EAST, SOUTH, z)
        squares = [(x, y) for y in range(y0 // ASKED * ASKED, y1 + 1, ASKED) for x in range(x0 // ASKED * ASKED, x1 + 1, ASKED)]
        if z > 13:
            # It has nothing finer where it has nothing at the zoom before.
            squares = [(x, y) for x, y in squares if (x // 2 // ASKED * ASKED, y // 2 // ASKED * ASKED) in over]
        with ThreadPoolExecutor(4) as pool:
            got = [(s, tiles) for s, tiles in zip(squares, pool.map(lambda s: held(z, *s), squares)) if tiles.any()]
        np.savez_compressed(path, at=np.array([s for s, _ in got]), tiles=np.packbits([t for _, t in got], axis=2))
    with np.load(path) as f:
        return {tuple(at): tiles for at, tiles in zip(f["at"].tolist(), np.unpackbits(f["tiles"], axis=2).astype(bool))}


def blocks(tiles):
    """Whether each block of a square is held, and the tiles missing from those that are, (across, down)."""
    k = ASKED // BLOCK
    cut = tiles.reshape(k, BLOCK, k, BLOCK)
    some = cut.any((1, 3))
    down, along = np.nonzero((some[:, None, :, None] & ~cut).reshape(ASKED, ASKED))
    return some, list(zip(along.tolist(), down.tolist()))


def there(z, x, y):
    """Whether the service gives a tile, whatever it says of it."""
    try:
        with urllib.request.urlopen(urllib.request.Request(f"{SERVICE}/tile/{z}/{y}/{x}", headers=AGENT), timeout=60) as f:
            return f.status == 200
    except urllib.error.HTTPError:
        return False


def packed(squares):
    """The blocks of a zoom, a bit each, and where the first lies."""
    k = ASKED // BLOCK
    x0, y0 = (min(at[i] for at in squares) for i in (0, 1))
    x1, y1 = (max(at[i] for at in squares) + ASKED for i in (0, 1))
    grid = np.zeros(((y1 - y0) // BLOCK, (x1 - x0) // BLOCK), bool)
    for (x, y), some in squares.items():
        j, i = (y - y0) // BLOCK, (x - x0) // BLOCK
        grid[j : j + k, i : i + k] = some
    return {"x": x0 // BLOCK, "y": y0 // BLOCK, "wide": grid.shape[1], "held": base64.b64encode(np.packbits(grid).tobytes()).decode()}


def under(squares):
    """The blocks at the next zoom that lie under those held, by square."""
    k, below = ASKED // BLOCK, {}
    for (x, y), some in squares.items():
        big = some.repeat(2, 0).repeat(2, 1)
        for j in (0, 1):
            for i in (0, 1):
                part = big[j * k : j * k + k, i * k : i * k + k]
                if part.any():
                    below[2 * x + i * ASKED, 2 * y + j * ASKED] = part
    return below


def main(sources, out=f"{HERE}/../../data/national"):
    folder = f"{sources}/usgs-photos"
    os.makedirs(folder, exist_ok=True)
    zooms, over, last = {}, {}, {}
    for z in range(FIRST, LAST + 1):
        squares, some, gaps = answers(z, over, folder), {}, 0
        for (x, y), tiles in squares.items():
            some[x, y], missing = blocks(tiles)
            for i, j in missing:
                gaps += 1
                # It denies a few that it gives when asked. One that it doesn't give would need a way to say so in the file.
                assert there(z, x + i, y + j), f"no tile {z}/{x + i}/{y + j}, in a block that is held"
        if z < LAST:
            zooms[z] = packed(some)
        else:
            below = under(last)
            assert below.keys() == some.keys() and all((below[at] == some[at]).all() for at in some), f"zoom {z} is not what lies under zoom {z - 1}"
        over, last = squares, some
        print(f"zoom {z}: {len(squares)} squares, {sum(int(s.sum()) for s in some.values())} blocks held, {gaps} tiles given that it says it hasn't", flush=True)
    with open(f"{out}/photos.json", "w") as f:
        json.dump(zooms, f, separators=(",", ":"))


if __name__ == "__main__":
    main(*sys.argv[1:])
