"""Tests of the large lines that EIA never drew: what is taken from Texas's list and from a county's map, where it goes, and what the gas model
does with it.

    python3 -B -m unittest test_added        # from web/scripts/national. With NATIONAL_TWIN set, also holds the shipped files to EIA's drawing
"""
import gzip
import json
import os
import sqlite3
import tempfile
import unittest
from collections import defaultdict
from math import inf
from types import SimpleNamespace

import numpy as np

import added
import check
import facts
import finer
import gasnet
import laid
import network
import ties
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


class FromACounty(unittest.TestCase):
    def test_a_routes_pieces_become_one_line_from_its_start(self):
        # Out of order and turned about, with gaps of 40 and 90 m between them, a short pipe into a station and one that begins too far off.
        pieces = [np.array(p, float) for p in ([[9000, 0], [5040, 0]], [[0, 0], [2000, 0], [5000, 0]], [[9000, 90], [9000, 4000]], [[5000, 0], [5000, 300]], [[9000, 4101], [9000, 4900]])]
        line = added.end_to_end(pieces, (9000, 4000))
        self.assertEqual(line.tolist(), [[9000, 4000], [9000, 90], [9000, 0], [5040, 0], [5000, 0], [2000, 0], [0, 0]])
        self.assertEqual(added.end_to_end(pieces, (0, 0)).tolist(), line[::-1].tolist())

    def test_a_file_with_too_little_of_a_line_is_refused(self):
        with tempfile.TemporaryDirectory() as folder:
            os.mkdir(f"{folder}/mountain-valley")
            with open(f"{folder}/mountain-valley/route.geojson", "w") as f:
                json.dump({"features": [{"geometry": {"type": "LineString", "coordinates": [[-80.5, 39.5], [-80.5, 38.5]]}}]}, f)
            with self.assertRaisesRegex(SystemExit, "69.* miles of Mountain Valley, which is 303.5"):
                added.elsewhere(folder, {})


class FromVolunteers(unittest.TestCase):
    def setUp(self):
        self.was = added.ELSEWHERE
        self.addCleanup(setattr, added, "ELSEWHERE", self.was)

    def answer(self, folder, ways):
        os.mkdir(f"{folder}/osm-pipelines-us")
        with gzip.open(f"{folder}/osm-pipelines-us/a.json.gz", "wt") as f:
            json.dump({"osm3s": {"timestamp_osm_base": "2026-12-27"}, "elements": [{"id": n, "tags": {"operator": "Somebody"}, "geometry": [{"lon": x, "lat": y} for x, y in points]} for n, points in ways.items()]}, f)

    def route(self, *pieces, miles, apart=added.APART):
        return added.Route("gas", "Eagle Pipeline", "Interstate", 2022, pieces, (-93.0, 30.0), miles, 42, "OSM", "the one", (("ACME", 500),), (("Falcon", 900), ("Heron", 1000)), apart)

    def test_a_route_is_made_of_the_named_ways_and_no_others(self):
        with tempfile.TemporaryDirectory() as folder:
            self.answer(folder, {5: [(-93.0, 30.5), (-93.0, 30.0)], 6: [(-93.0, 30.5), (-93.0, 31.0)], 7: [(-93.0, 31.0), (-93.0, 31.5)]})
            added.ELSEWHERE = {"Eagle": self.route(6, 5, miles=69)}
            (line,), meets = added.elsewhere(folder, {})
            self.assertEqual((line["points"][0], line["points"][-1]), ([-93.0, 30.0], [-93.0, 31.0]))
            self.assertEqual((line["operator"], line["inches"], line["by"], line["route"]), ("Eagle Pipeline", 42, "OSM", "the one"))
            self.assertNotIn("Somebody", json.dumps(line))
            # It can meet several companies at one end.
            self.assertEqual([(m["at"][1], m["company"], m["within"]) for m in meets], [(30.0, "ACME", 500), (31.0, "Falcon", 900), (31.0, "Heron", 1000)])
            added.ELSEWHERE = {"Eagle": self.route(6, 8, miles=69)}
            with self.assertRaisesRegex(SystemExit, r"no way \[8\] any more, which was part of Eagle"):
                added.elsewhere(folder, {})

    def test_what_texas_lists_goes_on_where_the_volunteers_begin(self):
        # 1.1 km lies between the two, under a river.
        texan = [np.array([network.albers(-93.0, y) for y in (30.0, 30.49)])]
        with tempfile.TemporaryDirectory() as folder:
            self.answer(folder, {5: [(-93.0, 30.5), (-93.0, 31.0)]})
            added.ELSEWHERE = {"Eagle": self.route(added.TEXAN, 5, miles=69, apart=1500)}
            (line,), _ = added.elsewhere(folder, {"Eagle": texan})
            self.assertEqual((line["points"][0], line["points"][-1]), ([-93.0, 30.0], [-93.0, 31.0]))
            added.ELSEWHERE = {"Eagle": self.route(added.TEXAN, 5, miles=69)}
            with self.assertRaisesRegex(SystemExit, "34.* miles of Eagle, which is 69"):
                added.elsewhere(folder, {"Eagle": texan})


