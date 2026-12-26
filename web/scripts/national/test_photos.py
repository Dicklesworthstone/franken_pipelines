"""Which photographs the USGS has. Needs no network."""
import io
import json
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


if __name__ == "__main__":
    unittest.main()
