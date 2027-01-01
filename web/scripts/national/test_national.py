"""Run with `python3 -B -m unittest discover -s web/scripts/national`. Needs numpy and scipy, and none of the source files."""
import gzip
import json
import math
import os
import random
import sqlite3
import struct
import tempfile
import types
import unittest
import zipfile
from collections import Counter
from unittest.mock import patch

import numpy as np
from scipy.sparse import csr_matrix

import abroad
import build
import canada
import check
import facts
import fit
import gasnet
import model
import names
import network
import stations
import ties
from network import Line, albers, components, length, lonlat


def line(operator, *geo):
    return Line("gas", 1, 0, operator, "", geo)


def north(p, metres):
    """A point so many metres further up the map."""
    x, y = albers(*p)
    return lonlat(x, y + metres)


class Abroad(unittest.TestCase):
    def way(self, *shape, layer="gas"):
        return {"properties": {"layer": layer}, "geometry": {"coordinates": [list(p) for p in shape]}}

    def test_a_line_names_the_nearest_federal_line_of_its_own_product_within_reach(self):
        border, inland = (-107.5, 49.0), (-107.5, 49.4)
        federal = {"gas": [line("FAR", north(border, 450), (-107.0, 49.1)), line("NEAR", north(border, -120), (-107.5, 48.0))], "crude": [line("OIL", border, (-107.6, 48.0))]}
        ways = [self.way(border, inland)]
        got = abroad.tie(ways, federal, lambda points: [True] * len(points))
        (met,) = ways[0]["properties"]["meets"]
        self.assertEqual((got["ends"], got["met"]), (2, 1))
        self.assertAlmostEqual(met["metres"], 120, delta=2)
        self.assertNotIn("OIL", met["company"].upper())

    def test_nothing_is_tied_past_the_limit_or_away_from_the_border(self):
        border, inland = (-107.5, 49.0), (-107.5, 49.4)
        federal = {"gas": [line("NEAR", north(border, -abroad.MEET - 20), (-107.5, 48.0)), line("INLAND", inland, (-107.0, 49.5))]}
        ways = [self.way(border, inland)]
        self.assertEqual(abroad.tie(ways, federal, lambda points: [p[1] < 49.1 for p in points])["met"], 0)
        self.assertNotIn("meets", ways[0]["properties"])

    def test_an_end_that_carries_on_as_another_line_is_not_loose(self):
        a, b, c = (-107.5, 49.0), (-107.5, 49.2), (-107.5, 49.4)
        self.assertEqual(sorted(p for _, p in abroad.ends([self.way(a, b), self.way(b, c)])), [a, c])


class Canada(unittest.TestCase):
    def rows(self, system="alliance", months=range(1, 13), point="Border", lon="-101.588", volume=lambda m: 100.0, daily=True, **more):
        for m in months:
            for _ in range(canada.calendar.monthrange(2025, m)[1] if daily else 1):
                yield system, {"Year": "2025", "Month": str(m), "Company": "Some Pipelines Ltd. on behalf of Some LP", "Pipeline": "Some pipeline", "Key Point": point, "Latitude": "49.0", "Longitude": lon, "Direction Of Flow": "south", "Trade Type": "export", canada.VOLUME: str(volume(m)), **more}

    def test_a_year_is_averaged_over_its_days_not_its_months(self):
        (p,), left = canada.points(self.rows(volume=lambda m: 310.0 if m == 2 else 0.0))
        self.assertEqual(p["flows"][0]["volume"], round(310 * 28 / 365, 1))
        self.assertEqual((p["layer"], p["company"], left), ("gas", "Some Pipelines Ltd.", []))

    def test_a_point_missing_part_of_the_year_is_left_out_whole(self):
        rows = [*self.rows(), *self.rows(months=range(1, 10), **{"Direction Of Flow": "north"})]
        self.assertEqual(canada.points(rows), ([], ["alliance: Border"]))

    def test_a_product_never_reported_does_not_cost_the_point_its_others(self):
        rows = [*self.rows("keystone", daily=False, Product="domestic heavy"), *self.rows("keystone", daily=False, volume=lambda m: "", Product="foreign light")]
        (p,), left = canada.points(rows)
        self.assertEqual(([f["product"] for f in p["flows"]], p["layer"], left), (["domestic heavy"], "crude", []))

    def test_a_longitude_without_its_minus_still_lands_in_canada(self):
        (p,), _ = canada.points(self.rows(lon="110.481"))
        self.assertEqual(p["lon"], -110.481)


class Joining(unittest.TestCase):
    main = line("TRUNK", (-90.0, 40.0), (-89.0, 40.0))

    def pieces(self, *lines):
        nodes, links, report = network.join(list(lines))
        return len(components(len(nodes), links)[0]), nodes, links, report

    def test_a_line_that_now_carries_oil_is_not_read_as_gas(self):
        rows = [("gas", 1, "Pony Express Pipeline"), ("gas", 2, "Rockies Express Pipeline"), ("crude", 1, "Tallgrass Energy"), ("gas", 3, "Trailblazer Pipeline Co")]
        with tempfile.TemporaryDirectory() as folder:
            db = sqlite3.connect(os.path.join(folder, "map.sqlite"))
            db.execute("CREATE TABLE features (layer, feature, operator, label)")
            db.execute("CREATE TABLE line_parts (layer, feature, part, coordinates)")
            for layer, feature, operator in rows:
                db.execute("INSERT INTO features VALUES (?, ?, ?, '')", (layer, feature, operator))
                db.execute("INSERT INTO line_parts VALUES (?, ?, 0, '[[-104, 41], [-103, 41]]')", (layer, feature))
            db.commit()
            db.close()
            got = network.load(os.path.join(folder, "map.sqlite"))
            # Trailblazer's has carried carbon dioxide since 2025, so the years before it still have it.
            self.assertEqual([network.converted(os.path.join(folder, "map.sqlite"), year) for year in (2024, 2025)], [1, 2])
        self.assertEqual([(layer, x.operator) for layer in network.LAYERS for x in got[layer]], [("gas", "Rockies Express Pipeline"), ("gas", "Trailblazer Pipeline Co"), ("crude", "Tallgrass Energy")])
        self.assertEqual([x.until for x in got["gas"]], [np.inf, 2024])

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

    def test_joins_are_counted_in_the_band_they_were_found_in(self):
        x, y = albers(-90.0, 40.0)
        u, v = albers(-89.0, 40.0)
        gaps = (0.4, 2, 8, 15, 35, 55, 58, 61)
        branches = []
        for n, gap in enumerate(gaps):
            foot = (x + (u - x) * (n + 1) / 10, y + (v - y) * (n + 1) / 10)
            branches.append(line("TRUNK", lonlat(foot[0], foot[1] + gap), lonlat(foot[0], foot[1] + 9000)))
        *_, report = self.pieces(self.main, *branches)
        self.assertEqual([(b, found) for b, found, _ in report["bands"]], [(1, 1), (3, 1), (10, 1), (20, 1), (40, 1), (60, 2)])
        self.assertEqual(report["joins"], {"touching": 1, "near": 6})
        self.assertEqual(sum(chance for *_, chance in report["bands"]), sum(report["by_chance"].values()))

    def test_ends_that_meet_only_by_chance_are_counted_as_chance(self):
        # Rungs 100 m apart: an end moved at random lands within 60 m of one wherever it falls among them.
        rungs = [line("GRID", lonlat(0, 1e6 + 100 * n), lonlat(40_000, 1e6 + 100 * n)) for n in range(400)]
        *_, report = self.pieces(*rungs)
        self.assertEqual(report["joins"], {})
        chance = sum(n for *_, n in report["bands"])
        self.assertGreater(chance, 250)
        self.assertEqual(chance, sum(report["by_chance"].values()))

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


class Breaks(unittest.TestCase):
    """Where a drawing stops short of a line that it goes on to, or breaks off and starts again."""

    main = line("TRUNK", (-90.0, 40.0), (-89.0, 40.0))

    def branch(self, operator, gap, long=9000):
        """A line north from `gap` metres above the middle of the main one."""
        x, y = albers(-90.0, 40.0)
        u, v = albers(-89.0, 40.0)
        x, y = (x + u) / 2, (y + v) / 2
        return line(operator, lonlat(x, y + gap), lonlat(x, y + gap + long))

    def endings(self, *lines):
        nodes, links, _ = network.join(list(lines))
        whole = sum(length(p) for *_, p in links)
        made = ties.endings(nodes, links, [names.key(lines[l[0]].operator) for l in links])
        self.assertAlmostEqual(sum(length(p) for *_, p in links), whole, delta=whole * 1e-4)
        return nodes, links, made

    def test_a_line_that_stops_just_short_of_another_ends_there(self):
        for operator, gap, tied in (("OTHER", 20, 1), ("OTHER", 240, 1), ("OTHER", 260, 0), ("TRUNK", 240, 1), ("TRUNK", 260, 0)):
            with self.subTest(operator=operator, gap=gap):
                nodes, links, made = self.endings(self.main, self.branch(operator, gap))
                self.assertEqual((len(made), len(links)), (tied, 2 + tied))
                for m, n in made:
                    self.assertAlmostEqual(math.dist(albers(*nodes[m][:2]), albers(*nodes[n][:2])), gap, delta=1)
                    # The place it is tied to is in the middle of the main line, which is cut there.
                    self.assertEqual(sum(n in l[1:3] for l in links), 2)

    def test_a_line_is_not_tied_to_what_it_is_already_part_of(self):
        # A pipe 200 m long into the main line: its free end is near the line, and joined to it already.
        nodes, links, made = self.endings(self.main, self.branch("TRUNK", 0, long=200))
        self.assertEqual((len(links), made), (3, []))

    def test_an_end_goes_to_the_nearest_line(self):
        x, y = albers(-89.5, 40.0)
        far, near = (line(name, lonlat(x - 5000, y + d), lonlat(x + 5000, y + d)) for name, d in (("FAR", 200), ("NEAR", -120)))
        nodes, links, made = self.endings(far, near, line("END", lonlat(x, y), lonlat(x + 2000, y + 30)))
        (_, n), = [t for t in made if math.dist(albers(*nodes[t[0]][:2]), (x, y)) < 1]
        self.assertAlmostEqual(albers(*nodes[n][:2])[1], y - 120, delta=1)

    def test_a_line_known_to_end_at_another_is_tied_to_it_from_miles_off(self):
        lines = [self.main, self.branch("STOPS SHORT", 5000)]
        nodes, links, _ = network.join(lines)
        end, owner = lonlat(*(np.mean([albers(-90.0, 40.0), albers(-89.0, 40.0)], 0) + [0, 5000])), [names.key(lines[l[0]].operator) for l in links]
        places = ties.ends(nodes, links, owner, [(end, "STOPS SHORT", "TRUNK", 6000)])
        (m, n), = ties.meetings(nodes, links, lines, places)
        # A line due north on this map isn't quite square to the main one, so the nearest point of it is a little less far.
        self.assertAlmostEqual(math.dist(albers(*nodes[m][:2]), albers(*nodes[n][:2])), 5000, delta=20)
        with self.assertRaises(ValueError):  # no line of that company ends within a mile of there
            ties.ends(nodes, links, owner, [((-89.5, 41.0), "STOPS SHORT", "TRUNK", 6000)])

    def test_a_line_is_not_tied_to_one_that_its_company_leads_to_already(self):
        """A pipe out of the main line and back to 200 m short of it, by a bend that another pipe goes on from. Joined some way round, its end is
        no nearer to the line than the ends of any short pipe are to each other. Another company's end in the same place would be tied."""
        x, y = albers(-89.5, 40.0)
        out, bend = line("TRUNK", lonlat(x, y), lonlat(x, y + 900)), [lonlat(x, y + 900), lonlat(x + 700, y + 900), lonlat(x + 700, y + 200)]
        main = line("TRUNK", lonlat(x - 40_000, y), lonlat(x, y), lonlat(x + 40_000, y))
        self.assertEqual(self.endings(main, out, line("TRUNK", *bend))[2], [])
        self.assertEqual(len(self.endings(main, out, line("OTHER", *bend))[2]), 1)

    def test_only_what_is_apart_is_tied_across_a_gap(self):
        """The two ends of one short pipe are near each other too, and tying them would leave it out."""
        x, y = albers(-90.0, 40.0)
        lines = [line("L", lonlat(x - 90_000, y), lonlat(x, y)), line("L", lonlat(x + 900, y), lonlat(x + 2100, y))]
        nodes, links, _ = network.join(lines)
        gaps = ties.gaps(nodes, links, ["L"] * len(links), np.full(len(nodes), "IA"), [])
        self.assertEqual([(round(d, -2), kind) for *_, d, kind in gaps], [(900, "gap")])


