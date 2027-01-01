"""Tests of how high the pressure in each gas line may go: what the documents say, which pipe each speaks for, and how a place where
lines of different limits meet is cut into levels.

    python3 -B -m unittest test_pressures        # from web/scripts/national. With NATIONAL_SOURCES set, also holds every figure to its document
"""
import csv
import io
import json
import math
import os
import re
import shutil
import subprocess
import tempfile
import unittest
import zipfile
from types import SimpleNamespace

import numpy as np

import build
import fit
import model
import pressures

DATA = os.path.join(os.path.dirname(os.path.abspath(__file__)), "../../data/national")
SOURCES = os.environ.get("NATIONAL_SOURCES")
MILE_OF_LONGITUDE = 1 / (69.172 * math.cos(math.radians(40)))


def report(psi, miles=0.0, inches=30, who="ALPHA PIPELINE CO", number="1", year=2015, north=0.0):
    """A report so many miles east of 100° W on the 40th parallel."""
    return pressures.Report(number, who, (-100 + miles * MILE_OF_LONGITUDE, 40 + north / 69), psi, inches, year)


class Line:
    """A line of ten-mile links along the 40th parallel, every one ALPHA's unless it says otherwise."""

    def __init__(self, count, owners=None):
        self.links = [(0, i, i + 1, [(-100 + 10 * j * MILE_OF_LONGITUDE, 40.0) for j in (i, i + 1)]) for i in range(count)]
        self.a, self.b, self.miles = np.arange(count), np.arange(1, count + 1), np.full(count, 10.0)
        self.inches, self.operator = np.full(count, 30), np.array(owners or ["ALPHA"] * count)

    def limits(self, found):
        """What `pressures.limits` says of it when these are the only reports there are."""
        was, pressures.reports = pressures.reports, lambda sources: found
        try:
            return pressures.limits(self.links, self.a, self.b, self.miles, self.inches, self.operator, "")
        finally:
            pressures.reports = was


class Speaking(unittest.TestCase):
    def test_pipe_between_two_reports_that_agree_has_their_limit_however_far_apart_they_are(self):
        line = Line(40)
        psi, which, documents = line.limits([report(936, 5, number="A"), report(940, 385, number="B")])
        self.assertTrue(((psi == 936) | (psi == 940)).all(), psi)
        # Each pipe goes by the nearer of the two.
        self.assertEqual((psi[0], psi[10], psi[30], psi[39]), (936, 936, 940, 940))
        self.assertEqual([documents[w]["number"] for w in (which[0], which[39])], ["A", "B"])
        self.assertEqual(documents[which[0]], {"psi": 936, "by": "", "number": "A", "year": 2015})

    def test_pipe_past_the_last_report_has_it_only_where_two_that_agree_are_near(self):
        psi, *_ = Line(40).limits([report(936, 3), report(936, 45)])
        # The further of the two is 92 miles from the middle of the tenth link, and 102 from the next one's.
        self.assertEqual(np.flatnonzero(psi).tolist(), list(range(10)))

    def test_reports_that_disagree_leave_what_is_between_them_without_a_limit(self):
        psi, which, _ = Line(10).limits([report(1440, 5), report(800, 85)])
        self.assertFalse(psi.any())
        self.assertTrue((which == -1).all())

    def test_one_report_alone_or_two_of_one_place_say_nothing(self):
        self.assertFalse(Line(10).limits([report(936, 45)])[0].any())
        self.assertFalse(Line(10).limits([report(936, 45), report(936, 45.5)])[0].any())

    def test_a_report_never_speaks_for_another_company_nor_for_small_pipe(self):
        line = Line(10, ["ALPHA"] * 5 + ["BETA"] * 5)
        line.inches[2] = 12
        psi, *_ = line.limits([report(936, 5), report(936, 45)])
        self.assertEqual(psi.tolist(), [936, 936, 0, 936, 936, 0, 0, 0, 0, 0])
        # Nor does one about small pipe speak for large, or one that lies too far from any of its company's lines.
        self.assertFalse(Line(10).limits([report(936, 5, 8), report(936, 45, 8)])[0].any())
        self.assertFalse(Line(10).limits([report(936, 5, north=9), report(936, 45, north=9)])[0].any())

    def test_a_report_with_no_size_is_of_the_pipe_it_stands_on_unless_no_main_line_has_its_limit(self):
        self.assertTrue(pressures.speaks(report(936, inches=0), 30))
        self.assertFalse(pressures.speaks(report(936, inches=0), 12))
        self.assertFalse(pressures.speaks(report(125, inches=0), 30))
        self.assertTrue(pressures.speaks(report(936, inches=36), 12))

    def test_a_document_about_a_whole_line_outweighs_a_report_and_keeps_to_the_pipe_it_names(self):
        line = Line(6, ["NORTHERN BORDER"] * 6)
        line.inches[:] = [42, 42, 42, 42, 36, 30]
        psi, which, documents = line.limits([report(1200, 5, 42, "NORTHERN BORDER PIPELINE COMPANY"), report(1200, 35, 42, "NORTHERN BORDER PIPELINE COMPANY")])
        self.assertEqual(psi[:4].tolist(), [1435] * 4)
        self.assertEqual(documents[which[0]], {"psi": 1435, "by": "PHMSA", "number": "PI-81-014", "year": 1981})
        self.assertNotIn(1435, psi[4:])


