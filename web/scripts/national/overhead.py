"""The ground from space round each plant in Canada and Mexico that the page shows in 3D: python3 -B scripts/national/overhead.py

The USGS has photographs of the United States alone. These are cut from ESA WorldCover's picture of the world in 2021, which
takes the middle one of a year's passes of the Sentinel-2 satellites at every place, so that no cloud is left. It is public, at
ten metres to a pixel, but its server lets no other site's page read it.

Two pictures go with a plant, each five tiles of the web's map across, as `squares` in src/national/ground.ts asks: one of the
ground near it, a pixel for a pixel, and one of the country round it. Run it again after tanks.py. It leaves alone what is there.
"""
import functools
import gzip
import json
import math
import os
import struct
import sys
import time
import urllib.error
import urllib.request
import zlib
from concurrent.futures import ThreadPoolExecutor

import numpy as np

import fit
from network import lonlat

HERE = os.path.dirname(os.path.abspath(__file__))
PUBLIC = "https://esa-worldcover-s2.s3.eu-central-1.amazonaws.com/rgbnir/2021"
CREDIT = {
    "attribution": "© ESA WorldCover project 2021 / Contains modified Copernicus Sentinel data (2021) processed by ESA WorldCover consortium",
    "license": "Creative Commons Attribution 4.0, https://creativecommons.org/licenses/by/4.0/",
    "source": "https://esa-worldcover.org/en/data-access",
}
SIDE = 5  # tiles
CELL, TILE = 12000, 1024  # pixels in a degree of the source, and in each square its files are packed in
# The zoom of the web's map → pixels across the picture, and which of the source's copies it is cut from, each half the last.
RINGS = {14: (1280, 0), 11: (640, 3)}


def ranged(url, start, size):
    """Part of a file, or None if there is no such file: the source has none for the open sea."""
    for left in (2, 1, 0):
        try:
            asked = urllib.request.Request(url, headers={"Range": f"bytes={start}-{start + size - 1}", "User-Agent": "pipeline-map-research/1.0"})
            with urllib.request.urlopen(asked, timeout=60) as f:
                return f.read()
        except urllib.error.HTTPError as e:
            if e.code in (403, 404):
                return None
            if not left:
                raise
        except OSError:
            if not left:
                raise
        time.sleep(1)


@functools.lru_cache(None)
def copies(lat, lon):
    """The file for the degree north and east of a corner, with the width, the places and the sizes of the squares of each copy in it."""
    ns, ew = f"{'N' if lat >= 0 else 'S'}{abs(lat):02d}", f"{'E' if lon >= 0 else 'W'}{abs(lon):03d}"
    url = f"{PUBLIC}/{ns}/ESA_WorldCover_10m_2021_v200_{ns}{ew}_S2RGBNIR.tif"
    b = ranged(url, 0, 65536)
    if b is None:
        return None
    if b[:4] != b"II*\0":
        raise ValueError(f"{url} is not the kind of TIFF this reads")
    out, at = [], struct.unpack_from("<I", b, 4)[0]
    while at:
        tags = {}
        n = struct.unpack_from("<H", b, at)[0]
        for i in range(n):
            tag, kind, count = struct.unpack_from("<HHI", b, at + 2 + 12 * i)
            if kind in (3, 4):
                size = 2 if kind == 3 else 4
                where = at + 10 + 12 * i if size * count <= 4 else struct.unpack_from("<I", b, at + 10 + 12 * i)[0]
                tags[tag] = struct.unpack_from(f"<{count}{'H' if kind == 3 else 'I'}", b, where)
        # Deflated, each row as differences, four bands of 16 bits side by side.
        if [tags.get(t) for t in (259, 317, 277, 258, 322, 323)] != [(8,), (2,), (4,), (16,) * 4, (TILE,), (TILE,)]:
            raise ValueError(f"{url} is packed in another way than this reads")
        out.append((tags[256][0], tags[324], tags[325]))
        at = struct.unpack_from("<I", b, at + 2 + 12 * n)[0]
    return url, out