class Names(unittest.TestCase):
    def test_spellings_of_one_company_agree(self):
        for a, b in (("Transcontinental Gas Pipe Line Company, LLC", "TRANSCONTINENTAL GAS PIPE LINE CO"), ("GAS  TRANSMISSION NORTHWEST LLC", "Gas Transmission Northwest")):
            self.assertEqual(names.key(a), names.key(b))

    def test_a_name_in_capitals_is_written_as_its_owner_writes_it(self):
        for filed, said in (("CENTERPOINT ENERGY RESOURCES CORP., DBA CENTERPOINT ENERGY MINNESOTA GAS", "CenterPoint Energy Minnesota Gas"), ("DTE GAS COMPANY", "DTE Gas"), ("NATURAL GAS PIPELINE CO OF AMERICA (KMI)", "Natural Gas Pipeline Co of America"), ("CRANBERRY PIPELINE CORP (WV)", "Cranberry Pipeline Corp (WV)"), ("MOUNTAINWEST PIPELINE, LLC", "MountainWest Pipeline")):
            self.assertEqual(names.spoken(filed, short=True), said)

    def test_a_name_one_source_misspells_still_finds_its_company(self):
        for a, b in (("Mohave Pipeline Co", "Mojave Pipeline Co"), ("Ozark Gas Tranmission", "Ozark Gas Transmission, LLC"), ("Millenium Pipeline", "Millennium Pipeline Co")):
            self.assertEqual(names.key(a), names.key(b))

    def test_no_name_leads_to_another_that_is_itself_replaced(self):
        self.assertFalse(set(names.RENAMED) & set(names.RENAMED.values()))
        self.assertFalse((set(names.FILED_BY) | set(names.RENAMED)) & set(names.FILED_BY.values()))

    def test_every_line_said_to_be_in_anothers_report_is_on_the_map(self):
        with open(os.path.join(os.path.dirname(__file__), "../../data/national/facts.json"), encoding="utf-8") as f:
            gas = {names.key(c["name"]) for c in json.load(f)["companies"] if "gas" in c["miles"]}
        self.assertEqual(set(names.FILED_BY) - gas, set())

    def test_every_family_for_one_product_has_a_line_of_it_on_the_map(self):
        with open(os.path.join(os.path.dirname(__file__), "../../data/national/facts.json"), encoding="utf-8") as f:
            drawn = {(layer, names.key(c["name"])) for c in json.load(f)["companies"] for layer in c["miles"]}
        self.assertEqual({k for k in names.FAMILY if isinstance(k, tuple)} - drawn, set())
        used = {(layer, f) for layer, k in drawn for f in names.FAMILY.get((layer, k), names.FAMILY.get(k, [k]))}
        self.assertEqual(set(names.SOLD) - used, set())


class Flows(unittest.TestCase):
    def test_a_line_that_meets_others_loses_what_its_fittings_take(self):
        """A tee, a valve and a bend at an end cost what 98 bores more of the same pipe would, however long the line."""
        for inches in (8.0, 24.0, 42.0):
            more = 98 * float(model.bore(inches)) / network.MILE
            for miles in (0.05, 1.0, 60.0):
                for joints in (0, 1, 2):
                    self.assertAlmostEqual(float(model.resistance(miles, inches, 2, joints) / model.resistance(miles + joints * more, inches, 2)), 1, 9)
        # On sixty miles of trunk line it is next to nothing, and on a hundred yards at a hub it is most of what there is.
        self.assertLess(model.resistance(60, 36, 1, 2) / model.resistance(60, 36, 1), 1.003)
        self.assertGreater(model.resistance(0.06, 36, 1, 2) / model.resistance(0.06, 36, 1), 2)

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


class Scoring(unittest.TestCase):
    def test_gas_that_changes_state_inside_a_tie_is_counted(self):
        # A line from A to B, drawn with a gap at the state line: its ends either side of the gap are tied as place 1.
        got = check.between(np.array([10.0, 10.0]), np.array(["AA", "BB"]), np.array(["AA", "BB"]), np.array([0, 1]), np.array([1, 2]), np.array([10.0, 0, -10]), np.array(["AA", "AA", "BB"]))
        self.assertAlmostEqual(got["AA", "BB"] * model.M3S, 10)

    def test_gas_the_reports_leave_out_is_what_two_neighbours_are_out_by(self):
        account = lambda made, used, got=0.0, abroad=0.0: {"production": made, "consumption": used, "from_storage": 0.0, "from_states": got, "from_abroad": abroad}
        # A has 30 to spare and B is short of 20. C is 6 out the other way, and D, which has 30 to spare, sells it abroad.
        accounts = {"AA": account(130.0, 60.0, -40.0), "BB": account(10.0, 70.0, 40.0), "CC": account(56.0, 50.0), "DD": account(80.0, 50.0, 0.0, -30.0)}
        borders = [("AA", "BB"), ("AA", "CC"), ("BB", "CC"), ("BB", "DD")]
        self.assertEqual(check.unreported(accounts, borders), {("AA", "BB"): 20.0})
        # Named the other way about, the gas runs the other way.
        turned = {{"AA": "BB", "BB": "AA"}.get(s, s): a for s, a in accounts.items()}
        self.assertEqual(check.unreported(turned, borders), {("AA", "BB"): -20.0})
        # Next to a neighbour with too little missing, or with none beside it at all, nothing is made up.
        self.assertEqual(check.unreported(accounts, [("AA", "CC"), ("BB", "DD")]), {})
        self.assertEqual(check.unreported({**accounts, "BB": account(29.0, 70.0, 40.0)}, borders), {})

    def test_every_state_sends_out_what_it_is_given(self):
        # Random places in four states and on the water, joined at random, some tied across a border. A flow made of loops and
        # paths balances by itself; what is put in at each place is whatever the flow then needs.
        rng = np.random.default_rng(11)
        names = np.array(["AA", "BB", "CC", "DD"])
        for _ in range(20):
            count, links = 40, 90
            state = rng.choice(names, count)
            a, b, q = rng.integers(0, count, links), rng.integers(0, count, links), rng.normal(size=links)
            # One end in five lies in another state than its place does.
            ends = [np.where(rng.random(links) < 0.2, rng.choice(names, links), state[e]) for e in (a, b)]
            put = np.bincount(a, q, count) - np.bincount(b, q, count)
            out = dict.fromkeys(names, 0.0)
            for (s, t), v in check.between(q, *ends, a, b, put, state).items():
                out[s] += v * model.M3S
                out[t] -= v * model.M3S
            for s in names:
                self.assertAlmostEqual(out[s], put[state == s].sum(), places=9)

    def test_gas_crosses_the_water_from_where_it_left_to_where_it_landed(self):
        # A sends 6 out to sea and a platform adds 2. B takes 5 of the 8 and C takes 3.
        got = check.between(np.array([6.0, 5.0, 3.0]), np.array(["AA", "", ""]), np.array(["", "BB", "CC"]), np.array([0, 1, 1]), np.array([1, 2, 3]), np.array([6.0, 2, -5, -3]), np.array(["AA", "", "BB", "CC"]))
        self.assertAlmostEqual(got["AA", "BB"] * model.M3S, 6 * 5 / 8)
        self.assertAlmostEqual(got["AA", "CC"] * model.M3S, 6 * 3 / 8)
        self.assertNotIn(("BB", "CC"), got)

    def test_the_least_error_is_what_the_accounts_leave(self):
        truth = {("AA", "BB"): 10.0, ("BB", "CC"): 4.0}
        self.assertEqual(check.least(truth, truth), 0)
        # Round a loop, every state sends out as much as before: it could all be right.
        self.assertAlmostEqual(check.least({("AA", "BB"): 12.0, ("BB", "CC"): 6.0, ("AA", "CC"): -2.0}, truth), 0)
        # A sends 3 more to B, and can't be made to send less.
        more = {("AA", "BB"): 13.0, ("BB", "CC"): 4.0}
        self.assertAlmostEqual(check.least(more, truth), 3 / 14)
        self.assertAlmostEqual(check.error(more, truth), 3 / 14)


