"""Run with `python3 -B -m unittest discover -s web/scripts/national`. Needs numpy and scipy, and none of the source files."""
import gzip
import json
import math
import os
import random
import struct
import tempfile
import unittest

import numpy as np

import build
import facts
import model
import names
import network
import ties
from network import Line, albers, components, length, lonlat


def line(operator, *geo):
    return Line("gas", 1, 0, operator, "", geo)


def north(p, metres):
    """A point so many metres further up the map."""
    x, y = albers(*p)
    return lonlat(x, y + metres)


class Joining(unittest.TestCase):
    main = line("TRUNK", (-90.0, 40.0), (-89.0, 40.0))

    def pieces(self, *lines):
        nodes, links, report = network.join(list(lines))
        return len(components(len(nodes), links)[0]), nodes, links, report

    def test_a_branch_that_stops_just_short_is_joined(self):
        # Its nearest point on the main line isn't a vertex, so the main line must be cut there.
        x, y = albers(-90.0, 40.0)
        u, v = albers(-89.0, 40.0)
        foot = (x + (u - x) * 0.4, y + (v - y) * 0.4)
        branch = line("TRUNK", lonlat(foot[0], foot[1] + 20), lonlat(foot[0], foot[1] + 9000))
        pieces, nodes, links, report = self.pieces(self.main, branch)
        self.assertEqual((pieces, len(links), report["joins"]), (1, 3, {"near": 1}))

    def test_another_companys_line_has_to_touch(self):
        x, y = albers(-89.5, 40.0)
        u, v = albers(-90.0, 40.0)
        w, z = albers(-89.0, 40.0)
        foot = (x, v + (z - v) * (x - u) / (w - u))
        for gap, pieces in ((20, 2), (0.5, 1)):
            with self.subTest(gap=gap):
                branch = line("OTHER", lonlat(foot[0], foot[1] + gap), lonlat(foot[0], foot[1] + 9000))
                self.assertEqual(self.pieces(self.main, branch)[0], pieces)

    def test_lines_that_only_cross_stay_apart(self):
        for operator in ("TRUNK", "OTHER"):
            with self.subTest(operator=operator):
                over = line(operator, (-89.5, 39.8), (-89.5, 40.2))
                self.assertEqual(self.pieces(self.main, over)[0], 2)

    def test_the_model_ties_a_crossing_and_keeps_every_mile(self):
        nodes, links, _ = network.join([self.main, line("OTHER", (-89.5, 39.8), (-89.5, 40.2))])
        before = sum(length(p) for *_, p in links)
        made = ties.crossings(nodes, links)
        self.assertEqual((len(made), len(links)), (1, 4))
        self.assertAlmostEqual(sum(length(p) for *_, p in links), before, delta=before * 1e-4)
        for m, n in made:
            self.assertLess(math.dist(albers(*nodes[m][:2]), albers(*nodes[n][:2])), 1)
            self.assertNotEqual(m, n)

    def test_a_long_crossed_line_keeps_its_miles(self):
        """Many cuts on one bent line, some of them on its own vertices."""
        rng = random.Random(3)
        bent = [(-95 + i * 0.25, 38 + rng.uniform(-0.05, 0.05)) for i in range(20)]
        across = [line(f"X{i}", (lon, 37.5), (lon, 38.5)) for i, lon in enumerate([-94.75, -94.6, -94.6001, -93.2, -91.0, bent[7][0], bent[-1][0]])]
        nodes, links, _ = network.join([line("TRUNK", *bent), *across])
        before = sum(length(p) for *_, p in links)
        ties.crossings(nodes, links)
        self.assertAlmostEqual(sum(length(p) for *_, p in links), before, delta=before * 1e-4)

    def test_projection_goes_there_and_back(self):
        for p in ((-122.4, 37.8), (-70.0, 44.0), (-96.0, 23.0)):
            self.assertAlmostEqual(math.dist(lonlat(*albers(*p)), p), 0, places=9)


