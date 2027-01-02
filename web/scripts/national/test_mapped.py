"""python3 -B -m unittest test_mapped, in this folder. NATIONAL_TWIN adds the check against the states' own outlines."""
import glob
import json
import os
import re
import unittest

import numpy as np

import added
import finer
import mapped
from fit import unpack
from network import albers

HERE = os.path.dirname(os.path.abspath(__file__))
DATA = f"{HERE}/../../data"
TWIN = os.environ.get("NATIONAL_TWIN")
GAS, CRUDE, FUELS, LIQUIDS = range(4)


class Tags(unittest.TestCase):
    def test_a_line_that_carries_oil_or_gas_is_read(self):
        said = mapped.reads({"man_made": "pipeline", "substance": "gas", "usage": "transmission", "operator": "Texas Gas Transmission, LLC", "name": "TGT Main Line #2", "diameter": '26"'})
        self.assertEqual(said, ("Texas Gas Transmission", "TGT Main Line #2", GAS, 0, 26, 26))
        self.assertEqual(mapped.reads({"substance": "oil", "usage": "gathering"}), ("", "", CRUDE, 1, 0, 0))
        self.assertEqual(mapped.reads({"substance": "ngl;propane", "operator": "ONEOK"})[2], LIQUIDS)
        self.assertEqual(finer.PRODUCTS[mapped.reads({"substance": "ammonia"})[2]], "ammonia")

    def test_hydrocarbons_are_fuels_only_where_it_is_known(self):
        self.assertEqual(mapped.reads({"substance": "hydrocarbons", "operator": "Kinder Morgan"})[2], FUELS)
        self.assertEqual(mapped.reads({"substance": "hydrocarbons", "operator": "Acme"}), "carries something else")

    def test_the_rest_is_left_out_and_it_says_why(self):
        for tags, why in (({"substance": "water"}, "carries something else"), ({"substance": "sewage"}, "carries something else"), ({"substance": "xylene"}, "carries something else"),
                          ({}, "doesn't say what it carries"), ({"operator": "Acme"}, "doesn't say what it carries"), ({"substance": "gas", "disused": "yes"}, "not in use"),
                          ({"substance": "gas", "abandoned": "yes"}, "not in use"), ({"substance": "oil", "proposed": "yes"}, "not in use"), ({"substance": "gas", "end_date": "2022"}, "not in use"),
                          ({"substance": "gas", "usage": "facility"}, "inside a plant or a town"), ({"substance": "gas", "usage": "distribution"}, "inside a plant or a town")):
            self.assertEqual(mapped.reads(tags), why, tags)

    def test_sizes(self):
        for text, inches in (('12.75"', (12.75, 12.75)), ("8.625 in", (8.63, 8.63)), ("30 in", (30, 30)), ("24", (24, 24)), ("610", (24.02, 24.02)), ("914 mm", (35.98, 35.98)), ('20";24"', (20, 24)),
                             ("", (0, 0)), (None, (0, 0)), ("4'", (0, 0)), ("large", (0, 0)), ('0.5"', (0, 0)), ("100 in", (0, 0))):
            self.assertEqual(mapped.across(text), inches, text)

    def test_operators_are_mended_and_a_persons_name_is_not_kept(self):
        for tag, name in (("Embridge", "Enbridge"), ("Operator=Flint Hills Resources Pine Bend", "Flint Hills Resources Pine Bend"), ("Intake to B11 Valve", ""), ("Tennessee Gas Pipeline Company, L.L.C.", "Tennessee Gas Pipeline"),
                          ("Gulf South Pipeline Company, LLC", "Gulf South Pipeline"), ("ANR PIPELIEN", "ANR Pipeline"), ("We Energiew", "We Energies"), ("NIPSCO", "NIPSCO"), ("BGE", "BGE"), ("ONEOK; Enterprise Products", "ONEOK"), ("", ""), ("DOE, JOHN Q.", ""), ("JOHN Q. DOE", "")):
            self.assertEqual(mapped.runner(tag), name, tag)

    def test_only_a_pipelines_name_is_a_name(self):
        for tag, name in (("Colonial Pipeline", "Colonial Pipeline"), ("Rockies Express Pileline", "Rockies Express Pipeline"), ("Tennessee Gas Pipeline - Line 100/2", "Tennessee Gas Pipeline - Line 100/2"),
                          ("Mainline Loop - Station 16 => 17", ""), ("B20 to B34 Valve", ""), ("Gas Pipeline", ""), ("Pipeline", ""), ("Piney Woods to Ray Braswell", "")):
            self.assertEqual(mapped.title(tag), name, tag)


