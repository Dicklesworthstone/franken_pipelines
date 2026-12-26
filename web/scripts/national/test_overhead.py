"""The ground from space round the plants of Canada and Mexico. Needs no network."""
import json
import math
import os
import struct
import unittest
import zlib
from unittest.mock import patch

import numpy as np

import overhead

HERE = os.path.dirname(os.path.abspath(__file__))
DATA = f"{HERE}/../../data"


def packed(pixels):
    """A file with one square in it, as the source packs them: a TIFF, deflated, each row as differences."""
    row = np.diff(pixels.astype(np.uint16), axis=1, prepend=np.zeros((overhead.TILE, 1, 4), np.uint16)).astype("<u2")
    body = zlib.compress(row.tobytes())
    tags = [(256, 3, (overhead.TILE,)), (257, 3, (overhead.TILE,)), (258, 3, (16,) * 4), (259, 3, (8,)), (277, 3, (4,)), (317, 3, (2,)), (322, 3, (overhead.TILE,)), (323, 3, (overhead.TILE,)), (324, 4, (4096,)), (325, 4, (len(body),))]
    head, tail = struct.pack("<H", len(tags)), b""
    for tag, kind, values in tags:
        raw = struct.pack(f"<{len(values)}{'H' if kind == 3 else 'I'}", *values)
        if len(raw) > 4:
            tail += raw
            raw = struct.pack("<I", 8 + 2 + 12 * len(tags) + 4 + len(tail) - len(raw))
        head += struct.pack("<HHI", tag, kind, len(values)) + raw.ljust(4, b"\0")
    return (b"II*\0" + struct.pack("<I", 8) + head + b"\0" * 4 + tail).ljust(4096, b"\0") + body


class Reading(unittest.TestCase):
    def setUp(self):
        for f in (overhead.copies, overhead.square):
            f.cache_clear()
            self.addCleanup(f.cache_clear)

    def test_a_square_is_unpacked_to_the_very_numbers_that_went_in(self):
        pixels = np.random.default_rng(3).integers(0, 65536, (overhead.TILE, overhead.TILE, 4), dtype=np.uint16)
        file, asked = packed(pixels), []

        def ranged(url, start, size):
            asked.append(url)
            return file[start : start + size]

        with patch.object(overhead, "ranged", ranged):
            got = overhead.square(53, -114, 0, 0, 0)
        np.testing.assert_array_equal(got, pixels[:, :, :3])
        self.assertTrue(all(u.endswith("/N53/ESA_WorldCover_10m_2021_v200_N53W114_S2RGBNIR.tif") for u in asked))

    def test_there_is_nothing_over_the_open_sea_and_another_kind_of_file_stops_the_build(self):
        with patch.object(overhead, "ranged", lambda *a: None):
            self.assertIsNone(overhead.square(30, -60, 0, 0, 0))
        overhead.copies.cache_clear()
        with patch.object(overhead, "ranged", lambda *a: b"\x89PNG" + b"\0" * 60), self.assertRaises(ValueError):
            overhead.copies(30, -60)


class Cutting(unittest.TestCase):
    """The source here says at each pixel how far east and south it is, so a picture shows where it was cut from."""

    def told(self, copy):
        per = overhead.CELL >> copy

        def square(lat, lon, copy_, i, j):
            self.assertEqual(copy_, copy)
            out = np.zeros((overhead.TILE, overhead.TILE, 3), np.uint16)
            out[..., 0] = 1 + np.arange(overhead.TILE) + i * overhead.TILE + (lon + 100) * per
            out[..., 1] = 1 + (np.arange(overhead.TILE) + j * overhead.TILE)[:, None] + (20 - lat) * per
            out[..., 2] = 1
            return out

        return square

    def test_every_pixel_is_from_its_own_place(self):
        for z, (pixels, copy) in overhead.RINGS.items():
            # Across the corner of four of the source's files, at 20° north and 99° west.
            x0, y0 = overhead.corner(-99, 20, z)
            with patch.object(overhead, "square", self.told(copy)):
                got = overhead.cut(z, x0, y0, pixels, copy) * 10000
            per, n = overhead.CELL >> copy, 2**z
            for i, j in ((0, 0), (pixels - 1, 0), (pixels // 3, pixels // 2), (pixels - 1, pixels - 1)):
                lon = (x0 + (i + 0.5) / pixels * 5) / n * 360 - 180
                lat = math.degrees(math.atan(math.sinh(math.pi * (1 - 2 * (y0 + (j + 0.5) / pixels * 5) / n))))
                self.assertAlmostEqual(got[j, i, 0], 0.5 + (lon + 100) * per, delta=0.02, msg=f"east at {z}")
                self.assertAlmostEqual(got[j, i, 1], 0.5 + (21 - lat) * per, delta=0.02, msg=f"south at {z}")

    def test_a_gap_is_filled_from_round_about_and_nothing_else_is_touched(self):
        r = np.full((33, 40, 3), 0.1)
        r[:, 20:] = 0.2
        r[4:9, 30:36] = np.nan
        r[20:, :8] = np.nan
        got = overhead.filled(r)
        self.assertFalse(np.isnan(got).any())
        kept = ~np.isnan(r)
        np.testing.assert_array_equal(got[kept], r[kept])
        np.testing.assert_allclose(got[4:9, 30:36], 0.2, atol=0.02)
        np.testing.assert_allclose(got[25:, :4], 0.1, atol=0.02)
        with self.assertRaises(ValueError):
            overhead.filled(np.full((4, 4, 3), np.nan))


class Shipped(unittest.TestCase):
    def test_each_plant_abroad_that_can_be_stood_in_has_its_two_pictures(self):
        from PIL import Image

        places = overhead.middles(f"{DATA}/national", f"{DATA}/openstreetmap")
        self.assertGreater(len(places), 60)
        self.assertIn("Tula", [name for name, *_ in places])
        seen = set()
        for name, lon, lat in places:
            for z, (pixels, _) in overhead.RINGS.items():
                file = f"{z}-{'-'.join(map(str, overhead.corner(lon, lat, z)))}.webp"
                if file in seen:
                    continue
                seen.add(file)
                with Image.open(f"{DATA}/overhead/{file}") as im:
                    self.assertEqual(im.size, (pixels, pixels), name)
                    p = np.asarray(im.convert("RGB"), float)
                # A real place: neither black nor blank anywhere much, and not all of one colour.
                self.assertLess((p.max(2) < 8).mean(), 0.02, f"{name} {file}")
                self.assertGreater(p.std(), 6, f"{name} {file}")
        with open(f"{DATA}/overhead/credit.json") as f:
            self.assertEqual(json.load(f)["pictures"], len(seen))


if __name__ == "__main__":
    unittest.main()
