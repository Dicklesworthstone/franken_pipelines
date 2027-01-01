"""Tests of the listed sizes: how they are read off the lists, and what the gas model does with them.

    python3 -B -m unittest test_laid        # from web/scripts/national. With NATIONAL_TWIN set, also holds listed.json.gz to the drawing
"""
import gzip
import json
import os
import tempfile
import unittest

import numpy as np

import facts
import laid
import model
from names import key

DATA = os.path.join(os.path.dirname(os.path.abspath(__file__)), "../../data/national")
TWIN = os.environ.get("NATIONAL_TWIN")


def pipe(size, start, stop, line=0):
    return [(k, size, line) for k in range(start, stop)]


def carries(size):
    return float(model.bore(size)) ** 2.5


class Together(unittest.TestCase):
    def test_nominal_sizes(self):
        self.assertEqual([laid.nominal(d) for d in (2.38, 4.5, 6.63, 8.63, 10.75, 12.75, 14, 20, 42)], [2, 4, 6, 8, 10, 12, 14, 20, 42])
        self.assertEqual(laid.nominal(12), 12)  # BSEE gives some sizes by name already

    def test_one_pipe_all_along(self):
        self.assertEqual(laid.together(pipe(36, 0, 100), 100), (36, 1, 1))

    def test_nothing_or_too_little(self):
        self.assertIsNone(laid.together([], 100))
        self.assertIsNone(laid.together(pipe(36, 0, 40), 100))
        self.assertEqual(laid.together(pipe(36, 0, 60), 100), (36, 1, 1))

    def test_a_listed_line_that_winds_less_is_still_one_whole_pipe(self):
        self.assertEqual(laid.together([(k, 24, 0) for k in range(100) if k % 5 < 3], 100), (24, 1, 1))

    def test_pipes_side_by_side_add_up(self):
        self.assertEqual(laid.together(pipe(30, 0, 100, 1) + pipe(30, 0, 100, 2), 100), (30, 2, 1))
        size, side, over = laid.together(pipe(36, 0, 100, 1) + pipe(30, 0, 100, 2), 100)
        self.assertEqual((size, side), (36, 2))
        self.assertAlmostEqual(side * over * carries(36), carries(36) + carries(30), places=9)

    def test_a_taper_counts_for_its_narrow_half(self):
        size, side, over = laid.together(pipe(24, 0, 50, 1) + pipe(16, 50, 100, 2), 100)
        # Two lengths in a row: the falls in squared pressure add, and each goes by one over the square of what the pipe carries.
        whole = ((carries(24) ** -2 + carries(16) ** -2) / 2) ** -0.5
        self.assertAlmostEqual(side * over * carries(size), whole, places=9)
        self.assertEqual(side, 1)

    def test_the_number_of_pipes_is_what_lies_there_and_not_what_would_carry_as_much(self):
        # One 30-inch pipe with 20-inch ends carries about what two 20-inch ones do.
        size, side, over = laid.together(pipe(20, 0, 20, 1) + pipe(30, 20, 80, 2) + pipe(20, 80, 100, 3), 100)
        self.assertEqual((size, side), (30, 1))
        self.assertAlmostEqual(over * carries(30), (0.4 * carries(20) ** -2 + 0.6 * carries(30) ** -2) ** -0.5, places=9)
        # Two pipes along nearly all of the way are two, though a first stretch with one of them holds them back.
        size, side, over = laid.together(pipe(24, 0, 100, 1) + pipe(30, 10, 100, 2), 100)
        self.assertEqual((size, side), (30, 2))
        self.assertAlmostEqual(side * over * carries(30), (0.1 * carries(24) ** -2 + 0.9 * (carries(24) + carries(30)) ** -2) ** -0.5, places=9)

    def test_a_small_lateral_beside_a_trunk_line_changes_nothing_to_speak_of(self):
        size, side, over = laid.together(pipe(42, 0, 100, 1) + pipe(4, 30, 60, 2), 100)
        self.assertEqual((size, side), (42, 1))
        self.assertLess(over, 1.01)
        # Nor does it make a narrow place where the trunk line itself isn't listed.
        self.assertEqual(laid.together(pipe(42, 0, 80, 1) + pipe(4, 80, 100, 2), 100), (42, 1, 1))

    def test_a_wide_pipe_beside_part_of_the_line_does_not_name_it(self):
        """Kinder Morgan's 24-inch line in west Texas, with the Permian Highway beside 30 of its 103 miles."""
        size, side, over = laid.together(pipe(24, 0, 103, 1) + pipe(42, 0, 30, 2), 103)
        self.assertEqual((size, side), (24, 1))
        self.assertTrue(1 < over < 1.3)

    def test_a_short_line_does_not_count_one_pipe_many_times(self):
        """A listed line runs on past both ends of a line that has one sample, so that all of it is nearest to that one."""
        self.assertEqual(laid.together([(0, 30, 5)] * 9, 1), (30, 1, 1))
        self.assertEqual(laid.together([(0, 30, 5)] * 9 + [(0, 30, 6)] * 4, 1), (30, 2, 1))

    def test_many_thin_pipes_are_not_named_for_one_wide_one(self):
        size, side, _ = laid.together(pipe(30, 0, 100, 1) + pipe(12, 0, 60, 2), 100)
        self.assertEqual((size, side), (30, 1))