class Cut(unittest.TestCase):
    class West:
        """Stands for the states: everything west of 0."""

        def of(self, points, wet=False):
            return points[:, 0] < 0

    def test_a_line_is_cut_where_it_leaves_the_states(self):
        line = np.array([[-10_000.0, 0], [10_000, 0]])
        (kept,) = mapped.there([line], self.West(), False)
        self.assertAlmostEqual(kept[0][0], -10_000)
        self.assertLess(abs(kept[-1][0]), mapped.CELL)
        self.assertEqual(mapped.there([-line], self.West(), False)[0].shape, (2, 2))
        self.assertEqual(mapped.there([line + [20_000, 0]], self.West(), False), [])
        # A line too short to have a sample goes by where it begins.
        short = np.array([[-50.0, 0], [-20, 0]])
        self.assertEqual(len(mapped.there([line, short, short + [100, 0]], self.West(), False)), 2)


class Once(unittest.TestCase):
    """A pipe that the filed lists draw isn't drawn again from the map."""

    line = staticmethod(lambda *points: np.array(points, float))

    def test_a_mapped_line_gives_way_for_as_long_as_it_runs_on_a_filed_one(self):
        # It runs 12 m beside the filed line for its first 2 km, and goes on for 1 km where that has ended.
        mine = self.line((0, 12), (3000, 12))
        left = mapped.Filed([(0, False, self.line((-500, 0), (2000, 0)))], {0: [mine]}).bare(0, False, mine)
        self.assertEqual(len(left), 1)
        self.assertAlmostEqual(left[0][0][0], 2000, delta=40)
        self.assertEqual(left[0][-1].tolist(), [3000, 12])
        # A short piece at the river goes altogether, like the 131 m of Golden Pass in the middle of the Sabine.
        short = self.line((1800, 4), (1931, 4))
        self.assertEqual(mapped.Filed([(0, True, self.line((0, 0), (2000, 0)))], {0: [short]}).bare(0, False, short), [])

    def test_a_neighbour_a_crossing_and_another_product_stay(self):
        road = self.line((0, 0), (3000, 0))
        for what, p, mine in (("60 m off", 0, self.line((0, 60), (3000, 60))), ("across", 0, self.line((1500, -900), (1500, 900))), ("oil", 1, self.line((0, 5), (3000, 5)))):
            left = mapped.Filed([(0, True, road)], {p: [mine]}).bare(p, False, mine)
            self.assertEqual([q.tolist() for q in left], [mine.tolist()], what)

    def test_a_line_with_gas_gives_way_only_to_one_with_gas(self):
        mine, road = self.line((0, 5), (3000, 5)), self.line((0, 0), (3000, 0))
        for gas in (False, True):
            self.assertEqual(len(mapped.Filed([(0, gas, road)], {0: [mine]}).bare(0, True, mine)), 0 if gas else 1)


