"""Which photographs the USGS has. Needs no network. NATIONAL_SOURCES is where photos.py keeps what the service said."""
import base64
import io
import json
import os
import unittest
from unittest.mock import patch

import numpy as np

import photos


class Asking(unittest.TestCase):
    def answered(self, answer):
        with patch("urllib.request.urlopen", lambda *a, **k: io.BytesIO(json.dumps(answer).encode())):
            return photos.held(12, 256, 1280)

    def test_an_answer_about_part_of_a_square_is_laid_where_it_belongs(self):
        got = self.answered({"location": {"left": 260, "top": 1290, "width": 3, "height": 2}, "data": [1, 0, 1, 1, 1, 0]})
        self.assertEqual(got.sum(), 4)
        np.testing.assert_array_equal(got[10:12, 4:7], [[1, 0, 1], [1, 1, 0]])

    def test_a_square_with_no_tiles_is_empty_and_any_other_error_stops_the_build(self):
        self.assertFalse(self.answered({"error": {"code": 422, "message": "Tiles not present"}}).any())
        with self.assertRaises(KeyError):
            self.answered({"error": {"code": 500, "message": "Service failed"}})

    def test_a_place_is_in_the_tile_the_map_puts_it_in(self):
        self.assertEqual(photos.corner(-180, 0, 9), (0, 256))
        self.assertEqual(photos.corner(-96.77, 35.99, 14), (3787, 6434))


class Blocks(unittest.TestCase):
    def test_a_tile_missing_from_a_block_that_is_held_is_told_of(self):
        tiles = np.zeros((photos.ASKED, photos.ASKED), bool)
        tiles[16:32, 32:48] = True
        tiles[20, 35] = False
        some, missing = photos.blocks(tiles)
        self.assertEqual(np.argwhere(some).tolist(), [[1, 2]])
        self.assertEqual(missing, [(35, 20)])

    def test_what_lies_under_a_block_is_four_at_the_next_zoom(self):
        some = np.zeros((8, 8), bool)
        some[7, 0] = True
        below = photos.under({(256, 128): some})
        self.assertEqual(list(below), [(512, 384)])
        self.assertEqual(np.argwhere(below[512, 384]).tolist(), [[6, 0], [6, 1], [7, 0], [7, 1]])


@unittest.skipUnless(os.environ.get("NATIONAL_SOURCES"), "NATIONAL_SOURCES is not set")
class Shipped(unittest.TestCase):
    def test_the_file_is_right_about_every_tile(self):
        """89 million that the service has, and those beside them that it hasn't."""
        with open(f"{photos.HERE}/../../data/national/photos.json") as f:
            zooms = json.load(f)
        self.assertEqual(sorted(map(int, zooms)), list(range(9, 16)))
        counted, denied = 0, {}
        for z in range(9, 17):
            b, size = zooms[str(min(z, 15))], 32 if z == 16 else 16
            bits = np.unpackbits(np.frombuffer(base64.b64decode(b["held"]), "u1")).astype(bool).reshape(-1, b["wide"])
            said, k = photos.answers(z, None, f"{os.environ['NATIONAL_SOURCES']}/usgs-photos"), photos.ASKED // size
            seen = 0
            for (x, y), tiles in said.items():
                j, i = y // size - b["y"], x // size - b["x"]
                ours = bits[j : j + k, i : i + k]
                seen += int(ours.sum())
                off = ours.repeat(size, 0).repeat(size, 1) != tiles
                if off.any():
                    denied[z] = denied.get(z, 0) + int(off.sum())
                counted += int(tiles.sum())
            self.assertEqual(seen, int(bits.sum()), f"zoom {z}: a block where the service has nothing")
        self.assertEqual(counted, 88_864_507)
        # The service denies these and gives them when asked.
        self.assertEqual(denied, {15: 1, 16: 4})


if __name__ == "__main__":
    unittest.main()