class Fitting(unittest.TestCase):
    """Two states joined by two lines alike, and a third state fed through the second."""

    a, b = np.array([0, 0, 1]), np.array([1, 1, 2])
    k, put = np.array([1.0, 1.0, 2.0]), np.array([10.0, -6.0, -4.0])

    def solve(self, B, y, weight):
        return model.flows(3, self.a, self.b, self.k, self.put, tolerance=1e-12, reports=(csr_matrix(B), np.array(y), weight))

    def test_a_report_it_already_meets_changes_nothing(self):
        alone, _, info = model.flows(3, self.a, self.b, self.k, self.put, tolerance=1e-12)
        self.assertEqual(list(info["drive"]), [0, 0, 0])
        fitted, _, info = self.solve([[1.0, 1.0, 0.0]], [10.0], 50.0)
        np.testing.assert_allclose(fitted, alone, atol=1e-5)
        np.testing.assert_allclose(info["drive"], 0, atol=1e-3)

    def test_the_drive_is_what_the_miss_costs_and_the_flow_still_balances(self):
        # A report of 7 on the first line alone, where friction would send 5.
        for weight in (0.1, 10.0, 1e4):
            q, potential, info = self.solve([[1.0, 0.0, 0.0]], [7.0], weight)
            self.assertAlmostEqual(q[0] + q[1], 10, 6)
            self.assertAlmostEqual(q[2], 4, 6)
            self.assertTrue(5 < q[0] < 7)
            self.assertAlmostEqual(info["drive"][0] / (weight * (7 - q[0])), 1, 5)
            self.assertEqual(list(info["drive"][1:]), [0, 0])
            # Friction on each line is the fall in potential and its drive.
            fall = potential[self.a] - potential[self.b] + info["drive"]
            np.testing.assert_allclose(self.k * q * np.abs(q), fall, rtol=1e-5)
        self.assertAlmostEqual(q[0], 7, 2)

    def test_a_line_that_is_full_sends_the_rest_another_way(self):
        # Friction would send 5 down each of the two lines alike, and the first has room for 3.
        first, starts = csr_matrix([[1.0, 0.0, 0.0]]), (None, np.array([9.0, 1.0, 4.0]), np.array([-2.0, 12.0, 4.0]))
        held = lambda room, start=None, **more: model.flows(3, self.a, self.b, self.k, self.put, start, tolerance=1e-12, rounds=200, rooms=(first, np.array([room]), 1e8), **more)
        for start in starts:
            q, potential, info = held(3.0, start)
            np.testing.assert_allclose(q, [3, 7, 4], atol=1e-5)
            # What turns the gas away is a drive against it, on that line alone.
            np.testing.assert_allclose(info["drive"], [9 - 49, 0, 0], atol=1e-3)
            np.testing.assert_allclose(self.k * q * np.abs(q), potential[self.a] - potential[self.b] + info["drive"], rtol=1e-5)
        # The same for gas that goes against the way the line is drawn.
        q, *_ = model.flows(3, self.b, self.a, self.k, self.put, tolerance=1e-12, rounds=200, rooms=(first, np.array([3.0]), 1e8))
        np.testing.assert_allclose(q, [-3, -7, -4], atol=1e-5)
        # A report of 7 on the line doesn't make it carry more than it can.
        q, *_ = held(3.0, reports=(first, np.array([7.0]), np.array([1e3])))
        np.testing.assert_allclose(q, [3, 7, 4], atol=1e-3)

    def test_room_to_spare_changes_nothing(self):
        alone, _, _ = model.flows(3, self.a, self.b, self.k, self.put, tolerance=1e-12)
        q, _, info = model.flows(3, self.a, self.b, self.k, self.put, tolerance=1e-12, rooms=(csr_matrix(np.eye(3)), np.array([5.001, 5.001, 4.001]), 1e8))
        np.testing.assert_allclose(q, alone, rtol=1e-6)
        self.assertEqual(list(info["drive"]), [0, 0, 0])

    def test_gas_with_no_other_way_goes_through_a_full_line_all_the_same(self):
        # The third line alone leads to the last place, which uses 4. Two lines with room for 2 each can't bring 10 either.
        rooms = csr_matrix(np.eye(3)), np.array([2.0, 2.0, 3.0]), 1e6
        for start in (None, np.array([9.0, 1.0, 4.0])):
            q, _, info = model.flows(3, self.a, self.b, self.k, self.put, start, tolerance=1e-12, rounds=200, rooms=rooms)
            np.testing.assert_allclose(q, [5, 5, 4], atol=1e-5)
            self.assertLess(info["imbalance"], 1e-9)

    def test_two_reports_that_disagree_are_missed_by_the_same(self):
        q, _, _ = self.solve([[1.0, 1.0, 0.0], [1.0, 1.0, 0.0]], [9.0, 11.0], 1e3)
        self.assertAlmostEqual(q[0] + q[1], 10, 6)

    def test_a_line_that_a_station_cut_is_as_wide_on_both_sides(self):
        # Link 3 was cut off link 0 and link 4 off link 2, and link 1 is whole. The run that link 4 is in has pipe of a known size.
        head, k, q = {"gas": 5, "cut": [0, 2]}, np.array([1.0, 1.0, 2.0, 3.0, 4.0]), np.array([10.0, -6.0, 5.0, -10.0, 5.0])
        net = types.SimpleNamespace(lines_head=head, run=np.arange(5), k=k, most=np.array([9.0, 9.0, 9.0, 9.0, np.inf]))
        was = np.array([0.0, 0.0, 1.0, 7.0, 0.0])
        for wide in ([1.5, 1.2, 1.25, 1.0, 1.0], [1.0, 1.2, 1.25, 1.5, 1.0]):
            wide = np.array(wide)
            drive, wider = fit.alike(net, q, was, wide)
            np.testing.assert_allclose(wider, [1.5, 1.2, 1.25, 1.5, 1.0])
            # What each run loses less its drive, which is all that the balance of the flows knows of it, stays as it was.
            np.testing.assert_allclose(k / wider**2 * q * np.abs(q) - drive, k / wide**2 * q * np.abs(q) - was)

    def test_a_line_too_thin_for_its_gas_is_widened_and_past_a_point_held_back(self):
        # The first of the two lines alike may lose 9, so it carries 3 as it is. The other two may lose anything.
        most = np.array([9.0, np.inf, np.inf])
        fit = lambda widest, most=most: model.flows(3, self.a, self.b, self.k, self.put, tolerance=1e-12, most=most, widest=widest, rounds=200)
        for start in (None, np.array([9.0, 1.0, 4.0]), np.array([0.1, 9.9, 4.0])):
            q, potential, info = model.flows(3, self.a, self.b, self.k, self.put, start, tolerance=1e-12, most=most, widest=3, rounds=200)
            # Up to three times as wide costs nothing: the other line loses 9 too, and the first is as wide as the rest of the gas takes.
            np.testing.assert_allclose(q, [7, 3, 4], atol=1e-6)
            np.testing.assert_allclose(info["k"], [9 / 49, 1, 2], rtol=1e-6)
            np.testing.assert_allclose(info["drive"], 0, atol=1e-5)
        # Twice as wide is 6. Past that the two lose alike, and what the first doesn't lose in its pipe a valve takes.
        q, potential, info = fit(2)
        np.testing.assert_allclose(q, [20 / 3, 10 / 3, 4], atol=1e-6)
        np.testing.assert_allclose(info["k"], [9 / (20 / 3) ** 2, 1, 2], rtol=1e-6)
        np.testing.assert_allclose(info["drive"], [9 - (10 / 3) ** 2, 0, 0], atol=1e-5)
        np.testing.assert_allclose(info["k"] * q * np.abs(q), potential[self.a] - potential[self.b] + info["drive"], rtol=1e-6)
        # Room to spare changes nothing.
        q, _, info = fit(2, np.array([26.0, np.inf, np.inf]))
        np.testing.assert_allclose(q, [5, 5, 4], atol=1e-6)
        self.assertEqual(list(info["k"]), list(self.k))

    def test_a_line_may_lose_what_a_station_every_40_miles_gives_back(self):
        got = model.losing(np.array([40.0, 40.0, 10.0, 0.0, 40.0]), np.array([1000.0, 1440.0, 1000.0, 1000.0, 1000.0]), np.array([True, True, True, True, False]))
        whole = (1000 * model.PSI) ** 2 - (500 * model.PSI) ** 2
        np.testing.assert_allclose(got[:4], [whole, 1.44**2 * whole, whole / 4, whole / 800])
        self.assertEqual(got[4], np.inf)

    def test_every_border_is_hidden_once_in_each_shuffle(self):
        for seed in fit.SHUFFLES:
            parts = fit.folds(102, seed)
            self.assertEqual(len(parts), fit.FOLDS)
            self.assertEqual(sorted(i for p in parts for i in p), list(range(102)))
        self.assertNotEqual(fit.folds(102, 2), fit.folds(102, 3))

    def test_a_point_is_within_a_ring_or_not(self):
        ring = np.array([[0, 0], [10, 0], [10, 10], [5, 3], [0, 10]], float)
        points = np.array([[5, 1], [5, 8], [1, 7], [9, 7], [11, 1], [-1, 1]], float)
        self.assertEqual(fit.within(points, ring).tolist(), [True, False, True, True, False, False])


class Packing(unittest.TestCase):
    def test_the_fits_own_reader_gives_back_what_was_packed(self):
        pack = build.Packer()
        pack.add("a", "I", [5, 3, 100000, 7], delta=1)
        pack.add("p", "i", [10, 20, 11, 22, 9, 25], delta=2)
        pack.add("n", "B", [0, 255, 3])
        pack.add("f", "f", [0.5, -2.25])
        with tempfile.TemporaryDirectory() as folder:
            one, two = os.path.join(folder, "1.gz"), os.path.join(folder, "2.gz")
            pack.write(one, {"links": 4})
            head, arrays, stored = fit.unpack(one)
            self.assertEqual({k: v.tolist() for k, v in arrays.items()}, {"a": [5, 3, 100000, 7], "p": [10, 20, 11, 22, 9, 25], "n": [0, 255, 3], "f": [0.5, -2.25]})
            fit.pack(two, head, arrays, stored)
            with open(one, "rb") as x, open(two, "rb") as y:
                self.assertEqual(x.read(), y.read())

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
        inches, _ = model.diameters(np.array([9.0, 5.0, 0.1]), *chain(3), np.array([90.0, 77.0, 4.2]), np.array(["T"] * 3), {"T": stock})
        self.assertEqual(list(inches), [42, 42, 42])

    def test_an_operators_only_line_gets_its_middle_size_not_its_smallest(self):
        inches, _ = model.diameters(np.array([1.0]), *chain(1), np.array([50.0]), np.array(["T"]), {"T": {8: 10, 24: 40}})
        self.assertEqual(list(inches), [24])

    def test_the_busiest_lines_get_the_widest_pipe_and_the_miles_add_up(self):
        miles, busy = np.full(100, 1.0), 1.3 ** np.arange(100.0)  # each a line of its own, not one trunk
        inches, strands = model.diameters(busy, *chain(100), miles, np.array(["T"] * 100), {"T": {8: 25, 16: 25, 36: 50}})
        self.assertTrue((np.diff(inches) >= 0).all())
        self.assertEqual([int((inches == s).sum()) for s in (8, 16, 36)], [25, 25, 50])
        self.assertTrue((strands == 1).all())


class Lanes(unittest.TestCase):
    # Five lines of 100 miles, each with ends of its own, the busiest first.
    apart = np.arange(0, 10, 2), np.arange(1, 11, 2)
    busy, miles, who = np.array([500.0, 400, 300, 200, 100]), np.full(5, 100.0), np.array(["T"] * 5)

    def test_one_pipe_lies_along_every_line_before_a_second_does(self):
        stock = {36: 300.0, 30: 200.0, 24: 200.0}
        sizes = model.lanes(self.busy, *self.apart, self.miles, self.who, {"T": stock})
        self.assertEqual(sizes.tolist(), [[36, 24, 0, 0], [36, 24, 0, 0], [36, 0, 0, 0], [30, 0, 0, 0], [30, 0, 0, 0]])
        # Every mile that the company reports is laid, at its own size.
        self.assertEqual({d: float((self.miles[:, None] * (sizes == d)).sum()) for d in stock}, stock)
        # Like pipes side by side would have used up the 36 inches on the busiest line and left 24 for the third.
        inches, strands = model.diameters(self.busy, *self.apart, self.miles, self.who, {"T": stock})
        self.assertEqual((inches.tolist(), strands.tolist()), ([36, 36, 30, 24, 24], [2, 2, 1, 1, 1]))

    def test_pipe_far_too_thin_to_be_a_loop_is_left_off(self):
        sizes = model.lanes(self.busy, *self.apart, self.miles, self.who, {"T": {36: 300.0, 30: 200.0, 4: 200.0}})
        self.assertEqual(sizes.tolist(), [[36, 0, 0, 0]] * 3 + [[30, 0, 0, 0]] * 2)
        # On a line that has no other pipe the same size stays.
        self.assertEqual(model.lanes(self.busy, *self.apart, self.miles, self.who, {"T": {4: 500.0}})[:, 0].tolist(), [4] * 5)

    def test_the_first_pipe_is_the_widest_and_a_company_with_one_pipe_a_line_keeps_its_sizes(self):
        r = np.random.default_rng(1)
        for _ in range(100):
            n = int(r.integers(2, 40))
            a, miles, busy = r.integers(0, n, n), r.uniform(0.1, 60, n), np.round(r.uniform(0, 900, n), -2)
            ends, who = (a, (a + r.integers(1, n, n)) % n), np.array(["T"] * n)
            stock = {int(d): float(v) for d, v in zip(r.choice([6, 8, 12, 16, 20, 24, 30, 36, 42], 4, replace=False), r.uniform(5, 900, 4))}
            sizes = model.lanes(busy, *ends, miles, who, {"T": stock})
            self.assertTrue((np.diff(sizes, axis=1) <= 0).all() and (sizes[:, 0] > 0).all())
            few = {d: v * miles.sum() / sum(stock.values()) for d, v in stock.items()}
            inches, strands = model.diameters(busy, *ends, miles, who, {"T": few})
            self.assertEqual((strands.max(), model.lanes(busy, *ends, miles, who, {"T": few}).tolist()), (1, [[d, 0, 0, 0] for d in inches]))

    def test_pipes_that_are_not_alike_carry_what_each_of_them_does(self):
        sizes = np.array([[36.0, 24, 0, 0], [30, 30, 0, 0], [42, 0, 0, 0]])
        each = model.capacity(np.array([36.0, 24.0]), np.ones(2))
        np.testing.assert_allclose(model.together(sizes, sizes[:, 0]), [each.sum() / (2 * each[0]), 1, 1])
        self.assertEqual(model.thinnest(sizes).tolist(), [24, 30, 42])
        # The same pipes, told by the thinnest of them.
        carries = [model.capacity(d, (sizes > 0).sum(1)) * model.together(sizes, d) for d in (sizes[:, 0], model.thinnest(sizes))]
        np.testing.assert_allclose(*carries)