class Files(unittest.TestCase):
    def test_only_reports_with_a_place_and_a_limit_on_a_line_are_kept_and_nobodys_name_is_read(self):
        columns = [*pressures.READS["2010-2026.zip"].values(), "PREPARER_NAME", "PREPARER_TELEPHONE"]
        row = {"REPORT_NUMBER": "20150001", "NAME": "ALPHA PIPELINE CO", "LOCATION_LONGITUDE": "-100", "LOCATION_LATITUDE": "40", "MOP_PSIG": "936", "PIPE_DIAMETER": "30", "IYEAR": "2015", "SYSTEM_PART_INVOLVED": "ONSHORE PIPELINE, INCLUDING VALVE SITES", "PREPARER_NAME": "SOMEBODY", "PREPARER_TELEPHONE": "555"}
        rows = [row, {**row, "LOCATION_LONGITUDE": "100"}, {**row, "MOP_PSIG": ""}, {**row, "MOP_PSIG": "15"}, {**row, "LOCATION_LATITUDE": ""}, {**row, "SYSTEM_PART_INVOLVED": "UNDERGROUND GAS STORAGE, INCLUDING WELLS"}, {**row, "SYSTEM_PART_INVOLVED": "ONSHORE REGULATOR/METERING STATION EQUIPMENT AND PIPING", "PIPE_DIAMETER": ""}]
        with tempfile.TemporaryDirectory() as folder:
            os.mkdir(f"{folder}/phmsa-incidents")
            for name, read in pressures.READS.items():
                out = io.StringIO()
                table = csv.DictWriter(out, columns if name == "2010-2026.zip" else list(read.values()), delimiter="\t")
                table.writeheader()
                if name == "2010-2026.zip":
                    table.writerows(rows)
                with zipfile.ZipFile(f"{folder}/phmsa-incidents/{name}", "w") as z:
                    z.writestr("incident_table.txt", out.getvalue().encode("latin-1"))
            got = pressures.reports(folder)
        self.assertEqual([(r.psi, r.inches, r.at) for r in got], [(936, 30, (-100, 40)), (936, 30, (-100, 40)), (936, 0, (-100, 40))])
        self.assertNotIn("SOMEBODY", str(got))
        for read in pressures.READS.values():
            self.assertFalse([c for c in read.values() if re.search("PREPARER|AUTHORIZER|CONTACT|PHONE|EMAIL|STREET|ADDRESS", c)])

    @unittest.skipUnless(SOURCES and shutil.which("pdftotext"), "needs the documents, and pdftotext")
    def test_every_figure_for_a_whole_line_is_in_its_document_word_for_word(self):
        own = {"PI-81-014": "ferc-pressures/PI81014.pdf", "CP16-10": "ferc-pressures/CP16-10.pdf", "CP14-518": "ferc-louisiana/golden-pass-final-eis-2016-whole.pdf", "CP15-551": "ferc-louisiana/calcasieu-pass-final-eis-v1-2018-10.pdf"}
        plain = lambda text: re.sub(r"\s+", " ", text.replace("’", "'"))
        for company, w in pressures.WHOLE.items():
            with self.subTest(company):
                if w.number in own:
                    text = subprocess.run(["pdftotext", "-layout", f"{SOURCES}/{own[w.number]}", "-"], capture_output=True, check=True, text=True).stdout
                else:
                    with open(f"{SOURCES}/federal-register-pressures/{w.number}.txt") as f:
                        text = f.read()
                self.assertIn(w.words, plain(text))
                self.assertIn(w.psi, [round(float(v.replace(",", ""))) for v in re.findall(r"\d[\d,]*(?:\.\d+)?", w.words)])
                # The document is about this line: it names the company.
                self.assertIn(company.removeprefix("PNGTS ").split()[0], plain(text).upper())