class Names(unittest.TestCase):
    def test_spellings_of_one_company_agree(self):
        for a, b in (("Transcontinental Gas Pipe Line Company, LLC", "TRANSCONTINENTAL GAS PIPE LINE CO"), ("GAS  TRANSMISSION NORTHWEST LLC", "Gas Transmission Northwest")):
            self.assertEqual(names.key(a), names.key(b))

    def test_no_name_leads_to_another_that_is_itself_replaced(self):
        self.assertFalse(set(names.RENAMED) & set(names.RENAMED.values()))


class Flows(unittest.TestCase):
    def test_parallel_lines_share_by_resistance(self):
        """Head loss is k q², so a line of four times the resistance carries half as much."""
        import numpy as np
        q, *_ = model.flows(2, np.array([0, 0]), np.array([1, 1]), np.array([1.0, 4.0]), np.array([30.0, -30.0]))
        self.assertAlmostEqual(q[0], 20, places=3)
        self.assertAlmostEqual(q[1], 10, places=3)

    def test_what_enters_a_place_leaves_it(self):
        import numpy as np
        rng = np.random.default_rng(5)
        a = np.array([0, 1, 2, 3, 4, 0, 1, 2])
        b = np.array([1, 2, 3, 4, 5, 2, 4, 5])
        put = np.array([50.0, 0, -10, 5, 0, -45])
        q, *_ = model.flows(6, a, b, rng.uniform(1, 20, 8), put)
        for n in range(6):
            self.assertAlmostEqual(q[a == n].sum() - q[b == n].sum(), put[n], places=3)


class Packing(unittest.TestCase):
    def test_a_written_file_reads_back(self):
        """Read here as web/src/national/data.ts reads it."""
        pack = build.Packer()
        pack.add("a", "i", [5, -3, 100000, 7], delta=1)
        pack.add("p", "i", [10, 20, 11, 22, 9, 25], delta=2)
        pack.add("f", "f", [0.5, -2.25])
        with tempfile.TemporaryDirectory() as folder:
            path = os.path.join(folder, "x.gz")
            pack.write(path, {"links": 4})
            with gzip.open(path) as f:
                raw = f.read()
        self.assertEqual(raw[:7], b"FRRNET2")
        n = struct.unpack("<I", raw[8:12])[0]
        head = json.loads(raw[12 : 12 + n])
        got = {}
        for name, (at, count, fmt, delta) in head["arrays"].items():
            width = struct.calcsize("<" + fmt)
            planes = raw[12 + n + at : 12 + n + at + count * width]
            values = list(struct.unpack(f"<{count}{fmt}", bytes(planes[k * count + i] for i in range(count) for k in range(width))))
            for i in range(delta, count) if delta else ():
                values[i] = (values[i] + values[i - delta] + 2**31) % 2**32 - 2**31
            got[name] = values
        self.assertEqual(got, {"a": [5, -3, 100000, 7], "p": [10, 20, 11, 22, 9, 25], "f": [0.5, -2.25]})
        self.assertEqual(head["links"], 4)

    def test_thinning_stays_within_its_tolerance(self):
        points = [(i * 100.0, 300 * math.sin(i / 7)) for i in range(200)]
        kept = build.thin(points, 60)
        self.assertLess(len(kept), len(points) / 2)
        self.assertEqual((kept[0], kept[-1]), (points[0], points[-1]))
        for p in points:
            self.assertLessEqual(min(network.nearest(p, a, b)[0] for a, b in zip(kept, kept[1:])), 60 + 1e-9)