class Reducing(unittest.TestCase):
    @staticmethod
    def cut(ends, put, miles=None, months=(), mix=None):
        a, b = np.array(ends).T
        size = len(ends)
        n = types.SimpleNamespace(links=ends, a=a, b=b, put=np.array(put, float), months=[np.array(m, float) for m in months], k=np.full(size, 2.0), q=np.zeros(size), inches=np.full(size, 24), strands=np.ones(size, int), mix=np.zeros((size, 4)) if mix is None else np.array(mix, float), miles=np.array(miles or [1.0] * size), limit=np.full(size, 1000))
        return build.reduced(n, {})

    def test_a_plain_line_becomes_one_run_with_all_its_resistance(self):
        places, runs, run, sign, before = self.cut([(0, 1), (2, 1), (2, 3)], [5, 0, 0, -5])
        self.assertEqual((places, len(runs), runs[0][:3]), ([0, 3], 1, (0, 1, 6.0)))
        self.assertEqual((list(run), list(sign), list(before)), ([0, 0, 0], [1, -1, 1], [0, 2, 4]))

    def test_a_run_holds_what_each_of_its_pipes_does(self):
        # Two miles, the second of a 24-inch pipe with a 16-inch one beside it. The stand-in for the pair has nothing to say here.
        plain, pair = (self.cut([(0, 1), (1, 2)], [5, 0, -5], mix=mix)[1][0][3] for mix in (None, [[0] * 4, [24, 16, 0, 0]]))
        mile = np.pi / 4 * 1609.344
        self.assertAlmostEqual(plain, 2 * mile * model.bore(24) ** 2, 3)
        self.assertAlmostEqual(pair - plain, mile * model.bore(16) ** 2, 3)

    def test_a_place_that_only_some_months_use_keeps_its_place(self):
        # A store at 1 that gives back in a year just what it took in.
        places, runs, *_ = self.cut([(0, 1), (1, 2), (2, 3)], [5, 0, 0, -5], months=[[5, 3, 0, -8], [5, -3, 0, -2]])
        self.assertEqual((places, len(runs)), ([0, 1, 3], 2))

    def test_a_line_that_comes_back_to_its_start_is_cut_in_two(self):
        # Gas goes from 0 to 1. A loop leaves 1 by way of 2, 3 and 4 and comes back to it.
        places, runs, run, _, _ = self.cut([(0, 1), (1, 2), (2, 3), (3, 4), (4, 1)], [5, -5, 0, 0, 0])
        self.assertTrue(all(r[0] != r[1] for r in runs), runs)
        self.assertEqual((places, len(runs)), ([0, 1, 3], 3))
        self.assertTrue((run >= 0).all())
        self.assertAlmostEqual(sum(r[2] for r in runs), 10)

    def test_a_circle_on_its_own_and_a_link_of_no_length_are_usable(self):
        _, runs, _, _, _ = self.cut([(0, 1), (1, 2), (2, 0)], [0, 0, 0], [1.0, 0.0, 1.0])
        self.assertTrue(all(r[0] != r[1] and r[3] > 0 for r in runs), runs)

    def test_the_largest_piece_is_measured_in_miles_not_links(self):
        n = types.SimpleNamespace(a=np.array([0, 2, 3]), b=np.array([1, 3, 4]), count=5, miles=np.array([90.0, 5.0, 5.0]))
        self.assertAlmostEqual(build.one_piece(n), 0.9)

    def test_a_trunk_keeps_its_size_past_small_deliveries(self):
        self.assertEqual(model.trunks(np.array([100.0, 95.0, 81.0, 79.0, 70.0, 10.0, 0.0, 0.0])).tolist(), [0, 0, 0, 1, 1, 2, 3, 3])
        # Four links of one trunk and a lateral, from a company with a little small pipe.
        busy, long = np.array([98.0, 100.0, 97.0, 96.0, 5.0]), np.array([20.0, 30.0, 25.0, 25.0, 10.0])
        inches, strands = model.diameters(busy, *chain(5), long, np.array(["x"] * 5), {"x": {36: 88.0, 16: 12.0, 8: 10.0}})
        self.assertEqual((inches.tolist(), strands.tolist()), ([36, 36, 36, 36, 8], [1] * 5))

    def test_sizes_carry_the_reported_capacity_and_the_flow(self):
        q = np.array([1.0, 1.0, 100.0, 1.0, 1.0])  # standard cubic metres a second
        inches, strands, factor = np.array([16.0, 36.0, 10.0, 36.0, 36.0]), np.array([1, 2, 1, 1, 1]), np.array([8.2, 1.0, 1.0, 3.0, 0.25])
        operator, stock = np.array(["x"] * 5), {"x": {10: 5.0, 16: 5.0, 24: 5.0, 36: 50.0}}
        big, many, left = model.fitted(q, inches, strands, factor, np.ones(5), operator, stock)
        self.assertEqual((big[0], many[0]), (36, 1), "a 16-inch line that must carry eight times as much is a 36-inch line")
        self.assertEqual((big[1], many[1], round(left[1], 9)), (36, 2, 1), "a line that already fits is left alone")
        self.assertEqual((big[3], many[3]), (36, 3), "beyond the largest size owned, pipes lie side by side")
        self.assertEqual((big[4], many[4], left[4]), (36, 1, 0.25), "a pipe held under what it could carry is still that pipe")
        np.testing.assert_allclose(model.capacity(big, many) * left, model.capacity(inches, strands) * factor * np.array([1, 1, (model.resistance(np.ones(1), [10.0], 1)[0] * 1e4 / model.CLOSEST) ** 0.5, 1, 1]))
        self.assertTrue((model.resistance(np.ones(5), big, many) / left**2 * q**2 <= model.CLOSEST * (1 + 1e-9)).all())


def chain(n):
    """The places joined by n links that follow each other."""
    return np.arange(n), np.arange(1, n + 1)


class Squares:
    """States as columns one degree wide: A, B, C and so on from longitude 0. Nothing lies west of it."""

    def of(self, points):
        return np.array(["ABCDEF"[int(x)] if x >= 0 else "" for x, _ in points])