class Shipped(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.files = {os.path.basename(p)[: -len(".bin.gz")]: unpack(p)[:2] for p in glob.glob(f"{DATA}/openstreetmap/close/*.bin.gz")}
        with open(f"{DATA}/openstreetmap/close/about.json") as f:
            cls.about = json.load(f)

    def test_every_file_says_whose_data_it_is(self):
        # A square that had a line once and has none now is empty, and the index doesn't have it.
        self.assertEqual(sorted(at for at, (head, _) in self.files.items() if head["lines"]), sorted(f"{x}.{y}" for x, y in self.about["tiles"]))
        for at, (head, arrays) in self.files.items():
            if not head["lines"]:
                self.assertEqual((head["rows"], sum(len(v) for v in arrays.values())), ([], 0), at)
        self.assertGreater(len(self.files), 500)
        for head in [self.about, *(h for h, _ in self.files.values())]:
            self.assertIn("OpenStreetMap contributors", head["attribution"])
            self.assertIn("opendatacommons.org/licenses/odbl", head["license"])
            self.assertRegex(head["as_of"], r"^20\d\d-\d\d-\d\d$")

    def test_nothing_else_is_made_from_them_but_four_lines_named_way_by_way(self):
        for path in glob.glob(f"{HERE}/*.py"):
            name = os.path.basename(path)
            if name in ("mapped.py", "test_mapped.py"):
                continue
            with open(path) as f:
                said = f.read()
            self.assertNotIn("openstreetmap/close", said, name)
            if name not in ("added.py", "test_added.py"):
                self.assertNotIn("osm-pipelines-us", said, name)
        # The routes that no public list has. Anything more of OpenStreetMap's on the national map is a decision for the site's owner.
        ways = {system: [p for p in r.pieces if isinstance(p, int)] for system, r in added.ELSEWHERE.items()}
        self.assertEqual({system: len(w) for system, w in ways.items() if w}, {"Golden Pass": 1, "Gulf Run": 2, "Louisiana Energy Access": 7, "TransCameron": 1})
        self.assertEqual({r.layer for r in added.ELSEWHERE.values()}, {"gas"})

    def test_each_line_drawn_on_these_routes_is_there_close_up_once(self):
        """Every 50 metres along the lines that EIA never drew, either the national map's line is still drawn, or one of its own name runs there in
        its place: as Texas lists it, as volunteers mapped it, or under the Sabine, where neither has it, as it was drawn."""
        names, ours = finer.names(f"{DATA}/national"), finer.national(f"{DATA}/national")
        gone, near = set(), finer.defaultdict(list)
        for path in glob.glob(f"{DATA}/national/finer/*.bin.gz") + glob.glob(f"{DATA}/openstreetmap/close/*.bin.gz"):
            head, a = unpack(path)[:2]
            gone.update(a["hidden"].tolist())
            points, ends = np.column_stack([a["x"], a["y"]]) * float(head["unit"]), np.cumsum(a["count"].astype(int))
            for link, n, end in zip(a["link"].astype(int).tolist(), a["count"].tolist(), ends):
                if names.get(link - 1) in mapped.ON_THEM:
                    near[names[link - 1]].append(points[end - n : end])
        trees, walked = {name: finer.cKDTree(finer.sampled(lines, 20)[0]) for name, lines in near.items()}, finer.defaultdict(float)
        self.assertEqual(set(trees), mapped.ON_THEM)
        for product in finer.network.LAYERS:
            for shape, link in zip(*ours[product][:2]):
                name = names.get(link)
                if name not in mapped.ON_THEM:
                    continue
                off = trees[name].query(finer.sampled([shape], min(50, finer.miles(shape) * finer.MILE))[0])[0]
                if link in gone:
                    self.assertLess(off.max(), finer.UPON + 20, (name, link))
                else:
                    self.assertGreater(off.max(), finer.UPON, (name, link))
                walked[name] += finer.miles(shape)
        self.assertEqual(set(walked), mapped.ON_THEM)
        self.assertGreater(walked["Golden Pass"], 66)

    def test_what_is_mapped_of_golden_pass_has_the_solvers_gas(self):
        head, a = finer.alone(*unpack(f"{DATA}/national/lines.bin.gz")[:2])
        names, tied = finer.names(f"{DATA}/national"), 0.0
        for path in glob.glob(f"{DATA}/openstreetmap/close/*.bin.gz"):
            one, b = unpack(path)[:2]
            points, ends = np.column_stack([b["x"], b["y"]]) * float(one["unit"]), np.cumsum(b["count"].astype(int))
            tied += sum(finer.miles(points[end - n : end]) for link, n, end in zip(b["link"].astype(int).tolist(), b["count"].tolist(), ends) if names.get(link - 1) == "Golden Pass")
        louisiana = sum(a["miles"][k] / 1000 for k, name in names.items() if name == "Golden Pass" and head["states"][a["state"][k]] == "LA")
        # And the piece under the river, which is drawn from here.
        self.assertAlmostEqual(tied, louisiana + 0.8, delta=0.5)

    def test_no_stub_is_left_where_the_lines_it_joined_have_given_way(self):
        gone, rest = set(), []
        for path in glob.glob(f"{DATA}/national/finer/*.bin.gz") + glob.glob(f"{DATA}/openstreetmap/close/*.bin.gz"):
            head, a = unpack(path)[:2]
            gone.update(a["hidden"].tolist())
            points, ends = np.column_stack([a["x"], a["y"]]) * float(head["unit"]), np.cumsum(a["count"].astype(int))
            rest += [points[end - n : end] for row, n, end in zip(a["row"], a["count"].tolist(), ends) if finer.KINDS[head["rows"][row][3]] == "federal"]
        for product in finer.network.LAYERS:
            self.assertEqual(finer.stubs(*finer.national(f"{DATA}/national")[product][:2], gone, rest), set(), product)

    def test_no_mapped_line_runs_on_a_filed_one(self):
        """One without a link's gas that lies within 15 m of a filed line of its product does so for less than 200 m together: where they cross or
        meet. The filed lines are looked at where the mapped ones are, as most of them are far inside Texas."""
        def read(folder):
            for path in sorted(glob.glob(f"{DATA}/{folder}/*.bin.gz")):
                head, a = unpack(path)[:2]
                points, ends = np.column_stack([a["x"], a["y"]]) * float(head["unit"]), np.cumsum(a["count"].astype(int))
                for row, link, n, end in zip(a["row"], a["link"].astype(int).tolist(), a["count"].tolist(), ends):
                    yield head["rows"][row], link, points[end - n : end]

        mine = finer.defaultdict(list)
        for row, link, line in read("openstreetmap/close"):
            if not link and row[3] != finer.KINDS.index("federal"):
                mine[row[2]].append(line)
        cells = lambda q: set(map(tuple, np.floor(q / 5000).astype(int).tolist()))
        home = {p: {(x + i, y + j) for x, y in cells(finer.sampled(lines, 1000)[0]) for i in (-1, 0, 1) for j in (-1, 0, 1)} for p, lines in mine.items()}
        filed, longest = finer.defaultdict(list), 0.0
        for row, _, line in read("national/finer"):
            if row[2] in home and cells(line) & home[row[2]]:
                filed[row[2]].append(line)
        self.assertGreater(sum(map(len, filed.values())), 1000)
        for p, lines in filed.items():
            points, _, on, _ = finer.sampled(mine[p], 10)
            upon = finer.cKDTree(finer.sampled(lines, 10)[0]).query(points, distance_upper_bound=15)[0] < 15
            # Runs of it, each within one line.
            edges = np.flatnonzero((np.diff(np.r_[False, upon]) != 0) | (np.diff(np.r_[-1, on]) != 0))
            for i, j in zip(edges, np.r_[edges[1:], len(on)]):
                if upon[i]:
                    longest = max(longest, (j - i) * 10)
        self.assertLess(longest, 200)

    def test_no_line_gives_way_twice(self):
        filed = {int(k) for p in glob.glob(f"{DATA}/national/finer/*.bin.gz") for k in unpack(p)[1]["hidden"]}
        ours = {int(k) for _, a in self.files.values() for k in a["hidden"]}
        self.assertGreater(len(ours), 9000)
        self.assertEqual(filed & ours, set())

    def test_a_line_carries_what_the_one_it_stands_for_does(self):
        layer = finer.alone(*unpack(f"{DATA}/national/lines.bin.gz")[:2])[1]["layer"]
        for name, (head, a) in self.files.items():
            of = np.array([r[2] for r in head["rows"]])[a["row"]]
            is_ours = a["link"] > 0
            self.assertTrue((of[is_ours] == layer[a["link"][is_ours].astype(int) - 1]).all(), name)

    def test_what_gives_way_is_still_drawn_wherever_it_ran(self):
        """Beside every line that gives way runs a mapped one of its product, or the rest of itself, but for stretches under 5 km."""
        ours, drawn = finer.national(f"{DATA}/national"), finer.defaultdict(list)
        for head, a in self.files.values():
            points, ends = np.column_stack([a["x"], a["y"]]) * float(head["unit"]), np.cumsum(a["count"].astype(int))
            for r, end, n in zip(a["row"], ends, a["count"]):
                drawn[head["rows"][r][2]].append(points[end - n : end])
        gone, checked = {int(k) for _, a in self.files.values() for k in a["hidden"]}, 0
        for p, product in enumerate(finer.network.LAYERS):
            tree = finer.cKDTree(finer.sampled(drawn[p], 300)[0])
            for shape, link in zip(*ours[product][:2]):
                if link not in gone or finer.miles(shape) < 3:
                    continue
                bare = tree.query(finer.sampled([shape], 500)[0])[0] > finer.BESIDE + 500
                edges = np.flatnonzero(np.diff(np.concatenate([[0], bare.astype(int), [0]])))
                self.assertLess(max((b - a for a, b in zip(edges[::2], edges[1::2])), default=0) * 500, finer.LONE, link)
                checked += 1
        self.assertGreater(checked, 2000)

    def test_no_name_is_a_persons_and_nothing_can_be_rung_or_visited(self):
        said = {str(v) for head, _ in self.files.values() for r in head["rows"] for v in r[:2]}
        self.assertFalse({v for v in said for wrong in mapped.MENDED if wrong in v})
        for v in said:
            self.assertNotRegex(v, r"\d{3}[-. )]+\d{3}[-. ]\d{4}|@|https?:|www\.")
            self.assertNotRegex(v, r"(?i)\b\d+ (\w+ )?(\w+ )?(street|avenue|road|drive)\b|\bsuite \d|\bp\.? ?o\.? box\b")
            self.assertFalse(finer.PERSONAL.match(v.upper()) and not finer.BUSINESS.search(v.upper()), v)

    @unittest.skipUnless(TWIN, "needs NATIONAL_TWIN")
    def test_none_of_them_is_in_texas_or_federal_waters(self):
        import facts
        states = facts.States(TWIN)
        rings = {c: [np.array([albers(*p) for p in ring]) for ring in states.outline(c)] for c in states.codes if c not in ("AK", "HI", "PR")}
        edge = {c: finer.cKDTree(finer.sampled(some, 250)[0]) for c, some in {"TX": rings["TX"], "rest": [p for c, some in rings.items() if c != "TX" for p in some]}.items()}
        where, seen = mapped.Where(TWIN), np.zeros(2, int)
        for name, (head, a) in self.files.items():
            points = np.column_stack([a["x"], a["y"]]) * float(head["unit"])
            # What is carried over from the national map isn't theirs.
            points = points[np.repeat(np.array([r[3] for r in head["rows"]])[a["row"]] != 3, a["count"].astype(int))]
            at = np.floor((points - where.low) / mapped.CELL).astype(int)
            inside = ((at >= 0) & (at < where.texas.shape[::-1])).all(1)
            points, at = points[inside], at[inside]
            texan = where.texas[at[:, 1], at[:, 0]]
            if texan.any():
                self.assertLess(edge["TX"].query(points[texan])[0].max(), 1000, name)
            # The Gulf and the sea off California, where the filed list has the lines.
            gulf = (points[:, 1] < albers(-90, 30.5)[1]) & (points[:, 0] < albers(-81, 27)[0]) & (points[:, 0] > albers(-97.5, 26)[0])
            pacific = (points[:, 0] < albers(-117.1, 32.5)[0]) & (points[:, 1] < albers(-124.2, 42)[1])
            seen += [gulf.sum(), pacific.sum()]
            outside = (gulf | pacific) & ~where.near[at[:, 1], at[:, 0]] & ~texan
            if outside.any():
                self.assertLess(edge["rest"].query(points[outside])[0].max(), mapped.COAST + 1000, name)
        self.assertGreater(seen.min(), 1000)


if __name__ == "__main__":
    unittest.main()