class Filled(unittest.TestCase):
    def test_a_short_link_between_two_of_its_company(self):
        size = [(36.0, 1, 1.0), None, (30.0, 2, 1.0), None]
        a, b = [0, 1, 2, 2], [1, 2, 3, 9]
        got = laid.filled(size, a, b, ["A"] * 4, [50, 0.2, 50, 0.2])
        self.assertEqual(got[1], (36.0, 1, 1.0))  # one 36 carries less than two 30s
        self.assertIsNone(got[3])  # nothing known at its far end
        self.assertIsNone(laid.filled(size, a, b, ["A", "B", "A", "A"], [50, 0.2, 50, 0.2])[1])  # another company's
        self.assertIsNone(laid.filled(size, a, b, ["A"] * 4, [50, 5, 50, 0.2])[1])  # too long to guess at


class Alike(unittest.TestCase):
    def test_a_line_all_of_one_size_keeps_it_where_the_sketch_strays(self):
        found = {0: pipe(42, 0, 30, 7), 1: pipe(42, 0, 5, 7)}
        size, samples, miles = [(42.0, 1, 1.0), None, None, None], {0: 30, 1: 40, 2: 30, 3: 10}, [3.7, 5, 3.7, 1.2]
        got = laid.alike(size, found, samples, [9, 9, 9, 8], ["TX"] * 4, miles)
        self.assertEqual(got, {1: (42.0, 1, 1.0), 2: (42.0, 1, 1.0)})  # the fourth is another line
        # Not past the state that has the list, nor from too short a part, nor where the part has two sizes.
        self.assertEqual(set(laid.alike(size, found, samples, [9] * 4, ["TX", "TX", "LA", "LA"], miles)), {1})
        self.assertEqual(laid.alike(size, found, {**samples, 2: 300}, [9, 9, 9, 8], ["TX"] * 4, miles), {})
        self.assertEqual(laid.alike(size, {**found, 1: pipe(24, 0, 5, 7)}, samples, [9, 9, 9, 8], ["TX"] * 4, miles), {})

    def test_it_runs_as_many_pipes_as_the_rest(self):
        found = {0: pipe(30, 0, 30, 1) + pipe(30, 0, 30, 2)}
        self.assertEqual(laid.alike([(30.0, 2, 1.0), None], found, {0: 30, 1: 20}, [1, 1], ["", ""], [4, 3]), {1: (30.0, 2, 1.0)})