class Meetings(unittest.TestCase):
    def test_a_line_is_tied_to_all_of_the_companys_in_reach_where_they_pass_it(self):
        # Two lines of B's run past A's end, 1 and 2 km off, and a third of it and one of C's are too far or another's.
        north = [(-80.0, 38.0), (-80.0, 39.0)]
        near, far, off = ([(-79.5, lat), (-80.0, lat), (-80.5, lat)] for lat in (39.009, 39.018, 39.1))
        lines = [SimpleNamespace(operator=o) for o in ("A", "B", "B", "B", "C")]
        nodes, links = [], []
        for i, points in enumerate((north, near, far, off, near)):
            links.append((i, len(nodes), len(nodes) + 1, points))
            nodes += [(*points[0], "end"), (*points[-1], "end")]
        made = ties.meetings(nodes, links, lines, [((-80.0, 39.0), "B", 2500)])
        self.assertEqual({a for a, _ in made}, {1})
        self.assertEqual(sorted((round(nodes[n][0], 4), nodes[n][1]) for _, n in made), [(-80.0, 39.009), (-80.0, 39.018)])
        # Each of the two is now in two pieces that meet there, and nothing else is cut.
        self.assertEqual(sorted(l[0] for l in links), [0, 1, 1, 2, 2, 3, 4])
        with self.assertRaisesRegex(ValueError, "no line of .'D'."):
            ties.meetings(nodes, links, lines, [((-80.0, 39.0), "D", 2500)])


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
    def test_a_line_is_there_from_its_first_full_year_to_its_last(self):
        lines = [SimpleNamespace(since=s, until=u) for s, u in ((0, inf), (2022, inf), (2025, inf), (0, 2024))]
        links = [(0, 0, 1, []), (2, 1, 2, []), (1, 2, 3, []), (2, 3, 4, []), (3, 4, 5, [])]
        for year, there in ((2021, [1, 0, 0, 0, 1]), (2022, [1, 0, 1, 0, 1]), (2024, [1, 0, 1, 0, 1]), (2025, [1, 1, 1, 1, 0])):
            self.assertEqual(gasnet.there(lines, links, year).astype(int).tolist(), there, year)

    def test_a_line_that_isnt_there_leaves_no_cut_in_another(self):
        # Two lines run north to south. One that opens later crosses both, twice the first, and an old one crosses the first.
        lines = [SimpleNamespace(since=s, until=inf) for s in (0, 0, 2025, 0)]
        drawn = [[(-90.0, 40.0), (-90.0, 41.0)], [(-89.0, 40.0), (-89.0, 41.0)], [(-90.5, 40.2), (-88.5, 40.2), (-90.5, 40.9)], [(-90.5, 40.4), (-89.5, 40.4)]]
        for one, points in zip(lines, drawn):
            one.geo = points
        nodes, links = [], []
        for i, points in enumerate(drawn):
            links.append((i, len(nodes), len(nodes) + 1, points))
            nodes += [(*points[0], "end"), (*points[-1], "end")]
        crossed = ties.crossings(nodes, links)
        pieces = lambda year: [i for i, *_ in links if lines[i].since <= year]
        self.assertGreater(len([i for i in pieces(2024) if i == 1]), 1)
        there = gasnet.there(lines, links, 2024)
        at = {n for l, was in zip(links, there) if was for n in l[1:3]}
        held = {n for t in crossed if t[0] in at and t[1] in at for n in t}
        made = ties.uncut(nodes, links, there, held)
        self.assertEqual(sorted(links[p[0]][0] for p in made), [0, 0, 1, 3, 3])
        self.assertEqual(sorted(i for p in made for i in p), np.flatnonzero(there).tolist())
        for p in made:
            for i, j in zip(p, p[1:]):
                self.assertEqual((links[i][0], links[i][2]), (links[j][0], links[j][1]))
            self.assertTrue({links[p[0]][1], links[p[-1]][2]} <= held | set(range(8)))
        # They are in the order that they'd have if the line had never been drawn, down to the corners.
        fresh, bare = [n for n in nodes[:8]], [(i, 2 * i, 2 * i + 1, drawn[i]) for i in (0, 1, 3)]
        ties.crossings(fresh, bare)
        whole = [ties.healed([links[i] for i in p], lines) for p in made]
        self.assertEqual([(i, points) for i, _, _, points in whole], [(i, points) for i, _, _, points in bare])
        # In a year with all of them there, every link stays as it is.
        self.assertEqual(ties.uncut(nodes, links, np.ones(len(links), bool), {n for t in crossed for n in t}), [[i] for i in range(len(links))])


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
        self.assertEqual(set(drawn), {*added.LINES, *added.ELSEWHERE})
        for system in added.LINES:
            self.assertLess(abs(drawn[system] / listed[system] - 1), 0.05, (system, drawn[system], listed[system]))
        # As published: FERC's certificates for Mountain Valley and Gulf Run, and the owners' own pages for Golden Pass and Louisiana Energy
        # Access. OpenStreetMap has 13 of TransCameron's 23.4.
        for system, miles in (("Mountain Valley", 303.5), ("Golden Pass", 69), ("Gulf Run", 134), ("Louisiana Energy Access", 150), ("TransCameron", 13.2)):
            self.assertAlmostEqual(drawn[system], miles, delta=3)
            self.assertEqual(len([one for one in self.lines if one["system"] == system]), 1)
        self.assertEqual({a["name"]: a["miles"] for a in self.facts["added"]}.keys(), drawn.keys())
        for a in self.facts["added"]:
            self.assertAlmostEqual(a["miles"], drawn[a["name"]], delta=0.2)

    def test_the_gas_lines_carry_gas_and_no_more_than_they_can(self):
        """What each owner says its line can carry, in billion cubic feet a day."""
        a = self.map
        for name, most in (("Matterhorn Express Pipeline", 2.5), ("Whistler Pipeline", 2.5), ("Permian Highway Pipeline", 2.65), ("Mountain Valley Pipeline", 2.0)):
            mine = np.flatnonzero(a["company"][: self.head["links"]] == self.company.index(name))
            run = self.flow["run"][mine].astype(int) - 1
            flow = np.where(run >= 0, np.abs(self.flow["flow"][run]), 0) / MMCFD / 1000
            miles = a["miles"][mine] / 1000
            self.assertGreater(np.average(flow, weights=miles), 0.2 * most, name)
            self.assertLess(flow.max(), 1.2 * most, name)

    def test_they_are_in_the_size_that_texas_lists(self):
        a = self.map
        for name, inches in (("Matterhorn Express Pipeline", {42, 36}), ("Whistler Pipeline", {42, 36}), ("Permian Highway Pipeline", {42}), ("Wink to Webster Pipeline", {36})):
            mine = a["company"] == self.company.index(name)
            miles, big = a["miles"][mine], np.isin(a["inches"][mine], list(inches)) & (a["known"][mine] == facts.TEXAS)
            self.assertGreater(miles[big].sum() / miles.sum(), 0.75, name)
        for name, inches, known in (("Mountain Valley", 42, facts.APPROVED), ("Gulf Run", 42, facts.APPROVED), ("TransCameron", 42, facts.APPROVED), ("Golden Pass", 42, facts.APPROVED), ("Louisiana Energy Access", 36, facts.MAPPED)):
            mine = a["company"] == self.company.index(f"{name} Pipeline")
            self.assertEqual((set(a["inches"][mine]), set(a["known"][mine]), set(a["strands"][mine])), ({inches}, {known}, {1}), name)

    def test_every_file_made_with_openstreetmaps_routes_says_so_and_carries_its_licence(self):
        with gzip.open(network.ADDED) as f:
            own = json.load(f)
        with gzip.open(f"{DATA}/listed.json.gz") as f:
            sizes = json.load(f)
        for head in (own, sizes, self.head, self.map_head, unpack(f"{DATA}/months.bin.gz")[0], self.facts):
            self.assertEqual({k: head.get(k) for k in network.CREDIT}, network.CREDIT)
        self.assertIn("OpenStreetMap contributors", network.CREDIT["attribution"])
        self.assertIn("opendatacommons.org/licenses/odbl", network.CREDIT["license"])
        # Four lines have such a route, and no other.
        self.assertEqual({one["system"] for one in own["lines"] if "OpenStreetMap" in one["route"]}, {"Golden Pass", "Gulf Run", "Louisiana Energy Access", "TransCameron"})

    def test_mountain_valley_is_one_piece_from_wetzel_county_to_station_165(self):
        mine, = (l["points"] for l in self.lines if l["system"] == "Mountain Valley")
        for (lon, lat), at in ((mine[0], (-80.543, 39.562)), (mine[-1], (-79.337, 36.833))):
            self.assertLess(network.miles((lon, lat), at), 0.5)


