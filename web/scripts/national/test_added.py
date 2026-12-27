"""Tests of the large lines that EIA never drew: what is taken from Texas's list, where it goes, and what the gas model does with it.

    python3 -B -m unittest test_added        # from web/scripts/national. With NATIONAL_TWIN set, also holds the shipped files to EIA's drawing
"""
import gzip
import json
import os
import sqlite3
import tempfile
import unittest
from collections import defaultdict
from types import SimpleNamespace

import numpy as np

import added
import facts
import finer
import gasnet
import laid
import network
from fit import unpack

DATA = os.path.join(os.path.dirname(os.path.abspath(__file__)), "../../data/national")
TWIN = os.environ.get("NATIONAL_TWIN")
MMCFD = 28316.846592 / 86400  # standard cubic metres a second in a million cubic feet a day


class FromTheList(unittest.TestCase):
    def row(self, system="Whistler", product="gas", kind="transmission"):
        return ("WWM Operating", system, finer.PRODUCTS.index(product), finer.KINDS.index(kind), 42.0, 42.0)

    def test_only_the_named_lines_that_are_open_are_taken(self):
        a, b = np.array([[0, 0], [1000, 0]], float), np.array([[1000, 0], [2000, 0]], float)
        found = {self.row(): [a, b], self.row("Blackcomb"): [a], self.row(""): [a], self.row(product="crude"): [a], self.row("Matterhorn Express", kind="coming"): [a]}
        got = added.paths(found)
        self.assertEqual(list(got), ["Whistler"])
        self.assertEqual([p.tolist() for p in got["Whistler"]], [[[0, 0], [1000, 0], [2000, 0]]])

    def test_a_line_that_eia_draws_after_all_is_noticed(self):
        lines = {layer: [] for layer in network.LAYERS}
        lines["gas"] = [SimpleNamespace(operator="Gulf Coast Express", label="Intrastate"), SimpleNamespace(operator="WHISTLER PIPELINE LLC", label="Intrastate")]
        self.assertEqual(added.namesakes(lines), [("Whistler", "WHISTLER PIPELINE LLC", "Intrastate")])


class WithEiasLines(unittest.TestCase):
    def test_they_are_put_after_eias_own_each_as_one_feature(self):
        with tempfile.TemporaryDirectory() as folder:
            db = sqlite3.connect(f"{folder}/map.sqlite")
            db.execute("CREATE TABLE features (layer, feature, operator, label)")
            db.execute("CREATE TABLE line_parts (layer, feature, part, coordinates)")
            for layer, feature in (("gas", 7), ("gas", 9), ("crude", 3)):
                db.execute("INSERT INTO features VALUES (?, ?, 'ACME', '')", (layer, feature))
                db.execute("INSERT INTO line_parts VALUES (?, ?, 0, '[[-100, 31], [-99, 31]]')", (layer, feature))
            db.commit()
            db.close()
            piece = {"system": "Eagle", "layer": "gas", "operator": "Eagle Pipeline", "label": "Intrastate", "since": 2022, "points": [[-99, 31], [-98, 31]]}
            with gzip.open(f"{folder}/added.json.gz", "wt") as f:
                json.dump({"lines": [piece, {**piece, "points": [[-98, 31], [-97, 31]]}, {**piece, "system": "Falcon", "since": 2025}]}, f)
            lines = network.drawing(f"{folder}/map.sqlite", f"{folder}/added.json.gz")
        self.assertEqual([(l.feature, l.operator, l.system, l.since) for l in lines["gas"]],
                         [(7, "ACME", "", 0), (9, "ACME", "", 0), (10, "Eagle Pipeline", "Eagle", 2022), (10, "Eagle Pipeline", "Eagle", 2022), (11, "Eagle Pipeline", "Falcon", 2025)])
        self.assertEqual([l.feature for l in lines["crude"]], [3])
        # One that starts where EIA's ends is joined to it.
        nodes, links, _ = network.join(lines["gas"][1:3])
        self.assertEqual(len(nodes), 3)


class InTheYear(unittest.TestCase):
    def test_a_line_is_there_from_its_first_full_year(self):
        lines = [SimpleNamespace(since=0), SimpleNamespace(since=2022), SimpleNamespace(since=2025)]
        links = [(0, 0, 1, []), (2, 1, 2, []), (1, 2, 3, []), (2, 3, 4, [])]
        for year, there in ((2021, [1, 0, 0, 0]), (2022, [1, 0, 1, 0]), (2024, [1, 0, 1, 0]), (2025, [1, 1, 1, 1])):
            self.assertEqual(gasnet.there(lines, links, year).astype(int).tolist(), there, year)


def shipped():
    with gzip.open(network.ADDED) as f:
        return json.load(f)["lines"]