@functools.lru_cache(32)
def square(lat, lon, copy, i, j):
    """One packed square: its red, green and blue, in ten-thousandths of the light that fell there. None where there is none."""
    found = copies(lat, lon)
    if not found:
        return None
    url, of = found
    width, places, sizes = of[copy]
    k = j * -(-width // TILE) + i
    if not sizes[k]:
        return None
    raw = np.frombuffer(zlib.decompress(ranged(url, places[k], sizes[k])), "<u2")
    return np.cumsum(raw.reshape(TILE, TILE, 4), axis=1, dtype=np.uint16)[:, :, :3]


def cut(z, x0, y0, pixels, copy):
    """SIDE by SIDE tiles of the web's map at zoom z, the first at (x0, y0): the share of the light each place sends back. NaN
    where the source has nothing."""
    k, n = (np.arange(pixels) + 0.5) / pixels * SIDE, 2**z
    lon, lat = (x0 + k) / n * 360 - 180, np.degrees(np.arctan(np.sinh(math.pi * (1 - 2 * (y0 + k) / n))))
    # The source's pixels, numbered over the whole globe from its north-west corner.
    per = CELL >> copy
    gx, gy = (lon + 180) * per - 0.5, (90 - lat) * per - 0.5
    ix, iy = np.floor(gx).astype(int), np.floor(gy).astype(int)
    left, top, right, bottom = ix[0], iy[0], ix[-1] + 2, iy[-1] + 2
    want = []
    for cy in range(top // per, (bottom - 1) // per + 1):
        for cx in range(left // per, (right - 1) // per + 1):
            rows = range(max(top - cy * per, 0) // TILE, (min(bottom - cy * per, per) - 1) // TILE + 1)
            columns = range(max(left - cx * per, 0) // TILE, (min(right - cx * per, per) - 1) // TILE + 1)
            want += [((89 - cy, cx - 180, copy, i, j), (cx * per + i * TILE, cy * per + j * TILE, (cx + 1) * per, (cy + 1) * per)) for j in rows for i in columns]
    patch = np.full((bottom - top, right - left, 3), np.nan, np.float32)
    with ThreadPoolExecutor(4) as pool:
        for (_, (x, y, east, south)), got in zip(want, pool.map(lambda w: square(*w[0]), want)):
            if got is None:
                continue
            a, b, c, d = max(left, x), max(top, y), min(right, x + TILE, east), min(bottom, y + TILE, south)
            piece = got[b - y : d - y, a - x : c - x].astype(np.float32)
            piece[(piece == 0).all(2)] = np.nan
            patch[b - top : d - top, a - left : c - left] = piece
    fx, fy = (gx - ix)[None, :, None], (gy - iy)[:, None, None]

    def at(down, along):
        return patch[np.ix_(iy - top + down, ix - left + along)]

    return ((at(0, 0) * (1 - fx) + at(0, 1) * fx) * (1 - fy) + (at(1, 0) * (1 - fx) + at(1, 1) * fx) * fy) / 10000


def filled(r):
    """A picture with its gaps, over open sea and on dazzling snow, filled from round about: from ever smaller copies of it."""
    gaps = np.isnan(r).any(2)
    if not gaps.any():
        return r
    if gaps.all():
        raise ValueError("The source has no picture of this place")
    h, w = r.shape[:2]
    small = np.zeros((-(-h // 2), -(-w // 2), 4), np.float64)
    have = np.dstack([np.where(gaps[..., None], 0, r), ~gaps])
    for j in (0, 1):
        for i in (0, 1):
            part = have[j::2, i::2]
            small[: part.shape[0], : part.shape[1]] += part
    with np.errstate(invalid="ignore"):
        below = filled(np.where(small[..., 3:] > 0, small[..., :3] / small[..., 3:], np.nan))
    # Halfway between the smaller copy's pixels, so that no squares show.
    y, x = np.clip((np.arange(h) - 0.5) / 2, 0, below.shape[0] - 1), np.clip((np.arange(w) - 0.5) / 2, 0, below.shape[1] - 1)
    j, i = np.floor(y).astype(int), np.floor(x).astype(int)
    fy, fx = (y - j)[:, None, None], (x - i)[None, :, None]
    j1, i1 = np.minimum(j + 1, below.shape[0] - 1), np.minimum(i + 1, below.shape[1] - 1)
    smooth = (below[np.ix_(j, i)] * (1 - fx) + below[np.ix_(j, i1)] * fx) * (1 - fy) + (below[np.ix_(j1, i)] * (1 - fx) + below[np.ix_(j1, i1)] * fx) * fy
    return np.where(gaps[..., None], smooth, r)


def shown(r):
    """The colours a screen shows, 0 to 255. Little ground sends back more than 30% of the light."""
    return (255 * np.clip(r / 0.30, 0, 1) ** (1 / 1.7) + 0.5).astype(np.uint8)


def corner(lon, lat, z):
    """The first tile of the square that `squares` in ground.ts lays about a place."""
    n = 2**z
    return int((lon + 180) / 360 * n) - SIDE // 2, int((1 - math.asinh(math.tan(math.radians(lat))) / math.pi) / 2 * n) - SIDE // 2


def middles(national, openstreetmap):
    """Where a visitor stands among the tanks of each plant outside the United States, by name: `spread` in src/national/tanks.ts."""
    with gzip.open(f"{national}/sites.json.gz") as f:
        file = json.load(f)
    head, tanks, _ = fit.unpack(f"{openstreetmap}/tanks.bin.gz")
    at, out = 0, []
    for kind, counts in head["plants"].items():
        k = file["kinds"].get(kind, {})
        for i, n in enumerate(counts):
            mine, at = slice(at, at + n), at + n
            if n and k.get("elsewhere", {i: None})[i]:
                x, y, w = (np.asarray(tanks[c][mine], float) / 10 for c in ("x", "y", "wide"))
                out.append((k["name"][i], *lonlat(k["x"][i] * file["unit"] + (x * w**2).sum() / (w**2).sum(), k["y"][i] * file["unit"] + (y * w**2).sum() / (w**2).sum())))
    return out


def main(out=f"{HERE}/../../data/overhead", national=f"{HERE}/../../data/national", openstreetmap=f"{HERE}/../../data/openstreetmap"):
    from PIL import Image

    os.makedirs(out, exist_ok=True)
    places = middles(national, openstreetmap)
    wanted = sorted({(z, *corner(lon, lat, z)) for _, lon, lat in places for z in RINGS})
    new = 0
    for z, x, y in wanted:
        path = f"{out}/{z}-{x}-{y}.webp"
        if os.path.exists(path):
            continue
        pixels, copy = RINGS[z]
        Image.fromarray(shown(filled(cut(z, x, y, pixels, copy)))).save(path, quality=76, method=6)
        new += 1
    with open(f"{out}/credit.json", "w") as f:
        json.dump({**CREDIT, "pictures": len(wanted)}, f, ensure_ascii=False, indent=1)
    size = sum(os.path.getsize(f"{out}/{z}-{x}-{y}.webp") for z, x, y in wanted)
    print(f"{len(places)} plants, {len(wanted)} pictures, {new} of them new, {size:,} bytes")


if __name__ == "__main__":
    main(*sys.argv[1:])