class Gas(unittest.TestCase):
    """The rules of model.py and gasnet.py for listed pipe."""

    def test_line_ends_count_by_what_their_pipes_carry(self):
        # Places 0, 1, 2 and 3 are the ends of four lines that meet at 4: a 4-inch, a 36-inch and two of no listed size.
        a, b = np.array([0, 1, 2, 3]), np.full(4, 4)
        inches, one = np.array([4.0, 36, 0, 0]), np.ones(4)
        wide, most = model.outlets(5, a, b, np.array(["TX"] * 5), np.array([0, 1, 2, 3]), inches, one.astype(int), one)
        self.assertAlmostEqual(wide[1] / wide[0], np.sqrt(model.resistance(1, 4, 1) / model.resistance(1, 36, 1)))
        self.assertAlmostEqual(wide[0] + wide[1], 2)  # listed ends come to one each on average, as the others do
        self.assertEqual(wide[2:4].tolist(), [1, 1])
        self.assertTrue(np.isinf(most[2:]).all())
        self.assertTrue(5 < most[0] < 50, most[0])  # a 4-inch line takes some millions of cubic feet a day, not 366
        self.assertTrue(1500 < most[1] < 6000, most[1])

    def test_a_plant_goes_to_the_nearest_line_that_can_feed_it(self):
        tree = model.cKDTree([(0.0, 0.0), (1000.0, 0.0), (9000.0, 0.0)])
        most = np.array([10.0, 300.0, np.inf])
        self.assertEqual([model.nearest(tree, (0, 0), gas, most, 5000)[1] for gas in (5, 100, 2000)], [0, 1, 0])
        self.assertEqual(model.nearest(tree, (0, 0), 2000, most, 10000)[1], 2)

    def test_what_a_company_has_left_goes_to_its_other_lines(self):
        owner, miles = np.array(["A, TX"] * 3), np.array([60.0, 40.0, 100.0])
        stock = {"A, TX": {36: 70.0, 24: 90.0, 12: 100.0}}
        rest = model.left(stock, owner, miles, np.array([36.0, 24.0, 0.0]), np.array([1, 2, 1]))["A, TX"]
        self.assertEqual(rest, {36.0: 10.0, 24.0: 10.0, 12.0: 100.0})
        # A stock that the listed lines use up still says how common each size is.
        self.assertEqual(model.left(stock, owner, miles * 9, np.array([36.0, 24.0, 12.0]), np.ones(3, int)), stock)
        self.assertEqual(model.left(stock, owner, np.array([600.0, 400.0, 1500.0]), np.array([36.0, 24.0, 0.0]), np.ones(3, int))["A, TX"], stock["A, TX"])

    def test_a_size_from_the_rest_of_a_line_gives_way_to_the_gas_and_one_listed_there_doesnt(self):
        inches = np.array([8.0, 8, 8, 42])
        most = model.room(inches, np.ones(4), np.ones(4)) / model.DAY  # million cubic feet a day
        self.assertTrue(20 < most[0] < 100, most[0])
        self.assertTrue(2500 < most[3] < 8000, most[3])
        gas, same = np.array([2180.0, 15, 2180, 2180]), np.array([True, True, False, True])
        self.assertEqual(model.overrun(gas, most, same).tolist(), [True, False, False, False])

    def test_field_gas_follows_the_width_within_a_district(self):
        state, district = np.array(["TX"] * 3 + ["OH"]), {0: "WEST", 1: "WEST", 2: "EAST", 3: ""}
        rich = model.richness(state, district, [0, 1, 2, 3], {"TX": {"WEST": 0.9, "EAST": 0.1}}, np.array([2.0, 1.0, 5.0, 1.0]))
        np.testing.assert_allclose(rich, [0.6, 0.3, 0.1, 1])


class Lists(unittest.TestCase):
    def test_a_line_that_isnt_open_yet_lends_no_line_its_size(self):
        """One page of the list, with Western Gateway in it beside a line of the same company that is in use."""
        import finer

        line = lambda permit, size, y: {"attributes": {"OPERATOR": "PHILLIPS 66 PIPELINE LLC", "SYSTEM_NAME": "X", "COMMODITY": "REFINED LIQUID PRODUCT", "SYSTEM_TYPE": "Hazardous Liquid Transmission", "STATUS": "In Service", "DIAMETER": size, "T4PERMIT": permit}, "geometry": {"paths": [[[-101.4, y], [-101.2, y]]]}}
        with tempfile.TemporaryDirectory() as folder:
            for name in ("texas-pipelines", "offshore-pipelines"):
                os.makedirs(f"{folder}/{name}")
            with gzip.open(f"{folder}/texas-pipelines/0.json.gz", "wt") as f:
                json.dump({"features": [line("10804", 20, 35.6), line("00520", 12.75, 35.61)]}, f)
            found, _ = finer.records(folder, "texas-pipelines", finer.texan)
        self.assertEqual(sorted((row[5], finer.is_open(row)) for row in found), [(12.75, True), (20, False)])
        self.assertEqual([row[5] for row, _ in laid.working(found)], [12.75])