def joint(limits, flows, put=(0.0,) * 9, inches=30):
    """Pipes that all meet at place 0, each from a place of its own: the network as `build.reduced` leaves it."""
    size = len(limits)
    n = SimpleNamespace(limit=np.array(limits), a=np.arange(1, size + 1), b=np.zeros(size, int), operator=np.array(["A", "B", "C", "D"][:size]))
    runs = [[i + 1, 0, 1.0, 100.0, float(q), inches, 1] for i, q in enumerate(flows)]
    return n, list(range(10, 11 + size)), runs, np.arange(size)


class Levels(unittest.TestCase):
    def test_a_place_becomes_one_for_every_level_of_pressure_that_meets_there(self):
        n, places, runs, run = joint([1440, 800, 1000], [5.0, -3.0, -2.0])
        places, got, tops, cut = build.levels(n, places, runs, run)
        self.assertEqual(cut, {0: [0, 4, 5]})
        self.assertEqual(places, [10, 11, 12, 13, 10, 10])
        self.assertEqual(tops, [800, 1440, 800, 1000, 1000, 1440])
        # Each pipe ends at its own level, and a metering run goes down from each level to the next.
        self.assertEqual([r[1] for r in got[:3]], [5, 0, 4])
        self.assertEqual([r[:2] for r in got[3:]], [[4, 0], [5, 4]])
        # The runs that were there keep all they had but their end, and gas balances at every level.
        self.assertEqual([r[2:] for r in got[:3]], [r[2:] for r in runs])
        left = np.zeros(len(places))
        for a, b, _, _, q, *_ in got:
            left[a] -= q
            left[b] += q
        np.testing.assert_allclose(left[[0, 4, 5]], 0, atol=1e-12)
        # What goes down from 1,440 is all of it, and from 1,000 to 800 only what the 800 pipe takes away.
        self.assertEqual([r[4] for r in got[3:]], [3.0, 5.0])

    def test_a_metering_run_is_as_wide_as_all_the_pipe_below_it(self):
        n, places, runs, run = joint([1440, 800, 800], [5.0, -3.0, -2.0])
        _, got, *_ = build.levels(n, places, runs, run)
        *_, inches, pipes = got[-1]
        self.assertEqual((inches, pipes), (30, 2.0))
        self.assertAlmostEqual(got[-1][2], float(model.drag(30, 0, 2.0, 2)))
        self.assertGreater(got[-1][2], 0)

    def test_pipes_with_nearly_the_same_limit_meet_as_they_are_and_keep_to_the_lowest(self):
        n, places, runs, run = joint([1000, 936, 975], [5.0, -3.0, -2.0])
        places, got, tops, cut = build.levels(n, places, runs, run)
        self.assertEqual((len(places), len(got), tops[0], cut), (4, 3, 936, {}))

    def test_a_run_keeps_to_the_lowest_limit_along_it(self):
        n = SimpleNamespace(limit=np.array([1000, 950]), a=np.array([1, 2]), b=np.array([2, 0]), operator=np.array(["A", "A"]))
        _, _, tops, _ = build.levels(n, [0, 1], [[1, 0, 2.0, 1.0, 5.0, 30, 1]], np.array([0, 0]))
        self.assertEqual(tops, [950, 950])

    def test_gas_enters_at_the_highest_level_and_leaves_from_the_lowest(self):
        cut = {1: [1, 3, 4]}
        got = build.placed(np.array([[1.0, 5.0, -2.0], [1.0, -4.0, 3.0]]), [0, 1, 2, 1, 1], cut)
        np.testing.assert_allclose(got, [[1, 0, -2, 0, 5], [1, -4, 3, 0, 0]])

    def test_a_station_pushes_gas_into_its_own_companys_highest_line_there(self):
        n, places, runs, run = joint([1440, 800, 1000], [5.0, -3.0, -2.0])
        places, runs, _, cut = build.levels(n, places, runs, run)
        # Places are numbered 10 and up in the whole network, so its lines are too.
        n.a, n.b = n.a + 10, n.b + 10
        self.assertEqual([build.lifted(n, places, runs, run, cut[0], 10, link) for link in range(3)], [(5, 0), (0, 1), (4, 2)])
        # One by its company's lower line belongs to the higher one, which it works for, and one by the higher stays there.
        n.operator = np.array(["A", "A", "C"])
        self.assertEqual([build.lifted(n, places, runs, run, cut[0], 10, link) for link in range(3)], [(5, 0), (5, 0), (4, 2)])
        # But not where the higher line has next to no gas for its machines, which then work for the line they stand by.
        n.q = np.array([1.0, 80.0, 0.0])
        self.assertEqual([build.lifted(n, places, runs, run, cut[0], 10, 1, watts) for watts in (0, 1e5, 5e6)], [(5, 0), (5, 0), (0, 1)])
        n.q = np.array([45.0, 80.0, 0.0])
        self.assertEqual(build.lifted(n, places, runs, run, cut[0], 10, 1, 5e6), (5, 0))
        # One whose company has no line there works for the highest of all.
        n.operator = np.array(["A", "B", "C"])
        run = run.copy()
        run[1] = -1
        self.assertEqual(build.lifted(n, places, runs, run, cut[0], 10, 1), (5, 1))

    def test_a_station_that_works_for_another_level_is_on_the_nearest_line_there(self):
        n, places, runs, run = joint([1440, 800, 1440], [5.0, -3.0, -2.0])
        places, runs, _, cut = build.levels(n, places, runs, run)
        n.a, n.b, n.operator = n.a + 10, n.b + 10, np.array(["A"] * 3)
        for near in (0, 2):
            self.assertEqual(build.lifted(n, places, runs, run, cut[0], 10, 1, off=lambda link: link != near)[1], near)

    def test_a_place_between_two_limits_is_kept_when_plain_joints_go(self):
        def places(limits):
            n = SimpleNamespace(links=[0] * 3, a=np.array([0, 1, 2]), b=np.array([1, 2, 3]), put=np.array([5.0, 0, 0, -5]), months=[], k=np.ones(3), q=np.zeros(3), inches=np.full(3, 24), strands=np.ones(3, int), mix=np.zeros((3, 4)), miles=np.ones(3), limit=np.array(limits))
            return build.reduced(n, {})[0]

        self.assertEqual(places([1000, 1000, 1000]), [0, 3])
        self.assertEqual(places([1000, 1000, 800]), [0, 2, 3])
        self.assertEqual(places([1000, 960, 960]), [0, 3])