class ByState(unittest.TestCase):
    def test_a_trunk_is_one_connected_stretch(self):
        # Two lines carry the same, 0-1-2 and 5-6-7. A third, 2-3, carries nearly as much, and 3-4 carries little.
        busy = np.array([10.0, 10, 10, 10, 9, 1])
        a, b = np.array([0, 5, 1, 6, 2, 3]), np.array([1, 6, 2, 7, 3, 4])
        self.assertEqual(model.stretches(busy, a, b).tolist(), [0, 1, 0, 1, 0, 2])
        self.assertEqual(model.stretches(np.zeros(0), a[:0], b[:0]).tolist(), [])
        # So the company's two sizes go to its two lines, where one trunk would have made both the same.
        inches, _ = model.diameters(np.full(4, 10.0), a[:4], b[:4], np.full(4, 50.0), np.array(["x"] * 4), {"x": {30: 100.0, 12: 100.0}})
        self.assertEqual(inches.tolist(), [30, 12, 30, 12])

    def test_a_line_is_cut_where_it_changes_state(self):
        # At the equator a degree is 69 miles. The first line runs from A into C, and the second stays in B.
        nodes = [(0.5, 0, "end"), (2.5, 0, "end"), (1.5, 0.2, "end"), (1.9, 0.2, "end")]
        links = [(7, 0, 1, [(0.5, 0), (0.6, 0), (2.4, 0), (2.5, 0)]), (8, 2, 3, [(1.5, 0.2), (1.9, 0.2)])]
        got, pieces, whole, where = network.at_borders(nodes, links, Squares())
        self.assertEqual((whole, where, got[:4]), ([0, 0, 0, 1], ["A", "B", "C", "B"], nodes))
        self.assertEqual([p[:3] for p in pieces], [(7, 0, 4), (7, 4, 5), (7, 5, 1), (8, 2, 3)])
        for n, at in ((4, 1), (5, 2)):
            self.assertLess(abs(got[n][0] - at) * 69, network.STEP)
        self.assertEqual([len(p[3]) for p in pieces], [3, 2, 3, 2])
        self.assertAlmostEqual(sum(network.length(p[3]) for p in pieces[:3]), network.length(links[0][3]), 6)
        # Off the equator the pieces of a long straight line measure longer than it does, but they share its miles.
        links = [(7, 0, 1, [(0.5, 45), (2.5, 46)]), (8, 2, 3, [(1.5, 0.2), (1.9, 0.2)])]
        miles = np.array([network.length(p) for *_, p in links])
        _, pieces, whole, _ = network.at_borders(nodes, links, Squares())
        self.assertGreater(sum(network.length(p) for *_, p in pieces[:3]), miles[0] + 1e-3)
        each = network.shared(miles, whole, pieces)
        self.assertAlmostEqual(each[:3].sum(), miles[0], 9)
        self.assertAlmostEqual(each[3], miles[1], 9)

    def test_a_line_that_wanders_over_a_border_river_stays_whole(self):
        # It dips from A into B for under 3 miles, twice. A line shorter than that has a state all the same.
        links = [(0, 0, 1, [(0.5, 0), (0.98, 0), (1.01, 0.01), (0.98, 0.02), (0.9, 0.5), (1.01, 0.51), (0.5, 0.6)]), (0, 2, 3, [(0.99, 0), (1.02, 0)])]
        got, pieces, whole, where = network.at_borders([(0, 0, "end")] * 4, links, Squares())
        self.assertEqual((len(got), [p[:3] for p in pieces], whole, where), (4, [(0, 0, 1), (0, 2, 3)], [0, 1], ["A", "B"]))
        self.assertEqual(pieces[0][3], links[0][3])

    def test_pipe_is_added_up_by_operator_and_state(self):
        def row(name, state, commodity="Natural Gas", **miles):
            return {"PARTA2NAMEOFCOMP": name, "PARTA5COMMODITY": commodity, "STATE_NAME": state, **{f"PARTH{k}": v for k, v in miles.items()}}

        rows = [
            row("ALPHA GAS CO", "KANSAS", ON36="190.9", ON4LESS="2.5"),
            row("ALPHA GAS CO", "KANSAS", ON36="1.1"),
            row("ALPHA GAS CO", "OCS-Gulf of America", OFF24="7"),
            row("ALPHA GAS CO", "WASHINGTON DC", ON12="1"),
            row("BRAVO PIPELINE", "KANSAS", "Crude Oil", ON20="5"),
            row("BRAVO PIPELINE", "KANSAS", "Hydrogen Gas", ON20="5"),
        ]
        got = facts.pipe(rows, {"KS": "Kansas", "DC": "District of Columbia"})
        self.assertEqual(got["gas", "ALPHA"], {"KS": {36: 192.0, 4: 2.5}, "": {24: 7.0}, "DC": {12: 1.0}})
        self.assertEqual({k: dict(v) for k, v in got.items() if k[1] != "ALPHA"}, {("crude", "BRAVO"): {"KS": {20: 5.0}}})
        self.assertEqual(facts.whole(got["gas", "ALPHA"]), {36: 192.0, 4: 2.5, 24: 7.0, 12: 1.0})
        with self.assertRaises(KeyError):
            facts.pipe([row("ALPHA GAS CO", "KANSSAS", ON36="1")], {"KS": "Kansas"})

    def test_a_line_takes_its_size_from_its_operators_pipe_in_its_own_state(self):
        # Alpha has small pipe in Kansas and large in Utah. It reports none in Iowa, and nobody knows who Bravo is.
        reported, everyone = {"ALPHA": {"KS": Counter({8: 50.0}), "UT": Counter({36: 150.0})}}, {20: 1000.0}
        filer, state, miles = ["ALPHA"] * 4 + ["BRAVO"], ["KS", "UT", "UT", "IA", "KS"], np.array([50.0, 60.0, 40.0, 10.0, 5.0])
        owner, stocked = model.stocks(filer, state, miles, reported, everyone)
        self.assertEqual(owner.tolist(), ["ALPHA, KS", "ALPHA, UT", "ALPHA, UT", "ALPHA", ""])
        self.assertAlmostEqual(sum(stocked["ALPHA"].values()), 10)
        self.assertAlmostEqual(stocked["ALPHA"][36] / stocked["ALPHA"][8], 3)
        self.assertEqual(stocked[""], {20: 5.0})
        inches, strands = model.diameters(np.array([9.0, 5.0, 1.0, 1.0, 1.0]), *chain(5), miles, owner, stocked)
        self.assertEqual(inches.tolist(), [8, 36, 36, 36, 20])
        # Utah has 150 miles of pipe on 100 miles of line, so half of it lies double. Borrowed pipe never does.
        self.assertEqual(strands.tolist(), [1, 2, 1, 1, 1])

    def test_pipe_reported_for_another_product_stands_in_before_pipe_in_another_state(self):
        # Alpha's gas liquids line runs through Kansas, where it reports only crude pipe, and Utah, where it reports both.
        reported, other = {"ALPHA": {"UT": Counter({8: 10.0})}}, {"ALPHA": {"KS": Counter({30: 900.0}), "UT": Counter({30: 900.0})}}
        miles = np.array([50.0, 10.0, 5.0])
        owner, stocked = model.stocks(["ALPHA"] * 3, ["KS", "UT", "IA"], miles, reported, {20: 1.0}, other)
        inches, strands = model.diameters(np.ones(3), *chain(3), miles, owner, stocked)
        self.assertEqual((inches.tolist(), strands.tolist()), ([30, 8, 8], [1, 1, 1]))

    def test_companies_that_share_a_report_share_its_pipe(self):
        sizes = {("crude", "BRIDGER"): {"WY": Counter({12: 100.0})}, ("crude", "DELTA"): {"WY": Counter({8: 40.0})}, ("hgl", "BRIDGER"): {"MT": Counter({6: 9.0})}}
        with patch.dict(names.FAMILY, {"TRUE": ["BRIDGER"], ("crude", "ECHO"): ["BRIDGER", "DELTA"]}, clear=True):
            pool, reported, other, moved = build.reports("crude", dict.fromkeys(["BRIDGER", "TRUE", "ECHO", "FOXTROT"], {"WY"}), sizes, {("crude", "BRIDGER"): (365e3, sizes["crude", "BRIDGER"], 2025)})
        self.assertEqual(pool, dict.fromkeys(["BRIDGER", "TRUE", "ECHO"], "BRIDGER + DELTA"))
        self.assertEqual(reported["BRIDGER + DELTA"], {"WY": {12: 100.0, 8: 40.0}})
        self.assertEqual(other["BRIDGER + DELTA"], {"MT": {6: 9.0}})
        self.assertEqual(moved, dict.fromkeys(["BRIDGER", "TRUE", "ECHO"], (10.0, 2025)))
        # Matched for this product, a report under another one counts. Otherwise its volume belongs to other lines.
        with patch.dict(names.FAMILY, {("products", "TRUE"): ["BRIDGER"]}, clear=True):
            alone, _, other, moved = build.reports("products", dict.fromkeys(["BRIDGER", "TRUE"], {"WY"}), sizes, {("crude", "BRIDGER"): (365e3, sizes["crude", "BRIDGER"], 2025)})
        self.assertEqual((alone, moved), ({"TRUE": "BRIDGER"}, {"TRUE": (10.0, 2025)}))
        self.assertEqual(other["BRIDGER"], {"WY": {12: 100.0}, "MT": {6: 9.0}})
        # Three lines of 40 miles draw on 140 miles of pipe, so 20 miles lie double. It isn't 140 miles for each.
        miles = np.full(12, 10.0)
        owner, stocked = model.stocks([pool[o] for o in ["BRIDGER", "TRUE", "ECHO"] * 4], ["WY"] * 12, miles, reported, {})
        inches, strands = model.diameters(1.3 ** np.arange(12.0), *chain(12), miles, owner, stocked)
        self.assertEqual(int((miles * strands).sum()), 140)

    def test_a_volume_counts_only_where_the_map_has_most_of_its_pipe(self):
        sizes = {("hgl", "ALPHA"): {"TX": Counter({20: 60.0}), "OH": Counter({6: 40.0})}, ("hgl", "BRAVO"): {"OH": Counter({6: 10.0})}}
        volumes = {("hgl", "ALPHA"): (365e3, sizes["hgl", "ALPHA"], 2025), ("hgl", "BRAVO"): (365e3, sizes["hgl", "BRAVO"], 2024)}
        with patch.dict(names.FAMILY, {"TWIN": ["ALPHA"]}, clear=True):
            moved = lambda **drawn: build.reports("hgl", drawn, sizes, volumes)[3]
            self.assertEqual(moved(ALPHA={"OH"}, BRAVO={"OH"}), {"BRAVO": (100.0, 2024)})
            self.assertEqual(moved(ALPHA={"OH", "TX"}), {"ALPHA": (10.0, 2025)})
            # Two operators that share a report share where it is drawn.
            self.assertEqual(moved(ALPHA={"OH"}, TWIN={"TX"}), {"ALPHA": (10.0, 2025), "TWIN": (10.0, 2025)})
            # Each report is judged by itself. Bravo's 10 miles are where the map draws the two, and Alpha's mostly aren't.
            with patch.dict(names.FAMILY, {"PARENT": ["ALPHA", "BRAVO"]}):
                self.assertEqual(moved(PARENT={"OH"}), {"PARENT": (100.0, 2024)})
                both, oldest = moved(PARENT={"OH", "TX"})["PARENT"]
                self.assertAlmostEqual(both, 2000 / 110)
                self.assertEqual(oldest, 2024)
            # The volume goes with the pipe in its own report, whatever pipe the lines are sized from now.
            volumes["hgl", "BRAVO"] = 365e3, {"OH": Counter({6: 40.0})}, 2021
            self.assertEqual(moved(BRAVO={"OH"}), {"BRAVO": (25.0, 2021)})
            # Its pipe is still what its lines in Ohio are sized from.
            self.assertEqual(build.reports("hgl", {"ALPHA": {"OH"}}, sizes, volumes)[1]["ALPHA"]["OH"], {6: 40.0})

    def test_a_volume_comes_from_the_latest_report_that_can_be_right(self):
        # 100 miles of 12-inch pipe hold about 80,000 barrels, so 40,000 barrels a day go 50 miles in one.
        line = {"TX": Counter({12: 100.0})}
        year = lambda *each: facts.believable({2025 - len(each) + 1 + i: (v * 100 * 365, line) for i, v in enumerate(each)})
        self.assertEqual(year(40e3, 41e3, 39e3, 30e3), 2025)
        self.assertEqual(year(40e3, 41e3, 39e3, 14e3), 2025)  # a third of its usual or more may be a poor year
        # Barrels in place of barrel-miles, for one year and for two. Then ten thousand times too much.
        self.assertEqual(year(40e3, 41e3, 39e3, 400), 2024)
        self.assertEqual(year(40e3, 41e3, 39e3, 400, 390), 2023)
        self.assertEqual(year(40e3, 41e3, 39e3, 390e6), 2024)
        # Early years filed that way don't cast doubt on the later ones, and a line that is always slow is only slow.
        self.assertEqual(year(400, 410, 390, 40e3, 41e3), 2025)
        self.assertEqual(year(500, 510, 490), 2025)
        self.assertIsNone(year(390e6))
        self.assertIsNone(facts.believable({}))

    def test_both_sides_of_a_sale_report_volumes_from_before_it(self):
        own, both = {"TX": Counter({12: 20.0})}, {"TX": Counter({12: 30.0})}
        filed = {
            ("crude", "SELLER"): {2023: (4e7, {"TX": Counter({12: 10.0})})},
            ("crude", "BUYER"): {2022: (9e7, own), 2023: (8e7, own), 2024: (12e7, both), 2025: (12e7, both)},
            ("crude", "NEW"): {2025: (12e7, both)},
            ("crude", "GONE"): {2024: (12e7, both)},
        }
        got = facts.chosen(filed, {("crude", "SELLER"): (2023, "BUYER")})
        self.assertEqual(got["crude", "SELLER"], (4e7, {"TX": {12: 10.0}}, 2023))
        self.assertEqual(got["crude", "BUYER"], (8e7, own, 2023))
        # A buyer that filed nothing until later has only its later reports. Someone who has stopped filing has none.
        self.assertEqual(facts.chosen(filed, {("crude", "OTHER"): (2023, "NEW")})["crude", "NEW"][2], 2025)
        self.assertNotIn(("crude", "GONE"), got)
        # Two sales: the buyer's volume is from before the first.
        self.assertEqual(facts.chosen(filed, {("crude", "SELLER"): (2023, "BUYER"), ("crude", "OTHER"): (2022, "BUYER")})["crude", "BUYER"][2], 2022)

    def test_sold_pipe_goes_back_to_the_line_it_was_built_for(self):
        with patch.dict(facts.SOLD, {("crude", "SELLER"): (2023, "BUYER")}, clear=True):
            self.assertEqual((facts.sold(2023), facts.sold(2024)), ({}, {("crude", "SELLER"): (2023, "BUYER")}))
        now = facts.pipe([], {}) | {("crude", "BUYER"): {"TX": Counter({30: 457.0, 12: 60.0}), "NM": Counter({8: 5.0}), "OK": Counter({8: 7.0})}}
        facts.handed_back(now, ("crude", "SELLER"), ("crude", "BUYER"), {"TX": Counter({30: 456.0}), "NM": Counter({8: 5.0})})
        self.assertEqual(now["crude", "SELLER"], {"TX": {30: 456.0}, "NM": {8: 5.0}})
        self.assertEqual(now["crude", "BUYER"], {"TX": {30: 1.0, 12: 60.0}, "OK": {8: 7.0}})
        # A seller that kept some lines gets back only what it sold, and the buyer's other 8-inch pipe stays its own.
        now["crude", "SELLER"] = {"TX": Counter({8: 20.0}), "KS": Counter({6: 2.0})}
        now["crude", "BUYER"] = {"TX": Counter({30: 495.0, 8: 11.0})}
        facts.handed_back(now, ("crude", "SELLER"), ("crude", "BUYER"), {"TX": Counter({30: 494.0, 8: 20.0})})
        self.assertEqual(now["crude", "SELLER"], {"TX": {30: 494.0, 8: 20.0}, "KS": {6: 2.0}})
        self.assertEqual(now["crude", "BUYER"], {"TX": {30: 1.0, 8: 11.0}})
        # Someone who reports only what it bought has nothing left.
        del now["crude", "SELLER"]
        now["crude", "BUYER"] = {"TX": Counter({30: 456.0}), "NM": Counter({8: 5.0})}
        facts.handed_back(now, ("crude", "SELLER"), ("crude", "BUYER"), {"TX": Counter({30: 456.0}), "NM": Counter({8: 5.0})})
        self.assertNotIn(("crude", "BUYER"), now)

    def test_a_line_that_changes_state_where_two_runs_meet_still_crosses(self):
        # Alpha runs 0-1 in Colorado and 1-2 in Kansas. Bravo's one run crosses by itself, and Charlie never leaves Kansas.
        a, b = np.array([0, 1, 0, 2]), np.array([1, 2, 2, 3])
        s, t = np.array(["CO", "KS", "CO", "KS"]), np.array(["CO", "KS", "KS", "KS"])
        operator, inches, strands = np.array(["ALPHA", "ALPHA", "BRAVO", "CHARLIE"]), np.array([36.0, 20.0, 24.0, 24.0]), np.ones(4)
        own = model.capacity(inches, strands)
        room = {("ALPHA", "CO", "KS"): 2 * own[1], ("BRAVO", "CO", "KS"): 0.5 * own[2], ("CHARLIE", "CO", "KS"): 9.0}
        np.testing.assert_allclose(model.border_factors(a, b, s, t, operator, inches, strands, room), [2, 2, 0.5, 1])

    def test_a_yard_of_small_pipe_at_a_border_widens_no_other(self):
        # Alpha's 36-inch trunk runs through Kansas and Colorado, and its last yards into Utah were given its 12-inch pipe.
        a, b, operator = np.arange(3), np.arange(1, 4), np.array(["ALPHA"] * 3)
        s, t = np.array(["KS", "CO", "CO"]), np.array(["CO", "CO", "UT"])
        inches, strands, miles, limit = np.array([36.0, 36.0, 12.0]), np.ones(3), np.array([100.0, 100.0, 0.01]), np.full(3, 1000.0)
        reported = {("ALPHA", "CO", "KS"): 1000.0, ("ALPHA", "CO", "UT"): 1000.0}
        built = model.designed(a, b, s, t, operator, miles, np.ones(3), {("ALPHA", "KS", "CO"): 1000.0, ("ALPHA", "CO", "UT"): 1000.0}, model.resistance(miles, inches, strands))
        np.testing.assert_allclose(built, 1000, rtol=1e-6)
        self.assertGreater(model.border_factors(a, b, s, t, operator, inches, strands, reported)[1], 3)
        got = model.factors(a, b, s, t, operator, inches, strands, reported, limit, built)
        self.assertLess(got[0], 1)
        self.assertEqual(got[1], 1)
        self.assertAlmostEqual(got[2] * model.room(inches, strands, 1)[2] / model.DAY, 1000, 6)

    def test_a_line_at_a_higher_pressure_needs_less_pipe_for_the_same_gas(self):
        # 3,000 million cubic feet a day are too much for one 36-inch pipe at 1,000 lb/in², however close the stations, and not at 2,000.
        a, b, s, t = np.array([0]), np.array([1]), np.array(["KS"]), np.array(["CO"])
        alone = lambda limit: model.factors(a, b, s, t, np.array(["ALPHA"]), np.array([36.0]), np.ones(1), {}, np.array([limit]), np.array([3000.0]))[0]
        self.assertAlmostEqual(alone(1000.0), 3000 * model.DAY / model.room(np.array([36.0]), 1, 1)[0], 9)
        self.assertGreater(alone(1000.0), 1.5)
        self.assertEqual(alone(2000.0), 1)
        # The same for what comes down the line, which is what `fitted` sees to.
        stocked, flow = {"x": {36: 1000.0}}, np.array([3000 * model.DAY])
        pipes = [model.fitted(flow, np.array([36.0]), np.ones(1, int), np.ones(1), np.array([40.0]), np.array(["x"]), stocked, np.array([limit]))[1][0] for limit in (1000.0, 2000.0)]
        self.assertEqual(pipes, [2, 1])

    @unittest.skipUnless(os.environ.get("NATIONAL_TWIN"), "NATIONAL_TWIN is not set")
    def test_no_company_has_far_more_gas_pipe_on_the_map_than_it_reports(self):
        # Until 28 December 2026 a listed capacity widened a company's pipe all over a state, and the map had 17,276 miles too many.
        data = os.path.join(os.path.dirname(network.ADDED))
        lines, l = fit.alone(*fit.unpack(f"{data}/lines.bin.gz")[:2])
        with open(f"{data}/facts.json") as f:
            who = [names.key(c["name"]) for c in json.load(f)["companies"]]
        states = facts.States(os.environ["NATIONAL_TWIN"])
        reported = {k: v for (layer, k), v in facts.sizes(os.environ["NATIONAL_TWIN"], states.names).items() if layer == "gas"}
        # A line over a border is tagged with the state it starts in, and counts here for the one its middle is in: Kern River's from Primm in
        # Nevada runs on for 98 miles in California.
        nodes, inner, starts = (l[k].astype(int) for k in ("nodes", "inner", "istart"))
        middle = [(inner[(first + last) // 2 * 2 :][:2] if last > first else (nodes[2 * a : 2 * a + 2] + nodes[2 * b : 2 * b + 2]) / 2) * lines["unit"] for a, b, first, last in zip(l["a"][: lines["gas"]].astype(int), l["b"].astype(int), starts, starts[1:])]
        lies = states.of([network.lonlat(*xy) for xy in middle])
        has, drawn = Counter(), Counter()
        for c, s, by, m, n in zip(l["company"][: lines["gas"]], l["state"], lies, l["miles"] / 1000, l["strands"]):
            where = gasnet.FILED_BY.get(who[c], who[c]), by or lines["states"][s]
            has[where] += m * n
            drawn[where] += m
        told = {(o, s): sum(sizes.values()) for o, by in reported.items() for s, sizes in by.items() if (o, s) in has}
        over = {w: has[w] - max(told[w], drawn[w]) for w in told}
        self.assertLess(sum(v for v in over.values() if v > 0), 0.05 * sum(told.values()))
        # Alliance has one pipe, and moves its gas at 1,935 lb/in². Gas Transmission Northwest has two through Oregon, and Kern River two through Nevada.
        for where in (("ALLIANCE", "ND"), ("ALLIANCE", "IA"), ("GAS TRANSMISSION NORTHWEST", "OR"), ("KERN RIVER", "NV")):
            self.assertLess(over[where], 0.1 * told[where], where)

    def test_a_trunk_stands_out_by_its_listed_capacity_even_when_quiet(self):
        # Kansas (0) to Colorado (1), on through Colorado to 2, then into Utah (3). At 1 a branch of 50 miles leads off to 4.
        a, b = np.array([0, 1, 2, 1]), np.array([1, 2, 3, 4])
        s, t = np.array(["KS", "CO", "CO", "CO"]), np.array(["CO", "CO", "UT", "CO"])
        q, miles, operator = np.array([1.0, 1.0, 1.0, 40.0]), np.array([10.0, 90.0, 10.0, 50.0]), np.array(["ALPHA"] * 4)
        listed = {("ALPHA", "KS", "CO"): 1000.0, ("ALPHA", "CO", "UT"): 800.0, ("ALPHA", "UT", "CO"): 300.0, ("BRAVO", "CO", "UT"): 9e9}
        got = model.designed(a, b, s, t, operator, miles, q, listed)
        # 1,000 comes in and 800 goes on, so the branch was built for the other 200.
        np.testing.assert_allclose(got, [1000, 800, 800, 200], rtol=1e-6)
        self.assertEqual(model.designed(a, b, s, t, np.array(["CHARLIE"] * 4), miles, q, listed).tolist(), [0] * 4)

    def test_a_trunk_in_two_runs_that_meet_at_the_border_was_built_for_its_capacity(self):
        a, b, s = np.array([0, 1]), np.array([1, 2]), np.array(["CO", "KS"])
        got = model.designed(a, b, s, s, np.array(["ALPHA"] * 2), np.ones(2), np.ones(2), {("ALPHA", "CO", "KS"): 820.0})
        np.testing.assert_allclose(got, [820, 820], rtol=1e-6)

    def test_a_companys_lines_over_a_border_add_up(self):
        rows = [("West Virginia", "Ohio", "Rover Pipeline", c) for c in (400, 400, 800)] + [("Ohio", "West Virginia", "Rover Pipeline", 900), ("West Virginia", "Ohio", "Texas Eastern Trans Corp", None)]
        with tempfile.TemporaryDirectory() as folder:
            db = sqlite3.connect(f"{folder}/Scenarios.sqlite")
            db.execute("CREATE TABLE capacity_inputs (year, origin, destination, pipeline, mmcfd)")
            db.executemany("INSERT INTO capacity_inputs VALUES (?, ?, ?, ?, ?)", [(facts.YEAR, *r) for r in rows] + [(facts.YEAR - 1, *rows[0][:3], 5000)])
            db.commit()
            db.close()
            # The three rows one way are three lines, and the way back is through the same pipe.
            self.assertEqual(facts.capacities(folder), {("ROVER", "Ohio", "West Virginia"): 1600, ("TEXAS EASTERN", "Ohio", "West Virginia"): 0})

    @unittest.skipUnless(os.environ.get("NATIONAL_TWIN"), "NATIONAL_TWIN is not set")
    def test_the_companies_lines_come_to_what_eia_gives_for_the_whole_border(self):
        got, whole = Counter(), Counter()
        for (_, *pair), c in facts.capacities(os.environ["NATIONAL_TWIN"]).items():
            got[tuple(pair)] += c
        for (a, b), (_, c) in facts.state_flows(os.environ["NATIONAL_TWIN"]).items():
            pair = min(a, b), max(a, b)
            whole[pair] = max(whole[pair], c or 0)
        self.assertGreater(len(whole), 100)
        # Each company counts the way it can carry more, so together they may come to more than either way of the border, and never to less.
        self.assertEqual([p for p, c in whole.items() if got[p] < c * (1 - 1e-9)], [])

    def test_a_line_grows_only_into_pipe_its_company_has_enough_of(self):
        # Both lines need far more than 16 inches. The company has 2 miles of 42-inch pipe and 100 of 30-inch.
        owner, stocked = np.array(["x", "x"]), {"x": {16: 50.0, 30: 100.0, 42: 2.0}}
        inches, strands, _ = model.fitted(np.ones(2), np.full(2, 16.0), np.ones(2, int), np.full(2, 12.0), np.array([40.0, 1.5]), owner, stocked)
        self.assertEqual(inches.tolist(), [30, 42])

    def test_halfway_goes_by_distance_not_by_points(self):
        np.testing.assert_allclose(network.halfway([(0, 0), (0.1, 0), (0.2, 0), (10, 0)]), [5, 0], rtol=1e-12)
        self.assertEqual(network.halfway([(3, 4), (3, 4)]), [3, 4])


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
            ("Trans Québec & Maritimes Pipeline", "Trans Québec & Maritimes Pipeline"),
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

class Months(unittest.TestCase):
    """The gas of each month. The account is made up: a state that makes a little, burns more, and stores some for the winter."""

    WINTER = [900, 800, 500, 300, 200, 200, 250, 250, 200, 250, 450, 700]
    GAVE = [600, 500, 200, 0, 0, 0, 0, 0, 0, 0, 100, 400]
    TOOK = [0, 0, 0, 200, 300, 300, 250, 250, 250, 200, 0, 0]

    def setUp(self):
        self.folder = tempfile.TemporaryDirectory()
        self.addCleanup(self.folder.cleanup)
        os.makedirs(f"{self.folder.name}/baseline/research-twin/sources")

    def year(self, series):
        """A GasYear read from a file of these: {id: (yearly figure, [monthly figures, None where EIA gives none] or None, its name if that matters)}."""
        rows = []
        for i, (whole, months, *name) in series.items():
            rows.append({"series_id": f"{i}.A", "name": f"{name[0] if name else i}, Annual", "f": "A", "units": "Million Cubic Feet", "data": [[str(facts.YEAR), whole], [str(facts.YEAR - 1), 7]]})
            if months:
                rows.append({"series_id": f"{i}.M", "name": f"{i}, Monthly", "f": "M", "units": "Million Cubic Feet", "data": [[f"{facts.YEAR}{m:02d}", v] for m, v in enumerate(months, 1)] + [[f"{facts.YEAR - 1}01", 7]]})
        with zipfile.ZipFile(f"{self.folder.name}/baseline/research-twin/sources/NG.zip", "w") as z:
            z.writestr("NG.txt", "\n".join(map(json.dumps, rows)))
        return facts.GasYear(self.folder.name)

    def account(self):
        return self.year({
            "NG.NA1490_SOH_2": (sum(self.WINTER) + 1200 + 90, None),
            "NG.NA1160_SOH_2": (900, [100] * 6 + [50] * 6),
            "NG.N3010OH2": (sum(self.WINTER), self.WINTER),
            "NG.N3045OH2": (1200, [100] * 12),
            "NG.N5060OH2": (sum(self.GAVE), self.GAVE),
            "NG.N5050OH2": (sum(self.TOOK), self.TOOK),
            "NG.N9050FX2": (330, [40] * 6 + [15] * 6),
            "NG.IN": (780, [90] * 6 + [40] * 6, "Riverton, OH Natural Gas Pipeline Imports From Canada"),
            "NG.OUT": (150, [5] * 6 + [20] * 6, "Lakeside, OH Natural Gas Pipeline Exports to Canada"),
        })

    def test_a_month_has_eias_own_figures_and_the_rest_follows_production(self):
        a = self.account().account("OH", 1)
        self.assertEqual((a["production"], a["power"], a["gave"], a["took"]), (100, 100, 600, 0))
        # 90 is burned at the wells and plants over a year in which 900 is made, so a month that makes 100 burns 10.
        self.assertAlmostEqual(a["consumption"], 900 + 100 + 10)

    def test_a_month_eia_leaves_out_gets_what_the_others_leave_by_its_days(self):
        y = self.year({"NG.N3010OH2": (1000, [100, 100, None, 100, 100, None] + [50] * 6), "NG.N3020OH2": (365, None)})
        # March and June share the 300 that is left, 31 days to 30.
        self.assertAlmostEqual(y.of("NG.N3010OH2.A", 3), 300 * 31 / 61)
        self.assertAlmostEqual(y.of("NG.N3010OH2.A", 6), 300 * 30 / 61)
        self.assertEqual(y.of("NG.N3010OH2.A", 4), 100)
        self.assertAlmostEqual(y.of("NG.N3020OH2.A", 2), 28)

    def placed(self, y, month=None):
        # The last is the end of a line in the Gulf, which every map of the country has.
        nodes = [(-83.0, 40.0), (-83.0, 41.0), (-82.0, 40.0), (-82.0, 41.0), (-90.0, 28.0)]
        account = {"OH": y.account("OH", month)}
        stores = [{"key": "A", "state": "OH", "at": (-83.0, 41.0), "gave": 300, "took": 100}, {"key": "B", "state": "OH", "at": (-82.0, 41.0), "gave": 100, "took": 100}, {"key": "C", "state": "OH", "at": (-70.0, 41.0), "gave": 900, "took": 900}]
        wells = [{"key": "X", "owner": "X", "at": (-83.0, 40.0), "hp": 100, "interstate": False}]
        days = facts.DAYS[month - 1] if month else sum(facts.DAYS)
        put, kinds, notes = model.place(nodes, np.array(["OH"] * 4 + [""]), np.array([1, 2, 1, 2, 1]), np.array([True] * 4 + [False]), account, y.offshore(month), y.points(month), {"Riverton": (-82.0, 40.0), "Lakeside": (-82.0, 41.0)}, 0, [{"state": "OH", "at": (-83.0, 41.0), "mmcf": 50}], wells, set(), stores, days)
        # Back to million cubic feet over the days in question.
        return {k: v / model.M3S * days / 365 for k, v in kinds.items()}, put

    def test_a_store_gives_in_winter_and_takes_in_summer_by_what_it_did_in_the_year(self):
        y = self.account()
        january, put = self.placed(y, 1)
        np.testing.assert_allclose(january["storage"], [0, 600 * 300 / 400, 0, 600 * 100 / 400, 0], atol=1e-9)
        self.assertAlmostEqual(put.sum(), 0)
        july, _ = self.placed(y, 7)
        np.testing.assert_allclose(july["storage"], [0, -125, 0, -125, 0], atol=1e-9)

    def test_the_twelve_months_add_up_to_the_year_at_every_place(self):
        y = self.account()
        months = [self.placed(y, m)[0] for m in range(1, 13)]
        whole, _ = self.placed(y)
        self.assertEqual(sorted(whole), ["border", "field", "offshore", "other", "power", "storage"])
        for kind in whole:
            self.assertGreater(np.abs(whole[kind]).sum(), 0, kind)
            np.testing.assert_allclose(sum(m[kind] for m in months), whole[kind], atol=1e-9, err_msg=kind)
        # The months themselves differ, or adding them up would show nothing.
        for kind in ("border", "field", "offshore", "other", "storage"):
            self.assertGreater(np.abs(months[0][kind] - months[6][kind]).sum(), 1, kind)

    def test_a_store_joins_its_own_companys_line_where_one_is_in_reach(self):
        # The first two places are 7 miles apart and the third is far off.
        nodes = [(-83.0, 40.0), (-83.0, 40.1), (-83.0, 42.0), (-90.0, 28.0)]
        gas = {"OH": {"production": 100, "consumption": 100, "power": 0, "from_storage": 0, "gave": 80, "took": 80}}
        wells = [{"key": "X", "owner": "X", "at": (-83.0, 42.0), "hp": 1, "interstate": False}]
        store = {"key": "A", "state": "OH", "at": (-83.0, 40.0), "gave": 80, "took": 20}
        def at(own):
            _, kinds, _ = model.place(nodes, np.array(["OH"] * 3 + [""]), np.ones(4, int), np.array([True] * 3 + [False]), {"OH": {**gas["OH"], "took": 20}}, 0, {}, {}, 0, [], wells, set(), [store], own=own)
            return np.flatnonzero(kinds["storage"]).tolist()
        self.assertEqual(at({}), [0])
        self.assertEqual(at({"B": np.array([1])}), [0])
        self.assertEqual(at({"A": np.array([1, 2])}), [1])
        self.assertEqual(at({"A": np.array([2])}), [0])

    def test_what_a_month_misses_balance_by_is_kept_as_a_share_of_its_use(self):
        # 100 made and 50 from storage against 120 used leaves 30 over, a quarter of the use.
        gas = {"OH": {"production": 100, "consumption": 120, "power": 0, "from_storage": 50, "gave": 80, "took": 30}}
        store = {"key": "A", "state": "OH", "at": (-83.0, 40.0), "gave": 80, "took": 30}
        put, _, notes = model.place([(-83.0, 40.0), (-83.0, 41.0), (-90.0, 28.0)], np.array(["OH", "OH", ""]), np.array([1, 1, 1]), np.array([True, True, False]), gas, 0, {}, {}, 0, [], [{"key": "X", "owner": "X", "at": (-83.0, 40.0), "hp": 1, "interstate": False}], set(), [store])
        self.assertAlmostEqual(notes["off by"], 30 / 120)
        self.assertAlmostEqual(put.sum(), 0)

    def test_with_no_store_near_a_line_storage_lessens_what_is_brought_in(self):
        gas = {"OH": {"production": 100, "consumption": 150, "power": 0, "from_storage": 50, "gave": 80, "took": 30}}
        args = [(-83.0, 40.0), (-83.0, 41.0), (-90.0, 28.0)], np.array(["OH", "OH", ""]), np.array([1, 1, 1]), np.array([True, True, False]), gas, 0, {}, {}, 0, [], [{"key": "X", "owner": "X", "at": (-83.0, 40.0), "hp": 1, "interstate": False}], set()
        _, kinds, notes = model.place(*args, [{"key": "C", "state": "OH", "at": (-70.0, 41.0), "gave": 1, "took": 1}])
        self.assertEqual(np.abs(kinds["storage"]).sum(), 0)
        self.assertAlmostEqual(notes["other use scaled by"], 1)

    def test_no_month_on_the_site_misses_balance_by_a_twentieth_before_it_is_adjusted(self):
        with open(os.path.join(os.path.dirname(__file__), "../../data/national/facts.json"), encoding="utf-8") as f:
            off = json.load(f)["checks"]["months_off_by"]
        self.assertEqual(len(off), 12)
        # Twelve figures of exactly nothing would mean they were taken after the adjustment.
        self.assertGreater(max(map(abs, off)), 0)
        self.assertLess(max(map(abs, off)), 0.05)

    def test_a_link_with_no_way_round_it_carries_all_that_lies_beyond_it(self):
        # 0 - 1 = 2 - 3 - 4, with two links side by side between 1 and 2, a ring 2 - 3 - 5, and a piece 6 - 7 of its own.
        a, b = np.array([0, 1, 2, 2, 3, 3, 5, 6]), np.array([1, 2, 1, 3, 4, 5, 2, 7])
        summer, winter = np.array([9.0, 0, -4, 0, -5, 0, 1, -1]), np.array([2.0, -1, -9, 0, 8, 0, -3, 3])
        np.testing.assert_allclose(model.forced(8, a, b, [summer, winter]), [9, 0, 0, 0, 8, 0, 0, 3])

    def test_what_is_forced_is_what_the_flows_give_whatever_the_pipes(self):
        rng = np.random.default_rng(3)
        for _ in range(20):
            count = 30
            a = np.arange(1, count)
            b = np.array([rng.integers(0, i) for i in a])
            a, b = np.concatenate([a, rng.integers(0, count, 6)]), np.concatenate([b, rng.integers(0, count, 6)])
            put = rng.normal(size=count)
            put -= put.mean()
            most = model.forced(count, a, b, [put])
            moving = a != b
            one, two = (np.abs(model.flows(count, a[moving], b[moving], rng.uniform(0.1, 10, moving.sum()), put)[0]) for _ in range(2))
            forced = most[moving] > 0
            np.testing.assert_allclose(one[forced], most[moving][forced], atol=1e-6)
            # The rest do depend on the pipes.
            self.assertTrue((np.abs(one - two)[~forced] > 1e-6).any() or forced.all())

    def test_a_store_with_two_thin_ways_out_gets_as_much_room_as_its_busiest_month_needs(self):
        # A store at 0 with a pipe to 1 and one to 2, each on a main line that ends at 3.
        a, b = np.array([0, 0, 1, 2]), np.array([1, 2, 3, 3])
        winter, summer = np.array([8.0, 0, 0, -8]), np.array([-5.0, 0, 0, 5])
        most, free = np.array([1.0, 3, 100, 100]), np.ones(4, bool)
        np.testing.assert_allclose(model.squeezed(4, a, b, most, free, [winter, summer]), [2, 6, 0, 0], rtol=2e-3)
        # Room for all of it on one of the two is enough, and a quieter store needs nothing.
        np.testing.assert_array_equal(model.squeezed(4, a, b, np.array([1.0, 8, 100, 100]), free, [winter, summer]), 0)
        np.testing.assert_array_equal(model.squeezed(4, a, b, most, free, [winter / 2, summer / 2]), 0)

    def test_a_size_on_a_public_list_stays_and_the_other_pipe_takes_the_rest(self):
        a, b = np.array([0, 0, 1, 2]), np.array([1, 2, 3, 3])
        most, load = np.array([1.0, 3, 100, 100]), np.array([8.0, 0, 0, -8])
        np.testing.assert_allclose(model.squeezed(4, a, b, most, np.array([False, True, True, True]), [load]), [0, 7, 0, 0], rtol=2e-3)
        # With both of them on a list there is nothing to widen.
        np.testing.assert_array_equal(model.squeezed(4, a, b, most, np.array([False, False, True, True]), [load]), 0)

    def test_a_wide_pipe_that_leads_only_to_narrow_ones_is_no_way_out(self):
        # The store at 0 has one pipe of its own, wide enough, and two thin ones go on from its far end to a main line at 4.
        a, b = np.array([0, 1, 1, 2, 3]), np.array([1, 2, 3, 4, 4])
        need = model.squeezed(5, a, b, np.array([8.0, 1, 3, 100, 100]), np.ones(5, bool), [np.array([8.0, 0, 0, 0, -8])])
        np.testing.assert_allclose(need, [0, 2, 6, 0, 0], rtol=2e-3)

    def test_gas_that_is_used_on_the_way_needs_no_room_beyond(self):
        # 8 come in at 0. 6 are used at 1, and only 2 go on to 4, by two pipes that carry 1.5 each. Were 3 used at 1, they would be too small.
        a, b = np.array([0, 1, 1, 2, 3]), np.array([1, 2, 3, 4, 4])
        most = np.array([8.0, 1.5, 1.5, 1.5, 1.5])
        np.testing.assert_array_equal(model.squeezed(5, a, b, most, np.ones(5, bool), [np.array([8.0, -6, 0, 0, -2])]), 0)
        np.testing.assert_allclose(model.squeezed(5, a, b, most, np.ones(5, bool), [np.array([8.0, -3, 0, 0, -5])]), [0, 2.5, 2.5, 2.5, 2.5], rtol=2e-3)

    def test_two_places_in_need_far_apart_are_each_given_what_they_need(self):
        # 3 can take 4 through a pipe that carries 2, and 4 can take 9 through one that carries 3, both from a main line 0 - 1 - 2.
        a, b = np.array([0, 1, 1, 2]), np.array([1, 2, 3, 4])
        need = model.squeezed(5, a, b, np.array([50.0, 50, 2, 3]), np.ones(4, bool), [np.array([13.0, 0, 0, -4, -9])])
        np.testing.assert_allclose(need, [0, 0, 4, 9], rtol=2e-3)

    def test_every_narrow_place_on_the_way_to_a_wide_line_is_opened_and_no_other(self):
        # 0 - 1 and 0 - 2, then 1 - 3 and 2 - 3, and only from 3 on a main line. 4 - 5 hangs on it and is nobody's way out.
        a, b = np.array([0, 0, 1, 2, 3, 4]), np.array([1, 2, 3, 3, 4, 5])
        need = model.squeezed(6, a, b, np.array([1.0, 3, 5, 1, 100, 0.1]), np.ones(6, bool), [np.array([8.0, 0, 0, 0, -8, 0])])
        self.assertGreaterEqual(need[0] + max(need[1], 3), 8 * 0.998)
        self.assertGreaterEqual(max(need[2], 5) + need[3], 8 * 0.998)
        self.assertEqual((need[4], need[5]), (0, 0))

    def test_what_is_opened_is_enough_and_no_more_than_that(self):
        rng = np.random.default_rng(11)
        opened = enough = 0
        for trial in range(60):
            count = 24
            a = np.concatenate([np.arange(1, count), rng.integers(0, count, 14)])
            b = np.concatenate([[rng.integers(0, i) for i in range(1, count)], rng.integers(0, count, 14)])
            most, free = rng.uniform(0.2, 4, len(a)), rng.uniform(size=len(a)) < (0.9 if trial % 2 else 2)
            load = np.zeros(count)
            store, main = rng.choice(count, 2, replace=False)
            load[store], load[main] = 6, -6
            most[(a == main) | (b == main)] = 50
            need = model.squeezed(count, a, b, most, free, [load])
            self.assertTrue(((need == 0) | (need > most)).all())
            np.testing.assert_array_equal(need[~free], 0)
            wide = np.maximum(most, need)
            if free.all() and (need > 0).any():
                enough += 1
                np.testing.assert_array_equal(model.squeezed(count, a, b, wide, free, [load]), 0)
            if (need > 0).any():
                opened += 1
                less = np.where(need > 0, need * 0.99, most)
                self.assertTrue((model.squeezed(count, a, b, less, free, [load]) > 0).any())
        self.assertGreater(opened, 20)
        self.assertGreater(enough, 10)

    def test_every_piece_balances_and_the_main_one_hardly_changes(self):
        put = np.array([5.0, -3.0, -2.0, 4.0, -1.0, 2.0])
        level = model.level(put, np.array([0, 0, 0, 1, 1, 2]))
        np.testing.assert_allclose(level, [5, -3, -2, 1, -1, 0])

    def test_the_calendar_file_has_each_months_gas_and_what_the_stores_did(self):
        y = self.account()
        y.months["NG.N5020OH2.M"] = dict(enumerate(range(1000, 2200, 100), 1))
        store = {"name": "DEEP-LAKE FIELD", "operator": "EXAMPLE DTE GAS CO, LLC", "state": "OH", "at": (-83.0, 41.0), "holds": 2000.0, "gave": 5.0, "took": 4.0, "rock": ["Salt Cavern"], "feet": (900.0, 1200.0), "since": 1950}
        n = types.SimpleNamespace(account={"OH": {}}, year=y, stores=[store, {**store, "state": "AK"}, {**store, "holds": 0.0, "gave": 0.0, "took": 0.0}], months=[np.array([0, 1.1, 0, -3.3]) * m for m in range(1, 13)])
        path = f"{self.folder.name}/months.bin.gz"
        build.calendar(n, [1, 3], {}, path)
        head, arrays, _ = fit.unpack(path)
        np.testing.assert_allclose(arrays["put"].reshape(2, 12), [[v * m for m in range(1, 13)] for v in (1.1, -3.3)], rtol=1 / 2**16)
        [s] = head["stores"]
        self.assertEqual((s["name"], s["company"], s["state"], s["holds"], s["feet"], s["since"], s["rock"]), ("Deep-Lake Field", "Example DTE Gas Co", "OH", 2000, [900, 1200], 1950, ["Salt Cavern"]))
        self.assertEqual((s["net"][0], s["net"][4]), (round(600 / 31, 2), round(-300 / 31, 2)))
        self.assertEqual(head["stored"], {"OH": list(range(1000, 2200, 100))})
        self.assertEqual(head["nation"][0]["gave"], round(600 / 31))


class Fields(unittest.TestCase):
    """Where a state's own gas comes in."""

    GAS = {s: {"production": 100, "consumption": 40, "power": 0, "from_storage": 0, "gave": 0, "took": 0} for s in ("OH", "TX")}

    def field(self, stations=(), state="OH", **more):
        # Three line ends in one state, and one in the Gulf.
        nodes = [(-83.0, 40.0), (-83.0, 42.0), (-81.0, 40.0), (-90.0, 28.0)]
        _, kinds, _ = model.place(nodes, np.array([state] * 3 + [""]), np.ones(4, int), np.array([True] * 3 + [False]), {state: self.GAS[state]}, 0, {}, {}, 0, [], stations, {"MAPPED"}, **more)
        return kinds["field"] / model.M3S

    def test_gas_comes_in_at_gatherers_and_never_at_an_interstate_pipelines_station(self):
        at = lambda name, where, interstate: {"key": name, "owner": name, "at": where, "hp": 1000, "interstate": interstate}
        trunk, gatherer = at("TRUNK", (-83.0, 42.0), True), at("GATHERER", (-81.0, 40.0), False)
        np.testing.assert_allclose(self.field([trunk, gatherer]), [0, 0, 100, 0], atol=1e-9)
        # With no gatherer in the state its gas comes in at every line end. The trunk's own station changes nothing.
        np.testing.assert_allclose(self.field([trunk]), [100 / 3] * 3 + [0], atol=1e-9)
        np.testing.assert_allclose(self.field([at("MAPPED", (-83.0, 42.0), False)]), [100 / 3] * 3 + [0], atol=1e-9)

    def test_the_station_file_says_who_is_an_interstate_pipeline(self):
        row = {"STATUS": "IN SERVICE", "COUNTRY": "USA", "OPERATOR": "A", "PIPECO": "A", "NAME": "N", "LONGITUDE": -90, "LATITUDE": 40, "CERT_HP": 1, "NUM_UNITS": 1, "STATE": "IL", "COUNTY": "PIKE"}
        said = ["FERC FORM 2, IMAGERY", "EPA ENVIROFACTS, FERC FORM 2, CORPORATE WEBSITE", "FERC FROM 2, CORPORATE WEBSITE, IMAGERY", "EPA ENVIROFACTS, IMAGERY"]
        with tempfile.TemporaryDirectory() as folder:
            with open(f"{folder}/compressors-00000.json", "w") as f:
                json.dump({"features": [{"attributes": {**row, "SOURCE": s}} for s in said]}, f)
            self.assertEqual([s["interstate"] for s in facts.stations(folder)], [True, True, True, False])

    def test_a_district_takes_in_the_part_of_its_states_gas_that_it_made(self):
        state, district = np.array(["TX", "TX", "TX", ""]), {0: "WEST", 1: "EAST", 2: "EAST"}
        rich = model.richness(state, district, [0, 1, 2], {"TX": {"WEST": 0.9, "EAST": 0.1}})
        np.testing.assert_allclose(self.field(state="TX", rich=rich), [90, 5, 5, 0], atol=1e-9)
        # A district with no line end in it leaves its part to the others, and a state that isn't split shares evenly.
        rich = model.richness(state, district, [0, 1, 2], {"TX": {"WEST": 0.4, "EAST": 0.4, "NORTH": 0.2}})
        np.testing.assert_allclose(self.field(state="TX", rich=rich), [50, 25, 25, 0], atol=1e-9)
        np.testing.assert_allclose(model.richness(state, district, [0, 1, 2], {"TX": {}}), [1, 1, 1, 0])

    def test_every_county_is_in_one_district(self):
        for state, districts in facts.DISTRICTS.items():
            named = [c for counties in districts.values() if counties for c in counties.split()]
            self.assertEqual(len(named), len(set(named)), state)
        self.assertEqual(sum(len(c.split()) for c in facts.DISTRICTS["TX"].values()), 254)
        self.assertEqual({s: sum(c is None for c in d.values()) for s, d in facts.DISTRICTS.items()}, {"TX": 0, "NM": 1, "LA": 1, "CA": 1})

    def test_a_place_is_in_the_district_of_the_nearest_known_county(self):
        with tempfile.TemporaryDirectory() as folder:
            os.makedirs(f"{folder}/study")
            db = sqlite3.connect(f"{folder}/study/Power.sqlite")
            db.execute("CREATE TABLE plants (state, county, longitude, latitude)")
            db.executemany("INSERT INTO plants VALUES (?, ?, ?, ?)", [("TX", "Reeves", -103.7, 31.4), ("TX", "De Witt", "-97.3", "29.1"), ("LA", "De Soto", -93.7, 32.0), ("LA", "St. Mary", -91.4, 29.6), ("TX", "Nowhere", -102, 31), ("TX", "Travis", "", "")])
            db.commit()
            db.close()
            found = facts.Districts(folder, [{"at": (-101.9, 35.2), "county": ("TX", "POTTER")}])
        for state, at, want in (("TX", (-103.5, 31.5), "RTX08"), ("TX", (-97.0, 29.0), "RTX02"), ("TX", (-101.0, 35.0), "RTX10"), ("LA", (-93.6, 32.2), "RLAN"), ("LA", (-91.0, 29.7), "RLASO"), ("OH", (-83.0, 40.0), ""), ("TX", (-102.0, 31.0), "RTX08")):
            self.assertEqual(found.of(state, at), want, (state, at))

    def test_a_districts_part_is_from_the_last_year_eia_gives(self):
        rows = [{"series_id": f"NG.RNGR20{d}_1.A", "name": d, "f": "A", "units": "Billion Cubic Feet", "data": data} for d, data in (("RNMEAST", [[str(facts.YEAR + 1), 999], ["2021", 30], ["2020", 1]]), ("RNMWEST", [["2021", 10], ["2020", 99]]))]
        with tempfile.TemporaryDirectory() as folder:
            os.makedirs(f"{folder}/baseline/research-twin/sources")
            with zipfile.ZipFile(f"{folder}/baseline/research-twin/sources/NG.zip", "w") as z:
                z.writestr("NG.txt", "\n".join(map(json.dumps, [*rows, {"category_id": "1", "childseries": ["NG.RNGR20RNMEAST_1.A"]}])))
            year = facts.GasYear(folder)
        self.assertEqual(year.districts("NM"), ({"RNMEAST": 0.75, "RNMWEST": 0.25}, 2021))
        self.assertEqual(year.districts("OH"), ({}, None))
        self.assertEqual(year.districts("TX"), ({}, None))


class Beside(unittest.TestCase):
    """Which line a compressor station stands on."""

    def test_a_station_between_two_far_corners_of_its_line_is_on_it(self):
        # One line runs 50 miles with no corner between its ends. The station is a mile north of it, a quarter of the way along.
        lines = [[(-100.0, 40.0), (-99.0, 40.0)], [(-99.8, 40.0), (-99.7, 40.01)]]
        beside = build.Beside(["A", "B"], lines)
        x0, y0 = network.albers(-100.0, 40.0)
        x1, y1 = network.albers(-99.0, 40.0)
        long = math.dist((x0, y0), (x1, y1))
        at = x0 + (x1 - x0) / 4 - (y1 - y0) / long * 1609, y0 + (y1 - y0) / 4 + (x1 - x0) / long * 1609
        metres, line, along = beside.nearest(("NOBODY", "A"), at)
        self.assertAlmostEqual(metres, 1609, places=3)
        self.assertEqual(line, 0)
        self.assertAlmostEqual(along, 0.25)
        # Its nearest corner is 12 miles off, so by corners alone it was on no line.
        self.assertGreater(min(math.dist(at, network.albers(*p)) for p in lines[0]), 6 * stations.SURE)
        self.assertEqual(beside.nearest(("B",), at)[1], 1)
        self.assertIsNone(beside.nearest(("NOBODY",), at))

    def test_a_line_of_no_length_is_still_a_place(self):
        beside = build.Beside(["A"], [[(-100.0, 40.0), (-100.0, 40.0)]])
        metres, line, along = beside.nearest(("A", "A"), network.albers(-100.0, 40.0))
        self.assertEqual((metres, line, along), (0, 0, 0))


class Stores(unittest.TestCase):
    def test_a_store_is_read_with_its_rock_and_never_with_a_well_named_for_a_person(self):
        b = [{"REPORT_NUMBER": "1", "OPERATOR_NAME": "EXAMPLE GAS CO", "PARTB_UNGS_FACILITY_NAME": "Deep Field ", "PARTB_LOCATION_STATE_ABBR": "OH", "PARTB_LOCATION_LATITUDE": "41", "PARTB_LOCATION_LONGITUDE": "-83", "PARTB_WORKING_GAS_CAPACITY_BCF": "1,002.5", "PARTB_VOL_WTHDRWN_AT_FCLTY_BCF": "3", "PARTB_VOL_INJCTD_AT_FCLTY_BCF": "2"}]
        rock = {"REPORT_NUMBER": "1", "PARTB_UNGS_FACILITY_NAME": "Deep Field ", "PARTC_RESERVOIR_TYPE": "Salt Cavern", "PARTC_INDICATOR_WELL_TEXT": "A. Person 3"}
        c = [{**rock, "PARTC_RESERVOIR_MIN_DEPTH_FT": "3000", "PARTC_RESERVOIR_MAX_DEPTH_FT": "4000", "PARTC_IN_SERVICE_YEAR": "1980"}, {**rock, "PARTC_RESERVOIR_MIN_DEPTH_FT": "0", "PARTC_RESERVOIR_MAX_DEPTH_FT": "5000", "PARTC_IN_SERVICE_YEAR": "1975"}]
        with patch.object(facts, "table", lambda archive, member: b if "Part B" in member else c):
            [s] = facts.stores("nowhere")
        self.assertEqual((s["name"], s["holds"], s["gave"], s["took"], s["feet"], s["since"], s["rock"]), ("Deep Field", 1002500, 3000, 2000, (3000, 5000), 1975, ["Salt Cavern"]))
        self.assertNotIn("Person", json.dumps(s))


if __name__ == "__main__":
    unittest.main()