@unittest.skipUnless(TWIN, "NATIONAL_TWIN is not set")
class Listed(unittest.TestCase):
    """listed.json.gz itself, by lines whose size is public knowledge."""

    @classmethod
    def setUpClass(cls):
        cls.mapped = laid.mapped(TWIN)

    def test_it_belongs_to_this_drawing(self):
        for layer, (lines, links, _) in self.mapped.items():
            size, side, over, by = facts.listed(layer, links)
            self.assertEqual(len(size), len(links))
            self.assertTrue((size > 0).any(), layer)
            self.assertTrue(((size == 0) | (size >= 1) & (size <= 48)).all())
            # A line is never named for a pipe that carries twice what it does, and nearly all carry about what the pipes they are named for would.
            self.assertGreater((side * over)[size > 0].min(), 0.5)
            miles = np.array([laid.network.length(p) for *_, p in links])
            near = (over > 0.35) & (over < 1.5)
            self.assertGreater(miles[near & (size > 0)].sum() / miles[size > 0].sum(), 0.99, layer)
            self.assertLess(over.max(), 2)
            # A line that EIA never drew, and whose size comes with its route, has that one from end to end and says whose word it is. No other
            # line has a permit's, or OpenStreetMap's.
            permit = np.array([lines[l[0]].inches for l in links])
            self.assertEqual(by[permit > 0].tolist(), [facts.LISTS[lines[l[0]].by] for l in links if lines[l[0]].inches])
            self.assertEqual(size[permit > 0].tolist(), permit[permit > 0].tolist())
            self.assertEqual(set(by[(size > 0) & (permit == 0)].tolist()) - {facts.TEXAS, facts.OFFSHORE, facts.SAME}, set())
            self.assertFalse(by[size == 0].any())
        with self.assertRaises(ValueError):
            facts.listed("gas", self.mapped["gas"][1][1:])

    def test_well_known_lines(self):
        """The size each company gives for its line. By miles, since a line can have a loop or a branch of another size."""
        lines, links, _ = self.mapped["gas"]
        size, _, _, by = facts.listed("gas", links)
        miles, operator = np.array([laid.network.length(p) for *_, p in links]), np.array([key(lines[l[0]].operator) for l in links])
        for name, inches in (("GULF COAST EXPRESS", 42), ("COMANCHE TRAIL", 42), ("VALLEY CROSSING", 48), ("ROADRUNNER", 30), ("GULFSTREAM", 36)):
            mine = (operator == key(name)) & (size > 0)
            self.assertGreater(miles[mine].sum(), 20, name)
            self.assertGreater(miles[mine & (size == inches)].sum() / miles[mine].sum(), 0.95, name)
        # These two run from Waha to the border near El Paso with a third beside them, and only their names tell which is which.
        for name, inches in (("COMANCHE TRAIL", 42), ("ROADRUNNER", 30)):
            mine = operator == key(name)
            self.assertGreater(miles[mine & (size == inches)].sum() / miles[mine].sum(), 0.95, name)
        # Gulf Coast Express is 42 inches for its whole length, and EIA's sketch strays from most of it.
        self.assertGreater(miles[(operator == key("GULF COAST EXPRESS")) & (size == 42)].sum(), 400)
        # Destin laid 76 miles of 36-inch pipe from Main Pass 260 to Pascagoula, and 45 of 24-inch on to Viosca Knoll 900.
        for inches, long in ((36, 76), (24, 45)):
            self.assertAlmostEqual(miles[(operator == "DESTIN") & (size == inches) & facts.on_list(by)].sum(), long, delta=4)


if __name__ == "__main__":
    unittest.main()
