"""The storage tanks beside the plants. With NATIONAL_SOURCES set, the shipped file is also rebuilt and compared."""
import glob
import gzip
import json
import math
import os
import tempfile
import unittest
from unittest.mock import patch

import numpy as np

import fit
import tanks
from network import albers

HERE = os.path.dirname(os.path.abspath(__file__))
DATA = f"{HERE}/../../data/national"
SHIPPED = f"{HERE}/../../data/openstreetmap/tanks.bin.gz"
SOURCES = os.environ.get("NATIONAL_SOURCES")


def drawn(lon=-96.75, lat=35.95, wide=80.0, tall=None, id=1, **tags):
    """A tank as the Overpass service gives it."""
    up, across = (tall or wide) / 2 / tanks.DEGREE, wide / 2 / tanks.DEGREE / math.cos(math.radians(lat))
    return {"type": "way", "id": id, "bounds": {"minlat": lat - up, "maxlat": lat + up, "minlon": lon - across, "maxlon": lon + across}, "tags": {"man_made": "storage_tank", **{k.replace("__", ":"): v for k, v in tags.items()}}}


class OneTank(unittest.TestCase):
    def test_a_tank_is_as_wide_as_it_is_drawn(self):
        lon, lat, wide, high = tanks.read(drawn(wide=84.4, height="14.6"))
        self.assertAlmostEqual(lon, -96.75)
        self.assertAlmostEqual(lat, 35.95)
        self.assertAlmostEqual(wide, 84.4, places=1)
        self.assertEqual(high, 14.6)

    def test_what_holds_something_else_is_left_out(self):
        for holds in ("water", "sewage", "silage", "Drinking_Water", "wine", "manure"):
            self.assertEqual(tanks.read(drawn(content=holds)), "holds water, sewage, feed or something else", holds)
        self.assertEqual(tanks.read(drawn(building="silo")), "holds water, sewage, feed or something else")
        for holds in ("oil", "fuel", "Natural_Gas", "oil;chemicals", "propane", "lng", "unknown"):
            self.assertEqual(len(tanks.read(drawn(content=holds))), 4, holds)
        self.assertEqual(len(tanks.read(drawn(building="storage_tank"))), 4)

    def test_what_isnt_a_round_tank_on_the_ground_is_left_out(self):
        self.assertEqual(tanks.read(drawn(location="roof")), "on a roof or underground")
        self.assertEqual(tanks.read(drawn(generator__source="solar")), "on a roof or underground")
        self.assertEqual(tanks.read(drawn(wide=30, tall=40)), "not round")
        self.assertEqual(len(tanks.read(drawn(wide=30, tall=33))), 4)
        self.assertEqual(tanks.read(drawn(wide=2)), "under 3 m wide or over 130")
        self.assertEqual(tanks.read(drawn(wide=200)), "under 3 m wide or over 130")

    def test_a_height_is_read_in_metres_or_feet_and_not_believed_if_it_cant_be_one(self):
        for text, metres in (("12", 12), ("12.5 m", 12.5), ("48 ft", 14.63), ("48'", 14.63), ("500", None), ("1", None), ("two storeys", None), (None, None), ("", None)):
            got = tanks.height(text)
            self.assertEqual(got if metres is None else round(got, 2), metres, text)


