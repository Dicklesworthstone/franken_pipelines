"""Tests of Canada's gas network: how its routes are put together from the topographic maps, whose is whose, and how it is joined to the US one.

    python3 -B -m unittest test_north        # from web/scripts/national
"""
import gzip
import json
import math
import os
import struct
import tempfile
import unittest
from collections import Counter
from types import SimpleNamespace

import numpy as np

import abroad
import canvec
import fit
import join
import model
import north
from network import albers, lonlat

DATA = os.path.join(os.path.dirname(os.path.abspath(__file__)), "../../data/national")
DAY = 0.0864  # million cubic metres a day for one m³/s
KM = 1000.0


def line(*points):
    """A line on the map through points given in kilometres."""
    return canvec.dense([lonlat(x * KM, y * KM) for x, y in points])


class Routes(unittest.TestCase):
    def test_a_shapefile_is_read_part_by_part(self):
        parts = [[(-100.0, 50.0), (-101.0, 51.0)], [(-102.0, 52.0), (-103.0, 53.0), (-104.0, 54.0)]]
        points = [p for part in parts for p in part]
        body = struct.pack("<i4dii2i", 3, 0, 0, 0, 0, 2, 5, 0, 2) + struct.pack("<10d", *(v for p in points for v in p))
        shp = bytes(100) + struct.pack(">ii", 1, len(body) // 2) + body
        field = lambda name, width: name.encode().ljust(11, b"\0") + b"C" + bytes(4) + bytes([width]) + bytes(15)
        head = field("kind", 12) + field("many", 3) + b"\r"
        dbf = struct.pack("<4sIHH", b"\x03\0\0\0", 1, 32 + len(head), 16).ljust(32, b"\0") + head + b" " + "Gaz é".encode().ljust(12) + b"2  "
        self.assertEqual(canvec.shapes(shp, dbf), [({"kind": "Gaz é", "many": "2"}, parts)])
        with self.assertRaises(ValueError):
            canvec.shapes(shp + struct.pack(">ii", 2, len(body) // 2) + body, dbf)

    def test_the_coarse_map_adds_only_what_the_fine_one_lacks(self):
        fine = [(line((0, 0), (40, 0)), 1, "50K")]
        beside, further = (line((0, 0.8), (40, 0.8)), 0, "250K"), (line((20, 0), (20, 30)), 0, "250K")
        got = canvec.unlike([beside, further], fine)
        self.assertEqual(len(got), 1)
        # What is taken begins a little before it has gone far enough, so that the two can be joined.
        self.assertLess(canvec.cKDTree(fine[0][0]).query(got[0][0])[0].min(), 400)
        self.assertGreater(canvec.metres(got[0][0]), 29 * KM)

    def test_a_walk_goes_along_the_lines_and_says_so_where_there_are_none(self):
        every = [("Natural Gas", line((0, 0), (30, 0)), 1, "50K"), ("Natural Gas", line((36, 0), (60, 0)), 1, "50K"), ("Natural Gas", line((60, 0), (60, 90), (70, 90), (70, 0)), 1, "50K")]
        at = lambda x, y: lonlat(x * KM, y * KM)
        (over, much), (straight, none) = canvec.walks(every, [(at(1, 1), at(59, 0.5), 1.5), (at(60, 0), at(70, 0), 1.5)])
        self.assertAlmostEqual(canvec.metres(over) / KM, 58, delta=0.5)  # over the gap between two sheets
        self.assertAlmostEqual(much, (52 + 6 * canvec.BARE) / 58, delta=0.05)
        # Nine times round is no way from one to the other, so no map has it.
        self.assertIsNone(none)
        self.assertEqual(len(straight), 2)

    def test_a_break_in_a_great_line_is_closed_unless_there_is_a_short_way_round(self):
        west, east = line((0, 0), (50, 0)), line((50.24, 0), (100, 0))
        way = line((0, 0), (100, 0))
        far = line((10, 0), (10, 60), (90, 60), (90, 0))
        for rest, closed in (([], True), ([far], True), ([line((49, 0), (49, 2), (52, 2), (52, 0))], False)):
            lines = [(p, 1, "50K") for p in (west, east, *rest)]
            found = [(2, 0, 0, int(np.hypot(*(west - rest[0][0]).T).argmin()), 0.0, "touching"), (2, len(rest[0]) - 1, 1, int(np.hypot(*(east - rest[0][-1]).T).argmin()), 0.0, "touching")] if rest else []
            got = canvec.mended(lines, found, [way])
            self.assertEqual([(g[0], g[2], g[-1]) for g in got] != [], closed, rest and canvec.metres(rest[0]))
            for i, p, j, q, d, how in got:
                self.assertEqual(({i, j}, how), ({0, 1}, "mended"))
                self.assertLess(d, 500)

    def test_pieces_of_a_line_become_one_network(self):
        # Two that touch, one that goes on over a gap, and a scrap by itself far away.
        every = [("Natural Gas", line((0, 0), (40, 0)), 2, "50K"), ("Natural Gas", line((40, 0.05), (40, 50)), 1, "50K"), ("Natural Gas", line((42, 0), (90, 0)), 1, "50K"), ("Natural Gas", line((400, 400), (420, 400)), 1, "50K"), ("Oil", line((0, 9), (90, 9)), 1, "50K")]
        n = canvec.network(every)
        self.assertAlmostEqual(sum(canvec.metres(canvec.dense(points)) for *_, points in n.links) / KM, 40 + 50 + 48 + 2, delta=0.6)
        self.assertEqual([round(k) for k, *_ in n.left], [20])
        self.assertEqual({(int(p), str(s)) for p, s in zip(n.pipes, n.scale)}, {(2, "50K"), (1, "50K"), (0, "gap")})


class Whose(unittest.TestCase):
    def test_every_way_goes_by_places_that_are_one_station_each(self):
        stations = {("TRANSCANADA PIPELINES LIMITED", f"STATION {i}"): (-100.0 - i, 50.0) for i in range(3)}
        with self.assertRaisesRegex(ValueError, "no station"):
            north.chains(stations)

    def test_a_listed_pipe_is_one_systems_own_and_the_other_on_its_way_has_its_own(self):
        of = {(system, chain[0]): w for w, (system, _, chain, *_) in enumerate(north.WAYS)}
        foothills, ngtl, mainline = of["Foothills Pipe Lines", "James River"], of["NGTL", "SCHRADER CREEK"], of["Canadian Mainline", "Empress"]
        self.assertEqual(north.second({foothills: 1.0, ngtl: 0.9}, foothills), ngtl)
        # A line that is as wide as its gas needs has room for everyone's, and two listed ones are never one pipe more.
        self.assertEqual(north.second({foothills: 0.9, ngtl: 1.0}, ngtl), -1)
        self.assertEqual(north.second({foothills: 1.0, mainline: 0.9}, foothills), -1)
        self.assertEqual(north.second({foothills: 1.0}, foothills), -1)

    def test_a_long_line_gets_places_along_it_and_keeps_its_length(self):
        points = [lonlat(x * KM, 0) for x in range(0, 101)]
        nodes, links, parent = north.spaced([points[0], points[-1]], [(0, 1, points)], 20.1 * KM)
        self.assertEqual((len(links), set(parent)), (5, {0}))
        self.assertEqual([l[1] for l in links[:-1]], [l[0] for l in links[1:]])
        self.assertEqual(sum((l[2][:-1] for l in links), []) + [points[-1]], points)

    def test_gas_that_leaves_the_us_goes_into_canada(self):
        points = {("Eastport", "ID", "pipe-in"): 900.0, ("Detroit", "MI", "pipe-out"): 70.0, ("Detroit", "MI", "pipe-in"): 20.0, ("Freeport", "TX", "ship-out"): 500.0}
        self.assertEqual(dict(north.crossings(points)), {"Eastport": -900.0, "Detroit": 50.0})

    def test_a_station_is_what_pumps_gas_along_a_line_and_is_said_as_a_person_would(self):
        register = {("NGTL", "GOLD CREEK COMPRESSOR STATION"): (-118.0, 55.0), ("NGTL", "GOLD CREEK B"): (-118.001, 55.001), ("ENBRIDGE GAS INC", "UG - Dawn Storage"): (-82.0, 42.7), ("NGTL", "Edson shop"): (-116.0, 53.0), ("SOMEBODY ELSE", "PLANT"): (-110.0, 50.0)}
        got = join.standing(register)
        self.assertEqual([(s["from"], s["hp"]) for s in got], [("NPRI", None)])
        self.assertIn("Gold Creek", {join.called(n) for _, n in register})


class Joined(unittest.TestCase):
    def test_two_networks_solved_apart_need_only_a_push_to_go_on_as_they_were(self):
        # A line in the south that takes gas at its north end, and one in the north that gives it at its south end, and a second pair.
        a, b, k = np.array([0, 1, 3, 4]), np.array([1, 2, 4, 5]), np.array([1e9, 2e9, 3e9, 1.5e9])
        put, none = np.array([60.0, 25.0, -85.0, 120.0, -25.0, -95.0]), np.zeros(4)
        put[5], put[4] = -60.0, -60.0
        q, potential = join.driven(6, a, b, k, put, none, np.array([50.0, 80.0, 100.0, 60.0]))
        np.testing.assert_allclose(q, [60, 85, 120, 60], rtol=1e-5)
        tie = SimpleNamespace(a=np.array([5, 4]), b=np.array([0, 1]), k=np.array([4e8, 4e8]))
        want = np.array([60.0, 25.0])
        push = join.pushes(tie.a, tie.b, tie.k, want, potential, model.merged(6, zip(a, b)))
        # Joined, with the crossings' gas taken off both sides and the pushes in, every line carries what it did.
        whole = put - np.bincount(tie.b, want, 6) + np.bincount(tie.a, want, 6)
        got, _ = join.driven(6, np.r_[a, tie.a], np.r_[b, tie.b], np.r_[k, tie.k], whole, np.r_[none, push], np.r_[q, want])
        np.testing.assert_allclose(got, [60, 85, 120, 60, 60, 25], rtol=1e-4)
        # And without them it doesn't, or they would be for nothing.
        other, _ = join.driven(6, np.r_[a, tie.a], np.r_[b, tie.b], np.r_[k, tie.k], whole, np.zeros(6), np.r_[q, want])
        self.assertGreater(np.abs(other - got).max(), 1)

    def test_a_crossing_is_the_place_that_has_its_gas_month_by_month(self):
        x, y = np.array([albers(*p) for p in [(-116.18, 48.99), (-116.3, 48.9), (-97.2, 48.97)]]).T
        season = 1 + 0.3 * np.cos(np.arange(12) / 6 * np.pi)
        months = np.array([-3 * np.ones(12), 100 * season, 50 * season])
        put = months.mean(1)
        towns = {"Eastport": np.r_[100, 100 * season], "Noyes": np.r_[50, 50 * season]}
        self.assertEqual(join.crossing(towns, put, months, x, y), {"Eastport": 1, "Noyes": 2})
        # One whose gas nobody takes there is left out, and not put down to the nearest.
        towns["Noyes"] = -towns["Noyes"]
        self.assertEqual(join.crossing(towns, put, months, x, y), {"Eastport": 1})

    def test_high_ground_is_filled_only_as_far_as_the_low_ground_beyond_it_may_hold(self):
        zrt, height = 121_398.8, [1200, 400, 400, 1200, 1200]
        weight = math.exp(-9.80665 * 800 / zrt)
        fill = lambda top, station=(), flow=(1, 1, 1, 1): [round(v, 9) for v in join.brims([0, 1, 2, 3], [1, 2, 3, 4], flow, height, top, [i in station for i in range(5)], zrt)]
        held = round(1000 * weight, 9)
        self.assertEqual(fill([1000] * 5), [held, 0, 0, held, held])
        # Behind a regulator the ground beyond is safe: the next place may hold less, and is let down to it.
        self.assertEqual(fill([1000, 1000, 1000, 1260, 1260]), [held, 0, 0, 0, 0])
        # Gas doesn't come back through a station. It goes on through one that stands idle, though.
        self.assertEqual(fill([1000] * 5, station=[3]), [held, 0, 0, 0, 0])
        self.assertEqual(fill([1000] * 5, station=[1]), [held, 0, 0, held, held])
        self.assertEqual(fill([1000] * 5, station=[3], flow=(1, 1, -1, 1)), [held, 0, 0, held, held])

    def test_taking_canada_out_again_gives_back_the_lines_as_they_were_numbered(self):
        arrays = {"a": np.arange(5), "miles": np.array([1, 2, 30, 40, 3]), "istart": np.array([0, 1, 1, 3, 4, 6]), "inner": np.arange(12), "nodes": np.arange(20)}
        head, got = fit.alone({"links": 5, "gas": 4, "north": [2, 4], "cut": []}, arrays)
        self.assertEqual(head, {"links": 3, "gas": 2, "cut": []})
        self.assertEqual({w: list(v) for w, v in got.items()}, {"a": [0, 1, 4], "miles": [1, 2, 3], "istart": [0, 1, 1, 3], "inner": [0, 1, 8, 9, 10, 11], "nodes": list(range(20))})
        self.assertIs(fit.alone({"links": 5}, arrays)[1], arrays)


class Shipped(unittest.TestCase):
    """The files that the page downloads."""

    @classmethod
    def setUpClass(cls):
        cls.head, cls.flow, _ = fit.unpack(f"{DATA}/flow.bin.gz")
        cls.lines_head, cls.lines, _ = fit.unpack(f"{DATA}/lines.bin.gz")
        cls.months = fit.unpack(f"{DATA}/months.bin.gz")[1]
        with open(f"{DATA}/facts.json") as f:
            cls.facts = json.load(f)
        cls.north = cls.facts["north"]
        cls.P, cls.R, cls.J = (cls.head["north"][w] for w in ("places", "runs", "joints"))

    def test_the_two_networks_meet_nowhere_but_at_the_joints(self):
        a, b = self.flow["a"].astype(int), self.flow["b"].astype(int)
        self.assertEqual(len(a) - self.J, len(self.head["north"]["towns"]))
        self.assertTrue((np.maximum(a, b)[: self.R] < self.P).all())
        self.assertTrue((np.minimum(a, b)[self.R : self.J] >= self.P).all())
        self.assertTrue((a[self.J :] >= self.P).all() and (b[self.J :] < self.P).all())
        # And all of both hangs together.
        self.assertEqual(len(np.unique(model.merged(self.head["places"], zip(a, b))[self.P :])), 1)

    def test_what_crosses_is_eias_figure_and_no_gas_is_made_at_the_border(self):
        said = [(c["town"], c["into_us"]) for c in self.north["crossings"]]
        self.assertEqual([t for t, _ in said], self.head["north"]["towns"])
        np.testing.assert_allclose(self.flow["flow"][self.J :] * DAY, [v for _, v in said], atol=0.002)
        put, months = self.flow["put"].astype(float), self.months["put"].reshape(-1, 12).astype(float)
        most = np.abs(put).sum()
        for who, part, out in (("the US", slice(0, self.P), 1), ("Canada", slice(self.P, None), -1)):
            self.assertLess(abs(put[part].sum() + out * sum(v for _, v in said) / DAY) / most, 1e-4, who)
            for m in range(12):
                over = sum(c["months"][m] for c in self.north["crossings"]) / DAY
                self.assertLess(abs(months[part, m].sum() + out * over) / most, 1e-4, f"{who}, month {m + 1}")

    def test_wells_and_stations_in_canada_fill_no_place_past_its_limit_and_the_us_is_as_it_was(self):
        brim, top = self.flow["brim"].astype(float), self.flow["top"].astype(int)
        self.assertFalse(brim[: self.P].any())
        self.assertTrue((brim < top).all())
        self.assertGreater((brim[self.P :][brim[self.P :] > 0] / top[self.P :][brim[self.P :] > 0]).min(), 0.8)
        papers = {1000, *(l["psi"] for l in self.facts["limits"])}
        self.assertEqual(set(top[self.P :]) - papers, set())

    def test_every_size_and_limit_says_where_it_is_from(self):
        part = slice(*self.lines_head["north"])
        known, limit = self.lines["known"][part], self.lines["limit"][part]
        self.assertEqual(set(known), {join.LISTED, join.FITTED})
        named = {self.facts["limits"][i - 1]["by"] for i in limit if i}
        self.assertEqual(named, {"Ontario Energy Board", "Transportation Safety Board of Canada", "Oil & Gas Journal", "Pembina Pipeline"})
        miles = self.lines["miles"][part] / 1000
        self.assertAlmostEqual(miles.sum(), self.north["miles"], delta=1)
        self.assertAlmostEqual(miles[known == join.LISTED].sum(), self.north["sized"], delta=1)
        self.assertAlmostEqual(miles[limit > 0].sum(), self.north["limited"], delta=1)
        self.assertEqual({s for s in self.lines["state"][part]} - {self.lines_head["states"].index(p) for p in self.facts["states"] if p in self.lines_head["states"]}, set())

    def test_the_miss_is_the_one_that_the_points_add_up_to(self):
        rows = self.north["points"]
        reached = [p for p in rows if "solved" in p]
        self.assertGreaterEqual(len(reached), 26)
        # A point that no line passes counts in full.
        miss = lambda some: sum(abs(p["measured"] - p.get("solved", 0)) for p in some) / sum(p["measured"] for p in some)
        for name, some in (("error", rows), ("line_error", [p for p in rows if not p.get("area")]), ("area_error", [p for p in rows if p.get("area")]), ("reached_error", reached)):
            self.assertAlmostEqual(self.north[name], miss(some), delta=0.002)
        self.assertEqual(sum(p["measured"] > 0 for p in rows), len(rows))
        self.assertEqual(join.missed([("A", "", 3.0, 2.0, 0), ("B", "", 1.0, None, None)]), 0.5)
        self.assertEqual(join.missed([("A", "", 3.0, 2.0, 0), ("B", "", 1.0, None, None)], True), 0.3333)
        # Two pairs of meters side by side.
        with open(f"{DATA}/canada.json") as f:
            self.assertEqual((sum(p["layer"] == "gas" for p in json.load(f)["points"]), self.north["listed"]), (len(rows) + 2,) * 2)

    def test_every_line_is_in_the_table_of_systems_and_companies(self):
        part = slice(*self.lines_head["north"])
        names = [c["name"] for c in self.facts["companies"]]
        have = Counter()
        for who, miles in zip(self.lines["company"][part], self.lines["miles"][part]):
            have[names[who]] += miles / 1000 * 1.609344
        rows = Counter()
        for r in (*self.north["systems"], *self.north["others"]):
            rows[join.spoken(r["company"]) or "Company not named on the map"] += r["km"]
            self.assertLessEqual(r["unmapped"], r["km"] + 1)
        self.assertEqual(set(rows), set(have))
        for who, km in have.items():
            self.assertAlmostEqual(rows[who], km, delta=3, msg=who)

    def test_provinces_that_send_gas_out_feed_those_that_take_it_in(self):
        sent = self.north["sent"]
        self.assertEqual({p for p, (here, _) in sent.items() if here > 0}, {"AB", "BC"})
        for p, (here, said) in sent.items():
            self.assertEqual(here > 0, said > 0, p)
        self.assertEqual({len(v) for v in self.north["months"].values()}, {12})

    def test_openstreetmaps_line_gives_way_where_the_map_has_the_same_pipe(self):
        at = lambda *points: [list(lonlat(x * KM, y * KM)) for x, y in points]
        feature = lambda points, country="CA", layer="gas": {"properties": {"country": country, "layer": layer, "twin": 1}, "geometry": {"coordinates": points}}
        with tempfile.TemporaryDirectory() as t:
            nodes = np.array([0, 0, 4000, 0], int)
            os.makedirs(f"{t}/data")
            fit.pack(f"{t}/data/lines.bin.gz", {"unit": 10, "north": [0, 1]}, {"a": np.array([0]), "b": np.array([1]), "istart": np.array([0, 0]), "inner": np.array([], int), "nodes": nodes}, {"a": ("I", 0), "b": ("I", 0), "istart": ("I", 0), "inner": ("i", 2), "nodes": ("i", 2)})
            some = [feature(at((0, 0.3), (39, 0.3))), feature(at((0, 2), (39, 2))), feature(at((0, 0), (10, 0), (10, 30))), feature(at((0, 0), (39, 0)), "MX"), feature(at((0, 0), (39, 0)), layer="crude")]
            with gzip.open(f"{t}/osm.gz", "wt") as f:
                json.dump({"features": some}, f)
            self.assertEqual(abroad.twins(f"{t}/osm.gz", f"{t}/data")[0], 1)
            with gzip.open(f"{t}/osm.gz") as f:
                self.assertEqual(["twin" in f["properties"] for f in json.load(f)["features"]], [True, False, False, False, False])


if __name__ == "__main__":
    unittest.main()