class Shipped(unittest.TestCase):
    """The files as the page has them."""

    @classmethod
    def setUpClass(cls):
        _, cls.lines, _ = fit.unpack(f"{DATA}/lines.bin.gz")
        cls.head, cls.flow, _ = fit.unpack(f"{DATA}/flow.bin.gz")
        with open(f"{DATA}/facts.json") as f:
            cls.facts = json.load(f)

    def test_every_line_with_a_limit_names_its_document(self):
        limit, documents = self.lines["limit"], self.facts["limits"]
        self.assertEqual(len(limit), self.head["links"])
        self.assertLessEqual(limit.max(), len(documents))
        for d in documents:
            self.assertTrue(d["number"] and 300 <= d["psi"] <= 2500 and 1970 < d["year"] <= 2026, d)
        miles = self.lines["miles"][: len(limit)] / 1000
        self.assertAlmostEqual(miles[limit > 0].sum(), self.facts["totals"]["gas"]["limited"] + self.facts["north"]["limited"], delta=60)
        self.assertGreater(miles[limit > 0].sum(), 40_000)

    def test_no_place_may_hold_more_than_any_line_that_ends_there(self):
        psi = np.array([0, *(d["psi"] for d in self.facts["limits"])])[self.lines["limit"]]
        psi[psi == 0] = pressures.USUAL
        run = self.flow["run"].astype(int) - 1
        least = np.full(self.head["runs"], np.inf)
        np.minimum.at(least, run[run >= 0], psi[run >= 0])
        top, on = self.flow["top"], np.isfinite(least)
        self.assertEqual(len(top), self.head["places"])
        for end in (self.flow["a"], self.flow["b"]):
            self.assertTrue((top[end[on]] <= least[on]).all())
            # Nor much less: only where pipes of nearly the same limit meet.
            self.assertTrue((top[end[on]] >= build.SAME**2 * least[on]).all())
        # A run with no line of its own is a metering run, and goes from a higher place down to a lower one.
        # The joints to Canada come last and are no regulators of their own.
        between = ~on & (np.arange(len(on)) < self.head["north"]["joints"])
        a, b = self.flow["a"][between], self.flow["b"][between]
        self.assertGreater(len(a), 1000)
        self.assertTrue((top[a] > top[b]).all())
        for axis in "xy":
            self.assertTrue((self.flow[axis][a] == self.flow[axis][b]).all())


if __name__ == "__main__":
    unittest.main()