class Shipped(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.lines = shipped()
        cls.head, cls.flow = unpack(f"{DATA}/flow.bin.gz")[:2]
        cls.map_head, cls.map = unpack(f"{DATA}/lines.bin.gz")[:2]
        with open(f"{DATA}/facts.json") as f:
            cls.facts = json.load(f)
        cls.company = [c["name"] for c in cls.facts["companies"]]

    def test_all_of_each_line_is_there(self):
        """The close map has every mile that Texas lists of it, which `test_finer` holds to the list itself."""
        listed, drawn = defaultdict(float), defaultdict(float)
        with open(f"{DATA}/finer/about.json") as f:
            tiles = json.load(f)["tiles"]
        for x, y in tiles:
            head, a = unpack(f"{DATA}/finer/{x}.{y}.bin.gz")[:2]
            points, ends = np.column_stack([a["x"], a["y"]]) * float(head["unit"]), np.cumsum(a["count"].astype(int))
            for row, end, n in zip(a["row"], ends, a["count"]):
                listed[head["rows"][row][1]] += finer.miles(points[end - n : end])
        for one in self.lines:
            drawn[one["system"]] += network.length([tuple(p) for p in one["points"]])
        self.assertEqual(set(drawn), set(added.LINES))
        for system, miles in drawn.items():
            self.assertLess(abs(miles / listed[system] - 1), 0.05, (system, miles, listed[system]))
        self.assertEqual({a["name"]: a["miles"] for a in self.facts["added"]}.keys(), drawn.keys())
        for a in self.facts["added"]:
            self.assertAlmostEqual(a["miles"], drawn[a["name"]], delta=0.2)

    def test_the_gas_lines_carry_gas_and_no_more_than_they_can(self):
        """What each owner says its line can carry, in billion cubic feet a day."""
        a = self.map
        for name, most in (("Matterhorn Express Pipeline", 2.5), ("Whistler Pipeline", 2.5), ("Permian Highway Pipeline", 2.65)):
            mine = np.flatnonzero(a["company"][: self.head["links"]] == self.company.index(name))
            run = self.flow["run"][mine].astype(int) - 1
            flow = np.where(run >= 0, np.abs(self.flow["flow"][run]), 0) / MMCFD / 1000
            miles = a["miles"][mine] / 1000
            self.assertGreater(np.average(flow, weights=miles), 0.2 * most, name)
            self.assertLess(flow.max(), 1.2 * most, name)

    def test_they_are_in_the_size_that_texas_lists(self):
        a = self.map
        for name, inches in (("Matterhorn Express Pipeline", {42, 36}), ("Whistler Pipeline", {42, 36}), ("Permian Highway Pipeline", {42}), ("Wink To Webster Pipeline", {36})):
            mine = a["company"] == self.company.index(name)
            miles, big = a["miles"][mine], np.isin(a["inches"][mine], list(inches)) & (a["known"][mine] == facts.TEXAS)
            self.assertGreater(miles[big].sum() / miles.sum(), 0.75, name)


@unittest.skipUnless(TWIN, "needs NATIONAL_TWIN")
class AgainstTheDrawing(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.mapped = laid.mapped(TWIN)

    def test_eia_has_none_of_them(self):
        self.assertEqual(added.namesakes(network.load(f"{TWIN}/Geography.sqlite")), [])

    def test_a_line_that_one_runs_along_keeps_its_own_size(self):
        """Permian Highway was laid along a 24-inch line of the same owner for much of its way, and 75 miles of that are listed beside it."""
        lines, links, _ = self.mapped["gas"]
        size, *_ = facts.listed("gas", links)
        ours = finer.sampled([finer.albers(*np.array(p).T) for l in shipped() if l["system"] == "Permian Highway" for p in [l["points"]]], 500)[0]
        tree = finer.cKDTree(ours)
        beside = 0.0
        for i, (line, _, _, points) in enumerate(links):
            if lines[line].operator.startswith("Kinder Morgan Texas") and not lines[line].system and size[i]:
                shape = finer.sampled([finer.albers(*np.array(points)[:, :2].T)], 500)[0]
                if (tree.query(shape)[0] < 3000).mean() > 0.9:
                    beside += network.length(points)
                    self.assertLess(size[i], 42, (i, size[i]))
        self.assertGreater(beside, 50)

    def test_the_lines_eia_drew_far_off_have_the_size_that_is_listed_under_their_name(self):
        for layer, name, inches in (("gas", "Gulf Coast Express", 42), ("crude", "Gray Oak", 30), ("crude", "EPIC Crude", 30), ("hgl", "Sand Hills", 20), ("hgl", "Shin Oak", 24), ("hgl", "Texas Express", 20)):
            lines, links, states = self.mapped[layer]
            size, _, _, by = facts.listed(layer, links)
            mine = np.array([laid.called(lines[l[0]]) == name for l in links]) & (np.array(states) == "TX")
            miles = np.array([network.length(p) for *_, p in links])
            self.assertGreater(miles[mine & facts.on_list(by)].sum() / miles[mine].sum(), 0.9, name)
            self.assertGreater(miles[mine & (size >= inches)].sum() / miles[mine].sum(), 0.6, name)