class Sizes(unittest.TestCase):
    def test_a_line_gets_the_size_that_most_of_its_operators_pipe_has(self):
        # ETC Tiger reports 196 of its 198 miles as 42 inches. Its quiet 4-mile stub isn't 6 inches because it comes last.
        stock = {6: 1.11, 16: 0.65, 42: 195.86}
        inches, _ = model.diameters(np.array([9.0, 5.0, 0.1]), np.array([90.0, 77.0, 4.2]), np.array(["T"] * 3), {"T": stock}, {})
        self.assertEqual(list(inches), [42, 42, 42])

    def test_an_operators_only_line_gets_its_middle_size_not_its_smallest(self):
        inches, _ = model.diameters(np.array([1.0]), np.array([50.0]), np.array(["T"]), {"T": {8: 10, 24: 40}}, {})
        self.assertEqual(list(inches), [24])

    def test_the_busiest_lines_get_the_widest_pipe_and_the_miles_add_up(self):
        miles, busy = np.full(100, 1.0), np.arange(100.0)
        inches, strands = model.diameters(busy, miles, np.array(["T"] * 100), {"T": {8: 25, 16: 25, 36: 50}}, {})
        self.assertTrue((np.diff(inches) >= 0).all())
        self.assertEqual([int((inches == s).sum()) for s in (8, 16, 36)], [25, 25, 50])
        self.assertTrue((strands == 1).all())


class Volumes(unittest.TestCase):
    @staticmethod
    def row(name, report, **columns):
        return {"PARTA2NAMEOFCOMP": name, "PARTA5COMMODITY": report, **{f"PARTCON{k}": str(v) for k, v in columns.items()}}

    def test_a_volume_counts_only_on_its_own_products_report(self):
        got = facts.volumes([self.row("ALPHA PIPE LINE CO", "Crude Oil", CRUDE=900, HVL=40), self.row("ALPHA PIPE LINE CO", "HVL", HVL=60, CRUDE=5)])
        self.assertEqual(sorted(got.values()), [60, 900])

    def test_volumes_that_cannot_be_told_apart_are_left_out(self):
        refined = "Refined and/or Petroleum Product (non-HVL)"
        got = facts.volumes([self.row("BRAVO", "Crude Oil", CRUDE=125_741), self.row("BRAVO", refined, CRUDE=126), self.row("BRAVO", "HVL", HVL=7), self.row("CHARLIE", refined, RPP=10)])
        self.assertEqual(got, {("hgl", "BRAVO"): 7, ("products", "CHARLIE"): 10})


class Spoken(unittest.TestCase):
    def test_company_names_read_as_written(self):
        for source, said in (
            ("COLONIALPIPELINE CO", "Colonial Pipeline Co"),
            ("Trans Pecos Pipeline", "Trans-Pecos Pipeline"),
            ("Texas Eastern Trans Co", "Texas Eastern Transmission Co"),
            ("Transcontinental Gas PL", "Transcontinental Gas Pipeline"),
            ("BP PIPELINE (North America)", "BP Pipeline (North America)"),
            ("EXXONMOBIL WEST COAST", "ExxonMobil West Coast"),
            ("PHILLIPS  66 PIPELINE", "Phillips 66 Pipeline"),
            ("KeyStone Gas (Sold to in 2005)", "KeyStone Gas"),
            ("Rockies Express Pipeline", "Rockies Express Pipeline"),
        ):
            self.assertEqual(names.spoken(source), said)

    def test_a_station_leaves_off_its_operators_legal_form(self):
        self.assertEqual(names.spoken("ANR PIPELINE COMPANY", short=True), "ANR Pipeline")
        self.assertEqual(names.spoken("4AM MIDSTREAM L.L.C.", short=True), "4AM Midstream")
        self.assertEqual(names.spoken("NATURAL GAS PIPELINE COMPANY OF AMERICA L.L.C.", short=True), "Natural Gas Pipeline Company of America")

    def test_the_word_cut_from_an_operator_comes_back_from_its_label(self):
        self.assertEqual(network.whole("MIDSTREAM PARTNERS", "Magellan"), "MAGELLAN MIDSTREAM PARTNERS")
        self.assertEqual(network.whole("SHELL MIDSTREAM PARTNERS", "Zydeco"), "SHELL MIDSTREAM PARTNERS")

if __name__ == "__main__":
    unittest.main()