class Beside(unittest.TestCase):
    def test_a_tank_goes_to_the_plant_that_keeps_oil_before_a_nearer_one_that_doesnt(self):
        marks = [(("tanks", 0), (0, 0)), (("tanks", 1), (3000, 0)), (("power", 0), (500, 0)), (("power", 1), (9000, 0))]
        by, lone, twice = tanks.beside([(600, 0, 50, None), (2000, 10, 20, 9), (2100, 0, 30, None), (9100, 5, 10, None), (6000, 0, 10, None), (600.5, 0.5, 20, None)], marks)
        self.assertEqual(by[("tanks", 0)], [(6000, 0, 500, 0)])
        # The widest first, and places in tenths of a metre from the plant's mark.
        self.assertEqual(by[("tanks", 1)], [(-9000, 0, 300, 0), (-10000, 100, 200, 90)])
        self.assertEqual(by[("power", 1)], [(1000, 50, 100, 0)])
        self.assertNotIn(("power", 0), by)
        self.assertEqual((lone, twice), (1, 1))

    def test_a_whole_build_counts_every_tank_once_and_forgets_none(self):
        with tempfile.TemporaryDirectory() as home, patch("builtins.print"):
            x, y = (round(v / 10) for v in albers(-96.75, 35.95))
            with gzip.open(f"{home}/sites.json.gz", "wt") as f:
                json.dump({"kinds": {"tanks": {"count": 2, "x": [x, x + 9000], "y": [y, y]}, "lng": {"count": 1, "x": [x], "y": [y], "known": [2]}}}, f)
            with open(f"{home}/facts.json", "w") as f:
                json.dump({"stations": [{"x": x - 9000, "y": y}]}, f)
            both = drawn(id=2, lon=-96.752)
            for i, some in enumerate(([drawn(), both, drawn(id=3, content="water")], [both, drawn(id=4, lon=-90)])):
                with open(f"{home}/osm-tanks-us-{i}.json", "w") as f:
                    json.dump({"osm3s": {"timestamp_osm_base": f"2026-12-2{i}T00:00:00Z"}, "elements": some}, f)
            tanks.main(home, home, home)
            head, arrays, _ = fit.unpack(f"{home}/tanks.bin.gz")
        self.assertEqual((head["listed"], head["count"], sum(head["left"].values()), head["as_of"]), (4, 2, 2, "2026-12-21"))
        # Nothing stands with the LNG plant, since only its ZIP code is known.
        self.assertEqual(head["plants"], {"tanks": [2, 0], "lng": [0], "compressors": [0]})
        self.assertEqual(sorted(np.abs(arrays["x"]) < 100), [False, True])

    def test_with_no_sources_nothing_is_written(self):
        with tempfile.TemporaryDirectory() as home:
            with self.assertRaises(FileNotFoundError):
                tanks.main(home, home)
            self.assertEqual(os.listdir(home), [])


class Shipped(unittest.TestCase):
    def test_it_adds_up_and_matches_the_plants_it_is_for(self):
        head, arrays, _ = fit.unpack(SHIPPED)
        self.assertIn("OpenStreetMap", head["attribution"])
        self.assertIn("Open Database License", head["license"])
        self.assertEqual(head["listed"], head["count"] + sum(head["left"].values()))
        self.assertEqual({len(v) for v in arrays.values()}, {head["count"]})
        self.assertEqual(sum(sum(n) for n in head["plants"].values()), head["count"])
        counts, _ = tanks.plants(DATA)
        self.assertEqual({kind: len(n) for kind, n in head["plants"].items()}, counts)
        self.assertLessEqual(float(np.hypot(arrays["x"] / 10, arrays["y"] / 10).max()), tanks.NEAR + 0.1)
        self.assertTrue(((arrays["wide"] >= 30) & (arrays["wide"] <= 1300)).all())

    @unittest.skipUnless(SOURCES and glob.glob(f"{SOURCES}/osm-tanks-*.json"), "NATIONAL_SOURCES doesn't say where the outlines are")
    def test_it_is_what_the_outlines_make(self):
        with tempfile.TemporaryDirectory() as out, patch("builtins.print"):
            tanks.main(SOURCES, out)
            made, shipped = fit.unpack(f"{out}/tanks.bin.gz"), fit.unpack(SHIPPED)
        self.assertEqual(made[0], shipped[0])
        for name, column in shipped[1].items():
            np.testing.assert_array_equal(made[1][name], column, name)


if __name__ == "__main__":
    unittest.main()