@unittest.skipUnless(TWIN, "needs NATIONAL_TWIN")
class AgainstTheDrawing(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.mapped = laid.mapped(TWIN)

    def test_a_line_that_eia_never_drew_meets_whom_it_is_published_to_and_else_only_what_it_crosses(self):
        lines, nodes, links, _, _, crossed, met, *_ = gasnet.joined(TWIN)
        at = defaultdict(set)
        for line, a, b, _ in links:
            at[a].add(line)
            at[b].add(line)
        who = defaultdict(set)
        for a, b in met:
            who[" and ".join(sorted({lines[line].system or lines[line].operator for line in at[a]}))] |= {lines[line].operator for line in at[b]}
        # The one of EIA's own that has a known meeting is Midcontinent Express, which EIA stops short of Transco's Station 85. Louisiana Energy
        # Access begins at wells and TransCameron at a plant, so neither is tied to a company there. What Gulf Run brings goes into Golden Pass.
        self.assertEqual(who, {
            "Mountain Valley": {"Equitrans Inc", "Transcontinental Gas PL"},
            "Golden Pass": {"Transcontinental Gas PL"},
            "Gulf Run": {"Enable Gas Transmission", "Golden Pass Pipeline"},
            "Louisiana Energy Access": {"Texas Eastern Trans Co", "Transcontinental Gas PL"},
            "TransCameron": {"Bridgeline Holdings Pipeline LP"},
            "Midcontinent Express Pipeline": {"Transcontinental Gas PL"},
        })
        for system in added.ELSEWHERE:
            mine = {i for i, l in enumerate(lines) if l.system == system}
            # No other end of a line touches it.
            for n, here in at.items():
                if here & mine:
                    self.assertTrue(here <= mine, (system, nodes[n], here))
        # Of the lines that Mountain Valley crosses, one is Columbia's, where FERC has them join.
        mine = {i for i, l in enumerate(lines) if l.system == "Mountain Valley"}
        over = {lines[line].operator for t in crossed for a, b in (t, t[::-1]) if at[a] <= mine for line in at[b]}
        self.assertIn("Columbia Gas Trans Co", over)

    def test_the_accounts_show_where_the_border_reports_leave_gas_out(self):
        """New Mexico's gas goes to Texas more every year without a report, and Mountain Valley's in 2025. If EIA ever mends its figures, this fails."""
        found, was = {}, facts.YEAR
        names = facts.States(TWIN).names
        code = {n: c for c, n in names.items()}
        try:
            for facts.YEAR in (2023, 2025):
                year = facts.GasYear(TWIN)
                accounts = {s: year.account(s) for s in year.states if s not in ("AK", "HI")}
                borders = sorted({tuple(sorted((code[s], code[t]))) for s, t in facts.state_flows(TWIN) if s in code and t in code})
                found[facts.YEAR] = {k: round(v / 1000) for k, v in check.unreported(accounts, borders).items()}
        finally:
            facts.YEAR = was
        self.assertEqual({y: set(q) for y, q in found.items()}, {2023: {("NM", "TX")}, 2025: {("NM", "TX"), ("VA", "WV")}})
        self.assertAlmostEqual(found[2023]["NM", "TX"], 1557, delta=5)
        self.assertAlmostEqual(found[2025]["NM", "TX"], 2108, delta=5)
        self.assertAlmostEqual(found[2025]["VA", "WV"], -398, delta=5)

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
